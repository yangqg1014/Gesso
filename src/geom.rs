// SPDX-License-Identifier: MIT OR Apache-2.0
// SPDX-FileCopyrightText: 2026 The Gesso Authors
//! 基础几何：点、尺寸、矩形、内边距、圆角，以及动效用的缓动曲线。

use std::ops::{Add, Div, Mul, Sub};

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Point {
    pub x: f32,
    pub y: f32,
}

impl Point {
    pub const ZERO: Point = Point { x: 0.0, y: 0.0 };

    pub const fn new(x: f32, y: f32) -> Self {
        Point { x, y }
    }

    pub fn lerp(self, other: Point, t: f32) -> Point {
        Point::new(lerp(self.x, other.x, t), lerp(self.y, other.y, t))
    }

    pub fn len(self) -> f32 {
        (self.x * self.x + self.y * self.y).sqrt()
    }

    pub fn dist(self, other: Point) -> f32 {
        (self - other).len()
    }
}

impl Add for Point {
    type Output = Point;
    fn add(self, rhs: Point) -> Point {
        Point::new(self.x + rhs.x, self.y + rhs.y)
    }
}

impl Sub for Point {
    type Output = Point;
    fn sub(self, rhs: Point) -> Point {
        Point::new(self.x - rhs.x, self.y - rhs.y)
    }
}

impl Mul<f32> for Point {
    type Output = Point;
    fn mul(self, rhs: f32) -> Point {
        Point::new(self.x * rhs, self.y * rhs)
    }
}

impl Div<f32> for Point {
    type Output = Point;
    fn div(self, rhs: f32) -> Point {
        Point::new(self.x / rhs, self.y / rhs)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Size {
    pub w: f32,
    pub h: f32,
}

impl Size {
    pub const ZERO: Size = Size { w: 0.0, h: 0.0 };

    pub const fn new(w: f32, h: f32) -> Self {
        Size { w, h }
    }

    pub const fn splat(v: f32) -> Self {
        Size { w: v, h: v }
    }

    pub fn max_with(self, other: Size) -> Size {
        Size::new(self.w.max(other.w), self.h.max(other.h))
    }

    pub fn is_zero(self) -> bool {
        self.w <= 0.0 && self.h <= 0.0
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Rect {
    pub x: f32,
    pub y: f32,
    pub w: f32,
    pub h: f32,
}

impl Rect {
    pub const ZERO: Rect = Rect { x: 0.0, y: 0.0, w: 0.0, h: 0.0 };

    pub const fn new(x: f32, y: f32, w: f32, h: f32) -> Self {
        Rect { x, y, w, h }
    }

    pub fn from_ltrb(l: f32, t: f32, r: f32, b: f32) -> Self {
        Rect::new(l, t, (r - l).max(0.0), (b - t).max(0.0))
    }

    pub fn size(self) -> Size {
        Size::new(self.w, self.h)
    }

    pub fn right(self) -> f32 {
        self.x + self.w
    }

    pub fn bottom(self) -> f32 {
        self.y + self.h
    }

    pub fn center(self) -> Point {
        Point::new(self.x + self.w * 0.5, self.y + self.h * 0.5)
    }

    pub fn origin(self) -> Point {
        Point::new(self.x, self.y)
    }

    pub fn is_empty(self) -> bool {
        self.w <= 0.0 || self.h <= 0.0
    }

    pub fn inset(self, e: EdgeInsets) -> Rect {
        Rect::new(
            self.x + e.left,
            self.y + e.top,
            (self.w - e.horizontal()).max(0.0),
            (self.h - e.vertical()).max(0.0),
        )
    }

    pub fn offset(self, dx: f32, dy: f32) -> Rect {
        Rect::new(self.x + dx, self.y + dy, self.w, self.h)
    }

    pub fn translate(self, p: Point) -> Rect {
        self.offset(p.x, p.y)
    }

    pub fn expand(self, v: f32) -> Rect {
        Rect::new(self.x - v, self.y - v, self.w + v * 2.0, self.h + v * 2.0)
    }

    pub fn with_width(self, w: f32) -> Rect {
        Rect::new(self.x, self.y, w, self.h)
    }

    pub fn with_height(self, h: f32) -> Rect {
        Rect::new(self.x, self.y, self.w, h)
    }

    pub fn contains(self, p: Point) -> bool {
        p.x >= self.x && p.x <= self.right() && p.y >= self.y && p.y <= self.bottom()
    }

    pub fn intersect(self, other: Rect) -> Rect {
        let l = self.x.max(other.x);
        let t = self.y.max(other.y);
        let r = self.right().min(other.right());
        let b = self.bottom().min(other.bottom());
        Rect::new(l, t, (r - l).max(0.0), (b - t).max(0.0))
    }

    pub fn union(self, other: Rect) -> Rect {
        if self.is_empty() {
            return other;
        }
        if other.is_empty() {
            return self;
        }
        Rect::from_ltrb(
            self.x.min(other.x),
            self.y.min(other.y),
            self.right().max(other.right()),
            self.bottom().max(other.bottom()),
        )
    }

    /// 水平居中一个固定宽度的子矩形。
    pub fn center_x(self, w: f32) -> Rect {
        Rect::new(self.x + (self.w - w) * 0.5, self.y, w, self.h)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct EdgeInsets {
    pub top: f32,
    pub right: f32,
    pub bottom: f32,
    pub left: f32,
}

impl EdgeInsets {
    pub const ZERO: EdgeInsets = EdgeInsets { top: 0.0, right: 0.0, bottom: 0.0, left: 0.0 };

    pub const fn all(v: f32) -> Self {
        EdgeInsets { top: v, right: v, bottom: v, left: v }
    }

    pub const fn symmetric(h: f32, v: f32) -> Self {
        EdgeInsets { top: v, right: h, bottom: v, left: h }
    }

    pub const fn xy(x: f32, y: f32) -> Self {
        EdgeInsets { top: y, right: x, bottom: y, left: x }
    }

    pub const fn new(top: f32, right: f32, bottom: f32, left: f32) -> Self {
        EdgeInsets { top, right, bottom, left }
    }

    pub fn horizontal(self) -> f32 {
        self.left + self.right
    }

    pub fn vertical(self) -> f32 {
        self.top + self.bottom
    }
}

/// 四角圆角（左上、右上、右下、左下）。
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Radius {
    pub tl: f32,
    pub tr: f32,
    pub br: f32,
    pub bl: f32,
}

impl Radius {
    pub const ZERO: Radius = Radius { tl: 0.0, tr: 0.0, br: 0.0, bl: 0.0 };

    pub const fn all(v: f32) -> Self {
        Radius { tl: v, tr: v, br: v, bl: v }
    }

    pub const fn top(v: f32) -> Self {
        Radius { tl: v, tr: v, br: 0.0, bl: 0.0 }
    }

    pub const fn bottom(v: f32) -> Self {
        Radius { tl: 0.0, tr: 0.0, br: v, bl: v }
    }

    pub const fn new(tl: f32, tr: f32, br: f32, bl: f32) -> Self {
        Radius { tl, tr, br, bl }
    }

    pub fn is_zero(self) -> bool {
        self.tl <= 0.0 && self.tr <= 0.0 && self.br <= 0.0 && self.bl <= 0.0
    }

    pub fn max(self) -> f32 {
        self.tl.max(self.tr).max(self.br).max(self.bl)
    }
}

#[inline]
pub fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

#[inline]
pub fn clamp(v: f32, lo: f32, hi: f32) -> f32 {
    v.max(lo).min(hi)
}

#[inline]
pub fn clamp01(v: f32) -> f32 {
    clamp(v, 0.0, 1.0)
}

#[inline]
pub fn smoothstep(t: f32) -> f32 {
    let t = clamp01(t);
    t * t * (3.0 - 2.0 * t)
}

// ---------------------------------------------------------------------------
// 动效曲线：与设计令牌中的 motion 一一对应
// ---------------------------------------------------------------------------

pub fn ease_linear(t: f32) -> f32 {
    clamp01(t)
}

pub fn ease_out_cubic(t: f32) -> f32 {
    let t = clamp01(t);
    1.0 - (1.0 - t).powi(3)
}

pub fn ease_in_out_cubic(t: f32) -> f32 {
    let t = clamp01(t);
    if t < 0.5 {
        4.0 * t * t * t
    } else {
        1.0 - (-2.0 * t + 2.0).powi(3) / 2.0
    }
}

pub fn ease_out_quint(t: f32) -> f32 {
    1.0 - (1.0 - clamp01(t)).powi(5)
}

pub fn ease_out_expo(t: f32) -> f32 {
    let t = clamp01(t);
    if t >= 1.0 {
        1.0
    } else {
        1.0 - 2f32.powf(-10.0 * t)
    }
}

/// 轻微回弹，用于弹层入场。
pub fn ease_out_back(t: f32) -> f32 {
    let t = clamp01(t);
    let c1 = 1.70158;
    let c3 = c1 + 1.0;
    1.0 + c3 * (t - 1.0).powi(3) + c1 * (t - 1.0).powi(2)
}

pub fn ease_out_bezier(t: f32, x1: f32, y1: f32, x2: f32, y2: f32) -> f32 {
    // 三次贝塞尔求解（牛顿迭代 + 二分兜底），与 CSS cubic-bezier 对齐。
    let t = clamp01(t);
    let cx = |s: f32| 3.0 * (1.0 - s).powi(2) * s * x1 + 3.0 * (1.0 - s) * s * s * x2 + s * s * s;
    let cy = |s: f32| 3.0 * (1.0 - s).powi(2) * s * y1 + 3.0 * (1.0 - s) * s * s * y2 + s * s * s;
    let mut lo = 0.0f32;
    let mut hi = 1.0f32;
    let mut s = t;
    for _ in 0..24 {
        let x = cx(s);
        if (x - t).abs() < 1e-5 {
            break;
        }
        if x < t {
            lo = s;
        } else {
            hi = s;
        }
        s = (lo + hi) * 0.5;
    }
    cy(s)
}
