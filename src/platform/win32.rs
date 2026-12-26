// SPDX-License-Identifier: MIT OR Apache-2.0
// SPDX-FileCopyrightText: 2026 The Gesso Authors
//! Win32 后端：`LoadLibraryA("user32.dll")` + 预置类 `STATIC` + `StretchDIBits`。
//!
//! 用系统预置的窗口类，省掉 `WNDCLASSW` 注册；每帧把画布直接 `StretchDIBits`
//! 到窗口 DC，再 `ValidateRect` 清掉脏区，不需要自己写 `WndProc`。
//! 导出符号仍然在运行时用 `GetProcAddress` 取，不静态链接 `user32` / `gdi32`
//! （`LoadLibraryA` / `GetProcAddress` 本身来自 `kernel32`，由 `std` 保证可用）。

#![allow(non_snake_case)]

use std::ffi::c_void;

use super::Backend;
use crate::app::Event;
use crate::canvas::Canvas;

extern "system" {
    fn LoadLibraryA(name: *const u8) -> *mut c_void;
    fn GetProcAddress(module: *mut c_void, name: *const u8) -> *mut c_void;
}

/// 把 `&str` 变成 NUL 结尾的窄字符串，喂给 `LoadLibraryA` / `GetProcAddress`
fn cstr(s: &str) -> Vec<u8> {
    let mut v = Vec::with_capacity(s.len() + 1);
    v.extend_from_slice(s.as_bytes());
    v.push(0);
    v
}

fn load_lib(name: &str) -> *mut c_void {
    let n = cstr(name);
    unsafe { LoadLibraryA(n.as_ptr()) }
}

fn lib_sym(module: *mut c_void, name: &str) -> *mut c_void {
    let n = cstr(name);
    unsafe { GetProcAddress(module, n.as_ptr()) }
}

type Hwnd = *mut c_void;
type Hdc = *mut c_void;
type HInstance = *mut c_void;

macro_rules! sym {
    ($lib:expr, $name:literal, $ty:ty) => {{
        let p = lib_sym($lib, $name);
        if p.is_null() {
            return None;
        }
        std::mem::transmute::<*mut c_void, $ty>(p)
    }};
}

struct User32 {
    CreateWindowExW: unsafe extern "system" fn(
        u32,
        *const u16,
        *const u16,
        u32,
        i32,
        i32,
        i32,
        i32,
        Hwnd,
        *mut c_void,
        HInstance,
        *mut c_void,
    ) -> Hwnd,
    ShowWindow: unsafe extern "system" fn(Hwnd, i32) -> i32,
    UpdateWindow: unsafe extern "system" fn(Hwnd) -> i32,
    PeekMessageW: unsafe extern "system" fn(*mut u8, Hwnd, u32, u32, u32) -> i32,
    TranslateMessage: unsafe extern "system" fn(*const u8) -> i32,
    GetDC: unsafe extern "system" fn(Hwnd) -> Hdc,
    ReleaseDC: unsafe extern "system" fn(Hwnd, Hdc) -> i32,
    GetClientRect: unsafe extern "system" fn(Hwnd, *mut i32) -> i32,
    ValidateRect: unsafe extern "system" fn(Hwnd, *const c_void) -> i32,
    SetProcessDPIAware: unsafe extern "system" fn() -> i32,
    DestroyWindow: unsafe extern "system" fn(Hwnd) -> i32,
}

struct Gdi32 {
    StretchDIBits: unsafe extern "system" fn(
        Hdc,
        i32,
        i32,
        i32,
        i32,
        i32,
        i32,
        i32,
        i32,
        *const u8,
        *const u8,
        u32,
        u32,
    ) -> i32,
}

struct Kernel32 {
    #[allow(dead_code)]
    Sleep: unsafe extern "system" fn(u32),
}

pub struct Win32 {
    u: User32,
    g: Gdi32,
    k: Kernel32,
    hwnd: Hwnd,
    w: u32,
    h: u32,
    bmi: Vec<u8>,
    bgra: Vec<u8>,
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(std::iter::once(0)).collect()
}

impl Win32 {
    pub fn open(width: u32, height: u32, title: &str) -> Option<Win32> {
        unsafe {
            let user = load_lib("user32.dll");
            let gdi = load_lib("gdi32.dll");
            let kern = load_lib("kernel32.dll");
            if user.is_null() || gdi.is_null() {
                return None;
            }
            let u = User32 {
                CreateWindowExW: sym!(user, "CreateWindowExW", unsafe extern "system" fn(
                    u32, *const u16, *const u16, u32, i32, i32, i32, i32, Hwnd, *mut c_void,
                    HInstance, *mut c_void
                ) -> Hwnd),
                ShowWindow: sym!(user, "ShowWindow", unsafe extern "system" fn(Hwnd, i32) -> i32),
                UpdateWindow: sym!(user, "UpdateWindow", unsafe extern "system" fn(Hwnd) -> i32),
                TranslateMessage: sym!(user, "TranslateMessage", unsafe extern "system" fn(*const u8) -> i32),
                PeekMessageW: sym!(user, "PeekMessageW", unsafe extern "system" fn(
                    *mut u8, Hwnd, u32, u32, u32
                ) -> i32),
                GetDC: sym!(user, "GetDC", unsafe extern "system" fn(Hwnd) -> Hdc),
                ReleaseDC: sym!(user, "ReleaseDC", unsafe extern "system" fn(Hwnd, Hdc) -> i32),
                GetClientRect: sym!(user, "GetClientRect", unsafe extern "system" fn(Hwnd, *mut i32) -> i32),
                ValidateRect: sym!(user, "ValidateRect", unsafe extern "system" fn(Hwnd, *const c_void) -> i32),
                SetProcessDPIAware: sym!(user, "SetProcessDPIAware", unsafe extern "system" fn() -> i32),
                DestroyWindow: sym!(user, "DestroyWindow", unsafe extern "system" fn(Hwnd) -> i32),
            };
            let g = Gdi32 {
                StretchDIBits: sym!(gdi, "StretchDIBits", unsafe extern "system" fn(
                    Hdc, i32, i32, i32, i32, i32, i32, i32, i32, *const u8, *const u8, u32, u32
                ) -> i32),
            };
            let k = Kernel32 {
                Sleep: sym!(kern, "Sleep", unsafe extern "system" fn(u32)),
            };

            (u.SetProcessDPIAware)();

            let class = wide("STATIC");
            let name = wide(title);
            // WS_OVERLAPPEDWINDOW 0x00CF0000 | WS_VISIBLE 0x10000000
            let style: u32 = 0x00CF0000 | 0x1000_0000;
            let hwnd = (u.CreateWindowExW)(
                0,
                class.as_ptr(),
                name.as_ptr(),
                style,
                64,
                48,
                width as i32,
                height as i32,
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
                std::ptr::null_mut(),
            );
            if hwnd.is_null() {
                return None;
            }
            (u.ShowWindow)(hwnd, 5);
            (u.UpdateWindow)(hwnd);

            let mut me = Win32 {
                u,
                g,
                k,
                hwnd,
                w: width,
                h: height,
                bmi: vec![0u8; 64],
                bgra: vec![0u8; (width as usize) * (height as usize) * 4],
            };
            // CreateWindowExW 期间的 WM_SIZE 是**同步**投递给 WndProc 的，
            // 进不了消息队列，所以这里必须自己量一次客户区，否则首帧会按
            // 创建尺寸画、被边框裁掉一截（Windows 的客户区总是比外框小）。
            me.refresh_size();
            Some(me)
        }
    }

    fn refresh_size(&mut self) {
        unsafe {
            let mut r = [0i32; 4];
            if (self.u.GetClientRect)(self.hwnd, r.as_mut_ptr()) != 0 {
                let w = (r[2] - r[0]).max(1) as u32;
                let h = (r[3] - r[1]).max(1) as u32;
                self.w = w;
                self.h = h;
            }
        }
    }
}

fn u32_at(b: &[u8], o: usize) -> u32 {
    u32::from_le_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]])
}

fn u64_at(b: &[u8], o: usize) -> u64 {
    let mut a = [0u8; 8];
    a.copy_from_slice(&b[o..o + 8]);
    u64::from_le_bytes(a)
}

/// lParam 里的鼠标坐标（低 16 位 x，高 16 位 y，各自是 i16）
fn lparam_xy(v: u64) -> (f32, f32) {
    let x = (v & 0xFFFF) as u16 as i16 as f32;
    let y = ((v >> 16) & 0xFFFF) as u16 as i16 as f32;
    (x, y)
}

impl Backend for Win32 {
    fn name(&self) -> &'static str {
        "win32"
    }

    fn size(&self) -> (f32, f32) {
        (self.w as f32, self.h as f32)
    }

    fn pump(&mut self) -> Vec<Event> {
        let mut out = Vec::new();
        // `WM_SIZE` 是 `SetWindowPos` **同步 SendMessage** 给窗口过程的，不是投递到
        // 消息队列：本后端没有自己的 `WndProc`（用系统预置的 `STATIC` 类），
        // 队列里永远等不到它。所以每轮自己量一次客户区，尺寸变了就补一个 Resize。
        let (ow, oh) = (self.w, self.h);
        self.refresh_size();
        if self.w != ow || self.h != oh {
            out.push(Event::Resize(self.w as f32, self.h as f32));
        }
        unsafe {
            let mut msg = [0u8; 96];
            // PM_REMOVE = 1
            while (self.u.PeekMessageW)(msg.as_mut_ptr(), std::ptr::null_mut(), 0, 0, 1) != 0 {
                let kind = u32_at(&msg, 8);
                let wparam = u64_at(&msg, 16);
                let lparam = u64_at(&msg, 24);
                match kind {
                    0x0200 => {
                        let (x, y) = lparam_xy(lparam);
                        out.push(Event::Pointer(x, y));
                    }
                    0x0201 => {
                        let (x, y) = lparam_xy(lparam);
                        out.push(Event::Down(x, y));
                    }
                    0x0202 => {
                        let (x, y) = lparam_xy(lparam);
                        out.push(Event::Up(x, y));
                    }
                    0x020A => {
                        // WM_MOUSEWHEEL：wParam 高 16 位是 120 的整数倍
                        let delta = ((wparam >> 16) & 0xFFFF) as u16 as i16 as f32 / 120.0;
                        out.push(Event::Wheel(delta * 48.0));
                    }
                    // WM_KEYDOWN / WM_SYSKEYDOWN：先把虚拟键翻译成特殊键；
                    // TranslateMessage 顺带生成 WM_CHAR（下面 0x0102 收）
                    0x0100 | 0x0104 => {
                        (self.u.TranslateMessage)(msg.as_ptr());
                        if let Some(k) = key_from_vk((wparam & 0xFFFF) as u32) {
                            out.push(Event::Key(k));
                        }
                    }
                    // WM_CHAR：可打印字符（已含 Shift / CapsLock）
                    0x0102 => {
                        let code = (wparam & 0xFFFF) as u32;
                        // 忽略退格/换行等控制字符，它们走 WM_KEYDOWN 的映射
                        if code >= 0x20 && code != 0x7F {
                            if let Some(c) = char::from_u32(code) {
                                out.push(Event::Key(crate::app::Key::Char(c)));
                            }
                        }
                    }
                    0x0005 => {
                        self.refresh_size();
                        out.push(Event::Resize(self.w as f32, self.h as f32));
                    }
                    0x0010 => out.push(Event::Close),
                    // WM_PAINT / WM_ERASEBKGND 由 present 负责，直接吃掉
                    _ => {}
                }
            }
        }
        out
    }

    fn present(&mut self, canvas: &Canvas) {
        let (w, h) = (canvas.width, canvas.height);
        if self.bgra.len() != w * h * 4 {
            self.bgra = vec![0u8; w * h * 4];
        }
        let src = canvas.data();
        for i in (0..w * h * 4).step_by(4) {
            self.bgra[i] = src[i + 2];
            self.bgra[i + 1] = src[i + 1];
            self.bgra[i + 2] = src[i];
            self.bgra[i + 3] = 0xFF;
        }
        // BITMAPINFOHEADER：biSize=40, biWidth, biHeight=-h（自上而下）, planes=1, bitCount=32
        self.bmi[..4].copy_from_slice(&40u32.to_le_bytes());
        self.bmi[4..8].copy_from_slice(&(w as i32).to_le_bytes());
        self.bmi[8..12].copy_from_slice(&(-(h as i32)).to_le_bytes());
        self.bmi[12..14].copy_from_slice(&1u16.to_le_bytes());
        self.bmi[14..16].copy_from_slice(&32u16.to_le_bytes());
        unsafe {
            let dc = (self.u.GetDC)(self.hwnd);
            if !dc.is_null() {
                // SRCCOPY
                (self.g.StretchDIBits)(
                    dc,
                    0,
                    0,
                    w as i32,
                    h as i32,
                    0,
                    0,
                    w as i32,
                    h as i32,
                    self.bgra.as_ptr(),
                    self.bmi.as_ptr(),
                    0,
                    0x00CC_0020,
                );
                (self.u.ReleaseDC)(self.hwnd, dc);
            }
            (self.u.ValidateRect)(self.hwnd, std::ptr::null());
            let _ = &self.k;
        }
    }
}

impl Drop for Win32 {
    fn drop(&mut self) {
        unsafe {
            (self.u.DestroyWindow)(self.hwnd);
        }
    }
}

/// Windows 虚拟键码 → [`crate::app::Key`]（只有"非字符"键；字符由 WM_CHAR 负责）。
fn key_from_vk(vk: u32) -> Option<crate::app::Key> {
    use crate::app::Key;
    Some(match vk {
        0x08 => Key::Backspace,
        0x09 => Key::Tab,
        0x0D => Key::Enter,
        0x1B => Key::Escape,
        0x2E => Key::Delete,
        0x25 => Key::Left,
        0x26 => Key::Up,
        0x27 => Key::Right,
        0x28 => Key::Down,
        0x24 => Key::Home,
        0x23 => Key::End,
        0x21 => Key::PageUp,
        0x22 => Key::PageDown,
        _ => return None,
    })
}
