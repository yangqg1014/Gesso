// SPDX-License-Identifier: MIT OR Apache-2.0
// SPDX-FileCopyrightText: 2026 The Gesso Authors
//! 窗口后端：把 `Canvas::data()` 推到真实窗口，把窗口事件翻译成 [`Event`]。
//!
//! 两个后端都是**运行时 dlopen**，不引入任何 crate，也不在编译期链接
//! `libX11` / `user32`：拿不到库就返回 `None`，调用方可以退回离屏出图。

pub mod win32;
pub mod x11;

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

/// 打开一个真实窗口：优先 X11，其次 Win32
pub fn open(width: u32, height: u32, title: &str) -> Option<Box<dyn Backend>> {
    #[cfg(target_os = "linux")]
    {
        if let Some(b) = x11::X11::open(width, height, title) {
            return Some(Box::new(b));
        }
    }
    if let Some(b) = win32::Win32::open(width, height, title) {
        return Some(Box::new(b));
    }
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
