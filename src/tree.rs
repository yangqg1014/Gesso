// SPDX-License-Identifier: MIT OR Apache-2.0
// SPDX-FileCopyrightText: 2026 The Gesso Authors
//! 树形控件：层级缩进、展开/收起、缩进引导线、选中态、虚拟视口。
//!
//! ```no_run
//! # use gesso::prelude::*;
//! # let theme = Theme::light(); let fonts = Fonts::load_system(); let scene = Scene::new();
//! # let ui = Ui::new(&theme, &fonts, &scene);
//! let tree = TreeNode::new("src", "src")
//!     .icon(&icons::FOLDER)
//!     .open(true)
//!     .child(TreeNode::new("main", "main.rs"))
//!     .child(TreeNode::new("lib", "lib.rs").badge("12", Tone::Accent));
//! let el = ui.tree()
//!     .root(tree)
//!     .row_height(30.0)
//!     .hover_keys("tree.")
//!     .build();
//! ```
//!
//! ## 状态放在哪里
//!
//! 树的"展开 / 收起"是**应用状态**，不是控件状态。两种给法：
//!
//! - 静态出图：`TreeNode::open(bool)` 写在数据里，`build()` 直接按它摊平。
//! - 可交互：`.expanded(|path| set.contains(path))`，把判定函数交给控件；点击某行时
//!   你会从 `st.focus` 拿到 `tree.0.1` 这样的 key（**下标路径**，与 label 无关），
//!   在应用里 toggle 这个路径再重绘即可。
//!
//! 行 key 一律是 `{前缀}{下标路径}`：`tree.0`、`tree.0.2`、`tree.1.0.3`。
//! 用下标而不是 label，label 改字不会让点击状态错位。

use crate::canvas::Canvas;
use crate::color::Color;
use crate::element::{Align, Element, Justify};
use crate::geom::{Radius, Rect};
use crate::icons::{self, Icon};
use crate::paint::{Background, Paint};
use crate::render::DrawCtx;
use crate::text::{TextStyle, Weight};
use crate::theme::Tone;
use crate::widgets::Ui;

/// 一个树节点（纯数据，可随意 clone）
#[derive(Clone)]
pub struct TreeNode {
    /// 业务标识（可选；行 key 用的是下标路径，不是这个）
    pub id: String,
    pub label: String,
    /// 前置图标；容器节点一般给 `icons::FOLDER`
    pub icon: Option<&'static Icon>,
    /// 右侧徽章（数量、状态）
    pub badge: Option<(String, Tone)>,
    /// 静态出图时的默认展开态
    pub open: bool,
    /// 副标题（第二行小字，可选）
    pub sub: Option<String>,
    pub children: Vec<TreeNode>,
    /// 这一行是否"有内容但不可展开"（灰色、不可点）
    pub dim: bool,
}

impl TreeNode {
    pub fn new(id: impl Into<String>, label: impl Into<String>) -> TreeNode {
        TreeNode {
            id: id.into(),
            label: label.into(),
            icon: None,
            badge: None,
            open: false,
            sub: None,
            children: Vec::new(),
            dim: false,
        }
    }

    pub fn icon(mut self, icon: &'static Icon) -> Self {
        self.icon = Some(icon);
        self
    }

    pub fn badge(mut self, text: impl Into<String>, tone: Tone) -> Self {
        self.badge = Some((text.into(), tone));
        self
    }

    pub fn open(mut self, v: bool) -> Self {
        self.open = v;
        self
    }

    pub fn sub(mut self, text: impl Into<String>) -> Self {
        self.sub = Some(text.into());
        self
    }

    pub fn dim(mut self, v: bool) -> Self {
        self.dim = v;
        self
    }

    pub fn child(mut self, node: TreeNode) -> Self {
        self.children.push(node);
        self
    }

    pub fn children(mut self, nodes: Vec<TreeNode>) -> Self {
        self.children.extend(nodes);
        self
    }

    pub fn has_children(&self) -> bool {
        !self.children.is_empty()
    }

    /// 节点总数（含自身）
    pub fn count(&self) -> usize {
        1 + self.children.iter().map(|c| c.count()).sum::<usize>()
    }
}

/// 摊平后的一行
struct FlatRow<'a> {
    node: &'a TreeNode,
    path: String,
    depth: usize,
    /// 祖先里谁还有后续兄弟（用于画引导线时判断竖线要不要继续往下）
    spine: Vec<bool>,
    /// 是不是父节点的最后一个孩子（决定引导线画成 └ 还是 ├）
    last: bool,
    open: bool,
}

/// 树控件构造器
pub struct Tree<'a> {
    ui: Ui<'a>,
    roots: Vec<TreeNode>,
    row_h: f32,
    indent: f32,
    prefix: Option<String>,
    selected: Option<String>,
    guides: bool,
    chevron_x: f32,
    expanded: Option<Box<dyn Fn(&str) -> bool + 'a>>,
    viewport: Option<f32>,
    offset: f32,
    width: Option<f32>,
}

impl<'a> Tree<'a> {
    pub fn new(ui: Ui<'a>) -> Tree<'a> {
        Tree {
            ui,
            roots: Vec::new(),
            row_h: 30.0,
            indent: 18.0,
            prefix: None,
            selected: None,
            guides: true,
            chevron_x: 16.0,
            expanded: None,
            viewport: None,
            offset: 0.0,
            width: None,
        }
    }

    /// 单根
    pub fn root(mut self, node: TreeNode) -> Self {
        self.roots = vec![node];
        self
    }

    /// 多根（森林）
    pub fn nodes(mut self, nodes: Vec<TreeNode>) -> Self {
        self.roots = nodes;
        self
    }

    pub fn row_height(mut self, h: f32) -> Self {
        self.row_h = h;
        self
    }

    /// 每层缩进（像素）
    pub fn indent(mut self, px: f32) -> Self {
        self.indent = px;
        self
    }

    /// 行 key 前缀，默认 `"tree."` → `tree.0.1`
    pub fn hover_keys(mut self, prefix: &str) -> Self {
        self.prefix = Some(prefix.to_string());
        self
    }

    /// 选中行的下标路径（如 `"0.2"`）
    pub fn selected(mut self, path: Option<&str>) -> Self {
        self.selected = path.map(|s| s.to_string());
        self
    }

    /// 缩进引导线（默认开）
    pub fn guides(mut self, on: bool) -> Self {
        self.guides = on;
        self
    }

    /// 展开判定：给一个闭包，控件每帧按它决定摊平哪些节点。
    ///
    /// 不给时用 `TreeNode::open`（静态出图够用）。
    pub fn expanded(mut self, f: impl Fn(&str) -> bool + 'a) -> Self {
        self.expanded = Some(Box::new(f));
        self
    }

    /// 视口高度：超出裁剪，配合 `.offset()` 做滚动
    pub fn viewport(mut self, h: f32) -> Self {
        self.viewport = Some(h);
        self
    }

    /// 滚动位移（像素，正数向下）。命中会自动补偿，不用手算坐标。
    pub fn offset(mut self, px: f32) -> Self {
        self.offset = px;
        self
    }

    pub fn w(mut self, w: f32) -> Self {
        self.width = Some(w);
        self
    }

    pub fn build(self) -> Element {
        let t = self.ui.theme;
        let mut rows: Vec<FlatRow> = Vec::new();
        for (i, n) in self.roots.iter().enumerate() {
            flatten(n, &i.to_string(), 0, &mut Vec::new(), i + 1 == self.roots.len(), self.expanded.as_deref(), &mut rows);
        }

        let prefix = self.prefix.clone().unwrap_or_else(|| "tree.".to_string());
        let row_h = self.row_h;
        let indent = self.indent;
        let guides = self.guides;
        let chevron_x = self.chevron_x;
        let sel = self.selected.clone();
        let scene = self.ui.scene;

        let mut body = Element::col();
        let total = rows.len();
        for (i, r) in rows.iter().enumerate() {
            // 虚拟视口：视口外整行跳过，只构造可见的那一屏
            if self.viewport.is_some() {
                let y = i as f32 * row_h;
                if y + row_h < self.offset - 0.5 || y > self.offset + self.viewport.unwrap() + 0.5 {
                    continue;
                }
            }
            let key = format!("{prefix}{}", r.path);
            let hovered = scene.hovered(&key);
            let selected = sel.as_deref() == Some(r.path.as_str());
            let spine = r.spine.clone();
            let depth = r.depth;
            let has_kids = r.node.has_children();
            let open = r.open;

            let bg = if selected {
                Background::new(Paint::Solid(t.accent_soft)).radius(7.0)
            } else if hovered {
                Background::new(Paint::Solid(t.surface_2)).radius(7.0)
            } else {
                Background::new(Paint::Solid(Color::TRANSPARENT)).radius(7.0)
            };

            // 缩进引导线：画在背景之上、内容之下（Element 的 shape 层）
            let guide_c = t.border.with_alpha(0.85);
            let pad_left = 8.0 + depth as f32 * indent;
            let mut row = Element::row()
                .key(&key)
                .h(row_h)
                .padding(crate::geom::EdgeInsets::new(0.0, 8.0, 0.0, pad_left))
                .gap(6.0)
                .align(Align::Center)
                .bg(bg);
            if guides && depth > 0 {
                let last = r.last;
                row = row.shape(move |c: &mut Canvas, rect: Rect, _ctx: &DrawCtx| {
                    let cx = |d: usize| (rect.x + 8.0 + d as f32 * indent + chevron_x * 0.5 - 1.0).round();
                    // 祖先竖线：只要那一层还有后续兄弟就一路画下去
                    for d in 0..depth {
                        if !spine.get(d).copied().unwrap_or(false) {
                            continue;
                        }
                        c.fill_rect(Rect::new(cx(d), rect.y, 1.0, rect.h), guide_c);
                    }
                    // 自己这一层的肘线：├ 或 └
                    let x = cx(depth - 1);
                    let mid = rect.y + (rect.h * 0.5).round();
                    c.fill_rect(Rect::new(x, if last { mid } else { rect.y }, 1.0, if last { rect.h - mid + rect.y } else { rect.h }), guide_c);
                    c.fill_rect(Rect::new(x, mid, chevron_x * 0.5 + 2.0, 1.0), guide_c);
                });
            }

            // 折叠箭头 / 占位
            if has_kids {
                let icon = if open { &icons::CHEVRON_DOWN } else { &icons::CHEVRON_RIGHT };
                row = row.child(
                    Element::stack()
                        .size(chevron_x, row_h)
                        .child(Element::row().align(Align::Center).child(Element::icon(icon, 12.0, t.text_muted))),
                );
            } else {
                row = row.child(Element::stack().size(chevron_x, row_h));
            }

            if let Some(ic) = r.node.icon {
                let tint = if has_kids { t.accent } else { t.text_muted };
                row = row.child(Element::icon(ic, 15.0, tint));
            }

            // 标题（可带副标题两行）
            let label_c = if r.node.dim {
                t.text_faint
            } else if selected {
                t.accent
            } else if has_kids {
                t.text
            } else {
                t.text_soft
            };
            let weight = if selected || (has_kids && open) { Weight::Semibold } else { Weight::Regular };
            let mut label_col = Element::col().grow(1.0).gap(0.0);
            label_col = label_col.child(Element::text(
                &r.node.label,
                TextStyle::new(13.0, weight, label_c).line_height(if r.node.sub.is_some() { 16.0 } else { row_h }),
            ));
            if let Some(sub) = &r.node.sub {
                label_col = label_col.child(Element::text(
                    sub,
                    TextStyle::new(11.0, Weight::Regular, t.text_faint).line_height(14.0),
                ));
            }
            row = row.child(label_col);

            if let Some((text, tone)) = &r.node.badge {
                let (fg, bgc) = t.tone(*tone);
                row = row.child(
                    Element::stack()
                        .h(18.0)
                        .pad_xy(7.0, 0.0)
                        .radius(9.0)
                        .fill(bgc)
                        .child(
                            Element::row()
                                .justify(Justify::Center)
                                .align(Align::Center)
                                .child(Element::text(
                                    text,
                                    TextStyle::new(10.5, Weight::Semibold, fg).line_height(18.0),
                                )),
                        ),
                );
            }
            let _ = total;
            body = body.child(row);
        }

        let mut root = body;
        if let Some(w) = self.width {
            root = root.w(w);
        }
        match self.viewport {
            Some(h) => Element::stack()
                .h(h)
                .clip()
                .child(root.scroll_y(self.offset)),
            None => root,
        }
    }
}

fn flatten<'a>(
    node: &'a TreeNode,
    path: &str,
    depth: usize,
    spine: &mut Vec<bool>,
    last: bool,
    expanded: Option<&(dyn Fn(&str) -> bool + 'a)>,
    out: &mut Vec<FlatRow<'a>>,
) {
    let open = match expanded {
        Some(f) => f(path),
        None => node.open,
    };
    out.push(FlatRow { node, path: path.to_string(), depth, spine: spine.clone(), last, open });
    if !open {
        return;
    }
    let n = node.children.len();
    for (i, c) in node.children.iter().enumerate() {
        spine.push(i + 1 < n);
        let child_path = format!("{path}.{i}");
        flatten(c, &child_path, depth + 1, spine, i + 1 == n, expanded, out);
        spine.pop();
    }
}

/// 便捷：从 `tree.0.1.2` 这样的 key 里取下标路径 `0.1.2`
pub fn path_of_key<'k>(key: &'k str) -> Option<&'k str> {
    key.strip_prefix("tree.")
}

/// 便捷：把 `0.1.2` 解析成下标序列
pub fn parse_path(path: &str) -> Option<Vec<usize>> {
    path.split('.').map(|s| s.parse::<usize>().ok()).collect()
}

/// 树的默认底色容器（可选：只是省得自己写 card）
pub fn tree_card(ui: Ui, title: &str, body: Element) -> Element {
    let t = ui.theme;
    let mut card = Element::col()
        .pad(14.0)
        .gap(10.0)
        .radius(t.radius_lg)
        .bg(Background::new(Paint::Solid(t.surface)).radius(t.radius_lg))
        .border(1.0, t.hairline());
    if !title.is_empty() {
        card = card.child(Element::text(
            title,
            TextStyle::new(11.0, Weight::Semibold, t.text_faint).line_height(15.0).tracking(0.4),
        ));
    }
    card.child(body)
}

/// 树里常用的圆点状态（小圆 + 文案），省得每处重复写
pub fn tree_status(label: &str, tone: Tone, ui: Ui) -> Element {
    let (fg, _) = ui.theme.tone(tone);
    Element::row()
        .align(Align::Center)
        .gap(5.0)
        .child(Element::stack().size(6.0, 6.0).radii(Radius::all(3.0)).fill(fg))
        .child(Element::text(label, TextStyle::new(11.0, Weight::Medium, fg).line_height(14.0)))
}
