// SPDX-License-Identifier: MIT OR Apache-2.0
// SPDX-FileCopyrightText: 2026 The Gesso Authors
//! 颜色：以 sRGB + 线性 alpha 表示，支持十六进制、混色、透明与感知亮度。

use crate::geom::clamp01;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Color {
    pub r: f32,
    pub g: f32,
    pub b: f32,
    pub a: f32,
}

impl Color {
    pub const TRANSPARENT: Color = Color { r: 0.0, g: 0.0, b: 0.0, a: 0.0 };
    pub const BLACK: Color = Color { r: 0.0, g: 0.0, b: 0.0, a: 1.0 };
    pub const WHITE: Color = Color { r: 1.0, g: 1.0, b: 1.0, a: 1.0 };

    pub const fn new(r: f32, g: f32, b: f32, a: f32) -> Self {
        Color { r, g, b, a }
    }

    /// `Color::rgb(91, 91, 245)`
    pub fn rgb(r: u8, g: u8, b: u8) -> Self {
        Color::new(r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0, 1.0)
    }

    pub fn rgba(r: u8, g: u8, b: u8, a: u8) -> Self {
        Color::new(r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0, a as f32 / 255.0)
    }

    /// `Color::hex(0x5B5BF5)` / `Color::hex(0x5B5BF5FF)`（含 alpha）
    pub fn hex(v: u32) -> Self {
        if v > 0x00FF_FFFF {
            Color::rgba(
                ((v >> 24) & 0xFF) as u8,
                ((v >> 16) & 0xFF) as u8,
                ((v >> 8) & 0xFF) as u8,
                (v & 0xFF) as u8,
            )
        } else {
            Color::rgb(((v >> 16) & 0xFF) as u8, ((v >> 8) & 0xFF) as u8, (v & 0xFF) as u8)
        }
    }

    /// 白色 / 黑色叠加，用于快速做边框与悬浮态。
    pub fn alpha(self, a: f32) -> Self {
        Color { a: clamp01(a) * self.a, ..self }
    }

    pub fn with_alpha(self, a: f32) -> Self {
        Color { a: clamp01(a), ..self }
    }

    pub fn opaque(self) -> Self {
        Color { a: 1.0, ..self }
    }

    pub fn mix(self, other: Color, t: f32) -> Color {
        let t = clamp01(t);
        Color::new(
            self.r + (other.r - self.r) * t,
            self.g + (other.g - self.g) * t,
            self.b + (other.b - self.b) * t,
            self.a + (other.a - self.a) * t,
        )
    }

    pub fn lighten(self, t: f32) -> Color {
        self.mix(Color::WHITE.with_alpha(self.a), t)
    }

    pub fn darken(self, t: f32) -> Color {
        self.mix(Color::BLACK.with_alpha(self.a), t)
    }

    /// WCAG 相对亮度，用于自动挑选前景色。
    pub fn luminance(self) -> f32 {
        fn ch(c: f32) -> f32 {
            if c <= 0.03928 {
                c / 12.92
            } else {
                ((c + 0.055) / 1.055).powf(2.4)
            }
        }
        0.2126 * ch(self.r) + 0.7152 * ch(self.g) + 0.0722 * ch(self.b)
    }

    pub fn contrast_text(self) -> Color {
        if self.luminance() > 0.55 {
            Color::hex(0x12141C)
        } else {
            Color::WHITE
        }
    }

    /// `#5B5BF0`
    pub fn hex_string(self) -> String {
        let b = self.to_rgba8();
        format!("#{:02X}{:02X}{:02X}", b[0], b[1], b[2])
    }

    pub fn to_rgba8(self) -> [u8; 4] {
        [
            (clamp01(self.r) * 255.0 + 0.5) as u8,
            (clamp01(self.g) * 255.0 + 0.5) as u8,
            (clamp01(self.b) * 255.0 + 0.5) as u8,
            (clamp01(self.a) * 255.0 + 0.5) as u8,
        ]
    }
}

/// 预乘 alpha 的 source-over 合成（在 sRGB 空间做，符合设计工具直觉）。
#[inline]
pub fn over(src: Color, dst: Color) -> Color {
    let sa = src.a;
    if sa >= 1.0 {
        return src;
    }
    if sa <= 0.0 {
        return dst;
    }
    let da = dst.a * (1.0 - sa);
    let out_a = sa + da;
    if out_a <= 0.0 {
        return Color::TRANSPARENT;
    }
    Color::new(
        (src.r * sa + dst.r * da) / out_a,
        (src.g * sa + dst.g * da) / out_a,
        (src.b * sa + dst.b * da) / out_a,
        out_a,
    )
}
