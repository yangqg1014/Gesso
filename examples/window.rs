// SPDX-License-Identifier: MIT OR Apache-2.0
// SPDX-FileCopyrightText: 2026 The Gesso Authors
//! 可交互窗口 demo：虚拟滚动表格 + 真实事件循环。
//!
//! ```bash
//! cargo run --release --example window             # 开一个真窗口（需要 X11 / Win32）
//! cargo run --release --example window -- --shot out.png               # 离屏出图（默认状态）
//! cargo run --release --example window -- --shot out.png --wheel 3000  # 回放滚轮
//! cargo run --release --example window -- --shot out.png --hover 140,520  # 回放悬浮
//! ```

use gesso::app::{App, Event, Key, State};
use gesso::color::Color;
use gesso::icons;
use gesso::prelude::*;
use gesso::theme::Tone;

const TOTAL: usize = 100_000;
const ROW_H: f32 = 44.0;
/// 窗口标题：自检要用它把 HWND 找回来
const TITLE: &str = "Gesso · 任务队列";

const NAMES: [(&str, &str, &str); 12] = [
    ("陈默", "CM", "设计系统"),
    ("林知遥", "LZ", "增长实验"),
    ("周砚", "ZY", "支付网关"),
    ("苏昀", "SY", "推荐算法"),
    ("何野", "HY", "风控引擎"),
    ("程一鸣", "CY", "客户端基建"),
    ("许青禾", "XQ", "数据看板"),
    ("高远", "GY", "搜索排序"),
    ("罗清", "LQ", "消息中台"),
    ("沈亦", "SY", "账号体系"),
    ("白露", "BL", "内容审核"),
    ("顾临", "GL", "结算清分"),
];

const PROJECTS: [&str; 8] = [
    "Atlas 设计语言重构",
    "新客转化漏斗 v3",
    "跨端支付链路治理",
    "召回模型蒸馏",
    "实时风控规则引擎",
    "冷启动性能专项",
    "指标口径统一",
    "搜索语义改写",
];

fn hash(i: usize, salt: u32) -> u32 {
    let mut x = (i as u32).wrapping_add(salt).wrapping_mul(2654435761);
    x ^= x >> 15;
    x = x.wrapping_mul(2246822519);
    x ^= x >> 13;
    x
}

fn money(v: u32) -> String {
    let s = v.to_string();
    let mut out = String::new();
    for (i, ch) in s.chars().rev().enumerate() {
        if i > 0 && i % 3 == 0 {
            out.push(',');
        }
        out.push(ch);
    }
    out.chars().rev().collect()
}

fn row_cells(i: usize, accent: Color, accent2: Color) -> Vec<Cell> {
    let (name, initials, role) = NAMES[(hash(i, 7) % NAMES.len() as u32) as usize];
    let project = PROJECTS[(hash(i, 13) % PROJECTS.len() as u32) as usize];
    let p = (hash(i, 23) % 100) as f32 / 100.0;
    let done = hash(i, 31) % 100 < 34;
    let late = !done && hash(i, 37) % 100 < 12;
    let (status, tone) = if done {
        ("已完成", Tone::Success)
    } else if late {
        ("已延期", Tone::Danger)
    } else if p > 0.6 {
        ("进行中", Tone::Accent)
    } else {
        ("待开始", Tone::Neutral)
    };
    let cost = 4_000 + hash(i, 41) % 96_000;
    let c1 = if hash(i, 43) % 2 == 0 { accent } else { accent2 };
    vec![
        Cell::mono(format!("#{:05}", i + 1)),
        Cell::person(initials, name, role, accent, c1),
        Cell::text(project),
        Cell::progress(p, if late { Tone::Danger } else { Tone::Accent }),
        Cell::badge(status, tone),
        Cell::strong(format!("¥{}", money(cost))),
    ]
}

/// 输入框里的文本。框架不持有文本状态，这里用最简单的进程内共享变量演示。
static QUERY: std::sync::Mutex<String> = std::sync::Mutex::new(String::new());
/// 点击计数 + 最后一次点击的 key：用来肉眼验证「连点同一个控件也算一次」
static CLICKS: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
static LAST_CLICK: std::sync::Mutex<Option<String>> = std::sync::Mutex::new(None);

fn query() -> String {
    QUERY.lock().map(|s| s.clone()).unwrap_or_default()
}

fn view(ui: &Ui, st: &State) -> Element {
    let t = ui.theme;
    if std::env::var("GESSO_DEBUG").is_ok() {
        eprintln!("[view] hover={:?} ptr={:?} wheel={}", st.hover, (st.pointer.x, st.pointer.y), st.wheel);
    }
    let active_nav = st
        .focus
        .as_deref()
        .and_then(|k| k.strip_prefix("nav."))
        .and_then(|s| s.parse::<usize>().ok())
        .unwrap_or(1);
    let selected = st
        .focus
        .as_deref()
        .and_then(|k| k.strip_prefix("vrow."))
        .and_then(|s| s.parse::<usize>().ok());

    // 视口高度：窗口高 - 页头 - 卡片头 - 表头 - 状态栏
    let raw_vh = (st.height - 24.0 * 2.0 - 74.0 - 56.0 - 40.0 - 38.0).max(160.0);
    // 取整到整行（行高 + 1px 分隔线），避免半行贴着卡片边缘
    let rows_fit = ((raw_vh + 1.0) / (ROW_H + 1.0)).floor().max(3.0);
    let vh = rows_fit * (ROW_H + 1.0);
    let visible = rows_fit as usize;
    let max_start = TOTAL.saturating_sub(visible);
    let q = query();
    let start = match q.trim().parse::<usize>() {
        Ok(n) => n.saturating_sub(1).min(max_start),   // 输入数字 = 跳到那一行
        Err(_) => ((st.wheel / ROW_H).max(0.0) as usize).min(max_start),
    };

    let (accent, accent2) = (t.accent, t.accent_2);

    // ---------------- 侧边栏 ----------------
    let nav_items: [(&'static gesso::icons::Icon, &'static str); 6] = [
        (&icons::HOME, "概览"),
        (&icons::GRID, "任务队列"),
        (&icons::USERS, "成员"),
        (&icons::CHART, "指标"),
        (&icons::FOLDER, "归档"),
        (&icons::TUNE, "设置"),
    ];
    let mut nav = Element::col().gap(2.0);
    nav = nav.child(
        Element::row()
            .h(52.0)
            .pad_xy(10.0, 0.0)
            .gap(10.0)
            .align(Align::Center)
            .child(
                Element::stack()
                    .size(30.0, 30.0)
                    .radius(9.0)
                    .fill(accent)
                    .center()
                    .child(Element::text(
                        "G",
                        TextStyle::new(15.0, Weight::Bold, Color::WHITE).line_height(19.0),
                    )),
            )
            .child(Element::text(
                "Gesso",
                TextStyle::new(15.5, Weight::Semibold, t.text).line_height(20.0),
            ))
            .child(ui.spacer())
            .child(ui.keycap("Ctrl K")),
    );
    nav = nav.child(Element::row().h(8.0));
    for (i, (icon, label)) in nav_items.iter().enumerate() {
        let icon: &'static gesso::icons::Icon = icon;
        let badge = if i == 1 { Some(3) } else { None };
        nav = nav.child(ui.nav_item(&format!("nav.{i}"), icon, label, i == active_nav, badge));
    }
    nav = nav.child(ui.spacer());
    nav = nav.child(ui.divider());
    nav = nav.child(Element::row().h(8.0));
    nav = nav.child(ui.list_row(
        "nav.me",
        &icons::USER,
        "沈知白",
        "产品设计 · 在线",
        ui.badge("Pro", Tone::Accent),
    ));

    let sidebar = Element::col()
        .w(228.0)
        .h(st.height)
        .pad(14.0)
        .gap(0.0)
        .fill(t.surface)
        .child(nav);

    // ---------------- 页头 ----------------
    let header = Element::row()
        .h(74.0)
        .align(Align::Center)
        .gap(12.0)
        .child(
            Element::col()
                .gap(4.0)
                .child(Element::text(
                    "任务队列",
                    TextStyle::new(24.0, Weight::Bold, t.text).line_height(30.0).tracking(-0.4),
                ))
                .child(ui.caption(&format!(
                    "10 万行数据 · 这一帧只构造了 {} 行",
                    visible + 1
                ))),
        )
        .child(ui.spacer())
        .child(ui.chip("only_mine", "只看我的", false))
        .child(ui.chip("done", "含已完成", true))
        .child(ui.button("refresh", "刷新", Variant::Ghost))
        .child(ui.button("export", "导出", Variant::Primary));

    // ---------------- 表格卡片 ----------------
    let card_head = Element::row()
        .h(56.0)
        .pad_xy(16.0, 0.0)
        .align(Align::Center)
        .gap(10.0)
        .child(ui.strong("全部任务"))
        .child(ui.badge(&format!("{} 行", TOTAL), Tone::Neutral))
        .child(ui.spacer())
        .child(ui.text_field(
            "q",
            "输入数字跳行 / 打个字试试",
            if q.is_empty() { None } else { Some(&q) },
            Some(&icons::SEARCH),
        ))
        .child(ui.icon_button("filter", &icons::FILTER, Variant::Ghost, 34.0));

    let click_hud = format!(
        "点击 {} 次 · 最后 {}",
        CLICKS.load(std::sync::atomic::Ordering::Relaxed),
        LAST_CLICK
            .lock()
            .ok()
            .and_then(|k| k.clone())
            .unwrap_or_else(|| "—".into())
    );
    let status = match selected {
        Some(i) => format!(
            "第 {} 行被选中 · 帧 {} · 悬浮 {} · {}",
            i + 1,
            st.frames,
            st.hover.clone().unwrap_or_else(|| "—".into()),
            click_hud
        ),
        None => format!(
            "帧 {} · 悬浮 {} · 滚轮 {:.0}px · {} · 可见行 {}-{}",
            st.frames,
            st.hover.clone().unwrap_or_else(|| "—".into()),
            st.wheel,
            click_hud,
            start + 1,
            (start + visible).min(TOTAL)
        ),
    };

    let table = ui
        .table()
        .col("编号", ColumnWidth::Fixed(82.0))
        .col("成员", ColumnWidth::Flex(1.5))
        .col("项目", ColumnWidth::Flex(1.8))
        .col("进度", ColumnWidth::Fixed(148.0))
        .col("状态", ColumnWidth::Fixed(96.0))
        .col_right("金额", ColumnWidth::Fixed(104.0))
        .row_height(ROW_H)
        .header_height(38.0)
        .zebra(true)
        .pad_x(16.0)
        .hover_keys("vrow.")
        .selected(selected)
        .viewport(vh)
        .virtual_rows(TOTAL, start, move |i| row_cells(i, accent, accent2))
        .build();

    let card = ui
        .card()
        .pad(0.0)
        .gap(0.0)
        .child(card_head)
        .child(ui.divider())
        .child(table)
        .child(ui.divider())
        .child(
            Element::row()
                .h(38.0)
                .pad_xy(16.0, 0.0)
                .align(Align::Center)
                .gap(8.0)
                .child(ui.caption(&status))
                .child(ui.spacer())
                .child(ui.caption(&format!("第 {} / {} 页", start / visible.max(1) + 1, TOTAL / visible.max(1)))),
        );

    let main = Element::col().grow(1.0).pad(24.0).gap(0.0).child(header).child(card);

    Element::row()
        .size(st.width, st.height)
        .gap(0.0)
        .fill(t.bg)
        .child(sidebar)
        .child(main)
}

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let mut shot: Option<String> = None;
    let mut wheel = 0.0f32;
    let mut hover: Option<(f32, f32)> = None;
    let mut scale = 1.0f32;
    let mut dark = false;
    let mut w = 1180.0f32;
    let mut h = 780.0f32;
    let mut selftest = false;
    let mut i = 0;
    while i < args.len() {
        match args[i].as_str() {
            "--shot" => {
                shot = Some(args[i + 1].clone());
                i += 2;
            }
            "--wheel" => {
                wheel = args[i + 1].parse().unwrap_or(0.0);
                i += 2;
            }
            "--hover" => {
                let p: Vec<f32> = args[i + 1].split(',').filter_map(|s| s.parse().ok()).collect();
                if p.len() == 2 {
                    hover = Some((p[0], p[1]));
                }
                i += 2;
            }
            "--scale" => {
                scale = args[i + 1].parse().unwrap_or(1.0);
                i += 2;
            }
            "--size" => {
                let p: Vec<f32> = args[i + 1].split('x').filter_map(|s| s.parse().ok()).collect();
                if p.len() == 2 {
                    w = p[0];
                    h = p[1];
                }
                i += 2;
            }
            "--dark" => {
                dark = true;
                i += 1;
            }
            "--selftest" => {
                selftest = true;
                i += 1;
            }
            _ => i += 1,
        }
    }

    let theme = if dark { Theme::dark() } else { Theme::light() };
    let fonts = Fonts::load_system();
    let mut app = App::new(w, h, scale, theme, fonts, view);
    // 点击回调：计数 + 记下最后点的 key，HUD 里显示，用来验证「点一次算一次」
    app.on_click(|key| {
        CLICKS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        if let Ok(mut last) = LAST_CLICK.lock() {
            *last = Some(key.to_string());
        }
    });
    app.on_key(|k| {
        let mut q = match QUERY.lock() {
            Ok(q) => q,
            Err(_) => return,
        };
        match k {
            // 非控制字符都收：中文/emoji 也能进（WM_CHAR 已经做过解码）
            Key::Char(c) if !c.is_control() => q.push(c),
            Key::Backspace => {
                q.pop();
            }
            Key::Escape => q.clear(),
            _ => {}
        }
    });

    // --selftest：开后窗，用**真实鼠标**（SetCursorPos + SendInput，跟人手一样）
    // 点一下控件、拖标题栏、拉右下角边框，逐项打印 PASS/FAIL，退出码即结论。
    // 框架升级后跑一次就知道"窗口还能不能动"，不用再靠肉眼。
    if selftest {
        let code = selfcheck::run(&mut app);
        std::process::exit(code);
    }

    match shot {
        Some(path) => {
            // 离屏回放：先滚轮，再悬浮，最后出一张高清图
            app.render();
            if wheel != 0.0 {
                app.dispatch(Event::Wheel(wheel));
            }
            if let Some((x, y)) = hover {
                app.dispatch(Event::Pointer(x, y));
            }
            let c = app.render();
            c.save_png(&path).unwrap();
            println!(
                "{} · {} 帧 · {:?}",
                path,
                app.state.frames,
                app.state.hover.clone().unwrap_or_else(|| "无悬浮".into())
            );
        }
        None => {
            if let Err(e) = gesso::platform::run(&mut app, TITLE) {
                eprintln!("开窗失败：{e}（可以加 --shot out.png 走离屏渲染）");
                std::process::exit(1);
            }
        }
    }
}

// ============================================================================
// --selftest：Windows 真机交互自检
// ============================================================================

#[cfg(not(target_os = "windows"))]
mod selfcheck {
    use super::*;

    /// 自检只验证 Win32 后端的窗口交互（X11 没有等价的"系统窗口边框"流程）
    pub fn run(_app: &mut App) -> i32 {
        println!("[selftest] 跳过：这一段只验证 Win32 后端的标题栏 / 边框 / 点击，请在 Windows 上跑");
        0
    }
}

#[cfg(target_os = "windows")]
mod selfcheck {
    use super::{App, Event, TITLE, CLICKS};
    use gesso::platform::{self, Backend};
    use std::ffi::c_void;
    use std::sync::atomic::Ordering;
    use std::time::{Duration, Instant};

    // 这一段是**测试脚手架**，可以直接静态链接 user32（框架本体仍然运行时取符号）。
    #[link(name = "user32")]
    extern "system" {
        fn EnumWindows(cb: unsafe extern "system" fn(*mut c_void, isize) -> i32, lp: isize) -> i32;
        fn GetWindowTextW(h: *mut c_void, buf: *mut u16, n: i32) -> i32;
        fn GetWindowRect(h: *mut c_void, r: *mut i32) -> i32;
        fn ClientToScreen(h: *mut c_void, p: *mut i32) -> i32;
        fn SetCursorPos(x: i32, y: i32) -> i32;
        fn SendInput(n: u32, inputs: *mut Input, size: i32) -> u32;
        fn SetForegroundWindow(h: *mut c_void) -> i32;
        fn GetForegroundWindow() -> *mut c_void;
        fn GetWindowThreadProcessId(h: *mut c_void, pid: *mut u32) -> u32;
        fn AttachThreadInput(a: u32, b: u32, attach: i32) -> i32;
        fn BringWindowToTop(h: *mut c_void) -> i32;
        fn OpenInputDesktop(flags: u32, inherit: i32, access: u32) -> *mut c_void;
        fn CloseDesktop(h: *mut c_void) -> i32;
    }

    extern "system" {
        fn GetCurrentThreadId() -> u32;
    }

    /// MOUSEINPUT（x64：32 字节）+ INPUT（40 字节），只用左键，够验证点与拖
    #[repr(C)]
    struct MouseInput {
        dx: i32,
        dy: i32,
        data: u32,
        flags: u32,
        time: u32,
        extra: usize,
    }

    #[repr(C)]
    struct Input {
        kind: u32,
        _pad: u32,
        mi: MouseInput,
    }

    const LEFTDOWN: u32 = 0x0002;
    const LEFTUP: u32 = 0x0004;

    fn send(flags: u32) {
        let mut input = Input {
            kind: 0,
            _pad: 0,
            mi: MouseInput { dx: 0, dy: 0, data: 0, flags, time: 0, extra: 0 },
        };
        unsafe {
            SendInput(1, &mut input, std::mem::size_of::<Input>() as i32);
        }
    }

    fn sleep(ms: u64) {
        std::thread::sleep(Duration::from_millis(ms));
    }

    struct Ctx {
        title: Vec<u16>,
        found: *mut c_void,
    }

    unsafe extern "system" fn enum_cb(h: *mut c_void, lp: isize) -> i32 {
        let ctx = &mut *(lp as *mut Ctx);
        let mut buf = [0u16; 256];
        let n = GetWindowTextW(h, buf.as_mut_ptr(), buf.len() as i32);
        if n > 0 && buf[..n as usize] == ctx.title[..ctx.title.len().saturating_sub(1)] {
            ctx.found = h;
            return 0; // 停止枚举
        }
        1
    }

    fn find(title: &str) -> *mut c_void {
        let mut ctx = Ctx { title: title.encode_utf16().chain(std::iter::once(0)).collect(), found: std::ptr::null_mut() };
        unsafe {
            EnumWindows(enum_cb, &mut ctx as *mut Ctx as isize);
        }
        ctx.found
    }

    /// `[left, top, right, bottom]`
    fn rect(h: *mut c_void) -> [i32; 4] {
        let mut r = [0i32; 4];
        unsafe {
            GetWindowRect(h, r.as_mut_ptr());
        }
        r
    }

    /// 把客户区坐标换成屏幕坐标
    fn client_to_screen(h: *mut c_void, x: i32, y: i32) -> (i32, i32) {
        let mut p = [x, y];
        unsafe {
            ClientToScreen(h, p.as_mut_ptr());
        }
        (p[0], p[1])
    }

    /// 抢前台：前台锁会挡住 `SetForegroundWindow`，先挂到当前前台线程上
    fn focus(h: *mut c_void) -> bool {
        unsafe {
            let mut pid = 0u32;
            let fg = GetWindowThreadProcessId(GetForegroundWindow(), &mut pid);
            let me = GetCurrentThreadId();
            if fg != 0 && fg != me {
                AttachThreadInput(me, fg, 1);
            }
            BringWindowToTop(h);
            SetForegroundWindow(h);
            if fg != 0 && fg != me {
                AttachThreadInput(me, fg, 0);
            }
            GetForegroundWindow() == h
        }
    }

    /// 输入桌面是否被锁屏 / 安全桌面占着（此时任何 SendInput 都到不了应用）
    fn input_locked() -> bool {
        unsafe {
            let d = OpenInputDesktop(0, 0, 0x0100); // DESKTOP_READOBJECTS
            if d.is_null() {
                true
            } else {
                CloseDesktop(d);
                false
            }
        }
    }

    fn click(x: i32, y: i32) {        unsafe {
            SetCursorPos(x, y);
        }
        sleep(120);
        send(LEFTDOWN);
        sleep(90);
        send(LEFTUP);
    }

    /// 单跳拖动：一次大位移，不和系统 modal 移动/缩放循环互相反馈
    fn drag(x: i32, y: i32, dx: i32, dy: i32) {
        unsafe {
            SetCursorPos(x, y);
        }
        sleep(150);
        send(LEFTDOWN);
        sleep(200);
        unsafe {
            SetCursorPos(x + dx, y + dy);
        }
        sleep(350);
        send(LEFTUP);
    }

    fn paint(app: &mut App, backend: &mut Box<dyn Backend>) {
        let c = app.render();
        backend.present(c);
    }

    /// 一边泵事件一边等输入脚本线程跑完。
    ///
    /// **必须开线程发输入**：标题栏 / 边框的拖动是系统在 `DispatchMessageW` 里起的
    /// modal 循环，会阻塞当前线程；同一线程既进循环又发"抬起"，直接互锁。
    fn drive(
        app: &mut App,
        backend: &mut Box<dyn Backend>,
        script: impl FnOnce() + Send + 'static,
        budget_ms: u64,
    ) -> Vec<Event> {
        let worker = std::thread::spawn(script);
        let start = Instant::now();
        let mut seen = Vec::new();
        while start.elapsed() < Duration::from_millis(budget_ms) && !worker.is_finished() {
            for ev in backend.pump() {
                seen.push(ev);
                app.dispatch(ev);
            }
            paint(app, backend);
            sleep(8);
        }
        let _ = worker.join();
        for ev in backend.pump() {
            seen.push(ev);
            app.dispatch(ev);
        }
        paint(app, backend);
        seen
    }

    fn verdict(ok: bool, detail: &str) -> bool {
        println!("{} {}", if ok { "PASS" } else { "FAIL" }, detail);
        ok
    }

    pub fn run(app: &mut App) -> i32 {
        let (w, h) = app.size();
        let mut backend = match platform::open(w as u32, h as u32, TITLE) {
            Some(b) => b,
            None => {
                println!("[selftest] 打不开窗口后端，无法自检");
                return 2;
            }
        };
        let (bw, bh) = backend.size();
        if (bw - w).abs() >= 0.5 || (bh - h).abs() >= 0.5 {
            app.dispatch(Event::Resize(bw, bh));
        }
        for _ in 0..3 {
            paint(app, &mut backend);
            sleep(80);
        }

        let hwnd = find(TITLE);
        if hwnd.is_null() {
            println!("[selftest] 找不到窗口 HWND（标题 '{TITLE}'），无法自检");
            return 2;
        }
        let fg = focus(hwnd);
        if !fg && input_locked() {
            // 锁屏 / 安全桌面占着输入：SendInput 一定到不了，这时候判 FAIL 是冤枉框架
            println!("[selftest] 跳过：桌面被锁屏（或安全桌面）占着，真实输入进不来；解锁后重跑同一条命令即可");
            return 3;
        }
        if !fg {
            println!("[selftest] 提示：窗口抢不到前台，输入可能被别的窗口截走；下面结论仅供参考");
        }

        let r0 = rect(hwnd);
        let (ox, oy) = client_to_screen(hwnd, 0, 0);
        println!(
            "[selftest] 窗口 {}×{} @ ({}, {})，客户区原点 ({}, {})",
            r0[2] - r0[0],
            r0[3] - r0[1],
            r0[0],
            r0[1],
            ox,
            oy
        );

        let mut pass = 0;
        let mut total = 0;

        // ---- 1. 点击：侧栏导航项，连点两次都要到 ----
        total += 1;
        let before = CLICKS.load(Ordering::Relaxed);
        let mut hit_key = None;
        // 侧栏 6 个导航项，取几个候选点轮着点，layout 变了也不至于完全点空
        for cy in [120, 161, 203, 245, 287, 329] {
            let (sx, sy) = client_to_screen(hwnd, 62, cy);
            drive(app, &mut backend, move || click(sx, sy), 400);
            if let Some(k) = app.take_click() {
                hit_key = Some(k);
                break;
            }
        }
        // 同一个点再点一次：验证"同控件连点"也能派发
        if hit_key.is_some() {
            for cy in [120, 161, 203, 245, 287, 329] {
                let (sx, sy) = client_to_screen(hwnd, 62, cy);
                drive(app, &mut backend, move || click(sx, sy), 400);
                if app.take_click().is_some() {
                    break;
                }
            }
        }
        let after = CLICKS.load(Ordering::Relaxed);
        let clicks_ok = hit_key.is_some() && after - before >= 2;
        pass += verdict(
            clicks_ok,
            &format!(
                "点击侧栏同一项 2 次 → 派发 {} 次（key={}）",
                after - before,
                hit_key.as_deref().unwrap_or("—")
            ),
        ) as i32;

        // ---- 2. 拖标题栏：位移要等于命令的 (+120, +60) ----
        total += 1;
        let r1 = rect(hwnd);
        let cx = r1[0] + (r1[2] - r1[0]) / 2;
        let cy = r1[1] + 16; // 标题栏中间
        drive(app, &mut backend, move || drag(cx, cy, 120, 60), 1200);
        let r2 = rect(hwnd);
        let (dx, dy) = (r2[0] - r1[0], r2[1] - r1[1]);
        pass += verdict(
            (dx - 120).abs() <= 4 && (dy - 60).abs() <= 4,
            &format!("拖标题栏 (+120,+60) → ({}, {}) → ({}, {})，实际位移 ({dx:+}, {dy:+})", r1[0], r1[1], r2[0], r2[1]),
        ) as i32;

        // ---- 3. 拉右下角边框：尺寸要变大 (+140, +70)，并收到 Event::Resize ----
        total += 1;
        let r3 = rect(hwnd);
        let (sw, sh) = (r3[2] - r3[0], r3[3] - r3[1]);
        let gx = r3[2] - 2;
        let gy = r3[3] - 2;
        let events = drive(app, &mut backend, move || drag(gx, gy, 140, 70), 1200);
        let r4 = rect(hwnd);
        let (dw, dh) = ((r4[2] - r4[0]) - sw, (r4[3] - r4[1]) - sh);
        let saw_resize = events.iter().any(|e| matches!(e, Event::Resize(..)));
        pass += verdict(
            (dw - 140).abs() <= 4 && (dh - 70).abs() <= 4 && saw_resize,
            &format!(
                "拉右下角边框 (+140,+70) → {sw}×{sh} → {}×{}，尺寸变化 ({dw:+}, {dh:+})，Event::Resize {}",
                r4[2] - r4[0],
                r4[3] - r4[1],
                if saw_resize { "有" } else { "没有" }
            ),
        ) as i32;

        println!("[selftest] 汇总 {pass}/{total} PASS");
        if pass == total {
            0
        } else {
            1
        }
    }
}
