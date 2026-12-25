// SPDX-License-Identifier: MIT OR Apache-2.0
// SPDX-FileCopyrightText: 2026 The Gesso Authors
//! 设计令牌：颜色、圆角、间距、字号、阴影、动效曲线。
//!
//! 所有控件都只消费令牌，因此换肤 = 换一个 `Theme`。

use crate::color::Color;
use crate::paint::{glow, shadow_lg, shadow_md, shadow_sm, shadow_xl, Paint, Shadow, Stop};
use crate::text::Typography;

#[derive(Clone, Debug)]
pub struct Theme {
    pub name: &'static str,
    pub dark: bool,

    // 背景层次
    pub bg: Color,
    pub surface: Color,
    pub surface_2: Color,
    pub surface_3: Color,
    pub overlay: Color,

    // 文本层次
    pub text: Color,
    pub text_soft: Color,
    pub text_muted: Color,
    pub text_faint: Color,

    // 描边
    pub border: Color,
    pub border_strong: Color,

    // 品牌色
    pub accent: Color,
    pub accent_2: Color,
    pub accent_soft: Color,
    pub on_accent: Color,

    // 语义色
    pub success: Color,
    pub success_soft: Color,
    pub warning: Color,
    pub warning_soft: Color,
    pub danger: Color,
    pub danger_soft: Color,
    pub info: Color,
    pub info_soft: Color,

    // 尺度
    pub radius_sm: f32,
    pub radius_md: f32,
    pub radius_lg: f32,
    pub radius_xl: f32,
    pub radius_xxl: f32,
    pub radius_pill: f32,

    pub shadow_1: Shadow,
    pub shadow_2: Shadow,
    pub shadow_3: Shadow,
    pub shadow_4: Shadow,

    pub typography: Typography,
}

impl Theme {
    pub fn light() -> Theme {
        let text = Color::hex(0x14161F);
        let muted = Color::hex(0x6E7488);
        Theme {
            name: "Gesso Light",
            dark: false,
            bg: Color::hex(0xF5F6FA),
            surface: Color::hex(0xFFFFFF),
            surface_2: Color::hex(0xF1F3F8),
            surface_3: Color::hex(0xE7EAF2),
            overlay: Color::hex(0x14161F).alpha(0.42),
            text,
            text_soft: Color::hex(0x3C4152),
            text_muted: muted,
            text_faint: Color::hex(0x9AA0B2),
            border: Color::hex(0x14161F).alpha(0.07),
            border_strong: Color::hex(0x14161F).alpha(0.13),
            accent: Color::hex(0x5B5BF0),
            accent_2: Color::hex(0x8B5CF6),
            accent_soft: Color::hex(0x5B5BF0).alpha(0.10),
            on_accent: Color::WHITE,
            success: Color::hex(0x0FA968),
            success_soft: Color::hex(0x0FA968).alpha(0.10),
            warning: Color::hex(0xD97706),
            warning_soft: Color::hex(0xF59E0B).alpha(0.13),
            danger: Color::hex(0xE11D48),
            danger_soft: Color::hex(0xE11D48).alpha(0.10),
            info: Color::hex(0x2563EB),
            info_soft: Color::hex(0x2563EB).alpha(0.10),
            radius_sm: 8.0,
            radius_md: 12.0,
            radius_lg: 16.0,
            radius_xl: 20.0,
            radius_xxl: 28.0,
            radius_pill: 999.0,
            shadow_1: shadow_sm(),
            shadow_2: shadow_md(),
            shadow_3: shadow_lg(),
            shadow_4: shadow_xl(),
            typography: Typography::new(text, muted),
        }
    }

    pub fn dark() -> Theme {
        let text = Color::hex(0xF4F6FA);
        let muted = Color::hex(0x99A1B5);
        Theme {
            name: "Gesso Dark",
            dark: true,
            bg: Color::hex(0x090B10),
            surface: Color::hex(0x13161F),
            surface_2: Color::hex(0x1A1E29),
            surface_3: Color::hex(0x232835),
            overlay: Color::hex(0x04060A).alpha(0.62),
            text,
            text_soft: Color::hex(0xC8CEDA),
            text_muted: muted,
            text_faint: Color::hex(0x6C7488),
            border: Color::WHITE.alpha(0.08),
            border_strong: Color::WHITE.alpha(0.15),
            accent: Color::hex(0x6F6FFF),
            accent_2: Color::hex(0xA06BFF),
            accent_soft: Color::hex(0x6F6FFF).alpha(0.16),
            on_accent: Color::WHITE,
            success: Color::hex(0x34D399),
            success_soft: Color::hex(0x34D399).alpha(0.14),
            warning: Color::hex(0xFBBF24),
            warning_soft: Color::hex(0xFBBF24).alpha(0.14),
            danger: Color::hex(0xFB7185),
            danger_soft: Color::hex(0xFB7185).alpha(0.14),
            info: Color::hex(0x60A5FA),
            info_soft: Color::hex(0x60A5FA).alpha(0.14),
            radius_sm: 8.0,
            radius_md: 12.0,
            radius_lg: 16.0,
            radius_xl: 20.0,
            radius_xxl: 28.0,
            radius_pill: 999.0,
            shadow_1: Shadow::new(Color::BLACK.alpha(0.30), 4.0, 0.0, 1.0),
            shadow_2: Shadow::new(Color::BLACK.alpha(0.42), 20.0, 0.0, 6.0),
            shadow_3: Shadow::new(Color::BLACK.alpha(0.50), 44.0, 0.0, 14.0),
            shadow_4: Shadow::new(Color::BLACK.alpha(0.62), 90.0, 0.0, 30.0),
            typography: Typography::new(text, muted),
        }
    }

    /// 换主色（品牌定制）
    pub fn with_accent(mut self, c0: Color, c1: Color) -> Theme {
        self.accent = c0;
        self.accent_2 = c1;
        self.accent_soft = c0.alpha(if self.dark { 0.18 } else { 0.10 });
        self
    }

    // -- 常用合成 ---------------------------------------------------------

    pub fn brand_paint(&self) -> Paint {
        Paint::linear(
            135.0,
            vec![Stop { t: 0.0, color: self.accent }, Stop { t: 1.0, color: self.accent_2 }],
        )
    }

    pub fn accent_glow(&self) -> Shadow {
        glow(self.accent.alpha(if self.dark { 0.34 } else { 0.22 }), 20.0, 8.0)
    }

    pub fn card_shadow(&self) -> Shadow {
        if self.dark {
            Shadow::new(Color::BLACK.alpha(0.45), 28.0, 0.0, 10.0)
        } else {
            Shadow::new(Color::hex(0x14163A).alpha(0.07), 26.0, 0.0, 8.0)
        }
    }

    pub fn hairline(&self) -> Color {
        if self.dark { Color::WHITE.alpha(0.07) } else { Color::hex(0x14161F).alpha(0.065) }
    }

    /// 顶部一层高光，让实心按钮和卡片有「被光打到」的质感。
    pub fn top_highlight(&self) -> Color {
        if self.dark { Color::WHITE.alpha(0.10) } else { Color::WHITE.alpha(0.22) }
    }

    pub fn tone(&self, tone: Tone) -> (Color, Color) {
        match tone {
            Tone::Accent => (self.accent, self.accent_soft),
            Tone::Success => (self.success, self.success_soft),
            Tone::Warning => (self.warning, self.warning_soft),
            Tone::Danger => (self.danger, self.danger_soft),
            Tone::Info => (self.info, self.info_soft),
            Tone::Neutral => (self.text_muted, self.surface_2),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Tone {
    Accent,
    Success,
    Warning,
    Danger,
    Info,
    Neutral,
}

/// 间距刻度（4pt 网格）
pub mod space {
    pub const XXS: f32 = 2.0;
    pub const XS: f32 = 4.0;
    pub const S: f32 = 8.0;
    pub const M: f32 = 12.0;
    pub const L: f32 = 16.0;
    pub const XL: f32 = 24.0;
    pub const XXL: f32 = 32.0;
    pub const HUGE: f32 = 48.0;
    pub const GIANT: f32 = 72.0;
}

/// 动效令牌
pub mod motion {
    pub const FAST: f32 = 0.14;
    pub const BASE: f32 = 0.24;
    pub const SLOW: f32 = 0.42;

    pub fn standard(t: f32) -> f32 {
        crate::geom::ease_out_bezier(t, 0.22, 0.61, 0.36, 1.0)
    }

    pub fn enter(t: f32) -> f32 {
        crate::geom::ease_out_bezier(t, 0.16, 1.0, 0.3, 1.0)
    }

    pub fn spring(t: f32) -> f32 {
        crate::geom::ease_out_bezier(t, 0.34, 1.56, 0.64, 1.0)
    }
}
