// SPDX-License-Identifier: MIT OR Apache-2.0
// SPDX-FileCopyrightText: 2026 The Gesso Authors
//! 软件光栅器：圆角矩形（SDF 抗锯齿）、渐变、投影、描边、路径、模糊、噪声、字形遮罩。
//!
//! 所有公开 API 使用「逻辑坐标」，内部按 `scale` 放大到设备像素（默认 2x，用于高清出图）。

use std::path::Path;

use crate::color::{over, Color};
use crate::geom::{clamp, Rect, Point, Radius};
use crate::image::Image;
use crate::paint::{Paint, Shadow};

#[derive(Clone, Copy, Debug)]
struct Clip {
    rect: Rect,
    radius: Radius,
}

pub struct Canvas {
    pub width: usize,
    pub height: usize,
    scale: f32,
    px: Vec<u8>,
    clips: Vec<Clip>,
}

impl Canvas {
    pub fn new(width: f32, height: f32, scale: f32) -> Canvas {
        let w = (width * scale).round() as usize;
        let h = (height * scale).round() as usize;
        Canvas {
            width: w,
            height: h,
            scale,
            px: vec![0u8; w * h * 4],
            clips: Vec::new(),
        }
    }

    pub fn scale(&self) -> f32 {
        self.scale
    }

    pub fn logical_size(&self) -> (f32, f32) {
        (self.width as f32 / self.scale, self.height as f32 / self.scale)
    }

    pub fn data(&self) -> &[u8] {
        &self.px
    }

    pub fn save_png(&self, path: impl AsRef<Path>) -> std::io::Result<()> {
        crate::png::write_png(path, self.width, self.height, &self.px)
    }

    // -- 剪辑 -------------------------------------------------------------

    pub fn push_clip(&mut self, rect: Rect, radius: Radius) {
        let dev = Rect::new(
            rect.x * self.scale,
            rect.y * self.scale,
            rect.w * self.scale,
            rect.h * self.scale,
        );
        let rad = Radius::all(radius.max() * self.scale);
        self.clips.push(Clip { rect: dev, radius: rad });
    }

    pub fn pop_clip(&mut self) {
        self.clips.pop();
    }

    /// 用闭包包住一段绘制，自动切回上层剪辑。
    pub fn with_clip<T>(&mut self, rect: Rect, radius: f32, f: impl FnOnce(&mut Canvas) -> T) -> T {
        self.push_clip(rect, Radius::all(radius));
        let out = f(self);
        self.pop_clip();
        out
    }

    fn clip_cov(&self, x: f32, y: f32) -> f32 {
        let mut c = 1.0;
        for clip in &self.clips {
            let sd = rrect_sd(x, y, clip.rect, clip.radius);
            c *= clamp(0.5 - sd, 0.0, 1.0);
            if c <= 0.0 {
                return 0.0;
            }
        }
        c
    }

    fn clip_bounds(&self) -> Rect {
        match self.clips.last() {
            Some(c) => c.rect.expand(2.0),
            None => Rect::new(0.0, 0.0, self.width as f32, self.height as f32),
        }
    }

    // -- 像素写入 ---------------------------------------------------------

    #[inline]
    pub fn blend(&mut self, x: i32, y: i32, color: Color, cov: f32) {
        if x < 0 || y < 0 || x >= self.width as i32 || y >= self.height as i32 {
            return;
        }
        let a = color.a * cov;
        if a <= 0.001 {
            return;
        }
        let i = ((y as usize) * self.width + x as usize) * 4;
        let dst = Color::new(
            self.px[i] as f32 / 255.0,
            self.px[i + 1] as f32 / 255.0,
            self.px[i + 2] as f32 / 255.0,
            self.px[i + 3] as f32 / 255.0,
        );
        let out = over(Color::new(color.r, color.g, color.b, a), dst);
        let bytes = out.to_rgba8();
        self.px[i..i + 4].copy_from_slice(&bytes);
    }

    fn fill_raw(&mut self, x0: i32, y0: i32, x1: i32, y1: i32, color: Color) {
        let x0 = x0.max(0);
        let y0 = y0.max(0);
        let x1 = x1.min(self.width as i32);
        let y1 = y1.min(self.height as i32);
        if x1 <= x0 || y1 <= y0 {
            return;
        }
        if color.a >= 0.999 {
            let row = color.to_rgba8();
            for y in y0..y1 {
                let start = ((y as usize) * self.width + x0 as usize) * 4;
                let end = ((y as usize) * self.width + x1 as usize) * 4;
                for i in (start..end).step_by(4) {
                    self.px[i..i + 4].copy_from_slice(&row);
                }
            }
        } else {
            for y in y0..y1 {
                for x in x0..x1 {
                    self.blend(x, y, color, 1.0);
                }
            }
        }
    }

    // -- 基础图形 ---------------------------------------------------------

    pub fn fill(&mut self, color: Color) {
        self.fill_raw(0, 0, self.width as i32, self.height as i32, color);
    }

    pub fn fill_rect(&mut self, rect: Rect, color: Color) {
        self.fill_round_rect(rect, Radius::ZERO, &Paint::Solid(color));
    }

    pub fn fill_round_rect(&mut self, rect: Rect, radius: Radius, paint: &Paint) {
        if paint.is_transparent() || rect.is_empty() {
            return;
        }
        let dev = Rect::new(
            rect.x * self.scale,
            rect.y * self.scale,
            rect.w * self.scale,
            rect.h * self.scale,
        );
        let dev_rad = Radius::new(
            radius.tl * self.scale,
            radius.tr * self.scale,
            radius.br * self.scale,
            radius.bl * self.scale,
        );
        let area = dev.intersect(self.clip_bounds());
        if area.is_empty() {
            return;
        }

        let x0 = area.x.floor() as i32;
        let y0 = area.y.floor() as i32;
        let x1 = area.right().ceil() as i32;
        let y1 = area.bottom().ceil() as i32;
        let plain = self.clips.len() <= 1;

        // 纯色只取一次色：省掉每像素的 u/v 归一化与采样（渐变仍走 sample）
        let solid = match paint {
            Paint::Solid(c) => Some(*c),
            _ => None,
        };

        // 左右都离开圆角圆心的这条竖带，覆盖率恒为 1，可以整段写
        let mid_x0 = (dev.x + dev_rad.tl.max(dev_rad.bl)).ceil() as i32;
        let mid_x1 = (dev.right() - dev_rad.tr.max(dev_rad.br)).floor() as i32;
        let span_ok = plain && solid.is_some() && mid_x1 > mid_x0;
        // 整段写要求素数中心离四条边都 ≥ 0.5px（否则那是半覆盖的边缘像素）
        let (band_y0, band_y1) = (dev.y + 0.5, dev.bottom() - 0.5);

        for y in y0..y1 {
            let py = y as f32 + 0.5;
            if span_ok && py >= band_y0 && py <= band_y1 {
                let c = solid.unwrap();
                let ax = x0.max(mid_x0);
                let bx = x1.min(mid_x1);
                if bx > ax {
                    if x0 < ax {
                        self.aa_row(y, x0, ax, dev, dev_rad, paint, solid, false);
                    }
                    self.fill_span(y, ax, bx, c);
                    if bx < x1 {
                        self.aa_row(y, bx, x1, dev, dev_rad, paint, solid, false);
                    }
                    continue;
                }
            }
            self.aa_row(y, x0, x1, dev, dev_rad, paint, solid, !plain);
        }
    }

    /// 一行的抗锯齿像素（圆角边缘 / 顶部底部过渡带）。
    #[allow(clippy::too_many_arguments)]
    fn aa_row(
        &mut self,
        y: i32,
        xa: i32,
        xb: i32,
        dev: Rect,
        dev_rad: Radius,
        paint: &Paint,
        solid: Option<Color>,
        with_clip: bool,
    ) {
        let py = y as f32 + 0.5;
        for x in xa..xb {
            let px = x as f32 + 0.5;
            let shape = clamp(0.5 - rrect_sd(px, py, dev, dev_rad), 0.0, 1.0);
            if shape <= 0.0 {
                continue;
            }
            let cov = if with_clip {
                let c = shape * self.clip_cov(px, py);
                if c <= 0.0015 {
                    continue;
                }
                c
            } else {
                if shape <= 0.0015 {
                    continue;
                }
                shape
            };
            let c = match solid {
                Some(c) => c,
                None => paint.sample(
                    (px - dev.x) / dev.w.max(0.0001),
                    (py - dev.y) / dev.h.max(0.0001),
                ),
            };
            self.blend(x, y, c, cov);
        }
    }

    /// 把位图贴到 `rect`（最近邻采样）。`alpha` 是整体不透明度。
    ///
    /// 圆角用外层 `.clip()` / `push_clip` 解决；这里只管采样与混合。
    pub fn draw_image(&mut self, img: &Image, rect: Rect, alpha: f32) {
        self.blit(img, rect, alpha, false);
    }

    /// 双线性采样版本：缩小时比最近邻干净得多（代价约 3 倍）。
    pub fn draw_image_smooth(&mut self, img: &Image, rect: Rect, alpha: f32) {
        self.blit(img, rect, alpha, true);
    }

    fn blit(&mut self, img: &Image, rect: Rect, alpha: f32, smooth: bool) {
        if img.w == 0 || img.h == 0 || alpha <= 0.003 || rect.is_empty() {
            return;
        }
        let dev = Rect::new(
            rect.x * self.scale,
            rect.y * self.scale,
            rect.w * self.scale,
            rect.h * self.scale,
        );
        let area = dev.intersect(self.clip_bounds());
        if area.is_empty() {
            return;
        }
        let plain = self.clips.len() <= 1;
        let (x0, y0) = (area.x.floor() as i32, area.y.floor() as i32);
        let (x1, y1) = (area.right().ceil() as i32, area.bottom().ceil() as i32);
        let (iw, ih) = (img.w as f32, img.h as f32);
        for y in y0..y1 {
            let v = ((y as f32 + 0.5) - dev.y) / dev.h.max(0.0001);
            if !(0.0..1.0).contains(&v) {
                continue;
            }
            for x in x0..x1 {
                let u = ((x as f32 + 0.5) - dev.x) / dev.w.max(0.0001);
                if !(0.0..1.0).contains(&u) {
                    continue;
                }
                let cov = if plain { 1.0 } else { self.clip_cov(x as f32 + 0.5, y as f32 + 0.5) };
                if cov <= 0.0015 {
                    continue;
                }
                let c = if smooth {
                    sample_bilinear(img, u * iw - 0.5, v * ih - 0.5)
                } else {
                    let px = ((u * iw) as u32).min(img.w - 1);
                    let py = ((v * ih) as u32).min(img.h - 1);
                    let p = img.at(px, py);
                    Color::new(
                        p[0] as f32 / 255.0,
                        p[1] as f32 / 255.0,
                        p[2] as f32 / 255.0,
                        p[3] as f32 / 255.0,
                    )
                };
                if c.a <= 0.003 {
                    continue;
                }
                self.blend(x, y, c, cov * alpha);
            }
        }
    }

    /// 整行写同一个颜色，覆盖率按 1 处理。不透明纯色直接写字节（不走 Color 混合）。
    fn fill_span(&mut self, y: i32, xa: i32, xb: i32, color: Color) {
        let x0 = xa.max(0);
        let x1 = xb.min(self.width as i32);
        if x1 <= x0 || y < 0 || y >= self.height as i32 {
            return;
        }
        let a = color.a;
        if a <= 0.001 {
            return;
        }
        let row = y as usize * self.width;
        if a >= 0.999 {
            let r = (color.r.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
            let g = (color.g.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
            let b = (color.b.clamp(0.0, 1.0) * 255.0 + 0.5) as u8;
            let mut i = (row + x0 as usize) * 4;
            for _ in x0..x1 {
                self.px[i] = r;
                self.px[i + 1] = g;
                self.px[i + 2] = b;
                self.px[i + 3] = 255;
                i += 4;
            }
        } else {
            for x in x0..x1 {
                self.blend(x, y, color, 1.0);
            }
        }
    }

    pub fn stroke_round_rect(&mut self, rect: Rect, radius: Radius, width: f32, paint: &Paint) {
        if paint.is_transparent() || rect.is_empty() || width <= 0.0 {
            return;
        }
        let dev = Rect::new(
            rect.x * self.scale,
            rect.y * self.scale,
            rect.w * self.scale,
            rect.h * self.scale,
        );
        // 描边以矩形边界为中心线
        let dev_rad = Radius::new(
            radius.tl * self.scale,
            radius.tr * self.scale,
            radius.br * self.scale,
            radius.bl * self.scale,
        );
        let half = width * self.scale * 0.5;
        let area = dev.expand(half + 1.0).intersect(self.clip_bounds());
        if area.is_empty() {
            return;
        }
        let x0 = area.x.floor() as i32;
        let y0 = area.y.floor() as i32;
        let x1 = area.right().ceil() as i32;
        let y1 = area.bottom().ceil() as i32;
        for y in y0..y1 {
            let py = y as f32 + 0.5;
            for x in x0..x1 {
                let px = x as f32 + 0.5;
                let sd = rrect_sd(px, py, dev, dev_rad).abs() - half;
                let cov = clamp(0.5 - sd, 0.0, 1.0) * self.clip_cov(px, py);
                if cov <= 0.0015 {
                    continue;
                }
                let u = (px - dev.x) / dev.w.max(0.0001);
                let v = (py - dev.y) / dev.h.max(0.0001);
                let c = paint.sample(u, v);
                self.blend(x, y, c, cov);
            }
        }
    }

    /// 1px（逻辑）细线，用于分割线与图表网格
    pub fn hairline(&mut self, rect: Rect, color: Color) {
        self.fill_rect(rect, color);
    }

    pub fn circle(&mut self, center: Point, r: f32, paint: &Paint) {
        self.fill_round_rect(
            Rect::new(center.x - r, center.y - r, r * 2.0, r * 2.0),
            Radius::all(r),
            paint,
        );
    }

    pub fn ring(&mut self, center: Point, r: f32, width: f32, color: Color) {
        self.stroke_round_rect(
            Rect::new(center.x - r, center.y - r, r * 2.0, r * 2.0),
            Radius::all(r),
            width,
            &Paint::Solid(color),
        );
    }

    /// 弧形（圆环扇区），用于环形图与进度环。`from`/`to` 为弧度，0 在 12 点方向顺时针。
    pub fn arc(&mut self, center: Point, radius: f32, width: f32, from: f32, to: f32, color: Color) {
        self.arc_paint(center, radius, width, from, to, &Paint::Solid(color));
    }

    pub fn arc_paint(&mut self, center: Point, radius: f32, width: f32, from: f32, to: f32, paint: &Paint) {
        if (to - from).abs() < 0.0001 {
            return;
        }
        let (from, to) = if to > from { (from, to) } else { (to, from) };
        let cdev = Point::new(center.x * self.scale, center.y * self.scale);
        let rdev = radius * self.scale;
        let half = width * self.scale * 0.5;
        let area = Rect::new(
            cdev.x - rdev - half - 2.0,
            cdev.y - rdev - half - 2.0,
            (rdev + half + 2.0) * 2.0,
            (rdev + half + 2.0) * 2.0,
        )
        .intersect(self.clip_bounds());
        if area.is_empty() {
            return;
        }
        let x0 = area.x.floor() as i32;
        let y0 = area.y.floor() as i32;
        let x1 = area.right().ceil() as i32;
        let y1 = area.bottom().ceil() as i32;
        let two_pi = std::f32::consts::PI * 2.0;
        for y in y0..y1 {
            let py = y as f32 + 0.5;
            for x in x0..x1 {
                let px = x as f32 + 0.5;
                let dx = px - cdev.x;
                let dy = py - cdev.y;
                let d = (dx * dx + dy * dy).sqrt();
                let cov_ring = clamp(0.5 - ((d - rdev).abs() - half), 0.0, 1.0);
                if cov_ring <= 0.0 {
                    continue;
                }
                // 角度：0 在正上方，顺时针
                let mut a = dx.atan2(-dy);
                if a < 0.0 {
                    a += two_pi;
                }
                let mut rel_from = from % two_pi;
                if rel_from < 0.0 {
                    rel_from += two_pi;
                }
                let mut rel_to = to % two_pi;
                if rel_to < 0.0 {
                    rel_to += two_pi;
                }
                // 端点的角度覆盖（用距离做圆头）
                let span = {
                    let mut a2 = a;
                    if a2 < rel_from {
                        a2 += two_pi;
                    }
                    let mut to2 = rel_to;
                    if to2 <= rel_from {
                        to2 += two_pi;
                    }
                    a2 <= to2
                };
                let mut cov = if span { cov_ring } else { 0.0 };
                // 圆头端点补足
                if cov < 1.0 {
                    for ang in [from, to] {
                        let ex = cdev.x + rdev * ang.sin();
                        let ey = cdev.y - rdev * ang.cos();
                        let dd = ((px - ex).powi(2) + (py - ey).powi(2)).sqrt();
                        cov = cov.max(clamp(half + 0.5 - dd, 0.0, 1.0));
                    }
                }
                let cov = cov * self.clip_cov(px, py);
                if cov <= 0.0015 {
                    continue;
                }
                let c = paint.sample(0.5, 0.5);
                self.blend(x, y, c, cov);
            }
        }
    }

    /// 折线（含圆头圆角），用于图标、迷你走势图。
    pub fn stroke_polyline(&mut self, points: &[Point], width: f32, color: Color, closed: bool) {
        if points.len() < 2 || width <= 0.0 || color.a <= 0.0 {
            return;
        }
        let dev: Vec<Point> = points.iter().map(|p| Point::new(p.x * self.scale, p.y * self.scale)).collect();
        let half = width * self.scale * 0.5;
        let (mut minx, mut miny, mut maxx, mut maxy) = (f32::MAX, f32::MAX, f32::MIN, f32::MIN);
        for p in &dev {
            minx = minx.min(p.x);
            miny = miny.min(p.y);
            maxx = maxx.max(p.x);
            maxy = maxy.max(p.y);
        }
        let bbox = Rect::from_ltrb(minx, miny, maxx, maxy);
        let area = bbox.expand(half + 2.0).intersect(self.clip_bounds());
        if area.is_empty() {
            return;
        }
        let count = if closed { dev.len() } else { dev.len() - 1 };
        let x0 = area.x.floor() as i32;
        let y0 = area.y.floor() as i32;
        let x1 = area.right().ceil() as i32;
        let y1 = area.bottom().ceil() as i32;
        for y in y0..y1 {
            let py = y as f32 + 0.5;
            for x in x0..x1 {
                let px = x as f32 + 0.5;
                let mut d = f32::MAX;
                for i in 0..count {
                    let a = dev[i];
                    let b = dev[(i + 1) % dev.len()];
                    d = d.min(seg_dist(px, py, a, b));
                }
                let cov = clamp(half + 0.5 - d, 0.0, 1.0) * self.clip_cov(px, py);
                if cov <= 0.0015 {
                    continue;
                }
                self.blend(x, y, color, cov);
            }
        }
    }

    /// 折线下方的面积填充（带渐变），用于图表。
    pub fn fill_area(&mut self, points: &[Point], bottom: f32, paint: &Paint) {
        if points.len() < 2 {
            return;
        }
        let dev: Vec<Point> = points.iter().map(|p| Point::new(p.x * self.scale, p.y * self.scale)).collect();
        let bottom_dev = bottom * self.scale;
        let (mut minx, mut maxx) = (f32::MAX, f32::MIN);
        let mut miny = f32::MAX;
        for p in &dev {
            minx = minx.min(p.x);
            maxx = maxx.max(p.x);
            miny = miny.min(p.y);
        }
        let area = Rect::from_ltrb(minx, miny, maxx + 1.0, bottom_dev).intersect(self.clip_bounds());
        if area.is_empty() {
            return;
        }
        let paint_box = Rect::from_ltrb(minx, miny, maxx, bottom_dev);
        for x in area.x.floor() as i32..area.right().ceil() as i32 {
            let px = x as f32 + 0.5;
            // 求该列折线 y
            let mut ytop: Option<f32> = None;
            for i in 0..dev.len() - 1 {
                let a = dev[i];
                let b = dev[i + 1];
                if (px >= a.x && px <= b.x) || (px >= b.x && px <= a.x) {
                    let t = if (b.x - a.x).abs() < 0.0001 { 0.0 } else { (px - a.x) / (b.x - a.x) };
                    let yy = a.y + t * (b.y - a.y);
                    ytop = Some(match ytop {
                        Some(v) => v.min(yy),
                        None => yy,
                    });
                }
            }
            let Some(top) = ytop else { continue };
            let ys = top.floor() as i32;
            let ye = bottom_dev.ceil() as i32;
            for y in ys.max(0)..ye.min(self.height as i32) {
                let py = y as f32 + 0.5;
                let cov = if py < top { clamp(0.5 - (top - py), 0.0, 1.0) } else { 1.0 } * self.clip_cov(px, py);
                if cov <= 0.0015 {
                    continue;
                }
                let u = (px - paint_box.x) / paint_box.w.max(1.0);
                let v = (py - paint_box.y) / paint_box.h.max(1.0);
                self.blend(x, y, paint.sample(u, v), cov);
            }
        }
    }

    pub fn shadow(&mut self, rect: Rect, radius: Radius, shadow: &Shadow) {
        if shadow.color.a <= 0.0 {
            return;
        }
        let dev = Rect::new(
            (rect.x + shadow.dx) * self.scale,
            (rect.y + shadow.dy) * self.scale,
            rect.w * self.scale,
            rect.h * self.scale,
        );
        let dev_rad = Radius::all(radius.max() * self.scale);
        let sigma = (shadow.blur * self.scale * 0.5).max(0.5);
        let pad = sigma * 3.0 + 2.0;
        let area = dev.expand(pad).intersect(self.clip_bounds());
        if area.is_empty() {
            return;
        }
        let x0 = area.x.floor() as i32;
        let y0 = area.y.floor() as i32;
        let x1 = area.right().ceil() as i32;
        let y1 = area.bottom().ceil() as i32;
        let two_s2 = 2.0 * sigma * sigma;
        for y in y0..y1 {
            let py = y as f32 + 0.5;
            for x in x0..x1 {
                let px = x as f32 + 0.5;
                let sd = rrect_sd(px, py, dev, dev_rad);
                let falloff = if sd <= 0.0 { 1.0 } else { (-(sd * sd) / two_s2).exp() };
                if falloff <= 0.002 {
                    continue;
                }
                let cov = falloff * self.clip_cov(px, py);
                self.blend(x, y, shadow.color, cov);
            }
        }
    }

    /// 圆形辉光（品牌色氛围光）
    pub fn glow(&mut self, center: Point, radius: f32, color: Color) {
        let cdev = Point::new(center.x * self.scale, center.y * self.scale);
        let rdev = radius * self.scale;
        let area = Rect::new(cdev.x - rdev, cdev.y - rdev, rdev * 2.0, rdev * 2.0).intersect(self.clip_bounds());
        if area.is_empty() {
            return;
        }
        let sigma = rdev * 0.55;
        let two_s2 = 2.0 * sigma * sigma;
        for y in area.y.floor() as i32..area.bottom().ceil() as i32 {
            let py = y as f32 + 0.5;
            for x in area.x.floor() as i32..area.right().ceil() as i32 {
                let px = x as f32 + 0.5;
                let d = ((px - cdev.x).powi(2) + (py - cdev.y).powi(2)).sqrt();
                let f = (-(d * d) / two_s2).exp() * (-(d / rdev).powi(4)).exp();
                let cov = f * self.clip_cov(px, py);
                if cov <= 0.002 {
                    continue;
                }
                self.blend(x, y, color, cov);
            }
        }
    }

    /// 背景模糊（毛玻璃）：对区域内像素做三次盒式模糊。
    pub fn blur_region(&mut self, rect: Rect, sigma: f32) {
        let dev = Rect::new(
            rect.x * self.scale,
            rect.y * self.scale,
            rect.w * self.scale,
            rect.h * self.scale,
        )
        .intersect(Rect::new(0.0, 0.0, self.width as f32, self.height as f32));
        if dev.is_empty() {
            return;
        }
        let x0 = dev.x.floor() as usize;
        let y0 = dev.y.floor() as usize;
        let x1 = dev.right().ceil().min(self.width as f32) as usize;
        let y1 = dev.bottom().ceil().min(self.height as f32) as usize;
        if x1 <= x0 || y1 <= y0 {
            return;
        }
        let w = x1 - x0;
        let h = y1 - y0;
        let mut buf = vec![0f32; w * h * 4];
        for y in 0..h {
            for x in 0..w {
                let i = ((y0 + y) * self.width + x0 + x) * 4;
                let o = (y * w + x) * 4;
                for c in 0..4 {
                    buf[o + c] = self.px[i + c] as f32;
                }
            }
        }
        let radius = ((sigma * self.scale * 0.55) as usize).max(1);
        let mut tmp = vec![0f32; buf.len()];
        for _ in 0..3 {
            box_blur_h(&buf, &mut tmp, w, h, radius);
            box_blur_v(&tmp, &mut buf, w, h, radius);
        }
        for y in 0..h {
            for x in 0..w {
                let i = ((y0 + y) * self.width + x0 + x) * 4;
                let o = (y * w + x) * 4;
                for c in 0..4 {
                    self.px[i + c] = clamp(buf[o + c], 0.0, 255.0) as u8;
                }
            }
        }
    }

    /// 细腻噪点，给大面积底色增加质感
    pub fn grain(&mut self, rect: Rect, intensity: f32) {
        if intensity <= 0.0 {
            return;
        }
        let dev = Rect::new(
            rect.x * self.scale,
            rect.y * self.scale,
            rect.w * self.scale,
            rect.h * self.scale,
        );
        for y in dev.y.floor() as i32..dev.bottom().ceil() as i32 {
            for x in dev.x.floor() as i32..dev.right().ceil() as i32 {
                let h = hash2(x, y);
                let v = (h - 0.5) * 2.0 * intensity;
                let c = if v > 0.0 {
                    Color::new(1.0, 1.0, 1.0, v)
                } else {
                    Color::new(0.0, 0.0, 0.0, -v)
                };
                self.blend(x, y, c, self.clip_cov(x as f32 + 0.5, y as f32 + 0.5));
            }
        }
    }

    /// 字形 / 任意遮罩（设备像素坐标）
    pub fn blend_mask(&mut self, x: f32, y: f32, w: usize, h: usize, cov: &[u8], tint: &dyn Fn(f32, f32) -> Color) {
        if w == 0 || h == 0 || cov.len() < w * h {
            return;
        }
        let bx = x.floor() as i32;
        let by = y.floor() as i32;
        let fx = x - bx as f32;
        let fy = y - by as f32;
        for row in 0..h {
            let py = by + row as i32;
            if py < 0 || py >= self.height as i32 {
                continue;
            }
            for col in 0..w {
                let a = cov[row * w + col] as f32 / 255.0;
                if a <= 0.002 {
                    continue;
                }
                let px = bx + col as i32;
                if px < 0 || px >= self.width as i32 {
                    continue;
                }
                let cc = self.clip_cov(px as f32 + 0.5, py as f32 + 0.5);
                if cc <= 0.002 {
                    continue;
                }
                let c = tint(px as f32 + fx, py as f32 + fy);
                self.blend(px, py, c, a * cc);
            }
        }
    }

    /// 极简直线（用于图表网格与分割）
    pub fn line(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, width: f32, color: Color) {
        self.stroke_polyline(&[Point::new(x0, y0), Point::new(x1, y1)], width, color, false);
    }

    /// 虚线
    pub fn dashed_line(&mut self, p0: Point, p1: Point, width: f32, dash: f32, gap: f32, color: Color) {
        let total = p0.dist(p1);
        if total <= 0.0 {
            return;
        }
        let dir = Point::new((p1.x - p0.x) / total, (p1.y - p0.y) / total);
        let mut t = 0.0;
        while t < total {
            let t2 = (t + dash).min(total);
            self.line(
                p0.x + dir.x * t,
                p0.y + dir.y * t,
                p0.x + dir.x * t2,
                p0.y + dir.y * t2,
                width,
                color,
            );
            t = t2 + gap;
        }
    }
}

// ---------------------------------------------------------------------------
// 内部工具
// ---------------------------------------------------------------------------

/// 圆角矩形的有符号距离场（负值在内部）
fn rrect_sd(px: f32, py: f32, r: Rect, rad: Radius) -> f32 {
    let m = (r.w.min(r.h) * 0.5).max(0.0);
    let rad = Radius {
        tl: rad.tl.min(m),
        tr: rad.tr.min(m),
        bl: rad.bl.min(m),
        br: rad.br.min(m),
    };
    let cx = r.x + r.w * 0.5;
    let cy = r.y + r.h * 0.5;
    let right = px > cx;
    let bottom = py > cy;
    let rr = if right {
        if bottom { rad.br } else { rad.tr }
    } else if bottom {
        rad.bl
    } else {
        rad.tl
    };
    let hs_x = (r.w * 0.5 - rr).max(0.0);
    let hs_y = (r.h * 0.5 - rr).max(0.0);
    let qx = (px - cx).abs() - hs_x;
    let qy = (py - cy).abs() - hs_y;
    let outside = (qx.max(0.0).powi(2) + qy.max(0.0).powi(2)).sqrt();
    let inside = qx.max(qy).min(0.0);
    outside + inside - rr
}

fn seg_dist(px: f32, py: f32, a: Point, b: Point) -> f32 {
    let vx = b.x - a.x;
    let vy = b.y - a.y;
    let wx = px - a.x;
    let wy = py - a.y;
    let len2 = vx * vx + vy * vy;
    let t = if len2 <= 0.000001 { 0.0 } else { ((wx * vx + wy * vy) / len2).clamp(0.0, 1.0) };
    let cx = a.x + vx * t;
    let cy = a.y + vy * t;
    ((px - cx).powi(2) + (py - cy).powi(2)).sqrt()
}

fn hash2(x: i32, y: i32) -> f32 {
    let mut h = (x as u32).wrapping_mul(0x9E37_79B1) ^ (y as u32).wrapping_mul(0x85EB_CA6B);
    h ^= h >> 13;
    h = h.wrapping_mul(0xC2B2_AE35);
    h ^= h >> 16;
    (h & 0xFFFF) as f32 / 65535.0
}

fn box_blur_h(src: &[f32], dst: &mut [f32], w: usize, h: usize, r: usize) {
    let div = (2 * r + 1) as f32;
    for y in 0..h {
        for c in 0..4 {
            let mut sum = 0.0;
            for k in 0..=r {
                sum += src[(y * w + k.min(w - 1)) * 4 + c];
            }
            for x in 0..w {
                dst[(y * w + x) * 4 + c] = sum / div;
                let add = (x + r + 1).min(w - 1);
                let sub = x.saturating_sub(r);
                sum += src[(y * w + add) * 4 + c];
                sum -= src[(y * w + sub) * 4 + c];
            }
        }
    }
}

fn box_blur_v(src: &[f32], dst: &mut [f32], w: usize, h: usize, r: usize) {
    let div = (2 * r + 1) as f32;
    for x in 0..w {
        for c in 0..4 {
            let mut sum = 0.0;
            for k in 0..=r {
                sum += src[(k.min(h - 1) * w + x) * 4 + c];
            }
            for y in 0..h {
                dst[(y * w + x) * 4 + c] = sum / div;
                let add = (y + r + 1).min(h - 1);
                let sub = y.saturating_sub(r);
                sum += src[(add * w + x) * 4 + c];
                sum -= src[(sub * w + x) * 4 + c];
            }
        }
    }
}

fn sample_bilinear(img: &Image, fx: f32, fy: f32) -> Color {
    let x0 = fx.floor();
    let y0 = fy.floor();
    let tx = fx - x0;
    let ty = fy - y0;
    let gx = x0 as i32;
    let gy = y0 as i32;
    let mut out = [0.0f32; 4];
    for (dx, dy, w) in [
        (0, 0, (1.0 - tx) * (1.0 - ty)),
        (1, 0, tx * (1.0 - ty)),
        (0, 1, (1.0 - tx) * ty),
        (1, 1, tx * ty),
    ] {
        let sx = (gx + dx).clamp(0, img.w as i32 - 1) as u32;
        let sy = (gy + dy).clamp(0, img.h as i32 - 1) as u32;
        let p = img.at(sx, sy);
        for c in 0..4 {
            out[c] += p[c] as f32 / 255.0 * w;
        }
    }
    Color::new(out[0], out[1], out[2], out[3])
}
