// SPDX-License-Identifier: MIT OR Apache-2.0
// SPDX-FileCopyrightText: 2026 The Gesso Authors
//! 表格控件：列宽（固定 / 弹性）、表头排序标记、斑马纹、悬浮行、多种单元格类型。
//!
//! ```no_run
//! # use gesso::prelude::*;
//! # let theme = Theme::light(); let fonts = Fonts::load_system(); let scene = Scene::new();
//! # let ui = Ui::new(&theme, &fonts, &scene);
//! let table = ui
//!     .table()
//!     .col("成员", ColumnWidth::Flex(1.4))
//!     .col("进度", ColumnWidth::Fixed(160.0))
//!     .col("状态", ColumnWidth::Fixed(96.0))
//!     .col_right("成本", ColumnWidth::Fixed(96.0))
//!     .row(vec![
//!         Cell::person("CM", "陈默", "设计系统", theme.accent, theme.accent_2),
//!         Cell::progress(0.82, Tone::Accent),
//!         Cell::badge("进行中", Tone::Accent),
//!         Cell::strong("¥48,200"),
//!     ])
//!     .build();
//! ```
//!
//! 表格本身只是"带尺寸的 Row + 分隔线"，保持和其余控件一致的纯函数式构造：
//! `build()` 之后就是一棵普通 `Element` 树。
//!
//! # 虚拟滚动 + 固定表头
//!
//! 数据量大时用 `.virtual_rows(总数, 起始行, 取行函数).viewport(高)`：
//! 只有可见的那一屏会真的构造 `Element`，表头留在视口外面所以永远固定，
//! 右侧自动出现滚动条。10 万行也只画十来行。
//!
//! ```no_run
//! # use gesso::prelude::*;
//! # let theme = Theme::light(); let fonts = Fonts::load_system(); let scene = Scene::new();
//! # let ui = Ui::new(&theme, &fonts, &scene);
//! let rows = |i: usize| vec![Cell::mono(format!("#{i}")), Cell::text(format!("第 {i} 行"))];
//! let table = ui
//!     .table()
//!     .col("编号", ColumnWidth::Fixed(90.0))
//!     .col("内容", ColumnWidth::Flex(1.0))
//!     .row_height(44.0)
//!     .hover_keys("row.")          // 行自动带 key，运行时能拿到 hover / click
//!     .virtual_rows(100_000, 400, rows)
//!     .viewport(480.0)
//!     .build();
//! ```

use crate::canvas::Canvas;
use crate::color::Color;
use crate::geom::{Radius, Rect};
use crate::render::DrawCtx;
use crate::element::{Align, Element, Justify};
use crate::icons::{self, Icon};
use crate::paint::{Background, Paint};
use crate::text::{TextAlign, TextStyle, Weight};
use crate::theme::Tone;
use crate::widgets::Ui;

/// 列宽
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ColumnWidth {
    /// 固定宽度（像素）
    Fixed(f32),
    /// 按权重分配剩余空间
    Flex(f32),
}

/// 排序方向（仅用于表头的小箭头）
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SortDir {
    Asc,
    Desc,
}

/// 单元格内容
pub enum Cell {
    Empty,
    /// 普通正文
    Text(String),
    /// 弱化正文（次要信息）
    Soft(String),
    /// 加粗正文（数字、金额）
    Strong(String),
    Mono(String),
    /// 数值 + 语义色
    Value(String, Tone),
    Badge(String, Tone),
    /// 圆点 + 文字
    Dot(String, Color),
    /// 头像 + 主标题 + 副标题
    Person {
        initials: String,
        name: String,
        sub: String,
        c0: Color,
        c1: Color,
    },
    /// 进度条 + 百分比
    Progress(f32, Tone),
    /// 迷你走势
    Spark(Vec<f32>, Tone),
    Icon(&'static Icon, Color),
    /// 任意自定义元素
    Node(Element),
}

impl Cell {
    pub fn text(s: impl Into<String>) -> Cell {
        Cell::Text(s.into())
    }
    pub fn soft(s: impl Into<String>) -> Cell {
        Cell::Soft(s.into())
    }
    pub fn strong(s: impl Into<String>) -> Cell {
        Cell::Strong(s.into())
    }
    pub fn mono(s: impl Into<String>) -> Cell {
        Cell::Mono(s.into())
    }
    pub fn value(s: impl Into<String>, tone: Tone) -> Cell {
        Cell::Value(s.into(), tone)
    }
    pub fn badge(s: impl Into<String>, tone: Tone) -> Cell {
        Cell::Badge(s.into(), tone)
    }
    pub fn dot(s: impl Into<String>, c: Color) -> Cell {
        Cell::Dot(s.into(), c)
    }
    pub fn person(
        initials: impl Into<String>,
        name: impl Into<String>,
        sub: impl Into<String>,
        c0: Color,
        c1: Color,
    ) -> Cell {
        Cell::Person {
            initials: initials.into(),
            name: name.into(),
            sub: sub.into(),
            c0,
            c1,
        }
    }
    pub fn progress(v: f32, tone: Tone) -> Cell {
        Cell::Progress(v, tone)
    }
    pub fn spark(data: &[f32], tone: Tone) -> Cell {
        Cell::Spark(data.to_vec(), tone)
    }
    pub fn icon(icon: &'static Icon, c: Color) -> Cell {
        Cell::Icon(icon, c)
    }
    pub fn node(el: Element) -> Cell {
        Cell::Node(el)
    }
}

struct Column {
    title: String,
    width: ColumnWidth,
    align: TextAlign,
    sort: Option<SortDir>,
}

/// 表格构造器，链式配置后 `build()` 出 `Element`
pub struct Table<'u, 'a> {
    ui: &'u Ui<'a>,
    cols: Vec<Column>,
    rows: Vec<Vec<Cell>>,
    row_h: f32,
    header_h: f32,
    zebra: bool,
    hover: Option<usize>,
    separator: bool,
    pad_x: f32,
    /// 虚拟滚动：总行数 + 起始行 + 行数据生成器（只为可见行构造 Element）
    virt: Option<Virt>,
    /// 视口高度（虚拟滚动时必须给，否则默认 320）
    viewport: Option<f32>,
    /// 行 key 前缀
    row_key_prefix: Option<String>,
    /// 选中行（下标与数据源一致）
    sel: Option<usize>,
}

struct Virt {
    total: usize,
    start: usize,
    rows_fn: Box<dyn Fn(usize) -> Vec<Cell>>,
}

impl<'a> Ui<'a> {
    pub fn table(&self) -> Table<'_, 'a> {
        Table {
            ui: self,
            cols: Vec::new(),
            rows: Vec::new(),
            row_h: 52.0,
            header_h: 36.0,
            zebra: false,
            hover: None,
            separator: true,
            pad_x: 10.0,
            virt: None,
            viewport: None,
            row_key_prefix: None,
            sel: None,
        }
    }
}

impl<'u, 'a> Table<'u, 'a> {
    pub fn col(mut self, title: &str, width: ColumnWidth) -> Self {
        self.cols.push(Column {
            title: title.to_string(),
            width,
            align: TextAlign::Left,
            sort: None,
        });
        self
    }

    pub fn col_right(mut self, title: &str, width: ColumnWidth) -> Self {
        self.cols.push(Column {
            title: title.to_string(),
            width,
            align: TextAlign::Right,
            sort: None,
        });
        self
    }

    pub fn col_center(mut self, title: &str, width: ColumnWidth) -> Self {
        self.cols.push(Column {
            title: title.to_string(),
            width,
            align: TextAlign::Center,
            sort: None,
        });
        self
    }

    /// 给最后添加的列加排序标记，如 `.sort_on(0, SortDir::Desc)`
    pub fn sort_on(mut self, idx: usize, dir: SortDir) -> Self {
        if let Some(c) = self.cols.get_mut(idx) {
            c.sort = Some(dir);
        }
        self
    }

    pub fn row(mut self, cells: Vec<Cell>) -> Self {
        self.rows.push(cells);
        self
    }

    pub fn filter_row(mut self, cells: Vec<Cell>) -> Self {
        // 语义别名：表头下方可以插一行"筛选行"
        self.rows.push(cells);
        self
    }

    pub fn row_height(mut self, h: f32) -> Self {
        self.row_h = h;
        self
    }

    pub fn header_height(mut self, h: f32) -> Self {
        self.header_h = h;
        self
    }

    pub fn zebra(mut self, on: bool) -> Self {
        self.zebra = on;
        self
    }

    /// 高亮某一行（做静态效果图时用）
    pub fn hover_row(mut self, idx: usize) -> Self {
        self.hover = Some(idx);
        self
    }

    pub fn separator(mut self, on: bool) -> Self {
        self.separator = on;
        self
    }

    pub fn pad_x(mut self, p: f32) -> Self {
        self.pad_x = p;
        self
    }

    /// 虚拟滚动：只构造 `start..start+可见行数` 的 Element，100 万行也只画一屏。
    /// 列宽固定行高时必须用 `.row_height()` 指定，`rows_fn` 负责按下标取一行数据。
    pub fn virtual_rows(
        mut self,
        total: usize,
        start: usize,
        rows_fn: impl Fn(usize) -> Vec<Cell> + 'static,
    ) -> Self {
        self.virt = Some(Virt { total, start, rows_fn: Box::new(rows_fn) });
        self
    }

    /// 视口高度：超出部分裁掉，表头固定不动
    pub fn viewport(mut self, h: f32) -> Self {
        self.viewport = Some(h);
        self
    }

    /// 标记选中行（会给它刷一层强调底色）
    pub fn selected(mut self, row: Option<usize>) -> Self {
        self.sel = row;
        self
    }

    /// 给每行挂 key（`前缀 + 行号`），运行时命中它就能拿到悬浮 / 点击的行，
    /// 不用自己算鼠标在表格里的相对坐标。
    pub fn hover_keys(mut self, prefix: &str) -> Self {
        self.row_key_prefix = Some(prefix.to_string());
        self
    }

    pub fn build(mut self) -> Element {
        let t = self.ui.theme;
        let mut root = Element::col();

        // ---- 表头 ----
        let mut head = Element::row()
            .h(self.header_h)
            .pad_xy(self.pad_x, 0.0)
            .align(Align::Center);
        for c in &self.cols {
            let mut inner = Element::row()
                .align(Align::Center)
                .justify(justify(c.align))
                .gap(4.0)
                .child(
                    Element::text(
                        &c.title,
                        TextStyle::new(11.0, Weight::Medium, t.text_faint)
                            .line_height(15.0)
                            .align(c.align)
                            .tracking(0.3),
                    ),
                );
            if let Some(dir) = c.sort {
                let icon = if dir == SortDir::Asc { &icons::CHEVRON_UP } else { &icons::CHEVRON_DOWN };
                let arrow = Element::icon(icon, 11.0, t.text_soft);
                // 右对齐列的箭头放到文字左侧，保证列头与数字右边缘对齐
                inner = if c.align == TextAlign::Right {
                    Element::row()
                        .align(Align::Center)
                        .justify(Justify::End)
                        .gap(4.0)
                        .child(arrow)
                        .child(Element::text(
                            &c.title,
                            TextStyle::new(11.0, Weight::Medium, t.text_faint)
                                .line_height(15.0)
                                .align(c.align)
                                .tracking(0.3),
                        ))
                } else {
                    inner.child(arrow)
                };
            }
            head = head.child(sized(inner, c.width));
        }
        root = root.child(head);
        root = root.child(hairline(t.hairline()));

        // ---- 数据行 ----
        if let Some(v) = self.virt.take() {
            let vh = self.viewport.unwrap_or(320.0).max(self.row_h);
            let visible = (vh / self.row_h).ceil() as usize + 1;
            let total = v.total.max(1);
            let start = v.start.min(total - 1);
            let end = (start + visible).min(total);

            let mut body = Element::col().grow(1.0).h(vh).clip();
            for i in start..end {
                let cells = (v.rows_fn)(i);
                body = body.child(self.row_of(cells, self.hover == Some(i - start), i));
                if self.separator && i + 1 < end {
                    body = body.child(hairline(t.hairline()));
                }
            }

            // 滚动条：浮在视口右边缘，行仍然铺满整个宽度
            let track_c = t.surface_3;
            let thumb_c = t.text_faint.alpha(0.55);
            let row_h = self.row_h;
            let bar = Element::stack()
                .w(6.0)
                .h(vh)
                .self_align(Align::End)
                .shape(move |canvas: &mut Canvas, rect: Rect, _ctx: &DrawCtx| {
                    let r = Rect::new(rect.x + 1.0, rect.y + 2.0, 4.0, rect.h - 4.0);
                    canvas.fill_round_rect(r, Radius::all(2.0), &Paint::Solid(track_c.alpha(0.35)));
                    let frac = (vh / (row_h * total as f32)).min(1.0);
                    if frac >= 0.999 {
                        return;
                    }
                    let th = (r.h * frac).max(30.0);
                    let span = (total as f32 - vh / row_h).max(1.0);
                    let ty = r.y + (r.h - th) * (start as f32 / span);
                    canvas.fill_round_rect(Rect::new(r.x, ty, 4.0, th), Radius::all(2.0), &Paint::Solid(thumb_c));
                });

            root = root.child(Element::stack().h(vh).child(body).child(bar));
            return root;
        }

        let row_count = self.rows.len();
        let rows = std::mem::take(&mut self.rows);
        for (i, cells) in rows.into_iter().enumerate() {
            root = root.child(self.row_of(cells, self.hover == Some(i), i));
            if self.separator && i + 1 < row_count {
                root = root.child(hairline(t.hairline()));
            }
        }
        root
    }

    fn row_of(&self, cells: Vec<Cell>, hovered: bool, zidx: usize) -> Element {
        let t = self.ui.theme;
        let row_key = self.row_key_prefix.as_ref().map(|p| format!("{p}{zidx}"));
        let scene_hover = row_key.as_ref().map(|k| self.ui.scene.hovered(k)).unwrap_or(false);
        let hovered = hovered || scene_hover;
        let bg = if self.sel == Some(zidx) {
            t.accent_soft
        } else if hovered {
            t.surface_3
        } else if self.zebra && zidx % 2 == 1 {
            t.surface_2.with_alpha(0.55)
        } else {
            Color::TRANSPARENT
        };
        let mut row = Element::row()
            .h(self.row_h)
            .pad_xy(self.pad_x, 0.0)
            .align(Align::Center)
            .bg(Background::new(Paint::Solid(bg)).radius(t.radius_sm));
        if let Some(k) = &row_key {
            row = row.key(k);
        }
        for (ci, c) in cells.into_iter().enumerate() {
            let (width, align) = match self.cols.get(ci) {
                Some(col) => (col.width, col.align),
                None => (ColumnWidth::Flex(1.0), TextAlign::Left),
            };
            row = row.child(sized(self.cell(c, align), width));
        }
        row
    }

    fn cell(&self, c: Cell, align: TextAlign) -> Element {
        let t = self.ui.theme;
        let ui = self.ui;
        let inner = match c {
            Cell::Empty => Element::row(),
            Cell::Text(s) => ui.text(&s, &TextStyle::new(13.0, Weight::Regular, t.text_soft).line_height(19.0)),
            Cell::Soft(s) => ui.text(&s, &TextStyle::new(12.5, Weight::Regular, t.text_muted).line_height(19.0)),
            Cell::Strong(s) => ui.text(&s, &TextStyle::new(13.0, Weight::Semibold, t.text).line_height(19.0)),
            Cell::Mono(s) => ui.text(&s, &TextStyle::new(12.5, Weight::Medium, t.text_soft).line_height(19.0).tracking(0.4)),
            Cell::Value(s, tone) => {
                let (c0, _) = t.tone(tone);
                ui.text(&s, &TextStyle::new(13.0, Weight::Semibold, c0).line_height(19.0))
            }
            Cell::Badge(s, tone) => ui.badge(&s, tone),
            Cell::Dot(s, c) => Element::row()
                .align(Align::Center)
                .gap(7.0)
                .child(Element::stack().size(6.0, 6.0).radius(3.0).fill(c))
                .child(ui.text(&s, &TextStyle::new(12.5, Weight::Regular, t.text_soft).line_height(18.0))),
            Cell::Person { initials, name, sub, c0, c1 } => Element::row()
                .align(Align::Center)
                .gap(10.0)
                .child(ui.avatar(&initials, c0, c1, 30.0))
                .child(
                    Element::col()
                        .gap(0.0)
                        .child(ui.text(&name, &TextStyle::new(13.0, Weight::Semibold, t.text).line_height(18.0)))
                        .child(ui.text(&sub, &TextStyle::new(11.0, Weight::Regular, t.text_muted).line_height(15.0))),
                ),
            Cell::Progress(v, tone) => {
                let (c0, _) = t.tone(tone);
                Element::row()
                    .align(Align::Center)
                    .gap(10.0)
                    .child(ui.progress(v, tone).w(88.0))
                    .child(ui.text(
                        &format!("{:.0}%", v * 100.0),
                        &TextStyle::new(11.5, Weight::Medium, c0).line_height(16.0),
                    ))
            }
            Cell::Spark(data, tone) => ui.sparkline(&data, 30.0, tone).w(84.0),
            Cell::Icon(ic, c) => Element::icon(ic, 16.0, c),
            Cell::Node(el) => el,
        };
        Element::row()
            .align(Align::Center)
            .justify(justify(align))
            .child(inner)
    }
}

fn justify(a: TextAlign) -> Justify {
    match a {
        TextAlign::Left => Justify::Start,
        TextAlign::Center => Justify::Center,
        TextAlign::Right => Justify::End,
    }
}

fn sized(mut el: Element, w: ColumnWidth) -> Element {
    match w {
        ColumnWidth::Fixed(px) => {
            el = el.w(px);
        }
        ColumnWidth::Flex(f) => {
            el = el.grow(f);
        }
    }
    el
}

fn hairline(c: Color) -> Element {
    Element::row().h(1.0).fill(c)
}
