// SPDX-License-Identifier: MIT OR Apache-2.0
// SPDX-FileCopyrightText: 2026 The Gesso Authors
//! 弹性布局：测量（intrinsic sizing）+ 排布（flex / gap / padding / 对齐 / 层叠）。

use crate::element::{Align, Content, Dir, Element, Justify};
use crate::geom::{Rect, Size};
use crate::text::Fonts;

pub const INF: f32 = 1.0e6;

pub fn layout(root: &mut Element, size: Size, fonts: &Fonts, scale: f32) {
    measure(root, size, fonts, scale);
    let w = root.layout.width.unwrap_or(size.w);
    let h = root.layout.height.unwrap_or(size.h);
    arrange(root, Rect::new(0.0, 0.0, w, h), fonts, scale);
}

/// 只做测量，返回内容自然高度（用于自动高度画布）
pub fn measure_height(root: &mut Element, width: f32, fonts: &Fonts, scale: f32) -> f32 {
    measure(root, Size::new(width, INF), fonts, scale).h
}

fn measure(el: &mut Element, avail: Size, fonts: &Fonts, scale: f32) -> Size {
    let pad = el.layout.padding;
    let inner_avail = Size::new(
        (avail.w - pad.horizontal()).max(0.0),
        (avail.h - pad.vertical()).max(0.0),
    );

    let content_size = match &mut el.content {
        Content::Empty => Size::ZERO,
        Content::Text { text, style, wrap, lines } => {
            let fixed = el.layout.width.or(el.layout.max_width);
            let max_w = fixed.unwrap_or(inner_avail.w);
            let limit = if *wrap && max_w < INF * 0.5 { max_w } else { INF };
            let new_lines = if limit < INF {
                fonts.wrap(text, style, limit, scale)
            } else {
                text.split('\n').map(|s| s.to_string()).collect()
            };
            let w = new_lines
                .iter()
                .map(|l| fonts.measure(l, style, scale))
                .fold(0.0f32, f32::max);
            let h = style.line_height * new_lines.len().max(1) as f32;
            *lines = new_lines;
            Size::new(w, h)
        }
        Content::Icon { size, .. } => Size::splat(*size),
        Content::Children(kids) => {
            let gap = el.layout.gap;
            match el.layout.dir {
                Dir::Row => {
                    let mut w = 0.0f32;
                    let mut h = 0.0f32;
                    for (i, kid) in kids.iter_mut().enumerate() {
                        let s = measure(kid, Size::new(inner_avail.w, inner_avail.h), fonts, scale);
                        w += s.w;
                        h = h.max(s.h);
                        if i > 0 {
                            w += gap;
                        }
                    }
                    Size::new(w, h)
                }
                Dir::Column => {
                    let mut w = 0.0f32;
                    let mut h = 0.0f32;
                    for (i, kid) in kids.iter_mut().enumerate() {
                        let s = measure(kid, Size::new(inner_avail.w, inner_avail.h), fonts, scale);
                        h += s.h;
                        w = w.max(s.w);
                        if i > 0 {
                            h += gap;
                        }
                    }
                    Size::new(w, h)
                }
                Dir::Stack => {
                    let mut w = 0.0f32;
                    let mut h = 0.0f32;
                    for kid in kids.iter_mut() {
                        let s = measure(kid, inner_avail, fonts, scale);
                        let pw = kid.layout.position.map(|p| p.x).unwrap_or(0.0);
                        let ph = kid.layout.position.map(|p| p.y).unwrap_or(0.0);
                        w = w.max(s.w + pw);
                        h = h.max(s.h + ph);
                    }
                    Size::new(w, h)
                }
            }
        }
    };

    let mut size = Size::new(
        content_size.w + pad.horizontal(),
        content_size.h + pad.vertical(),
    );
    if let Some(w) = el.layout.width {
        size.w = w;
    }
    if let Some(h) = el.layout.height {
        size.h = h;
    }
    if let Some(mw) = el.layout.min_width {
        size.w = size.w.max(mw);
    }
    if let Some(mh) = el.layout.min_height {
        size.h = size.h.max(mh);
    }
    if let Some(mw) = el.layout.max_width {
        size.w = size.w.min(mw);
    }
    el.measured = size;
    size
}

fn arrange(el: &mut Element, rect: Rect, fonts: &Fonts, scale: f32) {
    el.rect = rect;
    let inner = rect.inset(el.layout.padding);

    match &mut el.content {
        Content::Text { text, style, wrap, lines } => {
            if *wrap && inner.w > 1.0 {
                *lines = fonts.wrap(text, style, inner.w, scale);
            }
        }
        Content::Children(kids) => match el.layout.dir {
            Dir::Row | Dir::Column => {
                let is_row = el.layout.dir == Dir::Row;
                let gap = el.layout.gap;
                let n = kids.len();
                if n == 0 {
                    return;
                }
                let total_gap = if n > 1 { gap * (n - 1) as f32 } else { 0.0 };
                let avail_main = if is_row { inner.w } else { inner.h };
                let natural: f32 = kids
                    .iter()
                    .map(|k| if is_row { k.measured.w } else { k.measured.h })
                    .sum();
                let free = (avail_main - natural - total_gap).max(0.0);
                let total_flex: f32 = kids.iter().map(|k| k.layout.flex.max(0.0)).sum();

                let sizes: Vec<f32> = kids
                    .iter()
                    .map(|k| {
                        let base = if is_row { k.measured.w } else { k.measured.h };
                        if total_flex > 0.0 && k.layout.flex > 0.0 {
                            base + free * (k.layout.flex / total_flex)
                        } else {
                            base
                        }
                    })
                    .collect();

                let used: f32 = sizes.iter().sum::<f32>() + total_gap;
                let leftover = (avail_main - used).max(0.0);
                let (mut cursor, extra_gap) = match el.layout.justify {
                    Justify::Start => (0.0, 0.0),
                    Justify::Center => (leftover * 0.5, 0.0),
                    Justify::End => (leftover, 0.0),
                    Justify::SpaceBetween => (
                        0.0,
                        if n > 1 { leftover / (n - 1) as f32 } else { 0.0 },
                    ),
                    Justify::SpaceAround => (
                        if n > 0 { leftover / (n as f32 * 2.0) } else { 0.0 },
                        if n > 0 { leftover / n as f32 } else { 0.0 },
                    ),
                };

                for (i, kid) in kids.iter_mut().enumerate() {
                    let main_size = sizes[i];
                    let cross_avail = if is_row { inner.h } else { inner.w };
                    let align = kid.layout.self_align.unwrap_or(el.layout.align);
                    // 显式指定了交叉轴尺寸的元素不参与拉伸（对齐 CSS 的 align-items: stretch 语义）
                    let fixed_cross = if is_row { kid.layout.height.is_some() } else { kid.layout.width.is_some() };
                    let kid_cross = if align == Align::Stretch && !fixed_cross {
                        cross_avail
                    } else if is_row {
                        kid.layout.height.unwrap_or(kid.measured.h)
                    } else {
                        kid.layout.width.unwrap_or(kid.measured.w)
                    };
                    let cross_pos = match align {
                        Align::Center => (cross_avail - kid_cross) * 0.5,
                        Align::End => cross_avail - kid_cross,
                        _ => 0.0,
                    };
                    let child_rect = if is_row {
                        Rect::new(inner.x + cursor, inner.y + cross_pos, main_size, kid_cross)
                    } else {
                        Rect::new(inner.x + cross_pos, inner.y + cursor, kid_cross, main_size)
                    };
                    arrange(kid, child_rect, fonts, scale);
                    cursor += main_size + gap + extra_gap;
                }
            }
            Dir::Stack => {
                for kid in kids.iter_mut() {
                    let w = kid.layout.width.unwrap_or(inner.w);
                    let h = kid.layout.height.unwrap_or(inner.h);
                    let align = kid.layout.self_align.unwrap_or(el.layout.align);
                    let x_off = match align {
                        Align::Center => (inner.w - w) * 0.5,
                        Align::End => inner.w - w,
                        _ => 0.0,
                    };
                    let y_off = match el.layout.justify {
                        Justify::Center => (inner.h - h) * 0.5,
                        Justify::End => inner.h - h,
                        _ => 0.0,
                    };
                    let (mut x, mut y) = (inner.x + x_off, inner.y + y_off);
                    if let Some(p) = kid.layout.position {
                        x += p.x;
                        y += p.y;
                    }
                    arrange(kid, Rect::new(x, y, w, h), fonts, scale);
                }
            }
        },
        _ => {}
    }
}

/// 查找命中的元素（用于交互与调试）
pub fn hit_test(el: &Element, p: crate::geom::Point) -> Option<&Element> {
    hit_el_in(el, p, None, crate::geom::Point::ZERO)
}

fn hit_el_in<'a>(
    el: &'a Element,
    p: crate::geom::Point,
    clip: Option<crate::geom::Rect>,
    off: crate::geom::Point,
) -> Option<&'a Element> {
    let local = crate::geom::Point::new(p.x + off.x, p.y + off.y);
    if !el.rect.contains(local) {
        return None;
    }
    if let Some(c) = clip {
        if !c.contains(p) {
            return None;
        }
    }
    let clip = if el.clip {
        let painted = el.rect.offset(-off.x, -off.y);
        Some(match clip {
            Some(c) => c.intersect(painted),
            None => painted,
        })
    } else {
        clip
    };
    let child_off = crate::geom::Point::new(off.x + el.scroll.x, off.y + el.scroll.y);
    for child in el.children().iter().rev() {
        if let Some(hit) = hit_el_in(child, p, clip, child_off) {
            return Some(hit);
        }
    }
    if el.key.is_some() {
        Some(el)
    } else {
        None
    }
}

/// 找命中元素上最近的可交互 key（用于运行时）
pub fn hit_test_key(el: &Element, p: crate::geom::Point) -> Option<&str> {
    hit_key_in(el, p, None, crate::geom::Point::ZERO)
}

/// 带裁剪与滚动的命中。
///
/// * `clip` 是祖先 `.clip()` 裁出来的矩形（绘制坐标系）；
/// * `off` 是祖先滚动量的累计：子元素的 rect 还在布局位置，绘制却左移了 `off`，
///   所以这里把测试点加回去，保证"点到哪就命中哪"。
fn hit_key_in<'a>(
    el: &'a Element,
    p: crate::geom::Point,
    clip: Option<crate::geom::Rect>,
    off: crate::geom::Point,
) -> Option<&'a str> {
    let local = crate::geom::Point::new(p.x + off.x, p.y + off.y);
    if !el.rect.contains(local) {
        return None;
    }
    if let Some(c) = clip {
        if !c.contains(p) {
            return None;
        }
    }
    let clip = if el.clip {
        let painted = el.rect.offset(-off.x, -off.y);
        Some(match clip {
            Some(c) => c.intersect(painted),
            None => painted,
        })
    } else {
        clip
    };
    let child_off = crate::geom::Point::new(off.x + el.scroll.x, off.y + el.scroll.y);
    for child in el.children().iter().rev() {
        if let Some(k) = hit_key_in(child, p, clip, child_off) {
            return Some(k);
        }
    }
    el.key.as_deref()
}

/// 从树根查 key
pub fn hit_test_key_root(root: Option<&Element>, x: f32, y: f32) -> Option<String> {
    let r = root?;
    hit_test_key(r, crate::geom::Point::new(x, y)).map(|s| s.to_string())
}
