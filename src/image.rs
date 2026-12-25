// SPDX-License-Identifier: MIT OR Apache-2.0
// SPDX-FileCopyrightText: 2026 The Gesso Authors
//! 位图：解码 PNG、载入 RGBA 缓冲、贴到画布上。
//!
//! 和 `png.rs`（编码器）、`inflate.rs`（zlib 解码）一起构成零依赖的图片链路：
//! 读 PNG → 解压 → 反滤波 → RGBA8 → `Canvas::draw_image`。
//!
//! 支持 8 位、非隔行的 PNG：灰度(0)、RGB(2)、灰度+alpha(4)、RGBA(6)；
//! 调色板(3)与 16 位返回错误（够用就行，不做全套）。

use crate::color::Color;
use crate::inflate::zlib_decompress;

/// 一张 RGBA8 位图（行主序，alpha 非预乘）
#[derive(Clone)]
pub struct Image {
    pub w: u32,
    pub h: u32,
    /// 长度恒为 `w * h * 4`
    pub px: Vec<u8>,
}

impl Image {
    /// 从 RGBA8 缓冲构造（长度不符则返回 None）
    pub fn from_rgba8(w: u32, h: u32, px: Vec<u8>) -> Option<Image> {
        if px.len() != (w as usize) * (h as usize) * 4 {
            return None;
        }
        Some(Image { w, h, px })
    }

    /// 纯色位图
    pub fn filled(w: u32, h: u32, color: Color) -> Image {
        let c = color.to_rgba8();
        let mut px = Vec::with_capacity((w as usize) * (h as usize) * 4);
        for _ in 0..(w as usize) * (h as usize) {
            px.extend_from_slice(&c);
        }
        Image { w, h, px }
    }

    /// 解码 PNG 字节流
    pub fn from_png(bytes: &[u8]) -> Result<Image, &'static str> {
        const SIG: [u8; 8] = [0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a];
        if bytes.len() < 8 || bytes[..8] != SIG {
            return Err("png: 签名不对");
        }
        let mut p = 8;
        let mut width = 0u32;
        let mut height = 0u32;
        let mut color_type = 0u8;
        let mut depth = 0u8;
        let mut idat: Vec<u8> = Vec::new();
        let mut have_header = false;
        while p + 8 <= bytes.len() {
            let len = u32::from_be_bytes([bytes[p], bytes[p + 1], bytes[p + 2], bytes[p + 3]]) as usize;
            let ty = &bytes[p + 4..p + 8];
            let data_start = p + 8;
            let data_end = data_start + len;
            if data_end + 4 > bytes.len() {
                return Err("png: 数据块越界");
            }
            match ty {
                b"IHDR" => {
                    if len < 13 {
                        return Err("png: IHDR 太短");
                    }
                    let d = &bytes[data_start..data_start + 13];
                    width = u32::from_be_bytes([d[0], d[1], d[2], d[3]]);
                    height = u32::from_be_bytes([d[4], d[5], d[6], d[7]]);
                    depth = d[8];
                    color_type = d[9];
                    if d[10] != 0 {
                        return Err("png: 不支持的压缩方法");
                    }
                    if d[11] != 0 {
                        return Err("png: 不支持的滤波方法");
                    }
                    if d[12] != 0 {
                        return Err("png: 不支持隔行");
                    }
                    have_header = true;
                }
                b"IDAT" => idat.extend_from_slice(&bytes[data_start..data_end]),
                b"IEND" => break,
                _ => {}
            }
            p = data_end + 4; // 跳过 CRC
        }
        if !have_header || width == 0 || height == 0 {
            return Err("png: 缺 IHDR");
        }
        if depth != 8 {
            return Err("png: 只支持 8 位通道");
        }
        let channels = match color_type {
            0 => 1,
            2 => 3,
            4 => 2,
            6 => 4,
            _ => return Err("png: 只支持灰度/RGB/灰度A/RGBA"),
        };
        let raw = zlib_decompress(&idat)?;
        let stride = width as usize * channels;
        if raw.len() < (stride + 1) * height as usize {
            return Err("png: 像素数据不足");
        }

        // 反滤波（PNG 的 5 种行滤波）
        let mut cur = vec![0u8; stride];
        let mut prev = vec![0u8; stride];
        let mut px = vec![0u8; (width as usize) * (height as usize) * 4];
        for y in 0..height as usize {
            let row = &raw[y * (stride + 1)..(y + 1) * (stride + 1)];
            let filter = row[0];
            cur.copy_from_slice(&row[1..1 + stride]);
            for i in 0..stride {
                let a = if i >= channels { cur[i - channels] as i32 } else { 0 };
                let b = prev[i] as i32;
                let c = if i >= channels { prev[i - channels] as i32 } else { 0 };
                let v = cur[i] as i32;
                let out = match filter {
                    0 => v,
                    1 => v + a,
                    2 => v + b,
                    3 => v + (a + b) / 2,
                    4 => {
                        // Paeth
                        let pp = a + b - c;
                        let (pa, pb, pc) = ((pp - a).abs(), (pp - b).abs(), (pp - c).abs());
                        v + if pa <= pb && pa <= pc { a } else if pb <= pc { b } else { c }
                    }
                    _ => return Err("png: 非法滤波类型"),
                };
                cur[i] = (out & 0xff) as u8;
            }
            for x in 0..width as usize {
                let o = (y * width as usize + x) * 4;
                let s = x * channels;
                let (r, g, b, a) = match channels {
                    1 => (cur[s], cur[s], cur[s], 255),
                    2 => (cur[s], cur[s], cur[s], cur[s + 1]),
                    3 => (cur[s], cur[s + 1], cur[s + 2], 255),
                    _ => (cur[s], cur[s + 1], cur[s + 2], cur[s + 3]),
                };
                px[o] = r;
                px[o + 1] = g;
                px[o + 2] = b;
                px[o + 3] = a;
            }
            std::mem::swap(&mut cur, &mut prev);
        }
        Ok(Image { w: width, h: height, px })
    }

    /// 取一个像素（越界返回透明）
    #[inline]
    pub fn at(&self, x: u32, y: u32) -> [u8; 4] {
        if x >= self.w || y >= self.h {
            return [0, 0, 0, 0];
        }
        let i = ((y as usize) * (self.w as usize) + x as usize) * 4;
        [self.px[i], self.px[i + 1], self.px[i + 2], self.px[i + 3]]
    }
}
