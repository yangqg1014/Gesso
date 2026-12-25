// SPDX-License-Identifier: MIT OR Apache-2.0
// SPDX-FileCopyrightText: 2026 The Gesso Authors
//! 冒烟测试：最小可视图，用于校验字体栅格化与光栅器管线。
//! cargo run --release --example smoke

use gesso::prelude::*;

fn main() {
    let theme = Theme::light();
    let fonts = Fonts::load_system();
    println!("fonts = {:?}", fonts.font_names());
    let scene = Scene::new();
    let ui = Ui::new(&theme, &fonts, &scene);

    let mut root = Element::stack().size(760.0, 520.0).bg(Background::new(Paint::Solid(theme.bg))).child(
        ui.card()
            .size(680.0, 440.0)
            .position(40.0, 40.0)
            .gap(18.0)
            .child(ui.caption("AETHER UI · SMOKE TEST"))
            .child(ui.h1("用 Rust 构建精致的界面"))
            .child(ui.body("零依赖的软件光栅器 + TrueType 字形栅格化 + 弹性布局，全部只依赖 std。"))
            .child(
                Element::row()
                    .gap(12.0)
                    .align(Align::Center)
                    .child(ui.button("a", "开始构建", Variant::Primary))
                    .child(ui.button("b", "查看文档", Variant::Secondary))
                    .child(ui.button("c", "Ghost", Variant::Ghost))
                    .child(ui.badge("NEW", Tone::Accent))
                    .child(ui.avatar("AA", theme.accent, theme.accent_2, 40.0)),
            )
            .child(ui.divider())
            .child(
                Element::row()
                    .gap(20.0)
                    .align(Align::Center)
                    .child(ui.toggle("t1", true))
                    .child(ui.toggle("t2", false))
                    .child(ui.slider("s1", 0.62).w(220.0))
                    .child(ui.checkbox("c1", "同意条款", true)),
            )
            .child(ui.sparkline(&[3.0, 5.0, 4.0, 8.0, 6.0, 11.0, 9.0, 14.0, 12.0, 16.0], 70.0, Tone::Accent))
            .child(
                Element::row()
                    .gap(10.0)
                    .child(ui.button_sized("d", "小按钮", Variant::Primary, ButtonSize::Sm, None))
                    .child(ui.button_sized("e", "大按钮", Variant::Secondary, ButtonSize::Lg, None))
                    .child(ui.icon_button("f", &icons::BELL, Variant::Secondary, 38.0))
                    .child(ui.segmented(&["日", "周", "月"], 1, "sg")),
            ),
    );

    let mut canvas = Canvas::new(760.0, 520.0, 2.0);
    canvas.fill(theme.bg);
    render_on(&mut canvas, &theme, &fonts, &scene, &mut root);
    canvas.save_png("screenshots/smoke.png").unwrap();
    println!("saved screenshots/smoke.png {}x{}", canvas.width, canvas.height);
}
