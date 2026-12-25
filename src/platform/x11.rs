// SPDX-License-Identifier: MIT OR Apache-2.0
// SPDX-FileCopyrightText: 2026 The Gesso Authors
//! X11 后端：`dlopen("libX11.so.6")` + `XCreateSimpleWindow` + `XPutImage`。
//!
//! 不链接、不依赖 `x11` crate，只要能 `dlopen` 到 libX11 就能开窗。

#![allow(non_snake_case)]

use std::ffi::{CStr, CString};
use std::os::raw::{c_char, c_int, c_uint, c_ulong, c_void};

use super::Backend;
use crate::app::Event;
use crate::canvas::Canvas;

extern "C" {
    fn dlopen(filename: *const c_char, flag: c_int) -> *mut c_void;
    fn dlsym(handle: *mut c_void, symbol: *const c_char) -> *mut c_void;
    fn dlerror() -> *mut c_char;
    fn malloc(n: usize) -> *mut c_void;
    fn free(p: *mut c_void);
}

const RTLD_NOW: c_int = 2;

type Display = *mut c_void;
type Window = c_ulong;
type Visual = *mut c_void;
type Gc = *mut c_void;
type XImage = *mut c_void;

macro_rules! sym {
    ($lib:expr, $name:literal, $ty:ty) => {{
        let cname = concat!($name, "\0");
        let p = dlsym($lib, cname.as_ptr() as *const c_char);
        if p.is_null() {
            return None;
        }
        std::mem::transmute::<*mut c_void, $ty>(p)
    }};
}

struct Funcs {
    XOpenDisplay: unsafe extern "C" fn(*const c_char) -> Display,
    XDefaultScreen: unsafe extern "C" fn(Display) -> c_int,
    XRootWindow: unsafe extern "C" fn(Display, c_int) -> Window,
    XDefaultVisual: unsafe extern "C" fn(Display, c_int) -> Visual,
    XDefaultDepth: unsafe extern "C" fn(Display, c_int) -> c_int,
    XBlackPixel: unsafe extern "C" fn(Display, c_int) -> c_ulong,
    XWhitePixel: unsafe extern "C" fn(Display, c_int) -> c_ulong,
    XCreateSimpleWindow: unsafe extern "C" fn(
        Display,
        Window,
        c_int,
        c_int,
        c_uint,
        c_uint,
        c_uint,
        c_ulong,
        c_ulong,
    ) -> Window,
    XStoreName: unsafe extern "C" fn(Display, Window, *const c_char) -> c_int,
    XSelectInput: unsafe extern "C" fn(Display, Window, c_ulong) -> c_int,
    XMapWindow: unsafe extern "C" fn(Display, Window) -> c_int,
    XFlush: unsafe extern "C" fn(Display) -> c_int,
    #[allow(dead_code)]
    XSync: unsafe extern "C" fn(Display, c_int) -> c_int,
    XPending: unsafe extern "C" fn(Display) -> c_int,
    XNextEvent: unsafe extern "C" fn(Display, *mut u8) -> c_int,
    XCreateGC: unsafe extern "C" fn(Display, Window, c_ulong, *mut c_void) -> Gc,
    XCreateImage: unsafe extern "C" fn(
        Display,
        Visual,
        c_uint,
        c_int,
        c_int,
        *mut u8,
        c_uint,
        c_uint,
        c_int,
        c_int,
    ) -> XImage,
    XDestroyImage: unsafe extern "C" fn(XImage) -> c_int,
    XPutImage:
        unsafe extern "C" fn(Display, Window, Gc, XImage, c_int, c_int, c_int, c_int, c_uint, c_uint)
            -> c_int,
    XInternAtom: unsafe extern "C" fn(Display, *const c_char, c_int) -> c_ulong,
    XChangeProperty: unsafe extern "C" fn(
        Display,
        Window,
        c_ulong,
        c_ulong,
        c_int,
        c_int,
        *const u8,
        c_int,
    ) -> c_int,
    XLookupString: unsafe extern "C" fn(
        *mut c_void,
        *mut c_char,
        c_int,
        *mut c_ulong,
        *mut c_void,
    ) -> c_int,
    XSetWMProtocols: unsafe extern "C" fn(Display, Window, *mut c_ulong, c_int) -> c_int,
    XDestroyWindow: unsafe extern "C" fn(Display, Window) -> c_int,
    XCloseDisplay: unsafe extern "C" fn(Display) -> c_int,
}

pub struct X11 {
    f: Funcs,
    dpy: Display,
    win: Window,
    gc: Gc,
    img: XImage,
    /// XImage 用的像素缓冲（BGRA），由 malloc 分配、XDestroyImage 释放
    buf: *mut u8,
    buf_len: usize,
    w: u32,
    h: u32,
    wm_delete: c_ulong,
    wm_protocols: c_ulong,
    open: bool,
}

impl X11 {
    pub fn open(width: u32, height: u32, title: &str) -> Option<X11> {
        unsafe {
            let lib = dlopen("libX11.so.6\0".as_ptr() as *const c_char, RTLD_NOW);
            if lib.is_null() {
                let lib2 = dlopen("libX11.so\0".as_ptr() as *const c_char, RTLD_NOW);
                if lib2.is_null() {
                    return None;
                }
                return X11::init(lib2, width, height, title);
            }
            X11::init(lib, width, height, title)
        }
    }

    unsafe fn init(lib: *mut c_void, width: u32, height: u32, title: &str) -> Option<X11> {
        let f = Funcs {
            XOpenDisplay: sym!(lib, "XOpenDisplay", unsafe extern "C" fn(*const c_char) -> Display),
            XDefaultScreen: sym!(lib, "XDefaultScreen", unsafe extern "C" fn(Display) -> c_int),
            XRootWindow: sym!(lib, "XRootWindow", unsafe extern "C" fn(Display, c_int) -> Window),
            XDefaultVisual: sym!(lib, "XDefaultVisual", unsafe extern "C" fn(Display, c_int) -> Visual),
            XDefaultDepth: sym!(lib, "XDefaultDepth", unsafe extern "C" fn(Display, c_int) -> c_int),
            XBlackPixel: sym!(lib, "XBlackPixel", unsafe extern "C" fn(Display, c_int) -> c_ulong),
            XWhitePixel: sym!(lib, "XWhitePixel", unsafe extern "C" fn(Display, c_int) -> c_ulong),
            XCreateSimpleWindow: sym!(lib, "XCreateSimpleWindow", unsafe extern "C" fn(
                Display, Window, c_int, c_int, c_uint, c_uint, c_uint, c_ulong, c_ulong
            ) -> Window),
            XStoreName: sym!(lib, "XStoreName", unsafe extern "C" fn(Display, Window, *const c_char) -> c_int),
            XSelectInput: sym!(lib, "XSelectInput", unsafe extern "C" fn(Display, Window, c_ulong) -> c_int),
            XMapWindow: sym!(lib, "XMapWindow", unsafe extern "C" fn(Display, Window) -> c_int),
            XFlush: sym!(lib, "XFlush", unsafe extern "C" fn(Display) -> c_int),
            XSync: sym!(lib, "XSync", unsafe extern "C" fn(Display, c_int) -> c_int),
            XPending: sym!(lib, "XPending", unsafe extern "C" fn(Display) -> c_int),
            XNextEvent: sym!(lib, "XNextEvent", unsafe extern "C" fn(Display, *mut u8) -> c_int),
            XCreateGC: sym!(lib, "XCreateGC", unsafe extern "C" fn(Display, Window, c_ulong, *mut c_void) -> Gc),
            XCreateImage: sym!(lib, "XCreateImage", unsafe extern "C" fn(
                Display, Visual, c_uint, c_int, c_int, *mut u8, c_uint, c_uint, c_int, c_int
            ) -> XImage),
            XDestroyImage: sym!(lib, "XDestroyImage", unsafe extern "C" fn(XImage) -> c_int),
            XPutImage: sym!(lib, "XPutImage", unsafe extern "C" fn(
                Display, Window, Gc, XImage, c_int, c_int, c_int, c_int, c_uint, c_uint
            ) -> c_int),
            XInternAtom: sym!(lib, "XInternAtom", unsafe extern "C" fn(Display, *const c_char, c_int) -> c_ulong),
            XChangeProperty: sym!(lib, "XChangeProperty", unsafe extern "C" fn(
                Display, Window, c_ulong, c_ulong, c_int, c_int, *const u8, c_int
            ) -> c_int),
            XLookupString: sym!(lib, "XLookupString", unsafe extern "C" fn(
                *mut c_void, *mut c_char, c_int, *mut c_ulong, *mut c_void
            ) -> c_int),
            XSetWMProtocols: sym!(lib, "XSetWMProtocols", unsafe extern "C" fn(Display, Window, *mut c_ulong, c_int) -> c_int),
            XDestroyWindow: sym!(lib, "XDestroyWindow", unsafe extern "C" fn(Display, Window) -> c_int),
            XCloseDisplay: sym!(lib, "XCloseDisplay", unsafe extern "C" fn(Display) -> c_int),
        };

        let dpy = (f.XOpenDisplay)(std::ptr::null());
        if dpy.is_null() {
            return None;
        }
        let screen = (f.XDefaultScreen)(dpy);
        let root = (f.XRootWindow)(dpy, screen);
        // 屏幕居中
        let win = (f.XCreateSimpleWindow)(
            dpy,
            root,
            60,
            48,
            width,
            height,
            0,
            (f.XBlackPixel)(dpy, screen),
            (f.XWhitePixel)(dpy, screen),
        );
        if win == 0 {
            (f.XCloseDisplay)(dpy);
            return None;
        }
        // XStoreName 是 legacy STRING（Latin-1），中文标题会被读成乱码；
        // 现代 WM 认 _NET_WM_NAME + UTF8_STRING，两个都设。
        if let Ok(cs) = CString::new(title) {
            (f.XStoreName)(dpy, win, cs.as_ptr());
        }
        let net_wm_name = (f.XInternAtom)(dpy, b"_NET_WM_NAME\0".as_ptr() as *const c_char, 0);
        let utf8_string = (f.XInternAtom)(dpy, b"UTF8_STRING\0".as_ptr() as *const c_char, 0);
        if net_wm_name != 0 && utf8_string != 0 {
            let bytes = title.as_bytes();
            // format 8 / PropModeReplace(0)
            (f.XChangeProperty)(
                dpy,
                win,
                net_wm_name,
                utf8_string,
                8,
                0,
                bytes.as_ptr(),
                bytes.len() as c_int,
            );
        }
        // KeyPress 1 | ButtonPress 4 | ButtonRelease 8 | PointerMotion 64 | LeaveWindow 2048 | Exposure 32768 | StructureNotify 131072
        let mask: c_ulong = 1 | 4 | 8 | 64 | 2048 | 32768 | 131072;
        (f.XSelectInput)(dpy, win, mask);
        (f.XMapWindow)(dpy, win);
        (f.XFlush)(dpy);

        let wm_protocols = (f.XInternAtom)(dpy, b"WM_PROTOCOLS\0".as_ptr() as *const c_char, 0);
        let wm_delete = (f.XInternAtom)(dpy, b"WM_DELETE_WINDOW\0".as_ptr() as *const c_char, 0);
        let mut atom = wm_delete;
        (f.XSetWMProtocols)(dpy, win, &mut atom, 1);

        let gc = (f.XCreateGC)(dpy, win, 0, std::ptr::null_mut());
        let mut me = X11 {
            f,
            dpy,
            win,
            gc,
            img: std::ptr::null_mut(),
            buf: std::ptr::null_mut(),
            buf_len: 0,
            w: width,
            h: height,
            wm_delete,
            wm_protocols,
            open: true,
        };
        me.alloc_image(width, height)?;
        Some(me)
    }

    /// XKeyEvent → [`crate::app::Key`]。只出 ASCII 与编辑/导航键；非 ASCII 交给宿主输入法。
    fn translate_key(&self, ev: &mut [u8; 256]) -> Option<crate::app::Key> {
        use crate::app::Key;
        let mut buf = [0 as c_char; 8];
        let mut keysym: c_ulong = 0;
        let n = unsafe {
            (self.f.XLookupString)(
                ev.as_mut_ptr() as *mut c_void,
                buf.as_mut_ptr(),
                buf.len() as c_int,
                &mut keysym,
                std::ptr::null_mut(),
            )
        };
        if n > 0 {
            let b = buf[0] as u8;
            if (0x20..0x7f).contains(&b) {
                return Some(Key::Char(b as char));
            }
        }
        Some(match keysym {
            0xFF08 => Key::Backspace,
            0xFF09 => Key::Tab,
            0xFF0D => Key::Enter,
            0xFF1B => Key::Escape,
            0xFFFF => Key::Delete,
            0xFF51 => Key::Left,
            0xFF52 => Key::Up,
            0xFF53 => Key::Right,
            0xFF54 => Key::Down,
            0xFF50 => Key::Home,
            0xFF57 => Key::End,
            0xFF55 => Key::PageUp,
            0xFF56 => Key::PageDown,
            _ => return None,
        })
    }

    unsafe fn alloc_image(&mut self, w: u32, h: u32) -> Option<()> {
        if !self.img.is_null() {
            (self.f.XDestroyImage)(self.img);
            self.img = std::ptr::null_mut();
            self.buf = std::ptr::null_mut();
        }
        let len = (w as usize) * (h as usize) * 4;
        let data = malloc(len) as *mut u8;
        if data.is_null() {
            return None;
        }
        std::ptr::write_bytes(data, 0, len);
        let screen = (self.f.XDefaultScreen)(self.dpy);
        let visual = (self.f.XDefaultVisual)(self.dpy, screen);
        let depth = (self.f.XDefaultDepth)(self.dpy, screen) as c_uint;
        // ZPixmap = 2
        let img = (self.f.XCreateImage)(
            self.dpy,
            visual,
            depth,
            2,
            0,
            data,
            w,
            h,
            32,
            (w * 4) as c_int,
        );
        if img.is_null() {
            free(data as *mut c_void);
            return None;
        }
        self.img = img;
        self.buf = data;
        self.buf_len = len;
        self.w = w;
        self.h = h;
        Some(())
    }
}

fn i32_at(b: &[u8], o: usize) -> i32 {
    i32::from_le_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]])
}

fn u32_at(b: &[u8], o: usize) -> u32 {
    u32::from_le_bytes([b[o], b[o + 1], b[o + 2], b[o + 3]])
}

fn u64_at(b: &[u8], o: usize) -> u64 {
    let mut a = [0u8; 8];
    a.copy_from_slice(&b[o..o + 8]);
    u64::from_le_bytes(a)
}

impl Backend for X11 {
    fn name(&self) -> &'static str {
        "x11"
    }

    fn size(&self) -> (f32, f32) {
        (self.w as f32, self.h as f32)
    }

    fn pump(&mut self) -> Vec<Event> {
        let mut out = Vec::new();
        if !self.open {
            return out;
        }
        unsafe {
            let mut ev = [0u8; 256];
            while (self.f.XPending)(self.dpy) > 0 {
                (self.f.XNextEvent)(self.dpy, ev.as_mut_ptr());
                let kind = i32_at(&ev, 0);
                match kind {
                    // ButtonPress / ButtonRelease
                    4 | 5 => {
                        if u64_at(&ev, 32) != self.win {
                            continue;
                        }
                        let x = i32_at(&ev, 64) as f32;
                        let y = i32_at(&ev, 68) as f32;
                        let button = u32_at(&ev, 84);
                        match (kind, button) {
                            (4, 1) => out.push(Event::Down(x, y)),
                            (5, 1) => out.push(Event::Up(x, y)),
                            (4, 4) => out.push(Event::Wheel(-48.0)),
                            (4, 5) => out.push(Event::Wheel(48.0)),
                            _ => {}
                        }
                    }
                    // KeyPress（KeyRelease 是 3，忽略：我们只要"按下"）
                    2 => {
                        if u64_at(&ev, 32) != self.win {
                            continue;
                        }
                        if let Some(k) = self.translate_key(&mut ev) {
                            out.push(Event::Key(k));
                        }
                    }
                    // MotionNotify
                    6 => {
                        if u64_at(&ev, 32) != self.win {
                            continue;
                        }
                        out.push(Event::Pointer(i32_at(&ev, 64) as f32, i32_at(&ev, 68) as f32));
                    }
                    // LeaveNotify
                    8 => out.push(Event::Leave),
                    // ConfigureNotify
                    22 => {
                        if u64_at(&ev, 32) == self.win {
                            let w = u32_at(&ev, 56).max(1);
                            let h = u32_at(&ev, 60).max(1);
                            if w != self.w || h != self.h {
                                self.alloc_image(w, h);
                                out.push(Event::Resize(w as f32, h as f32));
                            }
                        }
                    }
                    // ClientMessage：点窗口关闭
                    33 => {
                        let ty = u64_at(&ev, 40);
                        let data0 = u64_at(&ev, 56);
                        if ty == self.wm_protocols && data0 == self.wm_delete {
                            out.push(Event::Close);
                        }
                    }
                    _ => {}
                }
            }
        }
        out
    }

    fn present(&mut self, canvas: &Canvas) {
        if self.img.is_null() || self.buf.is_null() {
            return;
        }
        let (w, h) = (canvas.width, canvas.height);
        if w as u32 != self.w || h as u32 != self.h {
            unsafe {
                let _ = self.alloc_image(w as u32, h as u32);
            }
        }
        let src = canvas.data();
        let len = (w * h * 4).min(self.buf_len);
        unsafe {
            // RGBA → BGRA（X11 24/32 位真彩，小端）
            let dst = std::slice::from_raw_parts_mut(self.buf, len);
            for i in (0..len).step_by(4) {
                dst[i] = src[i + 2];
                dst[i + 1] = src[i + 1];
                dst[i + 2] = src[i];
                dst[i + 3] = 0xFF;
            }
            (self.f.XPutImage)(
                self.dpy,
                self.win,
                self.gc,
                self.img,
                0,
                0,
                0,
                0,
                w as c_uint,
                h as c_uint,
            );
            (self.f.XFlush)(self.dpy);
        }
    }
}

impl Drop for X11 {
    fn drop(&mut self) {
        unsafe {
            if !self.img.is_null() {
                (self.f.XDestroyImage)(self.img);
            }
            if self.win != 0 {
                (self.f.XDestroyWindow)(self.dpy, self.win);
            }
            (self.f.XCloseDisplay)(self.dpy);
        }
    }
}

/// 后端可用性检查（不开窗，只探库）
pub fn available() -> bool {
    unsafe {
        let lib = dlopen("libX11.so.6\0".as_ptr() as *const c_char, RTLD_NOW);
        if !lib.is_null() {
            return true;
        }
        let lib = dlopen("libX11.so\0".as_ptr() as *const c_char, RTLD_NOW);
        if lib.is_null() {
            let e = dlerror();
            if !e.is_null() {
                let msg = CStr::from_ptr(e).to_string_lossy().to_string();
                let _ = msg;
            }
        }
        !lib.is_null()
    }
}
