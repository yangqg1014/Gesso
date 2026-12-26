// SPDX-License-Identifier: MIT OR Apache-2.0
// SPDX-FileCopyrightText: 2026 The Gesso Authors
//! 窗口后端：把 `Canvas::data()` 推到真实窗口，把窗口事件翻译成 [`Event`]。
//!
//! 两个后端都是**运行时 dlopen**，不引入任何 crate，也不在编译期链接
//! `libX11` / `user32`：拿不到库就返回 `None`，调用方可以退回离屏出图。

// 后端按目标平台编译：X11 只在 Linux，Win32 只在 Windows。
// 两者都必须用 `#[cfg]` 隔开——X11 的 `c_ulong` 在 Windows(LLP64) 上是 32 位，
// 与 Linux(LP64) 的 64 位 Atom 不等价，混编会直接编译失败。
#[cfg(target_os = "linux")]
pub mod x11;
#[cfg(target_os = "windows")]
pub mod win32;

use std::time::Duration;

use crate::app::{App, Event};
use crate::canvas::Canvas;

pub trait Backend {
    /// 窗口客户区逻辑尺寸
    fn size(&self) -> (f32, f32);
    /// 取走这一轮积攒的事件（非阻塞）
    fn pump(&mut self) -> Vec<Event>;
    /// 把画布推到窗口
    fn present(&mut self, canvas: &Canvas);
    /// 后端名字，方便打印
    fn name(&self) -> &'static str;
}

/// 打开一个真实窗口：Linux 走 X11，Windows 走 Win32，其余平台返回 `None`
#[cfg(target_os = "linux")]
pub fn open(width: u32, height: u32, title: &str) -> Option<Box<dyn Backend>> {
    x11::X11::open(width, height, title).map(|b| Box::new(b) as Box<dyn Backend>)
}

#[cfg(target_os = "windows")]
pub fn open(width: u32, height: u32, title: &str) -> Option<Box<dyn Backend>> {
    win32::Win32::open(width, height, title).map(|b| Box::new(b) as Box<dyn Backend>)
}

#[cfg(not(any(target_os = "linux", target_os = "windows")))]
pub fn open(_width: u32, _height: u32, _title: &str) -> Option<Box<dyn Backend>> {
    None
}

/// 跑起来：事件 → 状态 → 重绘，直到窗口关闭
pub fn run(app: &mut App, title: &str) -> std::io::Result<()> {
    let (w, h) = app.size();
    let mut backend = open(w as u32, h as u32, title).ok_or_else(|| {
        std::io::Error::new(
            std::io::ErrorKind::Other,
            "没有可用的窗口后端（需要 X11 或 Win32 运行库）",
        )
    })?;

    // 窗口的真实客户区通常不等于请求尺寸（Win32 要扣边框，X11 窗口管理器
    // 也可能改动），所以首帧之前先按后端量到的尺寸校正一次，避免边缘被裁。
    let (bw, bh) = backend.size();
    if (bw - w).abs() >= 0.5 || (bh - h).abs() >= 0.5 {
        app.dispatch(Event::Resize(bw, bh));
    }

    let mut dirty = true;
    loop {
        for ev in backend.pump() {
            if let Event::Close = ev {
                return Ok(());
            }
            if app.dispatch(ev) {
                dirty = true;
            }
        }
        if dirty {
            let c = app.render();
            backend.present(c);
            dirty = false;
        } else {
            std::thread::sleep(Duration::from_millis(6));
        }
    }
}
