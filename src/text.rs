// SPDX-License-Identifier: MIT OR Apache-2.0
// SPDX-FileCopyrightText: 2026 The Gesso Authors
//! 字体与排版：直接解析 TrueType（glyf）轮廓、自带扫描线栅格化、字形缓存、换行与测量。
//!
//! 不依赖 freetype / rusttype，因此整个框架可以只靠 `std` 编译。

use std::cell::RefCell;
use std::collections::HashMap;
use std::fs;
use std::path::Path;
use std::rc::Rc;

use crate::canvas::Canvas;
use crate::color::Color;
use crate::geom::{clamp, Point, Rect, Size};
use crate::paint::Paint;

// ---------------------------------------------------------------------------
// TrueType 解析
// ---------------------------------------------------------------------------

fn be16(d: &[u8], o: usize) -> u16 {
    if o + 2 > d.len() {
        return 0;
    }
    ((d[o] as u16) << 8) | d[o + 1] as u16
}

fn be32(d: &[u8], o: usize) -> u32 {
    if o + 4 > d.len() {
        return 0;
    }
    ((d[o] as u32) << 24) | ((d[o + 1] as u32) << 16) | ((d[o + 2] as u32) << 8) | d[o + 3] as u32
}

fn bei16(d: &[u8], o: usize) -> i16 {
    be16(d, o) as i16
}

fn f2dot14(d: &[u8], o: usize) -> f32 {
    bei16(d, o) as f32 / 16384.0
}

pub struct Face {
    pub name: String,
    data: Vec<u8>,
    upem: f32,
    loca_fmt: i16,
    num_glyphs: u16,
    num_hmetrics: u16,
    /// 以 em 为单位的字体度量
    pub ascent: f32,
    pub descent: f32,
    pub line_gap: f32,
    cmap_off: usize,
    cmap_fmt: u16,
    glyf_off: usize,
    loca_off: usize,
    hmtx_off: usize,
    has_outline: bool,
}

impl Face {
    pub fn load(path: impl AsRef<Path>) -> Option<Face> {
        let data = fs::read(path.as_ref()).ok()?;
        let name = path
            .as_ref()
            .file_stem()
            .map(|s| s.to_string_lossy().to_string())
            .unwrap_or_else(|| "font".into());
        Face::from_bytes(name, data)
    }

    pub fn from_bytes(name: String, data: Vec<u8>) -> Option<Face> {
        if data.len() < 12 {
            return None;
        }
        let tag = be32(&data, 0);
        let base = if tag == 0x7474_6366 {
            // 'ttcf'：取第一个字体
            be32(&data, 12) as usize
        } else {
            0
        };
        let num_tables = be16(&data, base + 4) as usize;
        let find = |want: &[u8; 4]| -> Option<(usize, usize)> {
            for i in 0..num_tables {
                let rec = base + 12 + i * 16;
                if rec + 16 > data.len() {
                    break;
                }
                if &data[rec..rec + 4] == want {
                    let off = be32(&data, rec + 8) as usize;
                    let len = be32(&data, rec + 12) as usize;
                    return Some((off, len));
                }
            }
            None
        };

        let (head, _) = find(b"head")?;
        let (maxp, _) = find(b"maxp")?;
        let (hhea, _) = find(b"hhea")?;
        let (hmtx, _) = find(b"hmtx")?;
        let (cmap, _) = find(b"cmap")?;
        let glyf = find(b"glyf");
        let loca = find(b"loca");

        let upem = be16(&data, head + 18) as f32;
        if upem <= 0.0 {
            return None;
        }
        let loca_fmt = bei16(&data, head + 50);
        let num_glyphs = be16(&data, maxp + 4);
        let num_hmetrics = be16(&data, hhea + 34);

        // cmap 子表：优先 format 12（全 Unicode），其次 format 4
        let n_sub = be16(&data, cmap + 2) as usize;
        let mut best_fmt = 0u16;
        let mut best_off = 0usize;
        let mut best_score = 0u8;
        for i in 0..n_sub {
            let rec = cmap + 4 + i * 8;
            let platform = be16(&data, rec);
            let encoding = be16(&data, rec + 2);
            let off = be32(&data, rec + 4) as usize;
            let fmt = be16(&data, cmap + off);
            let score: u8 = match (fmt, platform, encoding) {
                (12, _, _) => 3,
                (4, 3, 1) => 2,
                (4, 0, _) => 1,
                _ => 0,
            };
            if score > best_score {
                best_score = score;
                best_fmt = fmt;
                best_off = cmap + off;
            }
        }
        if best_fmt == 0 {
            return None;
        }

        let ascent = bei16(&data, hhea + 4) as f32 / upem;
        let descent = bei16(&data, hhea + 6) as f32 / upem;
        let line_gap = bei16(&data, hhea + 8) as f32 / upem;
        let (glyf_off, loca_off) = match (glyf, loca) {
            (Some((g, _)), Some((l, _))) => (g, l),
            _ => (0, 0),
        };

        Some(Face {
            name,
            data,
            upem,
            loca_fmt,
            num_glyphs,
            num_hmetrics: num_hmetrics.max(1),
            ascent: if ascent > 0.0 { ascent } else { 0.78 },
            descent: if descent < 0.0 { descent } else { -0.22 },
            line_gap,
            cmap_off: best_off,
            cmap_fmt: best_fmt,
            glyf_off,
            loca_off,
            hmtx_off: hmtx,
            has_outline: glyf_off > 0 && loca_off > 0,
        })
    }

    pub fn has_glyph(&self, c: char) -> bool {
        self.glyph_index(c) != 0
    }

    pub fn glyph_index(&self, c: char) -> u16 {
        let cp = c as u32;
        if self.cmap_fmt == 12 {
            let off = self.cmap_off;
            let n = be32(&self.data, off + 12) as usize;
            let mut lo = 0usize;
            let mut hi = n;
            while lo < hi {
                let mid = (lo + hi) / 2;
                let g = off + 16 + mid * 12;
                let start = be32(&self.data, g);
                let end = be32(&self.data, g + 4);
                if cp < start {
                    hi = mid;
                } else if cp > end {
                    lo = mid + 1;
                } else {
                    return (be32(&self.data, g + 8) + (cp - start)) as u16;
                }
            }
            0
        } else {
            let off = self.cmap_off;
            let seg2 = be16(&self.data, off + 6) as usize;
            let seg = seg2 / 2;
            if seg == 0 {
                return 0;
            }
            let end_base = off + 14;
            let start_base = end_base + seg2 + 2;
            let delta_base = start_base + seg2;
            let range_base = delta_base + seg2;
            if cp > 0xFFFF {
                return 0;
            }
            let c = cp as u16;
            for i in 0..seg {
                let end = be16(&self.data, end_base + i * 2);
                if c <= end {
                    let start = be16(&self.data, start_base + i * 2);
                    if c < start {
                        return 0;
                    }
                    let delta = bei16(&self.data, delta_base + i * 2);
                    let range = be16(&self.data, range_base + i * 2) as usize;
                    if range == 0 {
                        return (c as i32 + delta as i32) as u16;
                    }
                    let idx = range_base + i * 2 + range + (c - start) as usize * 2;
                    let gid = be16(&self.data, idx);
                    if gid == 0 {
                        return 0;
                    }
                    return (gid as i32 + delta as i32) as u16;
                }
            }
            0
        }
    }

    /// 以 em 为单位的前进宽度
    pub fn advance(&self, gid: u16) -> f32 {
        let i = (gid as usize).min(self.num_hmetrics as usize - 1);
        be16(&self.data, self.hmtx_off + i * 4) as f32 / self.upem
    }

    /// 以 em 为单位的字偶距（kern 表未解析，保留接口给未来的 GPOS 支持）
    pub fn kern(&self, _a: u16, _b: u16) -> f32 {
        0.0
    }

    fn glyph_range(&self, gid: u16) -> Option<(usize, usize)> {
        if gid as u32 >= self.num_glyphs as u32 || !self.has_outline {
            return None;
        }
        let g = gid as usize;
        let (start, end) = if self.loca_fmt == 0 {
            (
                be16(&self.data, self.loca_off + g * 2) as usize * 2,
                be16(&self.data, self.loca_off + g * 2 + 2) as usize * 2,
            )
        } else {
            (
                be32(&self.data, self.loca_off + g * 4) as usize,
                be32(&self.data, self.loca_off + g * 4 + 4) as usize,
            )
        };
        if end <= start {
            return None;
        }
        Some((self.glyf_off + start, self.glyf_off + end))
    }

    /// 取出字形轮廓：每个字形是一组「点 + 是否在曲线上」的闭合轮廓（字体单位，y 向上）。
    pub fn outline(&self, gid: u16) -> Vec<Vec<(f32, f32, bool)>> {
        let mut out = Vec::new();
        self.collect_outline(gid, &mut out, 0);
        out
    }

    fn collect_outline(&self, gid: u16, out: &mut Vec<Vec<(f32, f32, bool)>>, depth: u8) {
        if depth > 5 {
            return;
        }
        let Some((start, end)) = self.glyph_range(gid) else { return };
        let g = &self.data[start..end];
        if g.len() < 10 {
            return;
        }
        let nc = bei16(g, 0);
        if nc >= 0 {
            let n_contours = nc as usize;
            if n_contours == 0 {
                return;
            }
            let mut end_pts = Vec::with_capacity(n_contours);
            for i in 0..n_contours {
                end_pts.push(be16(g, 10 + i * 2) as usize);
            }
            let n_pts = *end_pts.last().unwrap() + 1;
            let ins_len = be16(g, 10 + n_contours * 2) as usize;
            let mut p = 10 + n_contours * 2 + 2 + ins_len;

            let mut flags = Vec::with_capacity(n_pts);
            while flags.len() < n_pts && p < g.len() {
                let f = g[p];
                p += 1;
                flags.push(f);
                if f & 0x08 != 0 && p < g.len() {
                    let rep = g[p];
                    p += 1;
                    for _ in 0..rep {
                        flags.push(f);
                    }
                }
            }
            if flags.len() < n_pts {
                return;
            }

            let mut xs = Vec::with_capacity(n_pts);
            let mut v: i32 = 0;
            for f in flags.iter().take(n_pts) {
                if f & 0x02 != 0 {
                    let d = if p < g.len() { g[p] as i32 } else { 0 };
                    p += 1;
                    v += if f & 0x10 != 0 { d } else { -d };
                } else if f & 0x10 == 0 {
                    v += bei16(g, p) as i32;
                    p += 2;
                }
                xs.push(v as f32);
            }
            let mut ys = Vec::with_capacity(n_pts);
            v = 0;
            for f in flags.iter().take(n_pts) {
                if f & 0x04 != 0 {
                    let d = if p < g.len() { g[p] as i32 } else { 0 };
                    p += 1;
                    v += if f & 0x20 != 0 { d } else { -d };
                } else if f & 0x20 == 0 {
                    v += bei16(g, p) as i32;
                    p += 2;
                }
                ys.push(v as f32);
            }

            let mut begin = 0usize;
            for &e in end_pts.iter() {
                if e < begin || e >= n_pts {
                    begin = e + 1;
                    continue;
                }
                let mut contour = Vec::with_capacity(e - begin + 1);
                for i in begin..=e {
                    contour.push((xs[i], ys[i], flags[i] & 0x01 != 0));
                }
                out.push(contour);
                begin = e + 1;
            }
        } else {
            // 复合字形
            let mut p = 10usize;
            loop {
                if p + 4 > g.len() {
                    break;
                }
                let flags = be16(g, p);
                let gi = be16(g, p + 2);
                p += 4;
                let (dx, dy) = if flags & 0x0001 != 0 {
                    let a = bei16(g, p) as f32;
                    let b = bei16(g, p + 2) as f32;
                    p += 4;
                    (a, b)
                } else {
                    let a = if p < g.len() { g[p] as i8 as f32 } else { 0.0 };
                    let b = if p + 1 < g.len() { g[p + 1] as i8 as f32 } else { 0.0 };
                    p += 2;
                    (a, b)
                };
                let (mut a, mut b, mut c, mut d) = (1.0f32, 0.0f32, 0.0f32, 1.0f32);
                if flags & 0x0008 != 0 {
                    let s = f2dot14(g, p);
                    p += 2;
                    a = s;
                    d = s;
                } else if flags & 0x0040 != 0 {
                    a = f2dot14(g, p);
                    d = f2dot14(g, p + 2);
                    p += 4;
                } else if flags & 0x0080 != 0 {
                    a = f2dot14(g, p);
                    b = f2dot14(g, p + 2);
                    c = f2dot14(g, p + 4);
                    d = f2dot14(g, p + 6);
                    p += 8;
                }
                let mut child = Vec::new();
                self.collect_outline(gi, &mut child, depth + 1);
                for contour in child {
                    out.push(
                        contour
                            .into_iter()
                            .map(|(x, y, on)| (a * x + c * y + dx, b * x + d * y + dy, on))
                            .collect(),
                    );
                }
                if flags & 0x0020 == 0 {
                    break;
                }
            }
        }
    }
}

// ---------------------------------------------------------------------------
// 字重、字体集合
// ---------------------------------------------------------------------------

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Weight {
    Regular,
    Medium,
    Semibold,
    Bold,
}

impl Weight {
    pub fn slot(self) -> usize {
        match self {
            Weight::Regular => 0,
            Weight::Medium => 1,
            Weight::Semibold => 2,
            Weight::Bold => 3,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum TextAlign {
    Left,
    Center,
    Right,
}

#[derive(Clone, Debug)]
pub struct TextStyle {
    pub size: f32,
    pub weight: Weight,
    pub color: Color,
    pub line_height: f32,
    pub letter_spacing: f32,
    pub align: TextAlign,
    /// 若设置，文字用渐变填充（标题点睛之笔）
    pub paint: Option<Paint>,
}

impl TextStyle {
    pub fn new(size: f32, weight: Weight, color: Color) -> TextStyle {
        TextStyle {
            size,
            weight,
            color,
            line_height: size * 1.45,
            letter_spacing: 0.0,
            align: TextAlign::Left,
            paint: None,
        }
    }

    pub fn line_height(mut self, lh: f32) -> Self {
        self.line_height = lh;
        self
    }

    pub fn tracking(mut self, ls: f32) -> Self {
        self.letter_spacing = ls;
        self
    }

    pub fn align(mut self, a: TextAlign) -> Self {
        self.align = a;
        self
    }

    pub fn paint(mut self, p: Paint) -> Self {
        self.paint = Some(p);
        self
    }

    pub fn color(mut self, c: Color) -> Self {
        self.color = c;
        self
    }
}

struct Glyph {
    w: usize,
    h: usize,
    left: i32,
    top: i32,
    advance: f32,
    cov: Vec<u8>,
}

/// 字体集合：4 个字重的拉丁字面 + 1 个 CJK 字面（缺字自动回退）。
/// 字面集合。`Clone` 只复制字面引用（`Rc`），字形缓存重新开始，
/// 所以 `Fonts::load_system()` 不要每帧调用，克隆一个到处传就行。
pub struct Fonts {
    faces: Vec<Rc<Face>>,
    latin: [usize; 4],
    cjk: usize,
    cache: RefCell<HashMap<(u16, u32, u16), Rc<Glyph>>>,
    pub ascent: f32,
    pub descent: f32,
}

// 字体候选表：**只按路径读系统字体，绝不随包分发**。
// 括号里是各自许可，供你和你的法务核对（详见 THIRD-PARTY.md）：
//   Lato              SIL OFL 1.1
//   DejaVu Sans       Bitstream Vera（类 MIT）
//   Liberation Sans   SIL OFL 1.1
//   Segoe UI          Microsoft 专有（仅运行时读本机文件，不随包分发）
//   Arial             Microsoft 专有（同上）
// 同一张表同时列 Linux 与 Windows 路径：`Face::load` 读不到就当没这个候选，代价是
// 一次 `open()` 失败，换来 `load_system()` 不用按平台分叉。
const LATIN_CANDIDATES: [&[&str]; 4] = [
    &[
        "C:\\Windows\\Fonts\\segoeui.ttf",
        "/usr/share/fonts/truetype/lato/Lato-Regular.ttf",
        "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
        "/usr/share/fonts/truetype/liberation/LiberationSans-Regular.ttf",
        "C:\\Windows\\Fonts\\arial.ttf",
    ],
    &[
        "C:\\Windows\\Fonts\\seguisb.ttf",
        "/usr/share/fonts/truetype/lato/Lato-Medium.ttf",
        "/usr/share/fonts/truetype/lato/Lato-Regular.ttf",
        "/usr/share/fonts/truetype/dejavu/DejaVuSans.ttf",
        "C:\\Windows\\Fonts\\segoeui.ttf",
        "C:\\Windows\\Fonts\\arial.ttf",
    ],
    &[
        "C:\\Windows\\Fonts\\seguisb.ttf",
        "/usr/share/fonts/truetype/lato/Lato-Semibold.ttf",
        "/usr/share/fonts/truetype/lato/Lato-Bold.ttf",
        "/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf",
        "C:\\Windows\\Fonts\\segoeuib.ttf",
        "C:\\Windows\\Fonts\\arialbd.ttf",
    ],
    &[
        "C:\\Windows\\Fonts\\segoeuib.ttf",
        "/usr/share/fonts/truetype/lato/Lato-Bold.ttf",
        "/usr/share/fonts/truetype/dejavu/DejaVuSans-Bold.ttf",
        "/usr/share/fonts/truetype/liberation/LiberationSans-Bold.ttf",
        "C:\\Windows\\Fonts\\arialbd.ttf",
    ],
];

// 中文候选：**顺序是有讲究的**——宽松许可的排前面，copyleft / 专有字体排后面。
// 运行时读系统字体不构成再分发，但如果你的发行包要自带字体，
// 请只挑 Droid（Apache-2.0）或 Noto（OFL），别把 GPL / Arphic / 微软字体塞进安装包。
const CJK_CANDIDATES: [&str; 10] = [
    "C:\\Windows\\Fonts\\msyh.ttc",                             // 微软雅黑（Microsoft 专有，仅运行时读本机）
    "C:\\Windows\\Fonts\\msyh.ttf",
    "/usr/share/fonts/truetype/droid/DroidSansFallbackFull.ttf", // Apache-2.0
    "/usr/share/fonts/opentype/noto/NotoSansCJK-Regular.ttc",   // SIL OFL 1.1
    "C:\\Windows\\Fonts\\simhei.ttf",                           // 黑体（Microsoft 专有）
    "/usr/share/fonts/truetype/wqy/wqy-zenhei.ttc",             // GPL-2.0 + 字体嵌入例外
    "C:\\Windows\\Fonts\\simsun.ttc",                           // 宋体（Microsoft 专有）
    "/usr/share/fonts/truetype/arphic/uming.ttc",               // Arphic Public License（copyleft，商用前须自行确认）
    "C:\\Windows\\Fonts\\Deng.ttf",                             // 等线（Microsoft 专有）
    "C:\\Windows\\Fonts\\msyhbd.ttc",
];

/// 候选表全落空时的兜底：扫系统字体目录，挑第一份能解析的字体。
fn scan_any_font() -> Option<Face> {
    let mut dirs: Vec<std::path::PathBuf> = Vec::new();
    if let Ok(w) = std::env::var("WINDIR") {
        dirs.push(std::path::Path::new(&w).join("Fonts"));
    }
    if let Ok(w) = std::env::var("SystemRoot") {
        dirs.push(std::path::Path::new(&w).join("Fonts"));
    }
    for d in ["/usr/share/fonts", "/usr/local/share/fonts"] {
        dirs.push(std::path::PathBuf::from(d));
    }
    if let Ok(h) = std::env::var("HOME") {
        dirs.push(std::path::Path::new(&h).join(".fonts"));
        dirs.push(std::path::Path::new(&h).join(".local/share/fonts"));
    }
    for d in dirs {
        if let Some(f) = scan_font_dir(&d, 0) {
            return Some(f);
        }
    }
    None
}

fn scan_font_dir(dir: &std::path::Path, depth: u32) -> Option<Face> {
    if depth > 3 {
        return None;
    }
    let mut entries: Vec<std::path::PathBuf> = std::fs::read_dir(dir)
        .ok()?
        .flatten()
        .map(|e| e.path())
        .collect();
    entries.sort();
    for p in entries.iter().filter(|p| p.is_file()) {
        let ext = p
            .extension()
            .and_then(|e| e.to_str())
            .unwrap_or("")
            .to_ascii_lowercase();
        if ext != "ttf" && ext != "ttc" {
            continue;
        }
        if let Some(s) = p.to_str() {
            if let Some(f) = Face::load(s) {
                return Some(f);
            }
        }
    }
    for p in entries.iter().filter(|p| p.is_dir()) {
        if let Some(f) = scan_font_dir(p, depth + 1) {
            return Some(f);
        }
    }
    None
}

impl Clone for Fonts {
    /// 只复制字面引用（`Rc`），字形缓存重新开始。
    /// 所以 `Fonts::load_system()` 别每帧调用，克隆一次到处传即可。
    fn clone(&self) -> Fonts {
        Fonts {
            faces: self.faces.clone(),
            latin: self.latin,
            cjk: self.cjk,
            cache: RefCell::new(HashMap::new()),
            ascent: self.ascent,
            descent: self.descent,
        }
    }
}

impl Fonts {
    /// 从系统字体目录加载（Linux 与 Windows 常见路径），一个都读不到就扫目录兜底。
    pub fn load_system() -> Fonts {
        let mut faces: Vec<Rc<Face>> = Vec::new();
        let mut latin = [0usize; 4];
        for (slot, candidates) in LATIN_CANDIDATES.iter().enumerate() {
            let mut idx = None;
            for path in candidates.iter() {
                if let Some(f) = Face::load(path) {
                    let existing = faces.iter().position(|e| e.name == f.name);
                    idx = Some(match existing {
                        Some(i) => i,
                        None => {
                            faces.push(Rc::new(f));
                            faces.len() - 1
                        }
                    });
                    break;
                }
            }
            latin[slot] = idx.unwrap_or(0);
        }
        let mut cjk = None;
        for path in CJK_CANDIDATES.iter() {
            if let Some(f) = Face::load(path) {
                faces.push(Rc::new(f));
                cjk = Some(faces.len() - 1);
                break;
            }
        }
        if faces.is_empty() {
            // 候选表全落空（精简过的容器、非 Linux/Windows 系统）：
            // 扫一遍系统字体目录，挑第一份能解析的字体，避免退化成"一个字都画不出"。
            if let Some(f) = scan_any_font() {
                faces.push(Rc::new(f));
            }
        }
        let cjk = cjk.unwrap_or(latin[0]);
        let mut fonts = Fonts {
            faces,
            latin,
            cjk,
            cache: RefCell::new(HashMap::new()),
            ascent: 0.78,
            descent: -0.22,
        };
        fonts.recompute_metrics();
        fonts
    }

    /// 显式指定 4 个拉丁字面与 1 个 CJK 字面。
    pub fn load(latin_paths: [&str; 4], cjk_path: &str) -> Fonts {
        let mut faces: Vec<Rc<Face>> = Vec::new();
        let mut latin = [0usize; 4];
        for (i, p) in latin_paths.iter().enumerate() {
            if let Some(f) = Face::load(p) {
                faces.push(Rc::new(f));
                latin[i] = faces.len() - 1;
            }
        }
        let cjk = if let Some(f) = Face::load(cjk_path) {
            faces.push(Rc::new(f));
            faces.len() - 1
        } else {
            latin[0]
        };
        let mut fonts = Fonts { faces, latin, cjk, cache: RefCell::new(HashMap::new()), ascent: 0.78, descent: -0.22 };
        fonts.recompute_metrics();
        fonts
    }

    fn recompute_metrics(&mut self) {
        let mut asc = 0.0f32;
        let mut desc = 0.0f32;
        for f in &self.faces {
            asc = asc.max(f.ascent);
            desc = desc.min(f.descent);
        }
        self.ascent = if asc > 0.0 { asc } else { 0.78 };
        self.descent = if desc < 0.0 { desc } else { -0.22 };
    }

    pub fn font_count(&self) -> usize {
        self.faces.len()
    }

    pub fn font_names(&self) -> Vec<String> {
        self.faces.iter().map(|f| f.name.clone()).collect()
    }

    fn face_for(&self, c: char, weight: Weight) -> usize {
        // 一个字体都没加载到：返回 0，由 `glyph` 里的 `get` 判空后走空字形
        if self.faces.is_empty() {
            return 0;
        }
        let is_wide = c as u32 >= 0x2E80;
        if is_wide && self.faces[self.cjk].has_glyph(c) {
            return self.cjk;
        }
        let primary = self.latin[weight.slot()];
        if self.faces[primary].has_glyph(c) {
            return primary;
        }
        // 回退：常规字重 → CJK → 任意字面
        if self.faces[self.latin[0]].has_glyph(c) {
            return self.latin[0];
        }
        if self.faces[self.cjk].has_glyph(c) {
            return self.cjk;
        }
        primary
    }

    fn glyph(&self, c: char, weight: Weight, px: f32) -> Option<Rc<Glyph>> {
        let face_idx = self.face_for(c, weight);
        let px_q = ((px * 4.0).round() as u32).max(1) as u16;
        let key = (face_idx as u16, c as u32, px_q);
        if let Some(g) = self.cache.borrow().get(&key) {
            return Some(g.clone());
        }
        let face = match self.faces.get(face_idx) {
            Some(f) => f.clone(),
            None => return None,
        };
        let size = px_q as f32 / 4.0;
        let gid = face.glyph_index(c);
        let advance = face.advance(gid) * size;
        let glyph = if gid == 0 {
            Glyph { w: 0, h: 0, left: 0, top: 0, advance, cov: Vec::new() }
        } else {
            let contours = face.outline(gid);
            let (w, h, left, top, cov) = rasterize(&contours, size / face.upem);
            Glyph { w, h, left, top, advance, cov }
        };
        let rc = Rc::new(glyph);
        self.cache.borrow_mut().insert(key, rc.clone());
        Some(rc)
    }

    pub fn line_height(&self, size: f32) -> f32 {
        (self.ascent - self.descent) * size
    }

    /// 逻辑单位下的行宽（不含 letter_spacing 之外的处理）
    pub fn measure(&self, text: &str, style: &TextStyle, scale: f32) -> f32 {
        let mut w = 0.0;
        let mut n = 0;
        for c in text.chars() {
            if let Some(g) = self.glyph(c, style.weight, style.size * scale) {
                w += g.advance;
                n += 1;
            }
        }
        w / scale + style.letter_spacing * (n as f32).max(0.0)
    }

    /// 单行高度（逻辑单位）
    pub fn measure_line(&self, style: &TextStyle) -> Size {
        Size::new(style.size * 0.5, style.line_height)
    }

    /// 按最大宽度换行；中英文混排，中文按字断行、英文按空格断行。
    pub fn wrap(&self, text: &str, style: &TextStyle, max_w: f32, scale: f32) -> Vec<String> {
        let mut lines = Vec::new();
        for para in text.split('\n') {
            let chars: Vec<char> = para.chars().collect();
            let mut cur = String::new();
            let mut cur_w = 0.0f32;
            let mut last_break: Option<(usize, f32)> = None; // (字符数, 当时宽度)
            for &c in &chars {
                let gw = self
                    .glyph(c, style.weight, style.size * scale)
                    .map(|g| g.advance / scale + style.letter_spacing)
                    .unwrap_or(0.0);
                let is_breakable_after = c == ' ' || c == '\t' || c == '-' || c == '/' || c == '，' || c == '。' || c == '、';
                let is_cjk = (c as u32) >= 0x2E80;
                if cur_w + gw > max_w && !cur.is_empty() {
                    if let Some((n_chars, w_at)) = last_break {
                        let head: String = cur.chars().take(n_chars).collect();
                        let tail: String = cur.chars().skip(n_chars).collect();
                        lines.push(head.trim_end().to_string());
                        cur = tail;
                        cur_w -= w_at;
                        if cur_w < 0.0 {
                            cur_w = 0.0;
                        }
                    } else {
                        lines.push(std::mem::take(&mut cur));
                        cur_w = 0.0;
                    }
                    last_break = None;
                }
                cur.push(c);
                cur_w += gw;
                if is_breakable_after || is_cjk {
                    last_break = Some((cur.chars().count(), cur_w));
                }
            }
            lines.push(cur);
        }
        lines
    }

    /// 绘制一段已经换好的文本；`rect` 为文本块（含行高）。
    pub fn draw_lines(&self, canvas: &mut Canvas, lines: &[String], rect: Rect, style: &TextStyle) {
        let scale = canvas.scale();
        // 行高大于字号时，多出来的行距上下均分，让字形在行盒内垂直居中
        let em = (self.ascent - self.descent) * style.size;
        let pad = ((style.line_height - em) * 0.5).max(0.0);
        let baseline0 = (rect.y + pad) * scale + self.ascent * style.size * scale;
        let lh = style.line_height * scale;
        let _ = pad;
        for (i, line) in lines.iter().enumerate() {
            let w = self.measure(line, style, scale) * scale;
            let x = match style.align {
                TextAlign::Left => rect.x * scale,
                TextAlign::Center => (rect.x + rect.w * 0.5) * scale - w * 0.5,
                TextAlign::Right => (rect.x + rect.w) * scale - w,
            };
            let y = baseline0 + i as f32 * lh;
            self.draw_line_at(canvas, line, x, y, style, rect);
        }
    }

    fn draw_line_at(&self, canvas: &mut Canvas, line: &str, x: f32, y: f32, style: &TextStyle, block: Rect) {
        let scale = canvas.scale();
        let px = style.size * scale;
        let mut pen = x;
        let bold_extra = if style.weight == Weight::Bold || style.weight == Weight::Semibold {
            0.0
        } else {
            0.0
        };
        for c in line.chars() {
            if c == ' ' {
                pen += self.glyph(c, style.weight, px).map(|g| g.advance).unwrap_or(px * 0.25);
                continue;
            }
            if let Some(g) = self.glyph(c, style.weight, px) {
                if g.w > 0 {
                    let faux = if (c as u32) >= 0x2E80 {
                        match style.weight {
                            Weight::Bold => px * 0.022,
                            Weight::Semibold => px * 0.012,
                            _ => 0.0,
                        }
                    } else {
                        0.0
                    };
                    let gx = pen + g.left as f32 + bold_extra;
                    let gy = y + g.top as f32;
                    let block_dev = Rect::new(
                        block.x * scale,
                        block.y * scale,
                        block.w * scale,
                        block.h * scale,
                    );
                    let color = style.color;
                    let paint = style.paint.clone();
                    let tint = |dx: f32, dy: f32| -> Color {
                        match &paint {
                            Some(p) => {
                                let u = ((dx - block_dev.x) / block_dev.w.max(1.0)).clamp(0.0, 1.0);
                                let v = ((dy - block_dev.y) / block_dev.h.max(1.0)).clamp(0.0, 1.0);
                                p.sample(u, v)
                            }
                            None => color,
                        }
                    };
                    canvas.blend_mask(gx, gy, g.w, g.h, &g.cov, &tint);
                    if faux > 0.0 {
                        // CJK 单字重：偏移补一层，模拟半粗 / 粗体
                        canvas.blend_mask(gx + faux, gy, g.w, g.h, &g.cov, &tint);
                    }
                }
                pen += g.advance + style.letter_spacing * scale;
            }
        }
    }

    /// 便捷绘制：自动换行 + 绘制。
    pub fn draw(&self, canvas: &mut Canvas, text: &str, rect: Rect, style: &TextStyle) {
        let scale = canvas.scale();
        let lines = if rect.w > 0.0 { self.wrap(text, style, rect.w, scale) } else { vec![text.to_string()] };
        self.draw_lines(canvas, &lines, rect, style);
    }

    /// 文本块的理论高度
    pub fn block_height(&self, lines: usize, style: &TextStyle) -> f32 {
        style.line_height * lines.max(1) as f32
    }
}

// ---------------------------------------------------------------------------
// 轮廓栅格化
// ---------------------------------------------------------------------------

fn quad_point(p0: (f32, f32), c: (f32, f32), p1: (f32, f32), t: f32) -> (f32, f32) {
    let mt = 1.0 - t;
    (
        mt * mt * p0.0 + 2.0 * mt * t * c.0 + t * t * p1.0,
        mt * mt * p0.1 + 2.0 * mt * t * c.1 + t * t * p1.1,
    )
}

fn flatten_contour(pts: &[(f32, f32, bool)], scale: f32, out: &mut Vec<(f32, f32)>) {
    let n = pts.len();
    if n < 2 {
        return;
    }
    let dev = |i: usize| -> (f32, f32) {
        let p = pts[i % n];
        (p.0 * scale, -p.1 * scale)
    };
    let on = |i: usize| -> bool { pts[i % n].2 };

    let start_idx = pts.iter().position(|p| p.2);
    let mut cur;
    let mut i;
    if let Some(s) = start_idx {
        cur = dev(s);
        out.push(cur);
        i = s + 1;
    } else {
        let a = dev(n - 1);
        let b = dev(0);
        cur = ((a.0 + b.0) * 0.5, (a.1 + b.1) * 0.5);
        i = 0;
    }

    let mut consumed = 0usize;
    while consumed < n {
        if on(i) {
            let p = dev(i);
            out.push(p);
            cur = p;
            consumed += 1;
            i += 1;
        } else {
            let ctrl = dev(i);
            let next_on = on(i + 1);
            let end = if next_on {
                dev(i + 1)
            } else {
                let a = dev(i + 1);
                ((ctrl.0 + a.0) * 0.5, (ctrl.1 + a.1) * 0.5)
            };
            let poly = (cur.0 - ctrl.0).hypot(cur.1 - ctrl.1) + (ctrl.0 - end.0).hypot(ctrl.1 - end.1);
            let steps = clamp((poly / 1.5).round(), 2.0, 24.0) as usize;
            for s in 1..=steps {
                out.push(quad_point(cur, ctrl, end, s as f32 / steps as f32));
            }
            cur = end;
            if next_on {
                consumed += 2;
                i += 2;
            } else {
                consumed += 1;
                i += 1;
            }
        }
    }
}

/// 扫描线栅格化：每个像素行内取 4 条子扫描线，水平方向做解析覆盖度累加。
fn rasterize(contours: &[Vec<(f32, f32, bool)>], scale: f32) -> (usize, usize, i32, i32, Vec<u8>) {
    let mut polys: Vec<Vec<(f32, f32)>> = Vec::new();
    for c in contours {
        let mut poly = Vec::new();
        flatten_contour(c, scale, &mut poly);
        if poly.len() > 1 {
            polys.push(poly);
        }
    }
    if polys.is_empty() {
        return (0, 0, 0, 0, Vec::new());
    }

    let mut minx = f32::MAX;
    let mut miny = f32::MAX;
    let mut maxx = f32::MIN;
    let mut maxy = f32::MIN;
    for poly in &polys {
        for p in poly {
            minx = minx.min(p.0);
            maxx = maxx.max(p.0);
            miny = miny.min(p.1);
            maxy = maxy.max(p.1);
        }
    }
    let left = minx.floor() as i32;
    let top = miny.floor() as i32;
    let w = (maxx.ceil() as i32 - left + 1).max(0) as usize;
    let h = (maxy.ceil() as i32 - top + 1).max(0) as usize;
    if w == 0 || h == 0 || w > 512 || h > 512 {
        return (0, 0, 0, 0, Vec::new());
    }

    const SS: usize = 4;
    let mut cov = vec![0.0f32; w * h];
    let mut crossings: Vec<(f32, i32)> = Vec::with_capacity(32);

    for row in 0..h {
        for s in 0..SS {
            let y = top as f32 + row as f32 + (s as f32 + 0.5) / SS as f32;
            crossings.clear();
            for poly in &polys {
                let n = poly.len();
                for i in 0..n {
                    let a = poly[i];
                    let b = poly[(i + 1) % n];
                    if (a.1 <= y && b.1 > y) || (b.1 <= y && a.1 > y) {
                        let t = (y - a.1) / (b.1 - a.1);
                        let x = a.0 + t * (b.0 - a.0);
                        crossings.push((x, if b.1 > a.1 { 1 } else { -1 }));
                    }
                }
            }
            if crossings.is_empty() {
                continue;
            }
            crossings.sort_by(|a, b| a.0.partial_cmp(&b.0).unwrap_or(std::cmp::Ordering::Equal));

            let mut winding = 0i32;
            let mut span_start = 0.0f32;
            for &(x, dir) in crossings.iter() {
                let prev = winding;
                winding += dir;
                if prev == 0 && winding != 0 {
                    span_start = x;
                } else if prev != 0 && winding == 0 {
                    add_span(&mut cov, row, w, left, span_start, x, 1.0 / SS as f32);
                }
            }
        }
    }

    let mut out = vec![0u8; w * h];
    for (i, v) in cov.iter().enumerate() {
        out[i] = (clamp(*v, 0.0, 1.0) * 255.0 + 0.5) as u8;
    }
    (w, h, left, top, out)
}

fn add_span(cov: &mut [f32], row: usize, w: usize, left: i32, x0: f32, x1: f32, weight: f32) {
    let a = (x0 - left as f32).max(0.0);
    let b = (x1 - left as f32).min(w as f32);
    if b <= a {
        return;
    }
    let base = row * w;
    let i0 = a.floor() as usize;
    let i1 = (b.ceil() as usize).min(w);
    for i in i0..i1 {
        let lo = (i as f32).max(a);
        let hi = ((i + 1) as f32).min(b);
        if hi > lo {
            cov[base + i] += (hi - lo) * weight;
        }
    }
}

// ---------------------------------------------------------------------------
// 便捷构造：常用字号
// ---------------------------------------------------------------------------

#[derive(Clone, Debug)]
pub struct Typography {
    pub display: TextStyle,
    pub h1: TextStyle,
    pub h2: TextStyle,
    pub h3: TextStyle,
    pub body: TextStyle,
    pub body_sm: TextStyle,
    pub label: TextStyle,
    pub caption: TextStyle,
    pub number: TextStyle,
}

impl Typography {
    pub fn new(text: Color, muted: Color) -> Typography {
        let body = TextStyle::new(15.0, Weight::Regular, text).line_height(23.0);
        Typography {
            display: TextStyle::new(56.0, Weight::Bold, text).line_height(64.0).tracking(-0.8),
            h1: TextStyle::new(34.0, Weight::Bold, text).line_height(42.0).tracking(-0.6),
            h2: TextStyle::new(24.0, Weight::Semibold, text).line_height(32.0).tracking(-0.3),
            h3: TextStyle::new(18.0, Weight::Semibold, text).line_height(26.0).tracking(-0.1),
            body,
            body_sm: TextStyle::new(13.5, Weight::Regular, muted).line_height(21.0),
            label: TextStyle::new(13.0, Weight::Medium, muted).line_height(18.0).tracking(0.2),
            caption: TextStyle::new(12.0, Weight::Medium, muted).line_height(16.0).tracking(0.3),
            number: TextStyle::new(30.0, Weight::Bold, text).line_height(36.0).tracking(-0.5),
        }
    }

    pub fn with_color(mut self, text: Color, muted: Color) -> Self {
        let fix = |s: &mut TextStyle| {
            if s.color.luminance() > 0.5 || s.color == text || s.color == muted {
                s.color = if s.size >= 15.0 { text } else { muted };
            }
        };
        fix(&mut self.display);
        fix(&mut self.h1);
        fix(&mut self.h2);
        fix(&mut self.h3);
        fix(&mut self.body);
        fix(&mut self.body_sm);
        fix(&mut self.label);
        fix(&mut self.caption);
        fix(&mut self.number);
        self
    }

    pub fn point(&self) -> Point {
        Point::new(0.0, 0.0)
    }
}
