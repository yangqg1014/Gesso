// SPDX-License-Identifier: MIT OR Apache-2.0
// SPDX-FileCopyrightText: 2026 The Gesso Authors
//! Win32 后端：`LoadLibraryA("user32.dll")` + 预置类 `STATIC` + 子类化窗口过程。
//!
//! 用系统预置的窗口类，省掉 `WNDCLASSW` 注册；每帧把画布直接 `StretchDIBits`
//! 到窗口 DC。系统预置类的原始过程对非客户区一律返回「穿透」，会让标题栏拖不动、
//! 边框拉不动、首次点击被吃掉，所以创建后用 `SetWindowLongPtrW(GWLP_WNDPROC)`
//! 挂一个自己的过程：非客户区消息（`0x0081–0x0088` / `0x00A0–0x00A9`，含
//! `WM_NCHITTEST`）和其余未识别消息都交回 `DefWindowProcW` 按窗口样式处理，
//! 客户区消息再从消息队列里翻译成 [`Event`]。
//!
//! 导出符号仍然在运行时用 `GetProcAddress` 取，不静态链接 `user32` / `gdi32`
//! （`LoadLibraryA` / `GetProcAddress` 本身来自 `kernel32`，由 `std` 保证可用）。

#![allow(non_snake_case)]

use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, AtomicIsize, Ordering};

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

/// `GWLP_WNDPROC`：`SetWindowLongPtrW` 的索引，用来替换窗口过程
const GWLP_WNDPROC: i32 = -4;
/// `MA_ACTIVATE`：`WM_MOUSEACTIVATE` 的返回值，点了就激活窗口
const MA_ACTIVATE: isize = 3;

/// 子类化窗口过程要用的几个函数指针，进程级保存（框架只开一个窗口）
static ORIG_PROC: AtomicIsize = AtomicIsize::new(0);
static CALL_PROC: AtomicIsize = AtomicIsize::new(0);
static DEF_PROC: AtomicIsize = AtomicIsize::new(0);
static VALIDATE_RECT: AtomicIsize = AtomicIsize::new(0);
/// 窗口过程告诉主循环：系统要重画 / 用户点了关闭
static PAINT_PENDING: AtomicBool = AtomicBool::new(false);
static CLOSE_PENDING: AtomicBool = AtomicBool::new(false);

fn load_fn<T>(slot: &AtomicIsize) -> Option<T> {
    let p = slot.load(Ordering::Relaxed);
    if p == 0 {
        return None;
    }
    Some(unsafe { std::mem::transmute_copy::<isize, T>(&p) })
}

/// 子类化后的窗口过程。
///
/// 只做三件事：非客户区消息交回 `DefWindowProcW`（标题栏能拖、边框能拉、
/// 点击不穿透）、把 `WM_PAINT` / `WM_CLOSE` 记成标志位留给主循环、剩下原样
/// 转发给原来的过程。真正的界面绘制发生在 [`Win32::present`]。
unsafe extern "system" fn wnd_proc(hwnd: Hwnd, msg: u32, wp: usize, lp: isize) -> isize {
    match msg {
        // WM_PAINT：先确认脏区，再让主循环补一帧（不确认就会不停重投，pump 不返回）
        0x000F => {
            if let Some(validate) =
                load_fn::<unsafe extern "system" fn(Hwnd, *const c_void) -> i32>(&VALIDATE_RECT)
            {
                validate(hwnd, std::ptr::null());
            }
            PAINT_PENDING.store(true, Ordering::Relaxed);
            0
        }
        // WM_ERASEBKGND：背景由画布自己铺，交给系统只会闪
        0x0014 => 1,
        // WM_MOUSEACTIVATE：不激活就直接点，首击被"激活"吃掉
        0x0021 => MA_ACTIVATE,
        // WM_CLOSE：不立刻销毁，交给主循环决定（否则窗口先没了还能继续画）
        0x0010 => {
            CLOSE_PENDING.store(true, Ordering::Relaxed);
            0
        }
        // 非客户区（WM_NCCREATE…WM_NCACTIVATE、WM_NCMOUSE…WM_NCXBUTTON）：
        // 必须问系统，它才知道哪儿是标题栏、哪儿是边框
        0x0081..=0x0088 | 0x00A0..=0x00A9 => {
            if let Some(def) =
                load_fn::<unsafe extern "system" fn(Hwnd, u32, usize, isize) -> isize>(&DEF_PROC)
            {
                def(hwnd, msg, wp, lp)
            } else {
                0
            }
        }
        _ => {
            if let (Some(call), Some(orig)) = (
                load_fn::<unsafe extern "system" fn(
                    *mut c_void,
                    Hwnd,
                    u32,
                    usize,
                    isize,
                ) -> isize>(&CALL_PROC),
                load_fn::<*mut c_void>(&ORIG_PROC),
            ) {
                call(orig, hwnd, msg, wp, lp)
            } else {
                0
            }
        }
    }
}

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
    DispatchMessageW: unsafe extern "system" fn(*const u8) -> isize,
    DefWindowProcW: unsafe extern "system" fn(Hwnd, u32, usize, isize) -> isize,
    CallWindowProcW:
        unsafe extern "system" fn(*mut c_void, Hwnd, u32, usize, isize) -> isize,
    /// 32 位系统上叫 `SetWindowLongW`，两边取到哪个就用哪个
    SetWindowLongPtrW: Option<unsafe extern "system" fn(Hwnd, i32, *mut c_void) -> *mut c_void>,
    SetCapture: unsafe extern "system" fn(Hwnd) -> Hwnd,
    ReleaseCapture: unsafe extern "system" fn() -> i32,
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
                DispatchMessageW: sym!(user, "DispatchMessageW", unsafe extern "system" fn(
                    *const u8
                ) -> isize),
                DefWindowProcW: sym!(user, "DefWindowProcW", unsafe extern "system" fn(
                    Hwnd, u32, usize, isize
                ) -> isize),
                CallWindowProcW: sym!(user, "CallWindowProcW", unsafe extern "system" fn(
                    *mut c_void, Hwnd, u32, usize, isize
                ) -> isize),
                // 64 位用 SetWindowLongPtrW，32 位只有 SetWindowLongW；取不到就算了，
                // 没子类化只是回到旧行为，不至于开不了窗
                SetWindowLongPtrW: {
                    let p = lib_sym(user, "SetWindowLongPtrW");
                    let p = if p.is_null() { lib_sym(user, "SetWindowLongW") } else { p };
                    if p.is_null() {
                        None
                    } else {
                        Some(std::mem::transmute::<
                            *mut c_void,
                            unsafe extern "system" fn(Hwnd, i32, *mut c_void) -> *mut c_void,
                        >(p))
                    }
                },
                SetCapture: sym!(user, "SetCapture", unsafe extern "system" fn(Hwnd) -> Hwnd),
                ReleaseCapture: sym!(user, "ReleaseCapture", unsafe extern "system" fn() -> i32),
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
            // 窗口过程在进程级，先把要用的三个函数指针挂上
            CALL_PROC.store(u.CallWindowProcW as usize as isize, Ordering::Relaxed);
            DEF_PROC.store(u.DefWindowProcW as usize as isize, Ordering::Relaxed);
            VALIDATE_RECT.store(u.ValidateRect as usize as isize, Ordering::Relaxed);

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
            // 子类化：系统预置类的原始过程把非客户区当透明，标题栏拖不动、边框
            // 拉不动、首击被吃掉；换成自己的过程（见 wnd_proc）再显示窗口。
            if let Some(set_long) = u.SetWindowLongPtrW {
                let orig = set_long(hwnd, GWLP_WNDPROC, wnd_proc as *mut c_void);
                ORIG_PROC.store(orig as isize, Ordering::Relaxed);
            }
            PAINT_PENDING.store(false, Ordering::Relaxed);
            CLOSE_PENDING.store(false, Ordering::Relaxed);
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
            // PM_REMOVE = 1；`PeekMessageW` 出错时返回 -1，所以判断 `> 0`
            while (self.u.PeekMessageW)(msg.as_mut_ptr(), std::ptr::null_mut(), 0, 0, 1) > 0 {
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
                        // 抓住鼠标：按住拖到窗口外也不丢 Up（拖选、拖滑块要用）
                        (self.u.SetCapture)(self.hwnd);
                        out.push(Event::Down(x, y));
                    }
                    0x0202 => {
                        let (x, y) = lparam_xy(lparam);
                        (self.u.ReleaseCapture)();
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
                    // WM_PAINT / WM_ERASEBKGND / 非客户区消息由窗口过程自己处理，
                    // 这里已经翻译成事件了，不再重复推
                    _ => {}
                }
                // 除了 WM_CLOSE，其余消息都继续往下发：不派发的话窗口过程永远
                // 收不到 WM_PAINT（窗口不会真正激活、键盘焦点也拿不到）
                if kind != 0x0010 {
                    (self.u.DispatchMessageW)(msg.as_ptr());
                }
            }
            // 窗口过程攒下的两个标志位：要重画 / 用户点了关闭
            if PAINT_PENDING.swap(false, Ordering::Relaxed) {
                out.push(Event::Repaint);
            }
            if CLOSE_PENDING.swap(false, Ordering::Relaxed) {
                out.push(Event::Close);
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
