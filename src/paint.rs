// SPDX-License-Identifier: MIT OR Apache-2.0
// SPDX-FileCopyrightText: 2026 The Gesso Authors
//! 画笔：纯色 / 线性渐变 / 径向渐变，以及阴影、描边、背景合成的描述。

use crate::color::Color;
use crate::geom::{clamp01, lerp, Radius};

#[derive(Clone, Copy, Debug)]
pub struct Stop {
    pub t: f32,
    pub color: Color,
}

pub fn stop(t: f32, color: Color) -> Stop {
    Stop { t: clamp01(t), color }
}

#[derive(Clone, Debug)]
pub enum Paint {
    Solid(Color),
    /// `angle` 单位是度：0 = 从左到右，90 = 从上到下。
    Linear { stops: Vec<Stop>, angle: f32 },
    /// `center` 是相对坐标 (0..1)，`radius` 相对形状短边。
    Radial { stops: Vec<Stop>, center: (f32, f32), radius: f32 },
}

impl Paint {
    pub fn solid(c: Color) -> Paint {
        Paint::Solid(c)
    }

    pub fn linear(angle: f32, stops: Vec<Stop>) -> Paint {
        Paint::Linear { stops, angle }
    }

    /// 常用：自上而下（90°）。
    pub fn vertical(stops: Vec<Stop>) -> Paint {
        Paint::linear(90.0, stops)
    }

    /// 常用：自左向右（0°）。
    pub fn horizontal(stops: Vec<Stop>) -> Paint {
        Paint::linear(0.0, stops)
    }

    pub fn radial(stops: Vec<Stop>, center: (f32, f32), radius: f32) -> Paint {
        Paint::Radial { stops, center, radius }
    }

    pub fn two(c0: Color, c1: Color) -> Paint {
        Paint::vertical(vec![stop(0.0, c0), stop(1.0, c1)])
    }

    /// 135° 双色渐变，最常用于品牌按钮。
    pub fn brand(c0: Color, c1: Color) -> Paint {
        Paint::linear(135.0, vec![stop(0.0, c0), stop(1.0, c1)])
    }

    /// 在归一化坐标 (u, v) ∈ [0,1] 处取色。
    pub fn sample(&self, u: f32, v: f32) -> Color {
        match self {
            Paint::Solid(c) => *c,
            Paint::Linear { stops, angle } => {
                let rad = angle.to_radians();
                let (dx, dy) = (rad.cos(), rad.sin());
                // 把 0..1 空间投影到方向上，再归一化到 0..1
                let len = dx.abs() + dy.abs();
                let t = ((u - 0.5) * dx + (v - 0.5) * dy) / len.max(0.0001) + 0.5;
                gradient_at(stops, t)
            }
            Paint::Radial { stops, center, radius } => {
                let d = ((u - center.0).powi(2) + (v - center.1).powi(2)).sqrt();
                gradient_at(stops, d / radius.max(0.0001))
            }
        }
    }

    pub fn is_transparent(&self) -> bool {
        match self {
            Paint::Solid(c) => c.a <= 0.0,
            Paint::Linear { stops, .. } | Paint::Radial { stops, .. } => {
                stops.iter().all(|s| s.color.a <= 0.0)
            }
        }
    }

    pub fn with_alpha(&self, a: f32) -> Paint {
        let f = |c: Color| c.with_alpha(c.a * clamp01(a));
        match self {
            Paint::Solid(c) => Paint::Solid(f(*c)),
            Paint::Linear { stops, angle } => Paint::Linear {
                stops: stops.iter().map(|s| Stop { t: s.t, color: f(s.color) }).collect(),
                angle: *angle,
            },
            Paint::Radial { stops, center, radius } => Paint::Radial {
                stops: stops.iter().map(|s| Stop { t: s.t, color: f(s.color) }).collect(),
                center: *center,
                radius: *radius,
            },
        }
    }
}

fn gradient_at(stops: &[Stop], t: f32) -> Color {
    if stops.is_empty() {
        return Color::TRANSPARENT;
    }
    let t = clamp01(t);
    if t <= stops[0].t {
        return stops[0].color;
    }
    for w in stops.windows(2) {
        let (a, b) = (w[0], w[1]);
        if t <= b.t {
            let span = (b.t - a.t).max(0.0001);
            return a.color.mix(b.color, (t - a.t) / span);
        }
    }
    stops[stops.len() - 1].color
}

/// 投影（高斯近似，用 SDF + 指数衰减实现，无多重采样）。
#[derive(Clone, Copy, Debug)]
pub struct Shadow {
    pub color: Color,
    pub blur: f32,
    pub dx: f32,
    pub dy: f32,
}

impl Shadow {
    pub fn new(color: Color, blur: f32, dx: f32, dy: f32) -> Shadow {
        Shadow { color, blur, dx, dy }
    }

    pub fn soft(c: Color, blur: f32, dy: f32) -> Shadow {
        Shadow::new(c, blur, 0.0, dy)
    }
}

#[derive(Clone, Debug)]
pub struct Border {
    pub width: f32,
    pub paint: Paint,
}

impl Border {
    pub fn solid(width: f32, c: Color) -> Border {
        Border { width, paint: Paint::Solid(c) }
    }
}

#[derive(Clone, Debug, Default)]
pub struct Background {
    pub paint: Option<Paint>,
    pub radius: Radius,
    pub shadow: Option<Shadow>,
    pub border: Option<Border>,
    /// 内阴影，用于输入框等「凹陷」质感
    pub inner_shadow: Option<Shadow>,
    /// 背景模糊（毛玻璃）：0 表示关闭，单位与阴影 blur 一致
    pub blur: f32,
}

impl Background {
    pub fn none() -> Background {
        Background::default()
    }

    pub fn new(paint: Paint) -> Background {
        Background { paint: Some(paint), ..Default::default() }
    }

    pub fn color(c: Color) -> Background {
        Background::new(Paint::Solid(c))
    }

    pub fn gradient(p: Paint) -> Background {
        Background::new(p)
    }

    pub fn radius(mut self, r: f32) -> Self {
        self.radius = Radius::all(r);
        self
    }

    pub fn radii(mut self, r: Radius) -> Self {
        self.radius = r;
        self
    }

    pub fn shadow(mut self, s: Shadow) -> Self {
        self.shadow = Some(s);
        self
    }

    pub fn border(mut self, width: f32, c: Color) -> Self {
        self.border = Some(Border::solid(width, c));
        self
    }

    pub fn inner_shadow(mut self, s: Shadow) -> Self {
        self.inner_shadow = Some(s);
        self
    }

    pub fn blur(mut self, b: f32) -> Self {
        self.blur = b;
        self
    }
}

/// 与设计令牌一致的若干合成阴影。
pub fn shadow_sm() -> Shadow {
    Shadow::new(Color::hex(0x0E1026).alpha(0.06), 3.0, 0.0, 1.0)
}

pub fn shadow_md() -> Shadow {
    Shadow::new(Color::hex(0x0E1026).alpha(0.10), 16.0, 0.0, 4.0)
}

pub fn shadow_lg() -> Shadow {
    Shadow::new(Color::hex(0x0E1026).alpha(0.14), 36.0, 0.0, 12.0)
}

pub fn shadow_xl() -> Shadow {
    Shadow::new(Color::hex(0x0A0C1E).alpha(0.20), 72.0, 0.0, 26.0)
}

pub fn glow(c: Color, blur: f32, dy: f32) -> Shadow {
    Shadow::new(c, blur, 0.0, dy)
}

/// 线性插值两组阴影（用于 hover 过渡），返回中间态。
pub fn mix_shadow(a: Option<Shadow>, b: Option<Shadow>, t: f32) -> Option<Shadow> {
    match (a, b) {
        (Some(x), Some(y)) => Some(Shadow {
            color: Color::new(
                lerp(x.color.r, y.color.r, t),
                lerp(x.color.g, y.color.g, t),
                lerp(x.color.b, y.color.b, t),
                lerp(x.color.a, y.color.a, t),
            ),
            blur: lerp(x.blur, y.blur, t),
            dx: lerp(x.dx, y.dx, t),
            dy: lerp(x.dy, y.dy, t),
        }),
        (Some(x), None) => Some(Shadow { color: x.color.alpha(1.0 - t), ..x }),
        (None, Some(y)) => Some(Shadow { color: y.color.alpha(t), ..y }),
        (None, None) => None,
    }
}
