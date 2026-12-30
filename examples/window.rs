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
            if let Err(e) = gesso::platform::run(&mut app, "Gesso · 任务队列") {
                eprintln!("开窗失败：{e}（可以加 --shot out.png 走离屏渲染）");
                std::process::exit(1);
            }
        }
    }
}
