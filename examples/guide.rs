// SPDX-License-Identifier: MIT OR Apache-2.0
// SPDX-FileCopyrightText: 2026 The Gesso Authors
//! 文档示例：`GUIDE.md` 里的片段都在这里，保证文档代码能编译、能出图。
//!
//! ```bash
//! cargo run --release --example guide
//! ```
//!
//! 输出：`screenshots/guide-basics.png`（布局 / 文本 / 控件 / 自绘）、
//! `screenshots/guide-table.png`（表格：静态 + 虚拟滚动 + 选中行）。

use gesso::prelude::*;

fn main() {
    let theme = Theme::light();
    let fonts = Fonts::load_system();
    let scene = Scene::new();
    let ui = Ui::new(&theme, &fonts, &scene);

    // ---------- 1. 布局：Row / Column / Stack ----------
    // Row 主轴横、Column 主轴竖，Stack 层叠；grow 抢主轴剩余空间，
    // align(交叉轴) / justify(主轴) / self_align(单独覆盖交叉轴)
    let layout_demo = ui
        .card()
        .grow(1.0)
        .child(ui.h3("布局"))
        .child(ui.caption("Row / Column / Stack + grow + align"))
        .child(
            Element::row()
                .h(72.0)
                .gap(8.0)
                .child(
                    Element::col()
                        .grow(1.0)
                        .gap(6.0)
                        .pad(8.0)
                        .radius(theme.radius_sm)
                        .fill(theme.surface_2)
                        .justify(Justify::Center)
                        .child(ui.caption("grow(1)"))
                        .child(ui.strong("自适应")),
                )
                .child(
                    Element::col()
                        .w(120.0)
                        .gap(6.0)
                        .pad(8.0)
                        .radius(theme.radius_sm)
                        .fill(theme.surface_3)
                        .justify(Justify::Center)
                        .child(ui.caption("w(120)"))
                        .child(ui.strong("固定宽")),
                )
                .child(
                    Element::stack()
                        .w(120.0)
                        .h(72.0)
                        .radius(theme.radius_sm)
                        .fill(theme.accent_soft)
                        .child(ui.caption("Stack：叠着放"))
                        .child(
                            Element::row()
                                .position(8.0, 40.0)
                                .pad_xy(6.0, 2.0)
                                .radius(6.0)
                                .fill(theme.accent)
                                .child(Element::text(
                                    "position(8,40)",
                                    TextStyle::new(11.0, Weight::Semibold, Color::WHITE).line_height(14.0),
                                )),
                        ),
                ),
        )
        .child(ui.caption("clip()：超出容器的部分被裁掉（容器只有 196 宽）"))
        .child(
            Element::row()
                .w(196.0)
                .h(30.0)
                .clip()
                .gap(6.0)
                .child(ui.chip("k1", "第一个", true))
                .child(ui.chip("k2", "第二个", false))
                .child(ui.chip("k3", "第三个", false))
                .child(ui.chip("k4", "被裁掉", false)),
        );

    // ---------- 2. 文本：字号 / 字重 / 行高 / 字距 / 渐变字 ----------
    let text_demo = ui
        .card()
        .grow(1.0)
        .child(ui.h3("文本"))
        .child(ui.display("Display 34"))
        .child(gradient_title(&theme, "渐变标题", theme.typography.h2.clone()))
        .child(ui.body("body 会把长句自动换行，行高来自主题令牌；中文用系统 CJK 字面回退。"))
        .child(
            Element::text(
                "自定义：12.5 / Semibold / tracking 0.4",
                TextStyle::new(12.5, Weight::Semibold, theme.text_muted)
                    .line_height(18.0)
                    .tracking(0.4),
            ),
        )
        .child(
            Element::row().gap(10.0).child(ui.caption("层级：")).child(ui.label("label"))
                .child(ui.caption("caption")).child(ui.strong("strong")),
        );

    // ---------- 3. 控件：按钮 / 徽章 / 开关 / 进度 ----------
    let widgets_demo = ui
        .card()
        .grow(1.0)
        .child(ui.h3("控件"))
        .child(
            Element::row().gap(8.0).align(Align::Center).child(
                ui.button("b1", "Primary", Variant::Primary),
            )
            .child(ui.button("b2", "Secondary", Variant::Secondary))
            .child(ui.button("b3", "Ghost", Variant::Ghost))
            .child(ui.button("b4", "Danger", Variant::Danger)),
        )
        .child(
            Element::row()
                .gap(8.0)
                .align(Align::Center)
                .child(ui.badge("Accent", Tone::Accent))
                .child(ui.badge_dot("在线", Tone::Success))
                .child(ui.chip("c1", "可点", true))
                .child(ui.keycap("Ctrl K"))
                .child(ui.spacer())
                .child(ui.toggle("tg", true)),
        )
        .child(
            Element::row().gap(12.0).align(Align::Center).child(ui.caption("进度")).child(
                Element::row().grow(1.0).child(ui.progress(0.62, Tone::Accent)),
            ),
        )
        .child(ui.text_field("tf", "搜索", None, Some(&icons::SEARCH)));

    // ---------- 4. 自绘：Shape 闭包 + Canvas ----------
    // 闭包是 'static：不要捕获 &Theme / &Fonts，用闭包参数里的 ctx
    let spark = [0.3f32, 0.55, 0.4, 0.72, 0.62, 0.9, 0.78];
    let spark_chart = Element::stack().grow(1.0).h(120.0).shape(
        move |canvas: &mut Canvas, rect: Rect, ctx: &DrawCtx| {
            let t = ctx.theme;
            let pts: Vec<Point> = spark
                .iter()
                .enumerate()
                .map(|(i, v)| {
                    Point::new(
                        rect.x + 8.0 + i as f32 * (rect.w - 16.0) / (spark.len() - 1) as f32,
                        rect.bottom() - 10.0 - v * (rect.h - 24.0),
                    )
                })
                .collect();
            // 面积填充
            canvas.fill_area(
                &pts,
                rect.bottom() - 10.0,
                &Paint::vertical(vec![
                    stop(0.0, t.accent.alpha(0.28)),
                    stop(1.0, t.accent.alpha(0.0)),
                ]),
            );
            canvas.stroke_polyline(&pts, 2.0, t.accent, false);
            // 端点 / 圆环 / 弧
            let last = *pts.last().unwrap();
            canvas.circle(last, 4.0, &Paint::Solid(t.accent));
            let c = Point::new(rect.x + 32.0, rect.y + 32.0);
            canvas.ring(c, 14.0, 4.0, t.surface_3);
            canvas.arc(c, 14.0, 4.0, 0.0, 2.2, t.accent); // 弧度：0 在 12 点，顺时针
            // 圆角块 + 噪点
            let chip = Rect::new(rect.right() - 96.0, rect.y + 14.0, 84.0, 40.0);
            canvas.fill_round_rect(
                chip,
                Radius::all(10.0),
                &Paint::linear(0.0, vec![stop(0.0, t.accent), stop(1.0, t.accent_2)]),
            );
            canvas.grain(chip, 0.06);
        },
    );

    let draw_demo = ui
        .card()
        .grow(1.0)
        .child(ui.h3("自绘"))
        .child(ui.caption("Element::canvas_shape：任何形状都能自己画"))
        .child(Element::row().h(120.0).child(spark_chart));

    // ---------- 5. 表格：静态 ----------
    let table_static = ui
        .table()
        .col("成员", ColumnWidth::Flex(1.4))
        .col("进度", ColumnWidth::Fixed(150.0))
        .col("状态", ColumnWidth::Fixed(92.0))
        .col_right("金额", ColumnWidth::Fixed(96.0))
        .sort_on(3, SortDir::Desc)
        .row_height(44.0)
        .zebra(true)
        .pad_x(16.0)
        .hover_row(1)
        .row(vec![
            Cell::person("CM", "陈默", "设计系统", theme.accent, theme.accent_2),
            Cell::progress(0.82, Tone::Accent),
            Cell::badge("进行中", Tone::Accent),
            Cell::strong("¥48,200"),
        ])
        .row(vec![
            Cell::person("LZ", "林知遥", "增长实验", theme.accent_2, theme.info),
            Cell::progress(0.34, Tone::Warning),
            Cell::badge("待开始", Tone::Neutral),
            Cell::strong("¥12,900"),
        ])
        .row(vec![
            Cell::person("ZY", "周砚", "支付网关", theme.success, theme.info),
            Cell::progress(1.0, Tone::Success),
            Cell::badge("已完成", Tone::Success),
            Cell::strong("¥96,400"),
        ])
        .build();

    let table_card = ui
        .card()
        .pad(0.0)
        .gap(0.0)
        .child(
            Element::row()
                .h(52.0)
                .pad_xy(16.0, 0.0)
                .align(Align::Center)
                .gap(8.0)
                .child(ui.strong("静态表格"))
                .child(ui.spacer())
                .child(ui.caption("sort_on / zebra / hover_row")),
        )
        .child(ui.divider())
        .child(table_static)
        .child(Element::row().h(10.0));

    // ---------- 拼页面 ----------
    let mut page = Element::col()
        .w(1360.0)
        .pad(28.0)
        .gap(20.0)
        .fill(theme.bg)
        .child(
            Element::col()
                .gap(6.0)
                .child(ui.display("Gesso 示例页"))
                .child(ui.caption("这个页面的代码见 examples/guide.rs，与 GUIDE.md 的片段一一对应")),
        )
        .child(
            Element::row()
                .gap(20.0)
                .child(layout_demo)
                .child(text_demo),
        )
        .child(
            Element::row()
                .gap(20.0)
                .child(widgets_demo)
                .child(draw_demo),
        )
        .child(table_card);

    // ---------- 6. 出图：定宽 + 自动高度（长图） ----------
    let w = 1360.0f32;
    let h = gesso::layout::measure_height(&mut page, w, &fonts, 2.0);
    let canvas = render(&theme, &fonts, &scene, &mut page, w, h, 2.0);
    canvas.save_png("screenshots/guide-basics.png").unwrap();
    println!("saved screenshots/guide-basics.png {w}x{h}");

    // ---------- 7. 虚拟滚动表格 + 运行时 ----------
    // 视图是纯函数：给状态，吐一棵树
    fn view(ui: &Ui, st: &gesso::app::State) -> Element {
        let t = ui.theme;
        let row_h = 42.0;
        // 滚轮累计位移 → 起始行
        let start = ((st.wheel / row_h).max(0.0) as usize).min(999_000);
        let selected = st
            .focus
            .as_deref()
            .and_then(|k| k.strip_prefix("row."))
            .and_then(|s| s.parse::<usize>().ok());
        Element::col()
            .size(st.width, st.height)
            .pad(24.0)
            .gap(14.0)
            .fill(t.bg)
            .child(ui.h2("虚拟滚动：10 万行"))
            .child(ui.caption(&format!(
                "起始行 {} · 悬浮 {} · 选中 {}",
                start,
                st.hover.as_deref().unwrap_or("—"),
                selected.map(|i| i + 1).unwrap_or(0)
            )))
            .child(
                ui.card()
                    .pad(0.0)
                    .gap(0.0)
                    .child(
                        ui.table()
                            .col("编号", ColumnWidth::Fixed(90.0))
                            .col("成员", ColumnWidth::Flex(1.2))
                            .col("项目", ColumnWidth::Flex(1.6))
                            .col("进度", ColumnWidth::Fixed(140.0))
                            .col("状态", ColumnWidth::Fixed(92.0))
                            .row_height(row_h)
                            .hover_keys("row.")
                            .selected(selected)
                            .viewport(420.0)
                            .virtual_rows(1_000_000, start, move |i| {
                                vec![
                                    Cell::mono(format!("#{:06}", i + 1)),
                                    Cell::text(format!("成员 {}", i % 37)),
                                    Cell::text(format!("项目 {}", i % 11)),
                                    Cell::progress((i % 100) as f32 / 100.0, Tone::Accent),
                                    Cell::badge(
                                        if i % 3 == 0 { "已完成" } else { "进行中" },
                                        if i % 3 == 0 { Tone::Success } else { Tone::Accent },
                                    ),
                                ]
                            })
                            .build(),
                    )
                    .child(ui.divider())
                    .child(
                        Element::row()
                            .h(38.0)
                            .pad_xy(16.0, 0.0)
                            .align(Align::Center)
                            .child(ui.caption("共 1,000,000 行 · 每帧只构造 11 行"))
                            .child(ui.spacer())
                            .child(ui.caption("滚轮 + 点击都在上一步被真实派发")),
                    ),
            )
    }

    let mut app = gesso::app::App::new(900.0, 600.0, 2.0, theme.clone(), fonts.clone(), view);
    app.render();
    app.dispatch(gesso::app::Event::Wheel(1260.0)); // 滚 30 行
    app.dispatch(gesso::app::Event::Pointer(420.0, 200.0)); // 悬浮到某行
    app.dispatch(gesso::app::Event::Down(420.0, 200.0)); // 按下 → 该行选中
    let canvas = app.render();
    std::fs::create_dir_all("screenshots").ok();
    canvas.save_png("screenshots/guide-table.png").unwrap();
    println!(
        "saved screenshots/guide-table.png · 悬浮 {:?} · 选中 {:?}",
        app.state.hover, app.state.focus
    );
}
