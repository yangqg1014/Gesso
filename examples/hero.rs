// SPDX-License-Identifier: MIT OR Apache-2.0
// SPDX-FileCopyrightText: 2026 The Gesso Authors
//! 落地页示例：产品首页 Hero（1600×1000，深浅双版）
//! cargo run --release --example hero

use gesso::prelude::*;

const W: f32 = 1600.0;
const H: f32 = 1000.0;

fn main() {
    let fonts = Fonts::load_system();
    for (tag, theme) in [("light", Theme::light()), ("dark", Theme::dark())] {
        let scene = Scene::new().hover(&["nav-2", "hero-2"]).press(&["hero-1"]);
        let ui = Ui::new(&theme, &fonts, &scene);
        let mut root = build(&ui, &theme);

        let mut canvas = Canvas::new(W, H, 2.0);
        canvas.fill(theme.bg);
        backdrop(&mut canvas, &theme);
        render_on(&mut canvas, &theme, &fonts, &scene, &mut root);

        let path = format!("screenshots/hero-{tag}.png");
        canvas.save_png(&path).unwrap();
        println!("saved {path}");
    }
}

/// 网格 + 光雾 + 噪点
fn backdrop(canvas: &mut Canvas, theme: &Theme) {
    let grid = if theme.dark { Color::WHITE.alpha(0.035) } else { Color::hex(0x2A2F45).alpha(0.045) };
    let step = 80.0;
    let mut x = 0.0;
    while x <= W {
        canvas.line(x, 0.0, x, H, 1.0, grid);
        x += step;
    }
    let mut y = 0.0;
    while y <= H {
        canvas.line(0.0, y, W, y, 1.0, grid);
        y += step;
    }
    // 中心被光雾吃掉，形成聚焦
    let veil = if theme.dark { theme.bg } else { theme.bg };
    canvas.glow(Point::new(W * 0.66, H * 0.34), 760.0, theme.accent.alpha(if theme.dark { 0.22 } else { 0.13 }));
    canvas.glow(Point::new(W * 0.30, H * 0.52), 620.0, theme.accent_2.alpha(if theme.dark { 0.18 } else { 0.10 }));
    canvas.glow(Point::new(W * 0.5, -160.0), 700.0, veil.alpha(if theme.dark { 0.5 } else { 0.85 }));
    canvas.glow(Point::new(W * 0.5, H + 220.0), 820.0, veil.alpha(if theme.dark { 0.55 } else { 0.9 }));
    canvas.grain(Rect::new(0.0, 0.0, W, H), if theme.dark { 0.016 } else { 0.007 });
}

fn build(ui: &Ui, theme: &Theme) -> Element {
    Element::stack()
        .size(W, H)
        .child(
            Element::col()
                .size(W, H)
                .pad_xy(72.0, 0.0)
                .child(navbar(ui, theme))
                .child(hero(ui, theme))
                .child(features(ui, theme)),
        )
}

fn navbar(ui: &Ui, theme: &Theme) -> Element {
    let t = theme;
    Element::row()
        .h(96.0)
        .align(Align::Center)
        .gap(12.0)
        .child(
            Element::stack()
                .size(32.0, 32.0)
                .radius(10.0)
                .center()
                .bg(Background::new(t.brand_paint()).radius(10.0).shadow(t.accent_glow()))
                .child(Element::icon(&icons::SPARKLE, 18.0, Color::WHITE)),
        )
        .child(ui.text("Gesso", &TextStyle::new(16.0, Weight::Bold, t.text).line_height(22.0).tracking(-0.2)))
        .child(ui.badge("v0.1", Tone::Neutral))
        .child(ui.spacer())
        .child(link(ui, t, "文档", false))
        .child(link(ui, t, "组件", true))
        .child(link(ui, t, "示例", false))
        .child(link(ui, t, "更新日志", false))
        .child(Element::row().w(16.0))
        .child(ui.button_sized("nav-cta", "开始使用", Variant::Primary, ButtonSize::Sm, Some(&icons::ARROW_RIGHT)))
}

fn link(ui: &Ui, t: &Theme, label: &str, hot: bool) -> Element {
    Element::row()
        .h(34.0)
        .pad_xy(12.0, 0.0)
        .radius(9.0)
        .align(Align::Center)
        .bg(Background::new(Paint::Solid(if hot { t.surface_2.with_alpha(if t.dark { 1.0 } else { 0.9 }) } else { Color::TRANSPARENT })).radius(9.0))
        .child(ui.text(
            label,
            &TextStyle::new(13.0, Weight::Medium, if hot { t.text } else { t.text_muted }).line_height(18.0),
        ))
}

// ---------------------------------------------------------------------------
// Hero
// ---------------------------------------------------------------------------

fn hero(ui: &Ui, theme: &Theme) -> Element {
    let t = theme;
    Element::row()
        .grow(1.0)
        .gap(56.0)
        .align(Align::Center)
        .child(
            Element::col()
                .grow(1.0)
                .gap(22.0)
                .child(
                    Element::row()
                        .align(Align::Center)
                        .gap(9.0)
                        .pad_xy(12.0, 7.0)
                        .radius(t.radius_pill)
                        .bg(glass(t, t.radius_pill, 0.6))
                        .child(Element::stack().size(7.0, 7.0).radius(4.0).fill(t.success))
                        .child(ui.text("v0.1.0 已发布 · 零依赖", &TextStyle::new(12.0, Weight::Medium, t.text_soft).line_height(16.0)))
                        .child(Element::icon(&icons::CHEVRON_RIGHT, 13.0, t.text_muted))
                        .self_align(Align::Start),
                )
                .child(
                    Element::col()
                        .gap(2.0)
                        .child(ui.text(
                            "用 Rust 画出",
                            &TextStyle::new(72.0, Weight::Bold, t.text).line_height(84.0).tracking(-2.4),
                        ))
                        .child(gradient_title(
                            t,
                            "克制的界面",
                            TextStyle::new(72.0, Weight::Bold, t.text).line_height(84.0).tracking(-2.4),
                        )),
                )
                .child(
                    ui.text(
                        "Gesso 是一套纯 std 实现的 Rust UI 工具包：设计令牌、弹性布局、TrueType 排版、软件光栅器与 30+ 控件。没有 C 依赖，没有窗口系统，一行代码就能把界面渲染成 2 倍高清 PNG。",
                        &TextStyle::new(16.0, Weight::Regular, t.text_muted).line_height(28.0),
                    )
                    .max_w(600.0)
                    .wrap(),
                )
                .child(
                    Element::row()
                        .gap(12.0)
                        .align(Align::Center)
                        .child(ui.button_sized("hero-1", "阅读快速上手", Variant::Primary, ButtonSize::Lg, Some(&icons::ARROW_RIGHT)))
                        .child(ui.button_sized("hero-2", "浏览组件总览", Variant::Secondary, ButtonSize::Lg, Some(&icons::GRID))),
                )
                .child(code_chip(ui, t))
                .child(
                    Element::row()
                        .gap(28.0)
                        .align(Align::Center)
                        .child(stat(ui, t, "0", "外部依赖"))
                        .child(divider_v(t))
                        .child(stat(ui, t, "30+", "内置控件"))
                        .child(divider_v(t))
                        .child(stat(ui, t, "2×", "高清输出"))
                        .child(divider_v(t))
                        .child(stat(ui, t, "8", "级字阶令牌")),
                ),
        )
        .child(preview_mock(ui, theme))
}

fn divider_v(t: &Theme) -> Element {
    Element::stack().w(1.0).h(26.0).fill(t.border)
}

fn stat(ui: &Ui, t: &Theme, value: &str, label: &str) -> Element {
    Element::col()
        .gap(2.0)
        .child(ui.text(value, &TextStyle::new(22.0, Weight::Bold, t.text).line_height(28.0).tracking(-0.5)))
        .child(ui.text(label, &TextStyle::new(11.5, Weight::Regular, t.text_faint).line_height(16.0)))
}

fn code_chip(ui: &Ui, t: &Theme) -> Element {
    Element::row()
        .align(Align::Center)
        .gap(12.0)
        .pad_xy(14.0, 11.0)
        .radius(12.0)
        .bg(glass(t, 12.0, 0.75))
        .child(Element::icon(&icons::PLAY, 13.0, t.accent))
        .child(ui.text(
            "cargo run --release --example gallery",
            &TextStyle::new(12.5, Weight::Medium, t.text_soft).line_height(18.0),
        ))
        .child(Element::stack().w(1.0).h(16.0).fill(t.border))
        .child(Element::icon(&icons::COPY, 14.0, t.text_muted))
        .self_align(Align::Start)
}

/// 右侧悬浮的界面缩略（用真实控件拼一个迷你面板）
fn preview_mock(ui: &Ui, theme: &Theme) -> Element {
    let t = theme;
    Element::stack()
        .size(560.0, 470.0)
        .child(
            Element::col()
                .w(520.0)
                .gap(16.0)
                .pad(18.0)
                .radius(22.0)
                .bg(Background::new(Paint::Solid(t.surface))
                    .radius(22.0)
                    .shadow(t.shadow_4)
                    .border(1.0, t.border))
                .child(
                    Element::row()
                        .align(Align::Center)
                        .gap(10.0)
                        .child(
                            Element::stack()
                                .size(26.0, 26.0)
                                .radius(8.0)
                                .center()
                                .bg(Background::new(t.brand_paint()).radius(8.0))
                                .child(Element::icon(&icons::SPARKLE, 14.0, Color::WHITE)),
                        )
                        .child(ui.text("Revenue", &TextStyle::new(13.0, Weight::Semibold, t.text).line_height(18.0)))
                        .child(ui.badge("live", Tone::Success))
                        .child(ui.spacer())
                        .child(Element::icon(&icons::DOTS, 15.0, t.text_faint)),
                )
                .child(
                    Element::row()
                        .align(Align::End)
                        .gap(10.0)
                        .child(ui.text("¥1,284,920", &TextStyle::new(30.0, Weight::Bold, t.text).line_height(38.0).tracking(-0.8)))
                        .child(ui.text("+18.2%", &TextStyle::new(13.0, Weight::Semibold, t.success).line_height(22.0))),
                )
                .child(ui.area_chart(
                    &[26.0, 34.0, 30.0, 44.0, 40.0, 52.0, 47.0, 63.0, 58.0, 71.0, 66.0, 82.0],
                    152.0,
                    &["Q1", "Q2", "Q3", "Q4"],
                    Some(11),
                    "k",
                ))
                .child(ui.divider())
                .child(
                    Element::row()
                        .gap(10.0)
                        .child(mini_stat(ui, t, "订单", "8,204", Tone::Accent))
                        .child(mini_stat(ui, t, "客单价", "¥156", Tone::Success)),
                ),
        )
        .child(
            // 浮在前面的小卡片
            Element::stack()
                .size(560.0, 470.0)
                .align(Align::End)
                .justify(Justify::End)
                .child(
                    Element::row()
                        .size(212.0, 84.0)
                        .offset(20.0, 26.0)
                        .align(Align::Center)
                        .gap(12.0)
                        .pad(14.0)
                        .radius(18.0)
                        .bg(glass(t, 18.0, 0.86))
                        .child(
                            Element::stack()
                                .size(38.0, 38.0)
                                .radius(12.0)
                                .center()
                                .bg(Background::new(Paint::linear(140.0, vec![stop(0.0, t.success.alpha(0.22)), stop(1.0, t.success.alpha(0.10))])).radius(12.0))
                                .child(Element::icon(&icons::TREND, 18.0, t.success)),
                        )
                        .child(
                            Element::col()
                                .gap(1.0)
                                .child(ui.text("周同比", &TextStyle::new(11.0, Weight::Medium, t.text_faint).line_height(15.0)))
                                .child(ui.text("+32.6%", &TextStyle::new(18.0, Weight::Bold, t.text).line_height(24.0).tracking(-0.3))),
                        )
                        .child(ui.spacer())
                        .child(ui.sparkline(&[4.0, 7.0, 6.0, 10.0, 9.0, 13.0, 16.0], 34.0, Tone::Success)),
                )
        )
}

fn mini_stat(ui: &Ui, t: &Theme, label: &str, value: &str, tone: Tone) -> Element {
    let (c, _) = t.tone(tone);
    Element::col()
        .grow(1.0)
        .gap(3.0)
        .pad(10.0)
        .radius(10.0)
        .bg(Background::new(Paint::Solid(t.surface_2)).radius(10.0))
        .child(
            Element::row()
                .gap(6.0)
                .align(Align::Center)
                .child(Element::stack().size(6.0, 6.0).radius(3.0).fill(c))
                .child(ui.text(label, &TextStyle::new(10.5, Weight::Medium, t.text_muted).line_height(14.0))),
        )
        .child(ui.text(value, &TextStyle::new(15.0, Weight::Semibold, t.text).line_height(20.0)))
}

// ---------------------------------------------------------------------------
// 特性
// ---------------------------------------------------------------------------

fn features(ui: &Ui, theme: &Theme) -> Element {
    let t = theme;
    let items: [(&Icon, &str, &str, Tone); 3] = [
        (&icons::LAYERS, "声明式布局", "Row / Column / Stack，flex grow 与对齐轴，一次写清响应式结构。", Tone::Accent),
        (&icons::CHART, "自绘光栅器", "SDF 圆角、渐变、投影、模糊与面积填充，全部逐像素可控。", Tone::Info),
        (&icons::SHIELD, "零外部依赖", "字体解析、PNG 编码、deflate 压缩都在库内，只依赖 std。", Tone::Success),
    ];
    let mut row = Element::row().gap(18.0).h(196.0).align(Align::Start);
    for (icon, title, desc, tone) in items {
        row = row.child(feature(ui, t, icon, title, desc, tone));
    }
    row
}

fn feature(ui: &Ui, t: &Theme, icon: &'static Icon, title: &str, desc: &str, tone: Tone) -> Element {
    ui.card()
        .grow(1.0)
        .gap(12.0)
        .pad(22.0)
        .bg(glass(t, 18.0, 0.82))
        .child(ui.icon_tile(icon, tone, 40.0))
        .child(ui.text(title, &TextStyle::new(15.5, Weight::Semibold, t.text).line_height(22.0)))
        .child(
            ui.text(desc, &TextStyle::new(12.5, Weight::Regular, t.text_muted).line_height(20.0))
                .wrap(),
        )
}
