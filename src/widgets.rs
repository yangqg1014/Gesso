// SPDX-License-Identifier: MIT OR Apache-2.0
// SPDX-FileCopyrightText: 2026 The Gesso Authors
//! 控件库：按钮、徽标、开关、滑块、输入框、分段控件、卡片、图表、提示条……
//!
//! 每个控件都是纯函数式的 `Element`，状态（hover / press / focus）从 `Scene` 读取，
//! 因此同一棵控件树既能实时渲染，也能在任意交互态下出图。

use crate::canvas::Canvas;
use crate::color::Color;
use crate::element::{Align, Content, Element, Justify, Scene};
use crate::geom::{EdgeInsets, Point, Radius, Rect};
use crate::icons::{self, Icon};
use crate::paint::{glow, stop, Background, Border, Paint, Shadow};
use crate::render::DrawCtx;
use crate::text::{Fonts, TextAlign, TextStyle, Weight};
use crate::theme::{space, Theme, Tone};

#[derive(Clone, Copy)]
pub struct Ui<'a> {
    pub theme: &'a Theme,
    pub fonts: &'a Fonts,
    pub scene: &'a Scene,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Variant {
    Primary,
    Secondary,
    Ghost,
    Subtle,
    Danger,
    Link,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ButtonSize {
    Sm,
    Md,
    Lg,
    Xl,
}

impl ButtonSize {
    pub fn metrics(self) -> (f32, f32, f32) {
        // (高度, 字号, 水平内边距)
        match self {
            ButtonSize::Sm => (30.0, 12.5, 12.0),
            ButtonSize::Md => (38.0, 14.0, 16.0),
            ButtonSize::Lg => (46.0, 15.0, 20.0),
            ButtonSize::Xl => (54.0, 16.0, 26.0),
        }
    }
}

fn wrapped(mut el: Element) -> Element {
    if let Content::Text { wrap, .. } = &mut el.content {
        *wrap = true;
    }
    el
}

impl<'a> Ui<'a> {
    pub fn new(theme: &'a Theme, fonts: &'a Fonts, scene: &'a Scene) -> Ui<'a> {
        Ui { theme, fonts, scene }
    }

    // -- 排版 -------------------------------------------------------------

    pub fn text(&self, s: &str, style: &TextStyle) -> Element {
        Element::text(s, style.clone())
    }

    pub fn display(&self, s: &str) -> Element {
        self.text(s, &self.theme.typography.display)
    }

    pub fn h1(&self, s: &str) -> Element {
        self.text(s, &self.theme.typography.h1)
    }

    pub fn h2(&self, s: &str) -> Element {
        self.text(s, &self.theme.typography.h2)
    }

    pub fn h3(&self, s: &str) -> Element {
        self.text(s, &self.theme.typography.h3)
    }

    pub fn body(&self, s: &str) -> Element {
        wrapped(self.text(s, &self.theme.typography.body))
    }

    pub fn body_sm(&self, s: &str) -> Element {
        wrapped(self.text(s, &self.theme.typography.body_sm))
    }

    pub fn label(&self, s: &str) -> Element {
        self.text(s, &self.theme.typography.label)
    }

    pub fn caption(&self, s: &str) -> Element {
        self.text(s, &self.theme.typography.caption)
    }

    pub fn strong(&self, s: &str) -> Element {
        let t = &self.theme.typography;
        self.text(s, &TextStyle::new(t.body.size, Weight::Semibold, self.theme.text).line_height(t.body.line_height))
    }

    pub fn mock_text(&self, s: &str, size: f32, color: Color) -> Element {
        self.text(s, &TextStyle::new(size, Weight::Regular, color).line_height(size * 1.4))
    }

    pub fn spacer(&self) -> Element {
        Element::row().grow(1.0).h(0.0)
    }

    pub fn divider(&self) -> Element {
        Element::row().h(1.0).fill(self.theme.hairline())
    }

    pub fn vdivider(&self, h: f32) -> Element {
        Element::col().w(1.0).h(h).fill(self.theme.hairline())
    }

    /// 滚动视口：固定高度 + 裁剪，内容按 `offset` 上移。
    ///
    /// 框架不持有滚动状态——`offset` 由调用方从自己的 State 传进来（通常就是轮子累积值）。
    /// 内容高度超过视口时，配合 [`Ui::scroll_view_with_bar`] 才有滑杆。
    pub fn scroll_view(&self, height: f32, offset: f32, content: Element) -> Element {
        // scroll 只影响绘制位移，布局和命中测试都会自动补偿（见 layout::hit_test_key）
        Element::col().h(height).clip().scroll_y(offset.max(0.0)).child(content)
    }

    /// 带滑杆的滚动视口。`content_h` 是内容的自然高度（用来算滑块比例）。
    pub fn scroll_view_with_bar(
        &self,
        height: f32,
        offset: f32,
        content_h: f32,
        content: Element,
    ) -> Element {
        let vh = height.max(1.0);
        let max = (content_h - vh).max(0.0);
        let off = offset.clamp(0.0, max);
        let frac = (vh / content_h.max(vh)).min(1.0);
        let t = self.theme;
        let track_c = t.surface_3;
        let thumb_c = t.text_faint.alpha(0.55);
        let bar_h = vh;

        let bar = Element::stack()
            .w(6.0)
            .h(bar_h)
            .self_align(Align::End)
            .shape(move |canvas: &mut Canvas, rect: Rect, _ctx: &DrawCtx| {
                if frac >= 0.999 {
                    return;
                }
                let r = Rect::new(rect.x + 1.0, rect.y + 2.0, 4.0, rect.h - 4.0);
                canvas.fill_round_rect(r, Radius::all(2.0), &Paint::Solid(track_c.alpha(0.35)));
                let th = (r.h * frac).max(30.0);
                let ty = r.y + (r.h - th) * (off / max.max(0.0001));
                canvas.fill_round_rect(
                    Rect::new(r.x, ty, 4.0, th),
                    Radius::all(2.0),
                    &Paint::Solid(thumb_c),
                );
            });

        Element::stack()
            .h(vh)
            .child(self.scroll_view(vh, off, content))
            .child(bar)
    }

    // -- 容器 -------------------------------------------------------------

    /// 树形控件构造器（见 [`crate::tree`]）
    pub fn tree(&self) -> crate::tree::Tree<'a> {
        crate::tree::Tree::new(*self)
    }

    /// AI 对话面板构造器（见 [`crate::ai`]）
    pub fn ai_panel(&self) -> crate::ai::AiPanel<'a> {
        crate::ai::AiPanel::new(*self)
    }

    /// AI 快捷入口按钮：渐变底 + 闪光图标
    pub fn ai_action(&self, key: &str, label: &str) -> Element {
        crate::ai::ai_action(*self, key, label)
    }

    /// AI 建议片（点一下就填进输入框）
    pub fn ai_suggestion(&self, key: &str, text: &str) -> Element {
        crate::ai::ai_suggestion(*self, key, text)
    }

    /// 模型徽章：`本地 · qwen3:4b` / `gpt-4o-mini`
    pub fn ai_badge(&self, model: &str, local: bool) -> Element {
        crate::ai::ai_badge(*self, model, local)
    }

    pub fn card(&self) -> Element {
        Element::col()
            .gap(space::M)
            .pad(space::XL)
            .radius(self.theme.radius_lg)
            .bg(
                Background::new(Paint::Solid(self.theme.surface))
                    .radius(self.theme.radius_lg)
                    .shadow(self.theme.card_shadow())
                    .border(1.0, self.theme.border),
            )
    }

    pub fn panel(&self) -> Element {
        Element::col()
            .gap(space::M)
            .pad(space::L)
            .radius(self.theme.radius_md)
            .bg(Background::new(Paint::Solid(self.theme.surface_2)).radius(self.theme.radius_md))
    }

    pub fn section(&self, title: &str, desc: &str) -> Element {
        Element::col()
            .gap(4.0)
            .child(self.h3(title))
            .child(self.caption(desc))
    }

    // -- 按钮 -------------------------------------------------------------

    pub fn button(&self, key: &str, label: &str, variant: Variant) -> Element {
        self.button_sized(key, label, variant, ButtonSize::Md, None)
    }

    pub fn button_sized(
        &self,
        key: &str,
        label: &str,
        variant: Variant,
        size: ButtonSize,
        icon: Option<&'static Icon>,
    ) -> Element {
        let hovered = self.scene.hovered(key);
        let pressed = self.scene.pressed(key);
        let focused = self.scene.focused(key);
        let t = self.theme;
        let (h, fs, padx) = size.metrics();

        let (bg, text_color) = match variant {
            Variant::Primary => {
                let c0 = if pressed {
                    t.accent.darken(0.10)
                } else if hovered {
                    t.accent.lighten(0.08)
                } else {
                    t.accent
                };
                let c1 = if pressed {
                    t.accent_2.darken(0.10)
                } else if hovered {
                    t.accent_2.lighten(0.08)
                } else {
                    t.accent_2
                };
                let sh = if pressed {
                    glow(t.accent.alpha(0.20), 12.0, 3.0)
                } else if hovered {
                    glow(t.accent.alpha(0.42), 30.0, 12.0)
                } else {
                    glow(t.accent.alpha(0.30), 22.0, 8.0)
                };
                (
                    Background::new(Paint::linear(
                        135.0,
                        vec![stop(0.0, c0), stop(1.0, c1)],
                    ))
                    .radius(if size == ButtonSize::Xl { 16.0 } else { 11.0 })
                    .shadow(sh)
                    .border(1.0, Color::WHITE.alpha(0.16)),
                    t.on_accent,
                )
            }
            Variant::Secondary => {
                let bgc = if pressed {
                    t.surface_3
                } else if hovered {
                    if t.dark { t.surface_3 } else { Color::hex(0xFAFBFE) }
                } else {
                    t.surface
                };
                (
                    Background::new(Paint::Solid(bgc))
                        .radius(11.0)
                        .shadow(if hovered { t.shadow_2 } else { t.shadow_1 })
                        .border(1.0, if hovered { t.border_strong } else { t.border }),
                    t.text,
                )
            }
            Variant::Ghost => {
                let bgc = if pressed {
                    t.surface_3
                } else if hovered {
                    t.surface_2
                } else {
                    Color::TRANSPARENT
                };
                (
                    Background::new(Paint::Solid(bgc)).radius(11.0),
                    if hovered { t.text } else { t.text_soft },
                )
            }
            Variant::Subtle => {
                let base = t.accent_soft;
                let bgc = if pressed {
                    base.with_alpha(base.a * 1.6)
                } else if hovered {
                    base.with_alpha(base.a * 1.3)
                } else {
                    base
                };
                (Background::new(Paint::Solid(bgc)).radius(11.0), t.accent)
            }
            Variant::Danger => {
                let c0 = if pressed { t.danger.darken(0.12) } else if hovered { t.danger.lighten(0.06) } else { t.danger };
                (
                    Background::new(Paint::Solid(c0))
                        .radius(11.0)
                        .shadow(glow(t.danger.alpha(0.22), 14.0, 5.0)),
                    Color::WHITE,
                )
            }
            Variant::Link => (
                Background::new(Paint::Solid(Color::TRANSPARENT)).radius(0.0),
                if hovered { t.accent_2 } else { t.accent },
            ),
        };

        let style = TextStyle::new(fs, Weight::Medium, text_color).line_height(h);
        let mut row = Element::row()
            .key(key)
            .h(h)
            .pad_xy(padx, 0.0)
            .gap(if icon.is_some() { 7.0 } else { 0.0 })
            .center()
            .bg(bg);
        if let Some(ic) = icon {
            row = row.child(Element::icon(ic, fs + 3.0, text_color));
        }
        row = row.child(Element::text(label, style));
        if focused {
            row = row.outline(3.0, t.accent.alpha(0.32));
        }
        row
    }

    pub fn icon_button(&self, key: &str, icon: &'static Icon, variant: Variant, size: f32) -> Element {
        let hovered = self.scene.hovered(key);
        let t = self.theme;
        let bg = match variant {
            Variant::Primary => Background::new(t.brand_paint()).radius(11.0).shadow(t.accent_glow()),
            Variant::Ghost => Background::new(Paint::Solid(if hovered { t.surface_2 } else { Color::TRANSPARENT }))
                .radius(10.0),
            _ => Background::new(Paint::Solid(if hovered { t.surface_3 } else { t.surface }))
                .radius(10.0)
                .border(1.0, t.border)
                .shadow(if hovered { t.shadow_1 } else { Shadow::new(Color::TRANSPARENT, 0.0, 0.0, 0.0) }),
        };
        let color = match variant {
            Variant::Primary => t.on_accent,
            Variant::Ghost => t.text_muted,
            _ => t.text_soft,
        };
        Element::stack()
            .key(key)
            .size(size, size)
            .center()
            .align(Align::Center)
            .justify(Justify::Center)
            .bg(bg)
            .child(Element::icon(icon, size * 0.46, color))
    }

    // -- 徽标 / 标签 -------------------------------------------------------

    pub fn badge(&self, label: &str, tone: Tone) -> Element {
        let (fg, bg) = self.theme.tone(tone);
        Element::row()
            .h(22.0)
            .pad_xy(8.0, 0.0)
            .center()
            .radius(self.theme.radius_pill)
            .bg(Background::new(Paint::Solid(bg)).radius(self.theme.radius_pill))
            .child(Element::text(
                label,
                TextStyle::new(11.5, Weight::Semibold, fg).line_height(22.0).tracking(0.1),
            ))
    }

    pub fn badge_dot(&self, label: &str, tone: Tone) -> Element {
        let (fg, bg) = self.theme.tone(tone);
        Element::row()
            .h(24.0)
            .pad_xy(9.0, 0.0)
            .gap(6.0)
            .center()
            .bg(Background::new(Paint::Solid(bg)).radius(self.theme.radius_pill))
            .child(Element::stack().size(6.0, 6.0).bg(Background::new(Paint::Solid(fg)).radius(3.0)))
            .child(Element::text(
                label,
                TextStyle::new(11.5, Weight::Medium, fg).line_height(24.0),
            ))
    }

    pub fn chip(&self, key: &str, label: &str, active: bool) -> Element {
        let t = self.theme;
        let hovered = self.scene.hovered(key);
        let bg = if active {
            Background::new(t.brand_paint()).radius(t.radius_pill)
        } else if hovered {
            Background::new(Paint::Solid(t.surface_3)).radius(t.radius_pill)
        } else {
            Background::new(Paint::Solid(t.surface_2)).radius(t.radius_pill).border(1.0, t.border)
        };
        Element::row()
            .key(key)
            .h(30.0)
            .pad_xy(13.0, 0.0)
            .center()
            .bg(bg)
            .child(Element::text(
                label,
                TextStyle::new(12.5, Weight::Medium, if active { t.on_accent } else { t.text_soft })
                    .line_height(30.0),
            ))
    }

    pub fn counter_badge(&self, n: u32) -> Element {
        let t = self.theme;
        Element::row()
            .h(18.0)
            .min_w(18.0)
            .pad_xy(6.0, 0.0)
            .center()
            .bg(Background::new(Paint::Solid(t.danger)).radius(9.0))
            .child(Element::text(
                &n.to_string(),
                TextStyle::new(10.5, Weight::Bold, Color::WHITE).line_height(18.0).align(TextAlign::Center),
            ))
    }

    // -- 表单 -------------------------------------------------------------

    pub fn text_field(&self, key: &str, placeholder: &str, value: Option<&str>, icon: Option<&'static Icon>) -> Element {
        let t = self.theme;
        let focused = self.scene.focused(key);
        let mut row = Element::row()
            .key(key)
            .h(40.0)
            .pad_xy(12.0, 0.0)
            .gap(8.0)
            .align(Align::Center)
            .radius(11.0)
            .bg(
                Background::new(Paint::Solid(if focused { t.surface } else { t.surface_2 }))
                    .radius(11.0)
                    .border(1.0, if focused { t.accent.alpha(0.55) } else { t.border }),
            );
        if let Some(ic) = icon {
            row = row.child(Element::icon(ic, 16.0, if focused { t.accent } else { t.text_muted }));
        }
        match value {
            Some(v) => {
                row = row.child(Element::text(v, TextStyle::new(14.0, Weight::Regular, t.text).line_height(40.0)));
                row = row.child(Element::row().w(1.5).h(18.0).fill(t.accent));
            }
            None => {
                row = row.child(Element::text(
                    placeholder,
                    TextStyle::new(14.0, Weight::Regular, t.text_faint).line_height(40.0),
                ));
            }
        }
        if focused {
            row = row.outline(3.0, t.accent.alpha(0.18));
        }
        row
    }

    pub fn toggle(&self, key: &str, on: bool) -> Element {
        let t = self.theme;
        let focused = self.scene.focused(key);
        let (w, h, knob) = (44.0, 26.0, 20.0);
        let track = if on {
            Background::new(t.brand_paint()).radius(h * 0.5).shadow(glow(t.accent.alpha(0.16), 8.0, 2.0))
        } else {
            Background::new(Paint::Solid(t.surface_3)).radius(h * 0.5).border(1.0, t.border_strong)
        };
        let kx = if on { w - knob - 3.0 } else { 3.0 };
        let mut el = Element::stack()
            .key(key)
            .size(w, h)
            .bg(track)
            .child(
                Element::stack()
                    .size(knob, knob)
                    .position(kx, 3.0)
                    .radius(knob * 0.5)
                    .bg(
                        Background::new(Paint::Solid(Color::WHITE))
                            .radius(knob * 0.5)
                            .shadow(Shadow::new(Color::hex(0x0B0D18).alpha(0.28), 6.0, 0.0, 2.0)),
                    ),
            );
        if focused {
            el = el.outline(3.0, t.accent.alpha(0.24));
        }
        el
    }

    pub fn slider(&self, key: &str, value: f32) -> Element {
        let t = self.theme;
        let v = value.clamp(0.0, 1.0);
        let accent = t.accent;
        let accent2 = t.accent_2;
        let track = t.surface_3;
        let thumb_shadow = t.shadow_2;
        let border = t.border_strong;
        Element::stack()
            .key(key)
            .h(22.0)
            .grow(1.0)
            .shape(move |canvas: &mut Canvas, rect: Rect, _ctx: &DrawCtx| {
                let cy = rect.center().y;
                let th = 6.0;
                canvas.fill_round_rect(
                    Rect::new(rect.x, cy - th * 0.5, rect.w, th),
                    Radius::all(th * 0.5),
                    &Paint::Solid(track),
                );
                let fw = (rect.w * v).max(th);
                canvas.fill_round_rect(
                    Rect::new(rect.x, cy - th * 0.5, fw, th),
                    Radius::all(th * 0.5),
                    &Paint::linear(0.0, vec![stop(0.0, accent), stop(1.0, accent2)]),
                );
                let cx = rect.x + rect.w * v;
                let thumb = Rect::new(cx - 9.0, cy - 9.0, 18.0, 18.0);
                canvas.shadow(thumb, Radius::all(9.0), &thumb_shadow);
                canvas.fill_round_rect(thumb, Radius::all(9.0), &Paint::Solid(Color::WHITE));
                canvas.stroke_round_rect(thumb, Radius::all(9.0), 1.0, &Paint::Solid(border));
                canvas.circle(Point::new(cx, cy), 3.6, &Paint::linear(0.0, vec![stop(0.0, accent), stop(1.0, accent2)]));
            })
    }

    pub fn checkbox(&self, key: &str, label: &str, on: bool) -> Element {
        let t = self.theme;
        let box_bg = if on {
            Background::new(t.brand_paint()).radius(6.0).border(1.0, Color::WHITE.alpha(0.18))
        } else {
            Background::new(Paint::Solid(t.surface)).radius(6.0).border(1.0, t.border_strong)
        };
        let mut box_el = Element::stack().size(19.0, 19.0).bg(box_bg);
        if on {
            box_el = box_el.child(Element::stack().size(19.0, 19.0).center().align(Align::Center).justify(Justify::Center).child(Element::icon(
                &icons::CHECK,
                12.0,
                Color::WHITE,
            )));
        }
        Element::row()
            .key(key)
            .gap(9.0)
            .center()
            .child(box_el)
            .child(Element::text(
                label,
                TextStyle::new(13.5, Weight::Regular, if on { t.text } else { t.text_soft }).line_height(20.0),
            ))
    }

    pub fn radio(&self, key: &str, label: &str, on: bool) -> Element {
        let t = self.theme;
        let ring = if on { t.accent } else { t.border_strong };
        let mut dot = Element::stack().size(18.0, 18.0).radius(9.0).bg(
            Background::new(Paint::Solid(if on { t.accent } else { t.surface }))
                .radius(9.0)
                .border(1.5, ring),
        );
        if on {
            dot = dot.child(
                Element::stack()
                    .size(7.0, 7.0)
                    .position(5.5, 5.5)
                    .radius(3.5)
                    .bg(Background::new(Paint::Solid(Color::WHITE)).radius(3.5)),
            );
        }
        Element::row()
            .key(key)
            .gap(9.0)
            .center()
            .child(dot)
            .child(Element::text(
                label,
                TextStyle::new(13.5, Weight::Regular, if on { t.text } else { t.text_soft }).line_height(20.0),
            ))
    }

    pub fn progress(&self, value: f32, tone: Tone) -> Element {
        let t = self.theme;
        let v = value.clamp(0.0, 1.0);
        let (c0, _) = t.tone(tone);
        let c1 = if tone == Tone::Accent { t.accent_2 } else { c0.lighten(0.25) };
        let track = t.surface_3;
        Element::stack().h(8.0).grow(1.0).shape(move |canvas: &mut Canvas, rect: Rect, _ctx: &DrawCtx| {
            canvas.fill_round_rect(rect, Radius::all(rect.h * 0.5), &Paint::Solid(track));
            let w = rect.w * v;
            if w > 0.0 {
                canvas.fill_round_rect(
                    Rect::new(rect.x, rect.y, w, rect.h),
                    Radius::all(rect.h * 0.5),
                    &Paint::linear(0.0, vec![stop(0.0, c0), stop(1.0, c1)]),
                );
            }
        })
    }

    pub fn segmented(&self, items: &[&str], active: usize, tag: &str) -> Element {
        let t = self.theme;
        let mut row = Element::row()
            .pad(4.0)
            .gap(2.0)
            .radius(t.radius_pill)
            .bg(Background::new(Paint::Solid(t.surface_2)).radius(t.radius_pill).border(1.0, t.border));
        for (i, item) in items.iter().enumerate() {
            let key = format!("{tag}{i}");
            let hovered = self.scene.hovered(&key);
            let is_active = i == active;
            let bg = if is_active {
                Background::new(Paint::Solid(t.surface))
                    .radius(t.radius_pill)
                    .shadow(t.shadow_1)
                    .border(1.0, t.border)
            } else if hovered {
                Background::new(Paint::Solid(t.surface_3)).radius(t.radius_pill)
            } else {
                Background::new(Paint::Solid(Color::TRANSPARENT)).radius(t.radius_pill)
            };
            row = row.child(
                Element::row()
                    .key(&key)
                    .h(30.0)
                    .pad_xy(14.0, 0.0)
                    .center()
                    .bg(bg)
                    .child(Element::text(
                        item,
                        TextStyle::new(12.5, if is_active { Weight::Semibold } else { Weight::Medium },
                            if is_active { t.text } else { t.text_muted })
                        .line_height(30.0),
                    )),
            );
        }
        row
    }

    pub fn tabs(&self, items: &[&str], active: usize, tag: &str) -> Element {
        let t = self.theme;
        let mut row = Element::row().gap(space::XL).h(38.0);
        for (i, item) in items.iter().enumerate() {
            let key = format!("{tag}{i}");
            let hovered = self.scene.hovered(&key);
            let is_active = i == active;
            let color = if is_active {
                t.text
            } else if hovered {
                t.text_soft
            } else {
                t.text_muted
            };
            let mut col = Element::col()
                .key(&key)
                .h(38.0)
                .justify(Justify::End)
                .gap(0.0)
                .child(Element::text(
                    item,
                    TextStyle::new(14.0, if is_active { Weight::Semibold } else { Weight::Medium }, color)
                        .line_height(34.0),
                ));
            col = col.child(Element::stack().h(2.5).grow(1.0).radius(2.0).fill(if is_active {
                t.accent
            } else {
                Color::TRANSPARENT
            }));
            row = row.child(col);
        }
        row
    }

    // -- 头像 -------------------------------------------------------------

    pub fn avatar(&self, initials: &str, c0: Color, c1: Color, size: f32) -> Element {
        Element::stack()
            .size(size, size)
            .radius(size * 0.5)
            .bg(
                Background::new(Paint::linear(140.0, vec![stop(0.0, c0), stop(1.0, c1)]))
                    .radius(size * 0.5)
                    .border(1.0, Color::WHITE.alpha(0.18)),
            )
            .child(
                Element::stack()
                    .size(size, size)
                    .align(Align::Center)
                    .justify(Justify::Center)
                    .child(Element::text(
                        initials,
                        TextStyle::new(size * 0.38, Weight::Semibold, Color::WHITE)
                            .line_height(size)
                            .align(TextAlign::Center)
                            .tracking(0.2),
                    )),
            )
    }

    pub fn avatar_with_status(&self, initials: &str, c0: Color, c1: Color, size: f32, online: bool) -> Element {
        let t = self.theme;
        Element::stack()
            .size(size, size)
            .child(self.avatar(initials, c0, c1, size))
            .child(
                Element::stack()
                    .size(size * 0.28, size * 0.28)
                    .position(size * 0.72, size * 0.72)
                    .radius(size * 0.14)
                    .bg(
                        Background::new(Paint::Solid(if online { t.success } else { t.text_faint }))
                            .radius(size * 0.14)
                            .border(2.0, t.surface),
                    ),
            )
    }

    pub fn icon_tile(&self, icon: &'static Icon, tone: Tone, size: f32) -> Element {
        let (fg, bg) = self.theme.tone(tone);
        Element::stack()
            .size(size, size)
            .radius(size * 0.3)
            .align(Align::Center)
            .justify(Justify::Center)
            .bg(
                Background::new(Paint::Solid(bg))
                    .radius(size * 0.3)
                    .border(1.0, fg.alpha(0.12)),
            )
            .child(Element::icon(icon, size * 0.5, fg))
    }

    // -- 数据展示 ---------------------------------------------------------

    pub fn stat_card(&self, label: &str, value: &str, delta: Option<(f32, Tone)>, spark: &[f32], tone: Tone) -> Element {
        let t = self.theme;
        let mut top = Element::row().align(Align::Center).gap(space::S).child(self.caption(label));
        top = top.child(self.spacer());
        if let Some((d, tn)) = delta {
            let arrow = if d >= 0.0 { &icons::ARROW_UP_RIGHT } else { &icons::ARROW_DOWN_RIGHT };
            let (fg, bg) = t.tone(tn);
            top = top.child(
                Element::row()
                    .h(21.0)
                    .pad_xy(7.0, 0.0)
                    .gap(3.0)
                    .center()
                    .radius(t.radius_pill)
                    .bg(Background::new(Paint::Solid(bg)).radius(t.radius_pill))
                    .child(Element::icon(arrow, 11.0, fg))
                    .child(Element::text(
                        &format!("{:.1}%", d.abs()),
                        TextStyle::new(11.0, Weight::Semibold, fg).line_height(21.0),
                    )),
            );
        }
        let (vg, _) = t.tone(tone);
        let _ = vg;
        self.card()
            .gap(space::M)
            .pad(18.0)
            .child(top)
            .child(Element::text(
                value,
                TextStyle::new(28.0, Weight::Bold, t.text).line_height(34.0).tracking(-0.6),
            ))
            .child(self.sparkline(spark, 44.0, tone))
    }

    pub fn sparkline(&self, data: &[f32], height: f32, tone: Tone) -> Element {
        let t = self.theme;
        let (c0, _) = t.tone(tone);
        let _c1 = if tone == Tone::Accent { t.accent_2 } else { c0.lighten(0.2) };
        let values: Vec<f32> = data.to_vec();
        Element::stack().h(height).grow(1.0).shape(move |canvas: &mut Canvas, rect: Rect, _ctx: &DrawCtx| {
            if values.len() < 2 {
                return;
            }
            let min = values.iter().cloned().fold(f32::MAX, f32::min);
            let max = values.iter().cloned().fold(f32::MIN, f32::max);
            let span = (max - min).max(0.001);
            let inner = rect.inset(EdgeInsets::new(4.0, 1.0, 2.0, 1.0));
            let n = values.len();
            let pts: Vec<Point> = values
                .iter()
                .enumerate()
                .map(|(i, v)| {
                    let x = inner.x + inner.w * (i as f32 / (n - 1) as f32);
                    let y = inner.bottom() - (v - min) / span * inner.h;
                    Point::new(x, y)
                })
                .collect();
            canvas.fill_area(
                &pts,
                inner.bottom(),
                &Paint::vertical(vec![stop(0.0, c0.alpha(0.22)), stop(1.0, c0.alpha(0.0))]),
            );
            canvas.stroke_polyline(&pts, 2.0, c0, false);
            if let Some(last) = pts.last() {
                canvas.circle(*last, 3.2, &Paint::Solid(c0));
            }
        })
    }

    pub fn area_chart(
        &self,
        data: &[f32],
        height: f32,
        labels: &[&str],
        marker: Option<usize>,
        unit: &str,
    ) -> Element {
        let t = self.theme;
        let accent = t.accent;
        let grid = t.hairline();
        let axis = t.text_faint;
        let values: Vec<f32> = data.to_vec();
        let label_strings: Vec<String> = labels.iter().map(|s| s.to_string()).collect();
        let unit = unit.to_string();
        let fonts_ptr = self.fonts as *const Fonts;
        let caption_style = TextStyle::new(11.0, Weight::Medium, axis).line_height(14.0);
        Element::stack().h(height).grow(1.0).shape(move |canvas: &mut Canvas, rect: Rect, ctx: &DrawCtx| {
            let _ = fonts_ptr;
            let pad_l = 42.0;
            let pad_b = 24.0;
            let pad_t = 10.0;
            let plot = Rect::new(rect.x + pad_l, rect.y + pad_t, (rect.w - pad_l - 6.0).max(10.0), (rect.h - pad_t - pad_b).max(10.0));
            if values.len() < 2 {
                return;
            }
            let min = values.iter().cloned().fold(f32::MAX, f32::min);
            let max = values.iter().cloned().fold(f32::MIN, f32::max);
            let pad = (max - min) * 0.18 + 0.5;
            let lo = min - pad;
            let hi = max + pad;
            let span = (hi - lo).max(0.001);

            // 网格与 Y 轴刻度
            let rows = 4;
            for i in 0..=rows {
                let y = plot.y + plot.h * i as f32 / rows as f32;
                canvas.dashed_line(
                    Point::new(plot.x, y),
                    Point::new(plot.right(), y),
                    1.0,
                    3.0,
                    5.0,
                    grid,
                );
                let val = hi - (hi - lo) * i as f32 / rows as f32;
                let txt = format!("{:.0}", val);
                ctx.fonts.draw(
                    canvas,
                    &txt,
                    Rect::new(rect.x, y - 7.0, pad_l - 8.0, 14.0),
                    &caption_style.clone().align(TextAlign::Right),
                );
            }

            let n = values.len();
            let pts: Vec<Point> = values
                .iter()
                .enumerate()
                .map(|(i, v)| {
                    let x = plot.x + plot.w * (i as f32 / (n - 1) as f32);
                    let y = plot.bottom() - (v - lo) / span * plot.h;
                    Point::new(x, y)
                })
                .collect();

            canvas.fill_area(
                &pts,
                plot.bottom(),
                &Paint::vertical(vec![stop(0.0, accent.alpha(0.26)), stop(0.55, accent.alpha(0.10)), stop(1.0, accent.alpha(0.0))]),
            );
            canvas.stroke_polyline(&pts, 2.4, accent, false);

            // X 轴标签
            if !label_strings.is_empty() {
                let step = (n as f32 / label_strings.len() as f32).max(1.0);
                for (li, lab) in label_strings.iter().enumerate() {
                    let idx = (li as f32 * step).round() as usize;
                    let idx = idx.min(n - 1);
                    let x = pts[idx].x;
                    ctx.fonts.draw(
                        canvas,
                        lab,
                        Rect::new(x - 30.0, plot.bottom() + 6.0, 60.0, 14.0),
                        &caption_style.clone().align(TextAlign::Center),
                    );
                }
            }

            // 标记点 + 悬浮提示
            if let Some(mi) = marker {
                let mi = mi.min(n - 1);
                let p = pts[mi];
                canvas.dashed_line(Point::new(p.x, plot.y), Point::new(p.x, plot.bottom()), 1.0, 4.0, 4.0, accent.alpha(0.45));
                canvas.circle(p, 6.5, &Paint::Solid(accent.alpha(0.22)));
                canvas.circle(p, 4.0, &Paint::Solid(Color::WHITE));
                canvas.ring(p, 4.0, 2.2, accent);

                let label = format!("{:.0}{}", values[mi], unit);
                let w = 58.0;
                let bx = (p.x - w * 0.5).clamp(plot.x, plot.right() - w);
                let by = (p.y - 34.0).max(plot.y - 2.0);
                let boxr = Rect::new(bx, by, w, 26.0);
                canvas.shadow(boxr, Radius::all(8.0), &ctx.theme.shadow_2);
                // 深色主题下反色的白标签太抢眼，改用浮层底色
                let (chip_bg, chip_fg) = if ctx.theme.dark {
                    (ctx.theme.surface_2, ctx.theme.text)
                } else {
                    (ctx.theme.text, ctx.theme.bg)
                };
                canvas.fill_round_rect(boxr, Radius::all(8.0), &Paint::Solid(chip_bg));
                if ctx.theme.dark {
                    canvas.stroke_round_rect(boxr, Radius::all(8.0), 1.0, &Paint::Solid(ctx.theme.border_strong));
                }
                ctx.fonts.draw(
                    canvas,
                    &label,
                    Rect::new(bx, by + 2.0, w, 22.0),
                    &TextStyle::new(11.5, Weight::Semibold, chip_fg).line_height(22.0).align(TextAlign::Center),
                );
            }
        })
    }

    pub fn bar_chart(&self, data: &[f32], labels: &[&str], height: f32) -> Element {
        let t = self.theme;
        let accent = t.accent;
        let accent2 = t.accent_2;
        let muted = t.surface_3;
        let hairline = t.hairline();
        let axis = t.text_faint;
        let values: Vec<f32> = data.to_vec();
        let labels: Vec<String> = labels.iter().map(|s| s.to_string()).collect();
        let caption = TextStyle::new(10.5, Weight::Medium, axis).line_height(13.0);
        Element::stack().h(height).grow(1.0).shape(move |canvas: &mut Canvas, rect: Rect, ctx: &DrawCtx| {
            if values.is_empty() {
                return;
            }
            let pad_b = 20.0;
            let plot = Rect::new(rect.x, rect.y + 4.0, rect.w, (rect.h - pad_b).max(10.0));
            let max = values.iter().cloned().fold(0.1f32, f32::max);
            let n = values.len();
            let slot = plot.w / n as f32;
            let bw = (slot * 0.46).min(26.0);
            for i in 0..=3 {
                let y = plot.y + plot.h * i as f32 / 3.0;
                canvas.line(plot.x, y, plot.right(), y, 1.0, hairline);
            }
            for (i, v) in values.iter().enumerate() {
                let h = (v / max) * plot.h;
                let x = plot.x + slot * i as f32 + (slot - bw) * 0.5;
                let y = plot.bottom() - h;
                // 背景槽
                canvas.fill_round_rect(
                    Rect::new(x, plot.y, bw, plot.h),
                    Radius::new(bw * 0.35, bw * 0.35, bw * 0.35, bw * 0.35),
                    &Paint::Solid(muted.with_alpha(0.55)),
                );
                canvas.fill_round_rect(
                    Rect::new(x, y, bw, h),
                    Radius::new(bw * 0.35, bw * 0.35, bw * 0.35, bw * 0.35),
                    &Paint::vertical(vec![stop(0.0, accent2), stop(1.0, accent)]),
                );
                if let Some(lab) = labels.get(i) {
                    ctx.fonts.draw(
                        canvas,
                        lab,
                        Rect::new(plot.x + slot * i as f32, plot.bottom() + 5.0, slot, 13.0),
                        &caption.clone().align(TextAlign::Center),
                    );
                }
            }
        })
    }

    pub fn donut(&self, segments: &[(f32, Color)], size: f32, center: &str, sub: &str) -> Element {
        let t = self.theme;
        let segs: Vec<(f32, Color)> = segments.to_vec();
        let thickness = size * 0.155;
        let center_text = center.to_string();
        let sub_text = sub.to_string();
        let track = t.surface_3;
        Element::stack().size(size, size).child(
            Element::stack().size(size, size).shape(move |canvas: &mut Canvas, rect: Rect, _ctx: &DrawCtx| {
                let c = rect.center();
                let r = rect.w * 0.5 - thickness * 0.5;
                canvas.arc(c, r, thickness, 0.0, std::f32::consts::PI * 2.0, track);
                let total: f32 = segs.iter().map(|s| s.0).sum::<f32>().max(0.0001);
                let gap = 0.045;
                let mut a = 0.0f32;
                for (v, color) in &segs {
                    let sweep = v / total * std::f32::consts::PI * 2.0;
                    canvas.arc(c, r, thickness, a + gap * 0.5, a + sweep - gap * 0.5, *color);
                    a += sweep;
                }
            }),
        ).child(
            Element::stack().size(size, size).align(Align::Center).justify(Justify::Center).child(
                Element::col().align(Align::Center).justify(Justify::Center).gap(1.0)
                    .child(Element::text(&center_text, TextStyle::new(size * 0.19, Weight::Bold, t.text).line_height(size * 0.24).align(TextAlign::Center)))
                    .child(Element::text(&sub_text, TextStyle::new(11.0, Weight::Medium, t.text_muted).line_height(15.0).align(TextAlign::Center))),
            ),
        )
    }

    // -- 列表 / 导航 -------------------------------------------------------

    pub fn list_row(&self, key: &str, icon: &'static Icon, title: &str, subtitle: &str, trailing: Element) -> Element {
        let t = self.theme;
        let hovered = self.scene.hovered(key);
        Element::row()
            .key(key)
            .pad_xy(10.0, 9.0)
            .gap(space::M)
            .align(Align::Center)
            .radius(t.radius_md)
            .bg(Background::new(Paint::Solid(if hovered { t.surface_2 } else { Color::TRANSPARENT })).radius(t.radius_md))
            .child(self.icon_tile(icon, Tone::Accent, 36.0))
            .child(
                Element::col()
                    .gap(2.0)
                    .grow(1.0)
                    .child(Element::text(title, TextStyle::new(13.5, Weight::Semibold, t.text).line_height(19.0)))
                    .child(Element::text(subtitle, TextStyle::new(12.0, Weight::Regular, t.text_muted).line_height(16.0))),
            )
            .child(trailing)
    }

    pub fn nav_item(&self, key: &str, icon: &'static Icon, label: &str, active: bool, badge: Option<u32>) -> Element {
        let t = self.theme;
        let hovered = self.scene.hovered(key);
        let bg = if active {
            Background::new(Paint::Solid(t.accent_soft)).radius(11.0)
        } else if hovered {
            Background::new(Paint::Solid(t.surface_2)).radius(11.0)
        } else {
            Background::new(Paint::Solid(Color::TRANSPARENT)).radius(11.0)
        };
        let fg = if active { t.accent } else { t.text_muted };
        let mut row = Element::row()
            .key(key)
            .h(40.0)
            .pad_xy(12.0, 0.0)
            .gap(10.0)
            .align(Align::Center)
            .bg(bg)
            .child(Element::icon(icon, 17.0, fg))
            .child(Element::text(
                label,
                TextStyle::new(13.5, if active { Weight::Semibold } else { Weight::Medium }, if active { t.text } else { t.text_soft })
                    .line_height(40.0),
            ))
            .child(self.spacer());
        if let Some(n) = badge {
            row = row.child(self.counter_badge(n));
        }
        row
    }

    pub fn breadcrumb(&self, items: &[&str]) -> Element {
        let t = self.theme;
        let mut row = Element::row().gap(6.0).align(Align::Center);
        for (i, item) in items.iter().enumerate() {
            if i > 0 {
                row = row.child(Element::icon(&icons::CHEVRON_RIGHT, 12.0, t.text_faint));
            }
            row = row.child(Element::text(
                item,
                TextStyle::new(12.5, Weight::Medium, if i + 1 == items.len() { t.text } else { t.text_muted })
                    .line_height(18.0),
            ));
        }
        row
    }

    // -- 反馈 -------------------------------------------------------------

    pub fn toast(&self, message: &str, icon: &'static Icon, tone: Tone) -> Element {
        let t = self.theme;
        let (fg, _) = t.tone(tone);
        Element::row()
            .pad_xy(14.0, 11.0)
            .gap(10.0)
            .align(Align::Center)
            .radius(14.0)
            .bg(
                Background::new(Paint::Solid(if t.dark { t.surface_3 } else { t.surface }))
                    .radius(14.0)
                    .shadow(t.shadow_3)
                    .border(1.0, t.border),
            )
            .child(self.icon_tile(icon, tone, 28.0))
            .child(Element::col().gap(1.0).child(Element::text(message, TextStyle::new(13.0, Weight::Semibold, t.text).line_height(18.0))))
            .child(Element::icon(&icons::CLOSE, 14.0, t.text_faint))
            .child(Element::stack().w(1.0))
            .child(Element::text("刚刚", TextStyle::new(11.0, Weight::Medium, fg).line_height(16.0)))
    }

    pub fn alert(&self, title: &str, desc: &str, tone: Tone, icon: &'static Icon) -> Element {
        let t = self.theme;
        let (fg, bg) = t.tone(tone);
        Element::row()
            .pad(14.0)
            .gap(11.0)
            .radius(t.radius_md)
            .bg(Background::new(Paint::Solid(bg)).radius(t.radius_md).border(1.0, fg.alpha(0.16)))
            .child(Element::icon(icon, 18.0, fg))
            .child(
                Element::col()
                    .gap(2.0)
                    .grow(1.0)
                    .child(Element::text(title, TextStyle::new(13.0, Weight::Semibold, t.text).line_height(19.0)))
                    .child(Element::text(desc, TextStyle::new(12.0, Weight::Regular, t.text_muted).line_height(18.0))),
            )
    }

    pub fn tooltip(&self, text: &str) -> Element {
        let t = self.theme;
        Element::row()
            .pad_xy(9.0, 5.0)
            .radius(7.0)
            .bg(
                Background::new(Paint::Solid(t.text))
                    .radius(7.0)
                    .shadow(t.shadow_2),
            )
            .child(Element::text(text, TextStyle::new(11.0, Weight::Medium, if t.dark { t.surface } else { Color::WHITE }).line_height(15.0)))
    }

    pub fn keycap(&self, text: &str) -> Element {
        let t = self.theme;
        Element::row()
            .h(22.0)
            .min_w(22.0)
            .pad_xy(6.0, 0.0)
            .center()
            .radius(6.0)
            .bg(Background::new(Paint::Solid(t.surface_2)).radius(6.0).border(1.0, t.border_strong))
            .child(Element::text(text, TextStyle::new(11.0, Weight::Medium, t.text_soft).line_height(22.0).align(TextAlign::Center)))
    }
}

/// 便捷：给卡片加一层「玻璃」质感（模糊背景 + 半透明填充 + 亮边）
pub fn glass(theme: &Theme, radius: f32, alpha: f32) -> Background {
    // 半透明填充 + 亮边 + 柔和投影。不用背景模糊：软件光栅器的模糊是矩形范围，
    // 圆角处会露出方形边缘，宁可少一层效果也要边缘干净。
    let fill = if theme.dark {
        theme.surface_2.with_alpha((alpha * 0.94).min(0.92))
    } else {
        Color::WHITE.with_alpha(alpha.min(0.94))
    };
    Background::new(Paint::Solid(fill))
        .radius(radius)
        .border(1.0, if theme.dark { Color::WHITE.alpha(0.12) } else { Color::WHITE.alpha(0.85) })
        .shadow(Shadow::new(Color::hex(0x0B0D18).alpha(if theme.dark { 0.45 } else { 0.10 }), 30.0, 0.0, 10.0))
}

/// 便捷：色板方块
pub fn swatch(color: Color, size: f32, radius: f32) -> Element {
    Element::stack().size(size, size).radius(radius).bg(
        Background::new(Paint::Solid(color))
            .radius(radius)
            .border(1.0, Color::BLACK.alpha(0.06)),
    )
}

/// 便捷：品牌渐变文字标题（返回带 paint 的文本元素）
pub fn gradient_title(theme: &Theme, text: &str, style: TextStyle) -> Element {
    Element::text(text, style.paint(Paint::linear(100.0, vec![stop(0.0, theme.accent), stop(0.55, theme.accent_2), stop(1.0, theme.accent.lighten(0.15))])))
}

pub fn border_of(theme: &Theme) -> Border {
    Border::solid(1.0, theme.border)
}
