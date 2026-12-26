// SPDX-License-Identifier: MIT OR Apache-2.0
// SPDX-FileCopyrightText: 2026 The Gesso Authors
//! 光栅/布局微基准：本文与 README 里引用的性能数字都来自这里（2 核 VM、release）。
//! `cargo run --release --example bench`
use gesso::app::{App, Event};
use gesso::prelude::*;
use gesso::image::Image;
use std::time::Instant;

fn bench(name: &str, iters: u32, mut f: impl FnMut()) {
    f();
    // 取 3 轮最好成绩，避开偶发调度抖动
    let mut best = f64::MAX;
    for _ in 0..3 {
        let t = Instant::now();
        for _ in 0..iters { f(); }
        let ms = t.elapsed().as_secs_f64() * 1000.0 / iters as f64;
        best = best.min(ms);
    }
    println!("{:<34} {:>8.2} ms", name, best);
}

fn main() {
    let theme = Theme::light();
    let fonts = Fonts::load_system();
    let scene = Scene::new();
    let ui = Ui::new(&theme, &fonts, &scene);
    let (w, h) = (1180.0f32, 780.0f32);

    // 近似 window 示例：侧栏 + 10 万行虚拟表（视口 20 行）
    let make = |start: usize| -> Element {
        Element::row().size(w, h).fill(theme.bg)
            .child(Element::col().w(228.0).pad(16.0).gap(6.0).fill(theme.surface)
                .with_children((0..8).map(|i| ui.nav_item(&format!("nav{i}"), &icons::HOME, "Overview", i == 0, None))))
            .child(Element::col().grow(1.0).pad(20.0).gap(12.0)
                .child(ui.h2("Tasks"))
                .child(ui.table()
                    .col("ID", ColumnWidth::Fixed(90.0))
                    .col("Member", ColumnWidth::Flex(1.2))
                    .col("Status", ColumnWidth::Fixed(100.0))
                    .col_right("Cost", ColumnWidth::Fixed(100.0))
                    .row_height(44.0)
                    .hover_keys("row.")
                    .viewport(600.0)
                    .virtual_rows(100_000, start, |i| vec![
                        Cell::mono(format!("#{i:06}")),
                        Cell::text(format!("Member {}", i % 37)),
                        Cell::badge("Active", Tone::Success),
                        Cell::value("1,280", Tone::Neutral),
                    ])
                    .build()))
    };

    for scale in [1.0f32, 2.0] {
        let t = Instant::now(); let mut r = make(0); let build = t.elapsed();
        let t = Instant::now(); let c = render(&theme, &fonts, &scene, &mut r, w, h, scale); let full = t.elapsed();
        println!("scale {scale}: build {:.2}ms  measure+layout+paint {:.2}ms  ({} bytes)", build.as_secs_f64()*1e3, full.as_secs_f64()*1e3, c.data().len());
    }

    // 交互帧：每帧 hover 都变（鼠标移动），新旧渲染路径对照
    {
        let mut app = App::new(w, h, 1.0, Theme::light(), Fonts::load_system(), |ui, st| {
            let t = ui.theme;
            Element::col().size(st.width, st.height).pad(20.0).gap(12.0).fill(t.bg)
                .child(ui.h2("Tasks"))
                .child(ui.table()
                    .col("ID", ColumnWidth::Fixed(90.0))
                    .col("Member", ColumnWidth::Flex(1.2))
                    .row_height(44.0)
                    .hover_keys("row.")
                    .viewport(600.0)
                    .virtual_rows(100_000, 0, |i| vec![
                        Cell::mono(format!("#{i:06}")),
                        Cell::text(format!("Member {}", i % 37)),
                    ])
                    .build())
        });
        app.render();
        // 每帧滚一格：光标停在某一行上不动、行在动 → hover 必须按新布局重算（收敛路径）
        app.dispatch(Event::Pointer(400.0, 300.0));
        app.render();
        let mut n = 0u32;
        bench("App::render（每帧滚动，hover 需重算）", 20, || {
            n += 1;
            let d = if n % 2 == 0 { 44.0 } else { -44.0 };
            app.dispatch(Event::Wheel(d));
            app.render();
        });
        println!("   hover 命中 = {:?}", app.state.hover);
    }

    // 单图元微基准（2x，200×200 区域，20 次）
    // 临时文件别写死 `/tmp`：Windows 上没有这个目录，用系统临时目录。
    let tmp_png = std::env::temp_dir().join("gesso-bench.png");
    let mut c = Canvas::new(w, h, 2.0);
    let rect = Rect::new(100.0, 100.0, 200.0, 200.0);
    let ang = Paint::linear(135.0, vec![stop(0.0, theme.accent), stop(1.0, theme.accent_2)]);
    bench("fill_round_rect 200x200 solid", 20, || c.fill_round_rect(rect, Radius::all(16.0), &Paint::Solid(theme.surface_2)));
    bench("fill_round_rect 200x200 gradient", 20, || c.fill_round_rect(rect, Radius::all(16.0), &ang));
    bench("shadow r=24 blur=40", 20, || c.shadow(rect, Radius::all(16.0), &Shadow::new(Color::rgba(0,0,0,90), 40.0, 0.0, 12.0)));
    bench("blur_region 200x200 sigma=12", 20, || { c.push_clip(rect, Radius::all(16.0)); c.blur_region(rect, 12.0); c.pop_clip(); });
    // PNG 编码 & 冷启动字体
    let t = Instant::now(); Fonts::load_system(); println!("Fonts::load_system (cold)       {:>8.2} ms", t.elapsed().as_secs_f64()*1e3);
    let t = Instant::now(); c.save_png(&tmp_png).unwrap(); println!("save_png {}x{} @2x          {:>8.2} ms", w as i32, h as i32, t.elapsed().as_secs_f64()*1e3);
    {
        let cold = Fonts::load_system();
        let mut cc = Canvas::new(400.0, 300.0, 2.0);
        let style = TextStyle::new(14.0, Weight::Regular, theme.text);
        let t = Instant::now();
        cold.draw(&mut cc, "The quick brown fox jumps over the lazy dog 0123456789", rect, &style);
        println!("first draw of 60 glyphs (cold cache) {:>7.2} ms", t.elapsed().as_secs_f64()*1e3);
        let t = Instant::now();
        cold.draw(&mut cc, "The quick brown fox jumps over the lazy dog 0123456789", rect, &style);
        println!("second draw (warm cache)            {:>7.2} ms", t.elapsed().as_secs_f64()*1e3);
    }
    bench("text 60 glyphs 14px", 20, || fonts.draw(&mut c, "The quick brown fox jumps over the lazy dog 0123456789", rect, &TextStyle::new(14.0, Weight::Regular, theme.text)));
    // 位图：解码 + 贴图
    if let Ok(bytes) = std::fs::read(&tmp_png) {
        println!("   （下面用 {} 当样本，{} KB）", tmp_png.display(), bytes.len() / 1024);
        bench("Image::from_png", 3, || { let _ = Image::from_png(&bytes).unwrap(); });
        let img = Image::from_png(&bytes).unwrap();
        let dst = Rect::new(0.0, 0.0, 590.0, 390.0);
        bench("draw_image_smooth 590x390 @2x", 10, || c.draw_image_smooth(&img, dst, 1.0));
        bench("draw_image (nearest) 590x390 @2x", 10, || c.draw_image(&img, dst, 1.0));
    }
}
