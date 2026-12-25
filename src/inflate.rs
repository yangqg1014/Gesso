// SPDX-License-Identifier: MIT OR Apache-2.0
// SPDX-FileCopyrightText: 2026 The Gesso Authors
//! 最小 zlib / DEFLATE 解压器（RFC 1950 / 1951）。
//!
//! 只做解码，给 PNG 用；和 `png.rs` 里的编码器对称。零依赖，纯 std。

/// zlib 流解压（跳过 2 字节头；adler32 不校验——图片数据的 CRC 在 PNG 层已查过）
pub fn zlib_decompress(data: &[u8]) -> Result<Vec<u8>, &'static str> {
    if data.len() < 2 {
        return Err("zlib: 太短");
    }
    let (cmf, flg) = (data[0], data[1]);
    if cmf & 0x0f != 8 {
        return Err("zlib: 不是 deflate");
    }
    if (u16::from(cmf) * 256 + u16::from(flg)) % 31 != 0 {
        return Err("zlib: 头校验失败");
    }
    if flg & 0x20 != 0 {
        return Err("zlib: 不支持预设字典");
    }
    let mut br = BitReader::new(&data[2..]);
    let mut out = Vec::with_capacity(data.len() * 4);
    loop {
        let last = br.bits(1)? == 1;
        match br.bits(2)? {
            0 => stored(&mut br, &mut out)?,
            1 => {
                let (lit, dist) = fixed_tables();
                codes(&mut br, &mut out, &lit, &dist)?;
            }
            2 => {
                let (lit, dist) = dynamic_tables(&mut br)?;
                codes(&mut br, &mut out, &lit, &dist)?;
            }
            _ => return Err("deflate: 非法块类型"),
        }
        if last {
            break;
        }
    }
    Ok(out)
}

struct BitReader<'a> {
    data: &'a [u8],
    pos: usize,
    bit: u32,
    acc: u64,
}

impl<'a> BitReader<'a> {
    fn new(data: &'a [u8]) -> BitReader<'a> {
        BitReader { data, pos: 0, bit: 0, acc: 0 }
    }

    fn bits(&mut self, n: u32) -> Result<u32, &'static str> {
        while self.bit < n {
            if self.pos >= self.data.len() {
                return Err("deflate: 数据提前结束");
            }
            self.acc |= u64::from(self.data[self.pos]) << self.bit;
            self.pos += 1;
            self.bit += 8;
        }
        let v = (self.acc & ((1u64 << n) - 1)) as u32;
        self.acc >>= n;
        self.bit -= n;
        Ok(v)
    }

    fn align(&mut self) {
        let drop = self.bit % 8;
        self.acc >>= drop;
        self.bit -= drop;
    }
}

fn stored(br: &mut BitReader, out: &mut Vec<u8>) -> Result<(), &'static str> {
    br.align();
    let len = br.bits(16)? as usize;
    let nlen = br.bits(16)? as usize;
    if len != (!nlen & 0xffff) {
        return Err("deflate: stored 长度校验失败");
    }
    for _ in 0..len {
        out.push(br.bits(8)? as u8);
    }
    Ok(())
}

/// 规范 Huffman 表：按码长分桶 + 偏移表 + 排序后的符号表（RFC 1951 §3.2.2 的 canonical 解码，代码自行实现）
struct Huff {
    count: [u16; 16],
    symbol: Vec<u16>,
}

impl Huff {
    fn new(lengths: &[u8]) -> Huff {
        let mut count = [0u16; 16];
        for &l in lengths {
            count[l as usize] += 1;
        }
        count[0] = 0;
        let mut offs = [0u16; 16];
        for i in 1..16 {
            offs[i] = offs[i - 1] + count[i - 1];
        }
        let mut symbol = vec![0u16; lengths.len()];
        for (sym, &l) in lengths.iter().enumerate() {
            if l != 0 {
                symbol[offs[l as usize] as usize] = sym as u16;
                offs[l as usize] += 1;
            }
        }
        Huff { count, symbol }
    }

    fn decode(&self, br: &mut BitReader) -> Result<u16, &'static str> {
        let mut code: i32 = 0;
        let mut first: i32 = 0;
        let mut index: i32 = 0;
        for len in 1..16 {
            code |= br.bits(1)? as i32;
            let count = self.count[len] as i32;
            if code - first < count {
                return Ok(self.symbol[(index + (code - first)) as usize]);
            }
            index += count;
            first = (first + count) << 1;
            code <<= 1;
        }
        Err("deflate: Huffman 码非法")
    }
}

fn fixed_tables() -> (Huff, Huff) {
    let mut lit = [0u8; 288];
    for (i, l) in lit.iter_mut().enumerate() {
        *l = match i {
            0..=143 => 8,
            144..=255 => 9,
            256..=279 => 7,
            _ => 8,
        };
    }
    let dist = [5u8; 30];
    (Huff::new(&lit), Huff::new(&dist))
}

fn dynamic_tables(br: &mut BitReader) -> Result<(Huff, Huff), &'static str> {
    const ORDER: [usize; 19] = [16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15];
    let hlit = br.bits(5)? as usize + 257;
    let hdist = br.bits(5)? as usize + 1;
    let hclen = br.bits(4)? as usize + 4;
    let mut cl = [0u8; 19];
    for i in 0..hclen {
        cl[ORDER[i]] = br.bits(3)? as u8;
    }
    let cl_huff = Huff::new(&cl);
    let total = hlit + hdist;
    let mut lengths = vec![0u8; total];
    let mut i = 0;
    while i < total {
        let sym = cl_huff.decode(br)?;
        match sym {
            0..=15 => {
                lengths[i] = sym as u8;
                i += 1;
            }
            16 => {
                if i == 0 {
                    return Err("deflate: 重复码没有前值");
                }
                let prev = lengths[i - 1];
                let rep = 3 + br.bits(2)? as usize;
                for _ in 0..rep {
                    if i >= total {
                        return Err("deflate: 码长溢出");
                    }
                    lengths[i] = prev;
                    i += 1;
                }
            }
            17 => {
                let rep = 3 + br.bits(3)? as usize;
                i = (i + rep).min(total);
            }
            18 => {
                let rep = 11 + br.bits(7)? as usize;
                i = (i + rep).min(total);
            }
            _ => return Err("deflate: 非法码长符号"),
        }
    }
    Ok((Huff::new(&lengths[..hlit]), Huff::new(&lengths[hlit..])))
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

fn codes(br: &mut BitReader, out: &mut Vec<u8>, lit: &Huff, dist: &Huff) -> Result<(), &'static str> {
    loop {
        let sym = lit.decode(br)?;
        match sym {
            0..=255 => out.push(sym as u8),
            256 => return Ok(()),
            257..=285 => {
                let i = (sym - 257) as usize;
                let len = LEN_BASE[i] as usize + br.bits(LEN_EXTRA[i] as u32)? as usize;
                let dsym = dist.decode(br)? as usize;
                if dsym >= DIST_BASE.len() {
                    return Err("deflate: 距离码越界");
                }
                let d = DIST_BASE[dsym] as usize + br.bits(DIST_EXTRA[dsym] as u32)? as usize;
                if d > out.len() {
                    return Err("deflate: 回指越界");
                }
                let start = out.len() - d;
                for k in 0..len {
                    let b = out[start + k];
                    out.push(b);
                }
            }
            _ => return Err("deflate: 非法长度符号"),
        }
        if out.len() > 1 << 30 {
            return Err("deflate: 输出过大");
        }
    }
}
