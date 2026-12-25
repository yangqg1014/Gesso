// SPDX-License-Identifier: MIT OR Apache-2.0
// SPDX-FileCopyrightText: 2026 The Gesso Authors
//! 应用界面示例：SaaS 控制台（1600×1000，深浅双版）
//! cargo run --release --example dashboard

use gesso::prelude::*;

const W: f32 = 1600.0;
const H: f32 = 1000.0;

fn main() {
    let fonts = Fonts::load_system();
    for (tag, theme) in [("light", Theme::light()), ("dark", Theme::dark())] {
        let scene = Scene::new()
            .hover(&["nav-2", "row-2", "btn-new", "tb-icon"])
            .press(&["btn-new"])
            .focus(&["search"]);
        let ui = Ui::new(&theme, &fonts, &scene);
        let mut root = build(&ui, &theme);

        let mut canvas = Canvas::new(W, H, 2.0);
        canvas.fill(theme.bg);
        canvas.glow(Point::new(W * 0.78, -180.0), 900.0, theme.accent.alpha(if theme.dark { 0.10 } else { 0.05 }));
        canvas.glow(Point::new(W * 0.2, H + 120.0), 720.0, theme.accent_2.alpha(if theme.dark { 0.07 } else { 0.04 }));
        canvas.grain(Rect::new(0.0, 0.0, W, H), if theme.dark { 0.012 } else { 0.006 });
        render_on(&mut canvas, &theme, &fonts, &scene, &mut root);

        let path = format!("screenshots/dashboard-{tag}.png");
        canvas.save_png(&path).unwrap();
        println!("saved {path}");
    }
}

fn build(ui: &Ui, theme: &Theme) -> Element {
    Element::row()
        .size(W, H)
        .child(sidebar(ui, theme))
        .child(main_area(ui, theme))
}

// ---------------------------------------------------------------------------
// 侧边栏
// ---------------------------------------------------------------------------

fn sidebar(ui: &Ui, theme: &Theme) -> Element {
    let t = theme;
    Element::col()
        .w(252.0)
        .h(H)
        .pad(18.0)
        .gap(6.0)
        .bg(Background::new(Paint::Solid(t.surface)).border(1.0, t.hairline()))
        .child(
            // 品牌
            Element::row()
                .align(Align::Center)
                .gap(10.0)
                .pad_xy(6.0, 0.0)
                .h(40.0)
                .child(
                    Element::stack()
                        .size(30.0, 30.0)
                        .radius(9.0)
                        .center()
                        .bg(Background::new(t.brand_paint()).radius(9.0).shadow(t.accent_glow()))
                        .child(Element::icon(&icons::SPARKLE, 17.0, Color::WHITE)),
                )
                .child(ui.text("Gesso", &TextStyle::new(15.5, Weight::Bold, t.text).line_height(20.0).tracking(-0.2)))
                .child(ui.badge("PRO", Tone::Accent)),
        )
        .child(
            // 工作区切换
            Element::row()
                .align(Align::Center)
                .gap(10.0)
                .pad_xy(10.0, 9.0)
                .radius(t.radius_md)
                .bg(Background::new(Paint::Solid(t.surface_2)).radius(t.radius_md))
                .child(ui.avatar("AT", t.accent, t.accent_2, 26.0))
                .child(
                    Element::col()
                        .gap(0.0)
                        .grow(1.0)
                        .child(ui.text("Gesso Team", &TextStyle::new(12.5, Weight::Semibold, t.text).line_height(16.0)))
                        .child(ui.text("12 位成员", &TextStyle::new(11.0, Weight::Regular, t.text_muted).line_height(14.0))),
                )
                .child(Element::icon(&icons::CHEVRON_DOWN, 14.0, t.text_muted)),
        )
        .child(Element::row().h(10.0))
        .child(ui.caption("工作区"))
        .child(ui.nav_item("nav-1", &icons::HOME, "总览", false, None))
        .child(ui.nav_item("nav-2", &icons::CHART, "分析", true, None))
        .child(ui.nav_item("nav-3", &icons::LAYERS, "项目", false, Some(8)))
        .child(ui.nav_item("nav-4", &icons::USERS, "团队", false, None))
        .child(ui.nav_item("nav-5", &icons::CALENDAR, "日程", false, None))
        .child(Element::row().h(10.0))
        .child(ui.caption("系统"))
        .child(ui.nav_item("nav-6", &icons::SHIELD, "权限", false, None))
        .child(ui.nav_item("nav-7", &icons::TUNE, "设置", false, None))
        .child(ui.spacer())
        .child(
            // 升级卡片
            Element::col()
                .gap(8.0)
                .pad(14.0)
                .radius(t.radius_md)
                .bg(Background::new(Paint::linear(
                    145.0,
                    vec![stop(0.0, t.accent.alpha(if t.dark { 0.22 } else { 0.09 })), stop(1.0, t.accent_2.alpha(if t.dark { 0.16 } else { 0.06 }))],
                ))
                .radius(t.radius_md)
                .border(1.0, t.accent.alpha(0.16)))
                .child(Element::row().gap(8.0).align(Align::Center).child(Element::icon(&icons::ZAP, 14.0, t.accent)).child(ui.text("用量 82%", &TextStyle::new(12.0, Weight::Semibold, t.text).line_height(16.0))))
                .child(ui.progress(0.82, Tone::Accent))
                .child(ui.button_sized("btn-up", "升级套餐", Variant::Primary, ButtonSize::Sm, None).grow(1.0)),
        )
        .child(
            Element::row()
                .align(Align::Center)
                .gap(10.0)
                .pad_xy(8.0, 6.0)
                .child(ui.avatar_with_status("CM", t.accent_2, t.info, 30.0, true))
                .child(
                    Element::col()
                        .gap(0.0)
                        .grow(1.0)
                        .child(ui.text("陈默", &TextStyle::new(12.5, Weight::Semibold, t.text).line_height(16.0)))
                        .child(ui.text("chen@gesso.dev", &TextStyle::new(10.5, Weight::Regular, t.text_muted).line_height(14.0))),
                )
                .child(Element::icon(&icons::DOTS, 15.0, t.text_faint)),
        )
}

// ---------------------------------------------------------------------------
// 主区域
// ---------------------------------------------------------------------------

fn main_area(ui: &Ui, theme: &Theme) -> Element {
    Element::col().grow(1.0).h(H).child(topbar(ui, theme)).child(content(ui, theme))
}

fn topbar(ui: &Ui, theme: &Theme) -> Element {
    let t = theme;
    Element::row()
        .h(66.0)
        .pad_xy(28.0, 0.0)
        .align(Align::Center)
        .gap(14.0)
        .bg(Background::new(Paint::Solid(if t.dark { t.bg } else { t.surface.alpha(0.65) })).border(1.0, t.hairline()))
        .child(ui.breadcrumb(&["Gesso Team", "分析", "概览"]))
        .child(ui.spacer())
        .child(ui.text_field("search", "搜索项目、成员或报表…", None, Some(&icons::SEARCH)).w(280.0))
        .child(ui.vdivider(24.0))
        .child(ui.icon_button("tb-icon", &icons::BELL, Variant::Ghost, 34.0))
        .child(ui.icon_button("tb-2", &icons::HELP, Variant::Ghost, 34.0))
        .child(ui.vdivider(24.0))
        .child(ui.button_sized("btn-new", "新建报表", Variant::Primary, ButtonSize::Md, Some(&icons::PLUS)))
}

fn content(ui: &Ui, theme: &Theme) -> Element {
    let t = theme;
    Element::col()
        .grow(1.0)
        .pad(28.0)
        .gap(20.0)
        .child(
            Element::row()
                .align(Align::End)
                .gap(16.0)
                .child(ui.h1("分析概览"))
                .child(ui.spacer())
                .child(ui.segmented(&["今日", "本周", "本月", "本季"], 2, "seg-range"))
                .child(ui.button_sized("btn-exp", "导出", Variant::Secondary, ButtonSize::Sm, Some(&icons::UPLOAD))),
        )
        .child(
            Element::row()
                .gap(16.0)
                .child(ui.stat_card("总访问量", "284,921", Some((12.4, Tone::Success)), &[8.0, 11.0, 9.0, 14.0, 12.0, 18.0, 16.0, 22.0], Tone::Accent).grow(1.0))
                .child(ui.stat_card("转化率", "6.82%", Some((2.1, Tone::Success)), &[5.0, 6.0, 5.5, 7.0, 6.4, 8.0, 7.6, 9.0], Tone::Success).grow(1.0))
                .child(ui.stat_card("平均时长", "4m 12s", Some((-3.4, Tone::Danger)), &[9.0, 8.0, 8.6, 7.4, 7.8, 6.9, 7.2, 6.4], Tone::Warning).grow(1.0))
                .child(ui.stat_card("活跃项目", "38", Some((8.0, Tone::Success)), &[12.0, 14.0, 13.0, 16.0, 15.0, 19.0, 18.0, 21.0], Tone::Info).grow(1.0)),
        )
        .child(
            Element::row()
                .gap(16.0)
                .child(traffic_card(ui, t))
                .child(channel_card(ui, t)),
        )
        .child(
            Element::row()
                .gap(16.0)
                .align(Align::Start)
                .child(team_card(ui, t))
                .child(activity_card(ui, t)),
        )
}

fn traffic_card(ui: &Ui, t: &Theme) -> Element {
    ui.card()
        .grow(1.0)
        .gap(14.0)
        .child(
            Element::row()
                .align(Align::Center)
                .gap(10.0)
                .child(ui.text("访问趋势", &TextStyle::new(16.0, Weight::Semibold, t.text).line_height(22.0)))
                .child(ui.badge("实时", Tone::Success))
                .child(ui.spacer())
                .child(legend_dot(ui, t, "本期", t.accent))
                .child(legend_dot(ui, t, "上期", t.text_faint.alpha(0.5))),
        )
        .child(ui.area_chart(
            &[32.0, 46.0, 38.0, 61.0, 55.0, 74.0, 66.0, 92.0, 84.0, 108.0, 96.0, 124.0],
            226.0,
            &["1月", "2月", "3月", "4月", "5月", "6月", "7月", "8月", "9月", "10月", "11月", "12月"],
            Some(11),
            "k",
        ))
}

fn legend_dot(ui: &Ui, t: &Theme, label: &str, c: Color) -> Element {
    Element::row()
        .gap(6.0)
        .align(Align::Center)
        .child(Element::stack().size(7.0, 7.0).radius(4.0).fill(c))
        .child(ui.text(label, &TextStyle::new(11.5, Weight::Regular, t.text_muted).line_height(16.0)))
}

fn channel_card(ui: &Ui, t: &Theme) -> Element {
    ui.card()
        .w(360.0)
        .gap(16.0)
        .child(
            Element::row()
                .align(Align::Center)
                .gap(8.0)
                .child(ui.text("流量来源", &TextStyle::new(16.0, Weight::Semibold, t.text).line_height(22.0)))
                .child(ui.spacer())
                .child(Element::icon(&icons::DOTS, 15.0, t.text_faint)),
        )
        .child(
            Element::row()
                .gap(18.0)
                .align(Align::Center)
                .child(ui.donut(
                    &[(0.42, t.accent), (0.26, t.accent_2), (0.18, t.info), (0.14, t.text_faint.alpha(0.65))],
                    132.0,
                    "284.9k",
                    "总访问",
                ))
                .child(
                    Element::col()
                        .gap(10.0)
                        .grow(1.0)
                        .child(legend_dot(ui, t, "直接访问  42%", t.accent))
                        .child(legend_dot(ui, t, "自然搜索  26%", t.accent_2))
                        .child(legend_dot(ui, t, "社交推荐  18%", t.info))
                        .child(legend_dot(ui, t, "其他  14%", t.text_faint.alpha(0.65))),
                ),
        )
        .child(ui.divider())
        .child(
            Element::row()
                .align(Align::Center)
                .gap(10.0)
                .child(Element::icon(&icons::TREND, 14.0, t.success))
                .child(ui.text("自然搜索环比 +18.2%", &TextStyle::new(12.0, Weight::Medium, t.text_soft).line_height(17.0)))
                .child(ui.spacer())
                .child(ui.badge("建议加大投放", Tone::Success)),
        )
}

fn team_card(ui: &Ui, t: &Theme) -> Element {
    let table = ui
        .table()
        .col("成员", ColumnWidth::Flex(1.4))
        .col("项目", ColumnWidth::Fixed(160.0))
        .col("进度", ColumnWidth::Fixed(170.0))
        .col("状态", ColumnWidth::Fixed(104.0))
        .col_right("成本", ColumnWidth::Fixed(96.0))
        .sort_on(4, SortDir::Desc)
        .row_height(48.0)
        .hover_row(1)
        .row(vec![
            Cell::person("CM", "陈默", "设计系统重构", t.accent, t.accent_2),
            Cell::text("Design Tokens"),
            Cell::progress(0.86, Tone::Accent),
            Cell::badge("进行中", Tone::Accent),
            Cell::strong("¥48,200"),
        ])
        .row(vec![
            Cell::person("LY", "李言", "移动端适配", t.info, t.accent),
            Cell::text("Responsive"),
            Cell::progress(0.62, Tone::Info),
            Cell::badge("进行中", Tone::Accent),
            Cell::strong("¥32,400"),
        ])
        .row(vec![
            Cell::person("ZW", "张薇", "组件文档", t.accent_2, t.danger),
            Cell::text("Docs Site"),
            Cell::progress(1.0, Tone::Success),
            Cell::badge("已完成", Tone::Success),
            Cell::strong("¥18,900"),
        ])
        .row(vec![
            Cell::person("HS", "何深", "性能优化", t.warning, t.accent_2),
            Cell::text("Rasterizer"),
            Cell::progress(0.34, Tone::Warning),
            Cell::badge("待评审", Tone::Warning),
            Cell::strong("¥26,700"),
        ])
        .build();

    ui.card()
        .grow(1.0)
        .gap(12.0)
        .child(
            Element::row()
                .align(Align::Center)
                .gap(8.0)
                .child(ui.text("团队产出", &TextStyle::new(16.0, Weight::Semibold, t.text).line_height(22.0)))
                .child(ui.badge("本周", Tone::Neutral))
                .child(ui.spacer())
                .child(ui.caption("4 / 24 条"))
                .child(ui.icon_button("tm-prev", &icons::CHEVRON_LEFT, Variant::Ghost, 28.0))
                .child(ui.icon_button("tm-next", &icons::CHEVRON_RIGHT, Variant::Ghost, 28.0)),
        )
        .child(table)
}

fn activity_card(ui: &Ui, t: &Theme) -> Element {
    ui.card()
        .w(360.0)
        .gap(12.0)
        .child(
            Element::row()
                .align(Align::Center)
                .gap(8.0)
                .child(ui.text("活跃度", &TextStyle::new(16.0, Weight::Semibold, t.text).line_height(22.0)))
                .child(ui.spacer())
                .child(ui.badge("近 7 天", Tone::Neutral)),
        )
        .child(ui.bar_chart(&[42.0, 58.0, 36.0, 74.0, 66.0, 88.0, 52.0], &["一", "二", "三", "四", "五", "六", "日"], 132.0))
        .child(ui.divider())
        .child(
            Element::col()
                .gap(10.0)
                .child(stat_line(ui, t, "峰值在线", "126 人", Tone::Accent))
                .child(stat_line(ui, t, "平均响应", "182 ms", Tone::Success))
                .child(stat_line(ui, t, "提交次数", "1,284", Tone::Info)),
        )
}

fn stat_line(ui: &Ui, t: &Theme, label: &str, value: &str, tone: Tone) -> Element {
    let (c, _) = t.tone(tone);
    Element::row()
        .align(Align::Center)
        .gap(8.0)
        .child(Element::stack().size(6.0, 6.0).radius(3.0).fill(c))
        .child(ui.text(label, &TextStyle::new(12.0, Weight::Regular, t.text_muted).line_height(17.0)))
        .child(ui.spacer())
        .child(ui.text(value, &TextStyle::new(12.5, Weight::Semibold, t.text).line_height(17.0)))
}
