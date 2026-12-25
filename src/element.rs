// SPDX-License-Identifier: MIT OR Apache-2.0
// SPDX-FileCopyrightText: 2026 The Gesso Authors
//! 元素树：声明式构建、可链式配置的布局与样式容器。

use std::collections::HashSet;

use crate::canvas::Canvas;
use crate::color::Color;
use crate::geom::{EdgeInsets, Point, Radius, Rect, Size};
use crate::icons::Icon;
use crate::paint::{Background, Shadow};
use crate::render::DrawCtx;
use crate::text::TextStyle;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Dir {
    Row,
    Column,
    /// 层叠：子元素默认铺满父容器，可用 `position` 绝对定位
    Stack,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Align {
    Start,
    Center,
    End,
    Stretch,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Justify {
    Start,
    Center,
    End,
    SpaceBetween,
    SpaceAround,
}

#[derive(Clone, Debug)]
pub struct Layout {
    pub dir: Dir,
    pub gap: f32,
    pub padding: EdgeInsets,
    pub width: Option<f32>,
    pub height: Option<f32>,
    pub min_width: Option<f32>,
    pub min_height: Option<f32>,
    pub max_width: Option<f32>,
    /// 主轴剩余空间的分配权重
    pub flex: f32,
    pub align: Align,
    pub justify: Justify,
    pub self_align: Option<Align>,
    /// 绝对定位（相对于父容器内容区左上角），仅 Stack 生效
    pub position: Option<Point>,
}

impl Default for Layout {
    fn default() -> Self {
        Layout {
            dir: Dir::Column,
            gap: 0.0,
            padding: EdgeInsets::ZERO,
            width: None,
            height: None,
            min_width: None,
            min_height: None,
            max_width: None,
            flex: 0.0,
            align: Align::Start,
            justify: Justify::Start,
            self_align: None,
            position: None,
        }
    }
}

pub enum Content {
    Empty,
    Text {
        text: String,
        style: TextStyle,
        wrap: bool,
        lines: Vec<String>,
    },
    Children(Vec<Element>),
    Icon {
        icon: &'static Icon,
        color: Color,
        size: f32,
        stroke: f32,
    },
}

pub struct Element {
    pub layout: Layout,
    pub bg: Background,
    pub content: Content,
    pub opacity: f32,
    /// 视觉位移（不影响布局），用于入场动效
    pub offset: Point,
    /// 外发光描边（focus ring）
    pub outline: Option<(f32, Color)>,
    pub clip: bool,
    pub rect: Rect,
    pub measured: Size,
    pub key: Option<String>,
    /// 自定义绘制层：画在背景之上、子元素之下（图表、装饰、复杂控件）
    pub shape: Option<Box<dyn Fn(&mut Canvas, Rect, &DrawCtx)>>,
    /// 子元素的滚动位移：绘制时整体左移/上移这么多，命中测试反向补偿。
    /// 布局不变，所以自己画滚动容器时不必重算任何尺寸。
    pub scroll: Point,
}

impl Element {
    pub fn new(dir: Dir) -> Element {
        let align = if matches!(dir, Dir::Column) { Align::Stretch } else { Align::Start };
        Element {
            layout: Layout { dir, align, ..Default::default() },
            bg: Background::none(),
            content: Content::Empty,
            opacity: 1.0,
            offset: Point::ZERO,
            outline: None,
            clip: false,
            rect: Rect::ZERO,
            measured: Size::ZERO,
            key: None,
            shape: None,
            scroll: Point::ZERO,
        }
    }

    pub fn row() -> Element {
        Element::new(Dir::Row)
    }

    pub fn col() -> Element {
        Element::new(Dir::Column)
    }

    pub fn stack() -> Element {
        Element::new(Dir::Stack)
    }

    pub fn text(text: &str, style: TextStyle) -> Element {
        let mut el = Element::new(Dir::Column);
        el.content = Content::Text { text: text.to_string(), style, wrap: false, lines: Vec::new() };
        el
    }

    pub fn icon(icon: &'static Icon, size: f32, color: Color) -> Element {
        let mut el = Element::new(Dir::Stack);
        el.content = Content::Icon { icon, color, size, stroke: (size / 24.0 * 1.9).max(1.25) };
        el.layout.width = Some(size);
        el.layout.height = Some(size);
        el
    }

    pub fn canvas_shape(f: impl Fn(&mut Canvas, Rect, &DrawCtx) + 'static) -> Element {
        let mut el = Element::new(Dir::Stack);
        el.shape = Some(Box::new(f));
        el
    }

    /// 实例方法：加一层自绘（可与子元素共存：自绘在下，子元素在上）
    pub fn shape(mut self, f: impl Fn(&mut Canvas, Rect, &DrawCtx) + 'static) -> Self {
        self.shape = Some(Box::new(f));
        self
    }

    /// 子元素整体滚动：绘制位移 `-x / -y`，命中测试自动补偿（`clip` 之后生效）。
    pub fn scroll(mut self, x: f32, y: f32) -> Self {
        self.scroll = Point::new(x, y);
        self
    }

    /// 只滚纵向。
    pub fn scroll_y(mut self, y: f32) -> Self {
        self.scroll = Point::new(0.0, y);
        self
    }

    pub fn key(mut self, key: &str) -> Self {
        self.key = Some(key.to_string());
        self
    }

    pub fn child(mut self, child: Element) -> Self {
        match &mut self.content {
            Content::Children(v) => v.push(child),
            _ => {
                self.content = Content::Children(vec![child]);
            }
        }
        self
    }

    pub fn with_children<I: IntoIterator<Item = Element>>(mut self, items: I) -> Self {
        let list: Vec<Element> = items.into_iter().collect();
        match &mut self.content {
            Content::Children(v) => v.extend(list),
            _ => {
                self.content = Content::Children(list);
            }
        }
        self
    }

    pub fn bg(mut self, bg: Background) -> Self {
        self.bg = bg;
        self
    }

    pub fn fill(mut self, c: Color) -> Self {
        self.bg.paint = Some(crate::paint::Paint::Solid(c));
        self
    }

    pub fn radius(mut self, r: f32) -> Self {
        self.bg.radius = Radius::all(r);
        self
    }

    pub fn radii(mut self, r: Radius) -> Self {
        self.bg.radius = r;
        self
    }

    pub fn shadow(mut self, s: Shadow) -> Self {
        self.bg.shadow = Some(s);
        self
    }

    pub fn border(mut self, width: f32, c: Color) -> Self {
        self.bg.border = Some(crate::paint::Border::solid(width, c));
        self
    }

    pub fn outline(mut self, width: f32, c: Color) -> Self {
        self.outline = Some((width, c));
        self
    }

    pub fn pad(mut self, v: f32) -> Self {
        self.layout.padding = EdgeInsets::all(v);
        self
    }

    pub fn pad_xy(mut self, x: f32, y: f32) -> Self {
        self.layout.padding = EdgeInsets::xy(x, y);
        self
    }

    pub fn pad_h(mut self, h: f32) -> Self {
        self.layout.padding = EdgeInsets::symmetric(h, self.layout.padding.top);
        self
    }

    pub fn pad_v(mut self, v: f32) -> Self {
        self.layout.padding = EdgeInsets::symmetric(self.layout.padding.left, v);
        self
    }

    pub fn padding(mut self, e: EdgeInsets) -> Self {
        self.layout.padding = e;
        self
    }

    pub fn gap(mut self, v: f32) -> Self {
        self.layout.gap = v;
        self
    }

    pub fn w(mut self, v: f32) -> Self {
        self.layout.width = Some(v);
        self
    }

    pub fn h(mut self, v: f32) -> Self {
        self.layout.height = Some(v);
        self
    }

    pub fn size(mut self, w: f32, h: f32) -> Self {
        self.layout.width = Some(w);
        self.layout.height = Some(h);
        self
    }

    pub fn min_w(mut self, v: f32) -> Self {
        self.layout.min_width = Some(v);
        self
    }

    pub fn min_h(mut self, v: f32) -> Self {
        self.layout.min_height = Some(v);
        self
    }

    pub fn max_w(mut self, v: f32) -> Self {
        self.layout.max_width = Some(v);
        self
    }

    pub fn grow(mut self, f: f32) -> Self {
        self.layout.flex = f;
        self
    }

    pub fn align(mut self, a: Align) -> Self {
        self.layout.align = a;
        self
    }

    pub fn justify(mut self, j: Justify) -> Self {
        self.layout.justify = j;
        self
    }

    pub fn self_align(mut self, a: Align) -> Self {
        self.layout.self_align = Some(a);
        self
    }

    /// 主轴与交叉轴都居中
    pub fn center(mut self) -> Self {
        self.layout.align = Align::Center;
        self.layout.justify = Justify::Center;
        self
    }

    pub fn position(mut self, x: f32, y: f32) -> Self {
        self.layout.position = Some(Point::new(x, y));
        self
    }

    pub fn opacity(mut self, o: f32) -> Self {
        self.opacity = o;
        self
    }

    pub fn offset(mut self, x: f32, y: f32) -> Self {
        self.offset = Point::new(x, y);
        self
    }

    /// 文本自动换行
    pub fn wrap(mut self) -> Self {
        if let Content::Text { wrap, .. } = &mut self.content {
            *wrap = true;
        }
        self
    }

    pub fn clip(mut self) -> Self {
        self.clip = true;
        self
    }

    pub fn spy(&self) -> f32 {
        self.measured.h
    }

    // -- 只读访问 ---------------------------------------------------------

    pub fn children(&self) -> &[Element] {
        match &self.content {
            Content::Children(v) => v,
            _ => &[],
        }
    }

    pub fn text_of(&self) -> Option<&str> {
        match &self.content {
            Content::Text { text, .. } => Some(text),
            _ => None,
        }
    }
}

/// 交互态与时间：让快照可以精确表达 hover / press / focus / 动效进度。
#[derive(Default, Clone)]
pub struct Scene {
    pub hover: HashSet<String>,
    pub press: HashSet<String>,
    pub focus: HashSet<String>,
    /// 动画时钟（秒）
    pub time: f32,
}

impl Scene {
    pub fn new() -> Scene {
        Scene::default()
    }

    pub fn hover(mut self, keys: &[&str]) -> Self {
        for k in keys {
            self.hover.insert((*k).to_string());
        }
        self
    }

    pub fn press(mut self, keys: &[&str]) -> Self {
        for k in keys {
            self.press.insert((*k).to_string());
        }
        self
    }

    pub fn focus(mut self, keys: &[&str]) -> Self {
        for k in keys {
            self.focus.insert((*k).to_string());
        }
        self
    }

    pub fn at(mut self, t: f32) -> Self {
        self.time = t;
        self
    }

    pub fn hovered(&self, key: &str) -> bool {
        self.hover.contains(key)
    }

    pub fn pressed(&self, key: &str) -> bool {
        self.press.contains(key)
    }

    pub fn focused(&self, key: &str) -> bool {
        self.focus.contains(key)
    }
}
