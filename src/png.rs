// SPDX-License-Identifier: MIT OR Apache-2.0
// SPDX-FileCopyrightText: 2026 The Gesso Authors
//! 从零实现的 PNG 编码器（含 deflate 压缩），不依赖任何第三方 crate。
//!
//! * `deflate`：固定 Huffman + LZ77（32K 窗口、hash chain 贪心匹配）
//! * PNG：RGBA8、逐行自适应滤波（None / Sub / Up）

use std::fs::File;
use std::io::{self, BufWriter, Write};
use std::path::Path;

pub fn write_png(path: impl AsRef<Path>, w: usize, h: usize, rgba: &[u8]) -> io::Result<()> {
    assert_eq!(rgba.len(), w * h * 4, "RGBA 缓冲区尺寸不匹配");

    let mut raw = Vec::with_capacity((w * 4 + 1) * h);
    let bpp = 4usize;
    let stride = w * bpp;
    let mut prev = vec![0u8; stride];
    for y in 0..h {
        let row = &rgba[y * stride..(y + 1) * stride];
        let (ft, filtered) = best_filter(row, &prev, bpp);
        raw.push(ft);
        raw.extend_from_slice(&filtered);
        prev.copy_from_slice(row);
    }

    let mut z = zlib_compress(&raw);

    let mut out = Vec::with_capacity(z.len() + 1024);
    out.extend_from_slice(&[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A]);

    // IHDR
    let mut ihdr = Vec::with_capacity(13);
    ihdr.extend_from_slice(&(w as u32).to_be_bytes());
    ihdr.extend_from_slice(&(h as u32).to_be_bytes());
    ihdr.extend_from_slice(&[8, 6, 0, 0, 0]); // 8bit, RGBA, deflate, no filter, no interlace
    write_chunk(&mut out, b"IHDR", &ihdr);

    // sRGB 意图：感知
    write_chunk(&mut out, b"sRGB", &[0]);

    // IDAT（单块即可）
    write_chunk(&mut out, b"IDAT", &z);
    z.clear();

    write_chunk(&mut out, b"IEND", &[]);

    let f = File::create(path)?;
    let mut bw = BufWriter::new(f);
    bw.write_all(&out)?;
    bw.flush()
}

fn write_chunk(out: &mut Vec<u8>, tag: &[u8; 4], data: &[u8]) {
    out.extend_from_slice(&(data.len() as u32).to_be_bytes());
    out.extend_from_slice(tag);
    out.extend_from_slice(data);
    let mut crc = Crc32::new();
    crc.update(tag);
    crc.update(data);
    out.extend_from_slice(&crc.finish().to_be_bytes());
}

// ---------------------------------------------------------------------------
// 行滤波
// ---------------------------------------------------------------------------

fn best_filter(row: &[u8], prev: &[u8], bpp: usize) -> (u8, Vec<u8>) {
    let n = row.len();
    let mut none = Vec::with_capacity(n);
    none.extend_from_slice(row);

    let mut sub = Vec::with_capacity(n);
    for i in 0..n {
        let a = if i >= bpp { row[i - bpp] } else { 0 };
        sub.push(row[i].wrapping_sub(a));
    }

    let mut up = Vec::with_capacity(n);
    for i in 0..n {
        up.push(row[i].wrapping_sub(prev[i]));
    }

    let score = |b: &[u8]| -> u64 { b.iter().map(|&v| (v as i8).unsigned_abs() as u64).sum() };
    let (sn, ss, su) = (score(&none), score(&sub), score(&up));
    if ss <= sn && ss <= su {
        (1, sub)
    } else if su <= sn {
        (2, up)
    } else {
        (0, none)
    }
}

// ---------------------------------------------------------------------------
// zlib / deflate
// ---------------------------------------------------------------------------

fn zlib_compress(data: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(data.len() / 3 + 64);
    out.push(0x78); // CMF: deflate, 32K window
    out.push(0x9C); // FLG: 默认压缩等级
    deflate_fixed(data, &mut out);
    out.extend_from_slice(&adler32(data).to_be_bytes());
    out
}

const LEN_BASE: [u16; 29] = [
    3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59, 67, 83, 99, 115, 131,
    163, 195, 227, 258,
];
const LEN_EXTRA: [u8; 29] = [
    0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 0,
];
const DIST_BASE: [u16; 30] = [
    1, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129, 193, 257, 385, 513, 769, 1025, 1537,
    2049, 3073, 4097, 6145, 8193, 12289, 16385, 24577,
];
const DIST_EXTRA: [u8; 30] = [
    0, 0, 0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9, 9, 10, 10, 11, 11, 12, 12, 13,
    13,
];

struct BitWriter {
    out: Vec<u8>,
    acc: u64,
    n: u32,
}

impl BitWriter {
    fn new() -> Self {
        BitWriter { out: Vec::new(), acc: 0, n: 0 }
    }

    /// 低位在前的原始比特写入
    fn bits(&mut self, v: u32, n: u32) {
        self.acc |= (v as u64) << self.n;
        self.n += n;
        while self.n >= 8 {
            self.out.push((self.acc & 0xFF) as u8);
            self.acc >>= 8;
            self.n -= 8;
        }
    }

    /// Huffman 码：高位在前的比特序
    fn code(&mut self, code: u32, len: u32) {
        let mut rev = 0u32;
        for i in 0..len {
            rev |= ((code >> i) & 1) << (len - 1 - i);
        }
        self.bits(rev, len);
    }

    fn flush(mut self) -> Vec<u8> {
        if self.n > 0 {
            self.out.push((self.acc & 0xFF) as u8);
        }
        self.out
    }
}

fn write_lit(bw: &mut BitWriter, sym: u32) {
    match sym {
        0..=143 => bw.code(0x30 + sym, 8),
        144..=255 => bw.code(0x190 + (sym - 144), 9),
        256..=279 => bw.code(sym - 256, 7),
        _ => bw.code(0xC0 + (sym - 280), 8),
    }
}

fn len_index(len: u16) -> usize {
    let mut i = 0;
    while i + 1 < LEN_BASE.len() && LEN_BASE[i + 1] <= len {
        i += 1;
    }
    i
}

fn dist_index(d: u16) -> usize {
    let mut i = 0;
    while i + 1 < DIST_BASE.len() && DIST_BASE[i + 1] <= d {
        i += 1;
    }
    i
}

fn deflate_fixed(data: &[u8], out: &mut Vec<u8>) {
    let mut bw = BitWriter::new();
    bw.bits(1, 1); // BFINAL
    bw.bits(1, 2); // BTYPE = 01 固定 Huffman

    const WINDOW: usize = 32768;
    const HASH_BITS: usize = 15;
    const HASH_SIZE: usize = 1 << HASH_BITS;
    const MAX_CHAIN: usize = 24;

    let n = data.len();
    let mut head = vec![usize::MAX; HASH_SIZE];
    let mut prev = vec![usize::MAX; n];

    let hash = |i: usize| -> usize {
        let a = data[i] as usize;
        let b = data[i + 1] as usize;
        let c = data[i + 2] as usize;
        ((a << 10) ^ (b << 5) ^ c) & (HASH_SIZE - 1)
    };

    let mut i = 0usize;
    while i < n {
        if i + 2 < n {
            let h = hash(i);
            let mut best_len = 0usize;
            let mut best_dist = 0usize;
            let mut cand = head[h];
            let mut chain = 0;
            while cand != usize::MAX && chain < MAX_CHAIN {
                if i - cand > WINDOW {
                    break;
                }
                if data[cand + best_len.min(2)] == data[i + best_len.min(2)] {
                    let mut l = 0usize;
                    let max = (n - i).min(258);
                    while l < max && data[cand + l] == data[i + l] {
                        l += 1;
                    }
                    if l > best_len {
                        best_len = l;
                        best_dist = i - cand;
                        if l >= 258 {
                            break;
                        }
                    }
                }
                cand = prev[cand];
                chain += 1;
            }

            prev[i] = head[h];
            head[h] = i;

            if best_len >= 3 {
                let li = len_index(best_len as u16);
                write_lit(&mut bw, 257 + li as u32);
                let extra = LEN_EXTRA[li] as u32;
                if extra > 0 {
                    bw.bits(best_len as u32 - LEN_BASE[li] as u32, extra);
                }
                let di = dist_index(best_dist as u16);
                bw.code(di as u32, 5);
                let e2 = DIST_EXTRA[di] as u32;
                if e2 > 0 {
                    bw.bits(best_dist as u32 - DIST_BASE[di] as u32, e2);
                }
                // 为匹配区间内的位置补充 hash，提升后续匹配率
                let end = (i + best_len).min(n.saturating_sub(2));
                let mut k = i + 1;
                while k < end {
                    let hk = hash(k);
                    prev[k] = head[hk];
                    head[hk] = k;
                    k += 1;
                }
                i += best_len;
            } else {
                write_lit(&mut bw, data[i] as u32);
                i += 1;
            }
        } else {
            write_lit(&mut bw, data[i] as u32);
            i += 1;
        }
    }

    write_lit(&mut bw, 256); // end of block
    out.extend_from_slice(&bw.flush());
}

fn adler32(data: &[u8]) -> u32 {
    let mut a: u32 = 1;
    let mut b: u32 = 0;
    for &byte in data {
        a = (a + byte as u32) % 65521;
        b = (b + a) % 65521;
    }
    (b << 16) | a
}

struct Crc32 {
    table: [u32; 256],
    value: u32,
}

impl Crc32 {
    fn new() -> Self {
        let mut table = [0u32; 256];
        for i in 0..256u32 {
            let mut c = i;
            for _ in 0..8 {
                c = if c & 1 != 0 { 0xEDB8_8320 ^ (c >> 1) } else { c >> 1 };
            }
            table[i as usize] = c;
        }
        Crc32 { table, value: 0xFFFF_FFFF }
    }

    fn update(&mut self, data: &[u8]) {
        for &b in data {
            let idx = ((self.value ^ b as u32) & 0xFF) as usize;
            self.value = self.table[idx] ^ (self.value >> 8);
        }
    }

    fn finish(&self) -> u32 {
        self.value ^ 0xFFFF_FFFF
    }
}
