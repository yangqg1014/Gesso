// SPDX-License-Identifier: MIT OR Apache-2.0
// SPDX-FileCopyrightText: 2026 The Gesso Authors
//! 绘制遍历：背景 → 投影 → 描边 → 裁剪 → 内容（文字 / 图标 / 自绘 / 子元素）。

use crate::canvas::Canvas;
use crate::color::Color;
use crate::element::{Content, Element, Scene};
use crate::geom::{Rect, Size};
use crate::layout;
use crate::paint::Paint;
use crate::text::Fonts;
use crate::theme::Theme;

pub struct DrawCtx<'a> {
    pub theme: &'a Theme,
    pub fonts: &'a Fonts,
    pub scene: &'a Scene,
}

impl<'a> DrawCtx<'a> {
    pub fn hovered(&self, key: &str) -> bool {
        self.scene.hovered(key)
    }

    pub fn pressed(&self, key: &str) -> bool {
        self.scene.pressed(key)
    }

    pub fn focused(&self, key: &str) -> bool {
        self.scene.focused(key)
    }
}

/// 新建画布 + 布局 + 绘制（背景使用主题底色）
pub fn render(
    theme: &Theme,
    fonts: &Fonts,
    scene: &Scene,
    root: &mut Element,
    width: f32,
    height: f32,
    scale: f32,
) -> Canvas {
    let mut canvas = Canvas::new(width, height, scale);
    canvas.fill(theme.bg);
    render_on(&mut canvas, theme, fonts, scene, root);
    canvas
}

/// 在已有画布上布局并绘制（用于自定义背景）
pub fn render_on(
    canvas: &mut Canvas,
    theme: &Theme,
    fonts: &Fonts,
    scene: &Scene,
    root: &mut Element,
) {
    let (w, h) = canvas.logical_size();
    layout_root(root, w, h, fonts, canvas.scale());
    paint_root(canvas, theme, fonts, scene, root);
}

/// 只做测量与排布，不画。交互运行时用它先收敛命中判定，最后才画一遍。
pub fn layout_root(root: &mut Element, width: f32, height: f32, fonts: &Fonts, scale: f32) {
    layout::layout(root, Size::new(width, height), fonts, scale);
}

/// 只画（要求树已经 layout 过）。与 [`layout_root`] 配对使用。
pub fn paint_root(
    canvas: &mut Canvas,
    theme: &Theme,
    fonts: &Fonts,
    scene: &Scene,
    root: &mut Element,
) {
    let ctx = DrawCtx { theme, fonts, scene };
    paint(root, canvas, &ctx, 1.0, 0.0, 0.0);
}

pub fn paint(el: &Element, canvas: &mut Canvas, ctx: &DrawCtx, alpha: f32, dx: f32, dy: f32) {
    let a = alpha * el.opacity;
    if a <= 0.003 {
        return;
    }
    let rect = el
        .rect
        .offset(dx + el.offset.x, dy + el.offset.y);
    if rect.is_empty() {
        return;
    }
    let radius = el.bg.radius;

    // 毛玻璃：先把背后的内容糊掉
    if el.bg.blur > 0.0 {
        canvas.push_clip(rect, radius);
        canvas.blur_region(rect, el.bg.blur);
        canvas.pop_clip();
    }

    if let Some(sh) = &el.bg.shadow {
        let mut s = *sh;
        s.color = s.color.with_alpha(s.color.a * a);
        canvas.shadow(rect, radius, &s);
    }

    if let Some(p) = &el.bg.paint {
        canvas.fill_round_rect(rect, radius, &p.with_alpha(a));
        // 顶部高光：一条 1px 的内描边，模拟光线（透明填充不描，避免留下幽灵边框）
        if !radius.is_zero() && !p.is_transparent() {
            let hi = ctx.theme.top_highlight();
            if hi.a > 0.0 {
                canvas.push_clip(rect, radius);
                canvas.stroke_round_rect(
                    rect.inset(crate::geom::EdgeInsets::all(0.5)),
                    radius,
                    1.0,
                    &Paint::Solid(hi.with_alpha(hi.a * a * 0.9)),
                );
                canvas.pop_clip();
            }
        }
    }

    if let Some(inner) = &el.bg.inner_shadow {
        canvas.push_clip(rect, radius);
        canvas.stroke_round_rect(
            rect.inset(crate::geom::EdgeInsets::all(0.0)),
            radius,
            inner.blur.max(1.0),
            &Paint::Solid(inner.color.with_alpha(inner.color.a * a)),
        );
        canvas.pop_clip();
    }

    if let Some(b) = &el.bg.border {
        canvas.stroke_round_rect(rect, radius, b.width, &b.paint.with_alpha(a));
    }

    if let Some((w, c)) = el.outline {
        let r = crate::geom::Radius::all(radius.max() + w).max() + w * 0.5;
        canvas.stroke_round_rect(rect.expand(w * 0.5), crate::geom::Radius::all(r), w, &Paint::Solid(c.with_alpha(c.a * a)));
    }

    let clip = el.clip || !radius.is_zero();
    if clip {
        canvas.push_clip(rect.expand(el.bg.border.as_ref().map(|b| b.width).unwrap_or(0.0) * 0.5 + 0.5), radius);
    }

    // 自绘层：在背景/边框之上、子元素之下（可与子元素共存）
    if let Some(f) = &el.shape {
        f(canvas, rect, ctx);
    }

    match &el.content {
        Content::Text { lines, style, .. } => {
            let mut st = style.clone();
            st.color = st.color.with_alpha(st.color.a * a);
            if let Some(p) = &st.paint {
                st.paint = Some(p.with_alpha(a));
            }
            ctx.fonts.draw_lines(canvas, lines, rect, &st);
        }
        Content::Icon { icon, color, size, stroke } => {
            draw_icon(canvas, rect, icon, color.with_alpha(color.a * a), *size, *stroke);
        }
        Content::Children(kids) => {
            let ndx = dx + el.offset.x - el.scroll.x;
            let ndy = dy + el.offset.y - el.scroll.y;
            for child in kids {
                paint(child, canvas, ctx, a, ndx, ndy);
            }
        }
        Content::Empty => {}
    }

    if clip {
        canvas.pop_clip();
    }
}

/// 把 24×24 设计网格的图标映射到 rect 内（正方形居中）
pub fn draw_icon(canvas: &mut Canvas, rect: Rect, icon: &crate::icons::Icon, color: Color, size: f32, stroke: f32) {
    let side = rect.w.min(rect.h).min(size.max(1.0));
    let ox = rect.x + (rect.w - side) * 0.5;
    let oy = rect.y + (rect.h - side) * 0.5;
    let k = side / 24.0;
    let map = |p: &(f32, f32)| crate::geom::Point::new(ox + p.0 * k, oy + p.1 * k);
    for path in icon.strokes {
        if path.len() < 2 {
            continue;
        }
        let pts: Vec<crate::geom::Point> = path.iter().map(map).collect();
        canvas.stroke_polyline(&pts, stroke, color, icon.closed);
    }
    for dot in icon.dots {
        canvas.circle(
            crate::geom::Point::new(ox + dot.0 * k, oy + dot.1 * k),
            dot.2 * k,
            &Paint::Solid(color),
        );
    }
}
