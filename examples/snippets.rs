// SPDX-License-Identifier: MIT OR Apache-2.0
// SPDX-FileCopyrightText: 2026 The Gesso Authors
//! 文档片段编译校验：GUIDE.md / GUIDE.en.md 里的自绘示例必须真能跑。
//! 输出写到 target/snippet-*.png（不是交付物）。
use gesso::prelude::*;

/// 文档 9.3：环形进度（自绘 + 叠文字）
fn ring_progress(theme: &Theme, value: f32, size: f32, label: &str) -> Element {
    let (accent, track) = (theme.accent, theme.surface_3);
    let stroke = size * 0.09;
    let text = theme.text;
    Element::stack()
        .size(size, size)
        .shape(move |canvas, rect, _ctx| {
            let r = rect.w * 0.5 - stroke;
            canvas.ring(rect.center(), r, stroke, track);
            // arc 收的是弧度：0 在 12 点，顺时针
            canvas.arc(rect.center(), r, stroke, 0.0, std::f32::consts::TAU * value.clamp(0.0, 1.0), accent);
        })
        // 文字要被"居中"，得套一层 row：Stack 里的 text 会铺满盒子并从左上画起
        .child(Element::row().center().child(Element::text(
            label,
            TextStyle::new(15.0, Weight::Bold, text).line_height(20.0),
        )))
}

/// 文档里的滚动视口示例：14 行 × 48 = 672，视口 240，滚到 96
fn scrolled_list(ui: &Ui, offset: f32) -> Element {
    let t = ui.theme;
    let rows: Vec<Element> = (0..14)
        .map(|i| {
            Element::row()
                .key(&format!("srow.{i}"))
                .h(48.0)
                .pad_xy(12.0, 0.0)
                .gap(10.0)
                .align(Align::Center)
                .child(ui.avatar(&format!("{:02}", i + 1), t.accent, t.accent_2, 26.0))
                .child(ui.strong(&format!("Row {i}")))
                .child(ui.spacer())
                .child(ui.caption(if i % 3 == 0 { "done" } else { "open" }))
        })
        .collect();
    let content = Element::col().with_children(rows);
    ui.scroll_view_with_bar(240.0, offset, 14.0 * 48.0, content)
}

fn main() {
    let theme = Theme::light();
    let fonts = Fonts::load_system();
    let scene = Scene::new();
    let ui = Ui::new(&theme, &fonts, &scene);

    let mut root = Element::col()
        .pad(24.0)
        .gap(16.0)
        .fill(theme.bg)
        .child(ui.h3("Snippets"))
        .child(Element::row().gap(24.0).child(ring_progress(&theme, 0.62, 96.0, "62%")).child(ring_progress(&theme, 0.28, 72.0, "28%")))
        .child(ui.body("Compiled from the docs."));

    let canvas = render(&theme, &fonts, &scene, &mut root, 320.0, 210.0, 2.0);
    canvas.save_png("target/snippet-9-3.png").unwrap();

    // ---- PNG 往返：先编码，再解码，逐字节比对 ----
    {
        let mut src = Element::stack().size(160.0, 100.0).radius(12.0).fill(theme.surface_2)
            .child(ui.h3("PNG"))
            .child(Element::row().justify(Justify::End).self_align(Align::End).pad(12.0)
                .child(Element::stack().size(36.0, 36.0).radius(18.0).fill(theme.accent)));
        let c = render(&theme, &fonts, &scene, &mut src, 160.0, 100.0, 2.0);
        c.save_png("target/snippet-png.png").unwrap();
        let bytes = std::fs::read("target/snippet-png.png").unwrap();
        match Image::from_png(&bytes) {
            Ok(img) => {
                let same = img.px == c.data();
                println!("PNG 往返：{}×{}，逐字节{}", img.w, img.h,
                    if same { "一致 ✅" } else { "不一致 ❌" });
            }
            Err(e) => println!("PNG 解码失败：{e}"),
        }
        // 顺带解一张真图（本仓库自己的截图），验证大图路径
        if let Ok(bytes) = std::fs::read("screenshots/gesso-guide-scroll.png") {
            match Image::from_png(&bytes) {
                Ok(img) => println!("大图解码：{}×{}（{} KB 源）", img.w, img.h, bytes.len() / 1024),
                Err(e) => println!("大图解码失败：{e}"),
            }
        }
    }

    // ---- 位图：解码真实 PNG，贴到画布上（最近邻 / 双线性 / 圆角裁剪） ----
    if let Ok(bytes) = std::fs::read("screenshots/gesso-guide-scroll.png") {
        if let Ok(img) = Image::from_png(&bytes) {
            let shot = |smooth: bool, size: (f32, f32), radius: f32| {
                let img = img.clone();
                Element::stack().size(size.0, size.1).shape(move |c: &mut Canvas, r: Rect, _ctx: &DrawCtx| {
                    c.push_clip(r, Radius::all(radius));
                    c.fill_round_rect(r, Radius::all(radius), &Paint::Solid(Color::WHITE));
                    if smooth {
                        c.draw_image_smooth(&img, shrink(r, 1.0), 1.0);
                    } else {
                        c.draw_image(&img, shrink(r, 1.0), 1.0);
                    }
                    c.pop_clip();
                    c.stroke_round_rect(shrink(r, 0.5), Radius::all(radius), 1.0, &Paint::Solid(theme.border));
                })
            };

            // 合成一张带 alpha 渐变的小图：放大看最近邻 vs 双线性的差别
            let mut tiny = Image::filled(16, 16, Color::new(0.0, 0.0, 0.0, 0.0));
            for y in 0..16u32 {
                for x in 0..16u32 {
                    let i = ((y * 16 + x) * 4) as usize;
                    let on = (x / 4 + y / 4) % 2 == 0;
                    let a = ((x + y) as f32 / 30.0 * 255.0) as u8;
                    let c = if on { theme.accent } else { theme.info };
                    let rgba = c.to_rgba8();
                    tiny.px[i] = rgba[0];
                    tiny.px[i + 1] = rgba[1];
                    tiny.px[i + 2] = rgba[2];
                    tiny.px[i + 3] = a;
                }
            }
            let tile = |smooth: bool| {
                let t = tiny.clone();
                Element::stack().size(96.0, 96.0).radius(10.0).fill(theme.surface_3).shape(
                    move |c: &mut Canvas, r: Rect, _ctx: &DrawCtx| {
                        c.push_clip(r, Radius::all(10.0));
                        if smooth {
                            c.draw_image_smooth(&t, shrink(r, 8.0), 1.0);
                        } else {
                            c.draw_image(&t, shrink(r, 8.0), 1.0);
                        }
                        c.pop_clip();
                    },
                )
            };

            let card = ui
                .card()
                .w(700.0)
                .child(ui.section("Images", "PNG 解码 → 贴图：最近邻 / 双线性 / 圆角裁剪"))
                .child(
                    Element::row().gap(14.0).align(Align::Center)
                        .child(shot(false, (160.0, 120.0), 0.0))
                        .child(shot(true, (160.0, 120.0), 0.0))
                        .child(shot(true, (88.0, 88.0), 44.0))
                        .child(
                            Element::col().gap(8.0)
                                .child(ui.caption("6× 放大"))
                                .child(Element::row().gap(10.0).child(tile(false)).child(tile(true))),
                        ),
                )
                .child(ui.caption("Canvas::draw_image / draw_image_smooth + push_clip；alpha 直接合成"));
            let mut root3 = Element::col().pad(24.0).fill(theme.bg).child(card);
            let shot3 = render(&theme, &fonts, &scene, &mut root3, 756.0, 300.0, 2.0);
            shot3.save_png("screenshots/gesso-guide-image.png").unwrap();
            println!("图片示例已出图 {}×{}", shot3.width, shot3.height);
        }
    }

    // 滚动视口：出图 + 验证"滚走的内容点不到、看得见的内容点得到"
    let card = ui
        .card()
        .w(380.0)
        .child(ui.section("Scroll view", "viewport 240 / offset 70（顶部露出半行，说明是真滚动）"))
        .child(scrolled_list(&ui, 70.0));
    let mut root2 = Element::col().pad(24.0).fill(theme.bg).child(card);
    let shot = render(&theme, &fonts, &scene, &mut root2, 428.0, 400.0, 2.0);
    shot.save_png("screenshots/gesso-guide-scroll.png").unwrap();

    // 滚动 + 裁剪都要参与命中：看得见的行点得到，滚出去/被裁掉的点不到
    let probe = |root: &Element, x: f32, y: f32| {
        gesso::layout::hit_test_key(root, Point::new(x, y)).map(|s| s.to_string())
    };
    for (label, y) in [("视口顶部（半行）", 120.0), ("视口中部", 240.0), ("视口下方（应被裁）", 370.0)] {
        println!("hit @{label:<22} y={y:<4} → {:?}", probe(&root2, 120.0, y));
    }
}

fn shrink(r: Rect, d: f32) -> Rect {
    Rect::new(r.x + d, r.y + d, r.w - d * 2.0, r.h - d * 2.0)
}
