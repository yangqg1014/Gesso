// SPDX-License-Identifier: MIT OR Apache-2.0
// SPDX-FileCopyrightText: 2026 The Gesso Authors
//! 组件总览：输出浅色 / 深色两版高清快照（自动高度）。
//! cargo run --release --example gallery

use gesso::prelude::*;

const W: f32 = 1560.0;

fn main() {
    let fonts = Fonts::load_system();
    for (tag, theme) in [("light", Theme::light()), ("dark", Theme::dark())] {
        let scene = Scene::new()
            .hover(&["btn-hover", "nav-hover"])
            .press(&["btn-press"])
            .focus(&["btn-focus", "field-focus"]);
        let ui = Ui::new(&theme, &fonts, &scene);
        let mut root = build(&ui, &theme);

        let h = gesso::layout::measure_height(&mut root, W, &fonts, 2.0) + 0.5;
        let mut canvas = Canvas::new(W, h, 2.0);
        canvas.fill(theme.bg);
        canvas.glow(Point::new(W * 0.92, -40.0), 780.0, theme.accent.alpha(if theme.dark { 0.12 } else { 0.055 }));
        canvas.glow(Point::new(W * 0.0, h * 0.55), 640.0, theme.accent_2.alpha(if theme.dark { 0.08 } else { 0.045 }));
        canvas.grain(Rect::new(0.0, 0.0, W, h), if theme.dark { 0.014 } else { 0.008 });
        render_on(&mut canvas, &theme, &fonts, &scene, &mut root);

        let path = format!("screenshots/gallery-{tag}.png");
        canvas.save_png(&path).unwrap();
        println!("saved {path} {}x{}", canvas.width, canvas.height);
    }
}

fn build(ui: &Ui, theme: &Theme) -> Element {
    Element::col()
        .w(W)
        .pad(56.0)
        .gap(40.0)
        .child(header(ui, theme))
        .child(
            Element::row()
                .gap(24.0)
                .align(Align::Start)
                .child(
                    Element::col()
                        .grow(1.0)
                        .gap(24.0)
                        .child(typo_card(ui, theme))
                        .child(forms_card(ui, theme))
                        .child(palette_card(ui, theme)),
                )
                .child(
                    Element::col()
                        .grow(1.0)
                        .gap(24.0)
                        .child(buttons_card(ui, theme))
                        .child(data_card(ui, theme))
                        .child(feedback_card(ui, theme)),
                )
                .child(
                    Element::col()
                        .grow(1.0)
                        .gap(24.0)
                        .child(nav_card(ui, theme))
                        .child(icons_card(ui, theme))
                        .child(elevation_card(ui, theme))
                        .child(rules_card(ui, theme)),
                ),
        )
        .child(table_card(ui, theme))
        .child(
            Element::row()
                .gap(24.0)
                .align(Align::Start)
                .child(Element::col().grow(1.0).child(tree_card(ui, theme)))
                .child(Element::col().grow(1.0).child(ai_card(ui, theme))),
        )
        .child(footer(ui, theme))
}


fn table_card(ui: &Ui, theme: &Theme) -> Element {
    let t = theme;
    let table = ui
        .table()
        .col("成员", ColumnWidth::Flex(1.5))
        .col("项目", ColumnWidth::Fixed(200.0))
        .col("进度", ColumnWidth::Fixed(190.0))
        .col("状态", ColumnWidth::Fixed(120.0))
        .col_center("活跃", ColumnWidth::Fixed(110.0))
        .col_right("成本", ColumnWidth::Fixed(120.0))
        .sort_on(5, SortDir::Desc)
        .row_height(54.0)
        .zebra(true)
        .hover_row(1)
        .row(vec![
            Cell::person("CM", "陈默", "设计系统重构", t.accent, t.accent_2),
            Cell::text("Design Tokens"),
            Cell::progress(0.86, Tone::Accent),
            Cell::badge("进行中", Tone::Accent),
            Cell::spark(&[5.0, 8.0, 6.0, 11.0, 9.0, 14.0], Tone::Accent),
            Cell::strong("¥48,200"),
        ])
        .row(vec![
            Cell::person("LY", "李言", "移动端适配", t.info, t.accent),
            Cell::text("Responsive"),
            Cell::progress(0.62, Tone::Info),
            Cell::badge("进行中", Tone::Accent),
            Cell::spark(&[8.0, 6.0, 9.0, 7.0, 10.0, 12.0], Tone::Info),
            Cell::strong("¥32,400"),
        ])
        .row(vec![
            Cell::person("ZW", "张薇", "组件文档", t.accent_2, t.danger),
            Cell::text("Docs Site"),
            Cell::progress(1.0, Tone::Success),
            Cell::badge("已完成", Tone::Success),
            Cell::spark(&[4.0, 7.0, 9.0, 12.0, 15.0, 18.0], Tone::Success),
            Cell::strong("¥18,900"),
        ])
        .row(vec![
            Cell::person("HS", "何深", "性能优化", t.warning, t.accent_2),
            Cell::text("Rasterizer"),
            Cell::progress(0.34, Tone::Warning),
            Cell::badge("待评审", Tone::Warning),
            Cell::spark(&[9.0, 7.0, 8.0, 5.0, 6.0, 4.0], Tone::Warning),
            Cell::strong("¥26,700"),
        ])
        .row(vec![
            Cell::person("QY", "秦越", "主题市场", t.success, t.info),
            Cell::text("Theme Store"),
            Cell::progress(0.08, Tone::Neutral),
            Cell::badge("排队中", Tone::Neutral),
            Cell::dot("未开始", t.text_faint),
            Cell::soft("—"),
        ])
        .build();

    ui.card()
        .gap(14.0)
        .child(
            Element::row()
                .align(Align::Center)
                .gap(10.0)
                .child(ui.text("表格", &TextStyle::new(17.0, Weight::Semibold, t.text).line_height(24.0)))
                .child(ui.badge("6 列 · 可排序 · 斑马纹", Tone::Neutral))
                .child(ui.spacer())
                .child(ui.segmented(&["全部", "进行中", "已完成"], 0, "tbf"))
                .child(ui.icon_button("tb-export", &icons::UPLOAD, Variant::Secondary, 32.0)),
        )
        .child(table)
        .child(ui.divider())
        .child(
            Element::row()
                .align(Align::Center)
                .gap(10.0)
                .child(ui.caption("共 24 条 · 已选 0 条"))
                .child(ui.spacer())
                .child(ui.icon_button("pg-prev", &icons::CHEVRON_LEFT, Variant::Ghost, 30.0))
                .child(ui.text("1 / 6", &TextStyle::new(12.0, Weight::Medium, t.text_soft).line_height(16.0)))
                .child(ui.icon_button("pg-next", &icons::CHEVRON_RIGHT, Variant::Ghost, 30.0)),
        )
}

fn header(ui: &Ui, theme: &Theme) -> Element {
    let t = theme;
    Element::col()
        .gap(24.0)
        .child(
            Element::row()
                .align(Align::Center)
                .gap(12.0)
                .child(
                    Element::stack()
                        .size(34.0, 34.0)
                        .radius(11.0)
                        .center()
                        .bg(Background::new(t.brand_paint()).radius(11.0).shadow(t.accent_glow()))
                        .child(Element::icon(&icons::SPARKLE, 19.0, Color::WHITE)),
                )
                .child(ui.text("Gesso", &TextStyle::new(16.0, Weight::Bold, t.text).line_height(22.0)))
                .child(ui.badge("v0.1.0 · stable", Tone::Neutral))
                .child(ui.spacer())
                .child(ui.chip("nav-chat", "组件", true))
                .child(ui.chip("nav-1", "主题", false))
                .child(ui.chip("nav-2", "文档", false))
                .child(ui.icon_button("h-search", &icons::SEARCH, Variant::Ghost, 36.0))
                .child(ui.icon_button("h-bell", &icons::BELL, Variant::Ghost, 36.0))
                .child(ui.button_sized("h-cta", "获取框架", Variant::Primary, ButtonSize::Sm, Some(&icons::ARROW_RIGHT))),
        )
        .child(
            Element::col()
                .gap(12.0)
                .child(ui.caption("DESIGN SYSTEM · COMPONENT GALLERY"))
                .child(gradient_title(
                    t,
                    "Gesso 组件总览",
                    TextStyle::new(52.0, Weight::Bold, t.text).line_height(58.0).tracking(-1.2),
                ))
                .child(
                    ui.text(
                        "一套零依赖的 Rust UI 工具包：设计令牌、弹性布局、TrueType 排版、软件光栅器与 30+ 控件，全部只依赖 std。",
                        &TextStyle::new(16.0, Weight::Regular, t.text_muted).line_height(26.0),
                    )
                    .max_w(780.0)
                    .wrap(),
                ),
        )
}

fn card_head(ui: &Ui, title: &str, meta: &str, theme: &Theme) -> Element {
    Element::row()
        .align(Align::Center)
        .gap(10.0)
        .child(ui.text(title, &TextStyle::new(17.0, Weight::Semibold, theme.text).line_height(24.0)))
        .child(ui.badge(meta, Tone::Neutral))
        .child(ui.spacer())
        .child(Element::icon(&icons::DOTS, 16.0, theme.text_faint))
}

// ---------------------------------------------------------------------------
// 排版
// ---------------------------------------------------------------------------

fn typo_card(ui: &Ui, theme: &Theme) -> Element {
    let t = theme;
    ui.card()
        .gap(16.0)
        .child(card_head(ui, "排版", "8 级字阶", t))
        .child(ui.divider())
        .child(ui.text("设计即秩序", &TextStyle::new(40.0, Weight::Bold, t.text).line_height(50.0).tracking(-1.0)))
        .child(ui.caption("Display · 56 / 64 · 收紧字距 -1.2"))
        .child(ui.divider())
        .child(type_row(ui, t, "Heading 1", "层级与节奏", 26.0, Weight::Bold, "34 / 42"))
        .child(type_row(ui, t, "Heading 2", "令牌驱动", 20.0, Weight::Semibold, "24 / 32"))
        .child(type_row(ui, t, "Body", "正文 15 / 23，适合长阅读。", 15.0, Weight::Regular, "15 / 23"))
        .child(type_row(ui, t, "Label", "BUTTON · 13 / 18", 13.0, Weight::Medium, "13 / 18"))
        .child(type_row(ui, t, "Caption", "辅助说明 · 12 / 16", 12.0, Weight::Regular, "12 / 16"))
        .child(ui.divider())
        .child(
            Element::row()
                .gap(16.0)
                .child(weight_sample(ui, t, "Regular", Weight::Regular))
                .child(weight_sample(ui, t, "Medium", Weight::Medium))
                .child(weight_sample(ui, t, "Semibold", Weight::Semibold))
                .child(weight_sample(ui, t, "Bold", Weight::Bold)),
        )
}

fn type_row(ui: &Ui, t: &Theme, name: &str, sample: &str, size: f32, weight: Weight, spec: &str) -> Element {
    Element::row()
        .align(Align::Center)
        .gap(14.0)
        .child(Element::text(name, TextStyle::new(11.5, Weight::Medium, t.text_faint).line_height(16.0)).w(64.0))
        .child(ui.text(sample, &TextStyle::new(size, weight, t.text).line_height(size * 1.45)))
        .child(ui.spacer())
        .child(Element::text(spec, TextStyle::new(11.0, Weight::Regular, t.text_faint).line_height(16.0)))
}

fn weight_sample(ui: &Ui, t: &Theme, label: &str, weight: Weight) -> Element {
    Element::col()
        .gap(4.0)
        .grow(1.0)
        .child(ui.text("Aa 字体", &TextStyle::new(19.0, weight, t.text_soft).line_height(26.0)))
        .child(Element::text(label, TextStyle::new(10.5, Weight::Regular, t.text_faint).line_height(14.0)))
}

// ---------------------------------------------------------------------------
// 按钮
// ---------------------------------------------------------------------------

fn buttons_card(ui: &Ui, theme: &Theme) -> Element {
    let t = theme;
    ui.card()
        .gap(14.0)
        .child(card_head(ui, "按钮", "6 变体 / 4 尺寸", t))
        .child(ui.divider())
        .child(
            Element::row()
                .gap(10.0)
                .align(Align::Center)
                .child(ui.button("b1", "开始构建", Variant::Primary))
                .child(ui.button("b2", "次要操作", Variant::Secondary))
                .child(ui.button("b3", "幽灵", Variant::Ghost)),
        )
        .child(
            Element::row()
                .gap(10.0)
                .align(Align::Center)
                .child(ui.button("b4", "强调", Variant::Subtle))
                .child(ui.button("b5", "删除", Variant::Danger))
                .child(ui.spacer())
                .child(
                    Element::row()
                        .gap(4.0)
                        .align(Align::Center)
                        .child(ui.text("Link", &TextStyle::new(13.0, Weight::Semibold, t.accent).line_height(20.0)))
                        .child(Element::icon(&icons::ARROW_RIGHT, 13.0, t.accent)),
                ),
        )
        .child(ui.divider())
        .child(
            Element::row()
                .gap(10.0)
                .align(Align::Center)
                .child(ui.button_sized("b6", "Small", Variant::Secondary, ButtonSize::Sm, None))
                .child(ui.button_sized("b7", "Medium", Variant::Secondary, ButtonSize::Md, None))
                .child(ui.button_sized("b8", "Large", Variant::Primary, ButtonSize::Lg, Some(&icons::ZAP)))
                .child(ui.spacer())
                .child(ui.icon_button("b9", &icons::PLUS, Variant::Primary, 38.0))
                .child(ui.icon_button("b10", &icons::HEART, Variant::Secondary, 38.0)),
        )
        .child(ui.divider())
        .child(ui.caption("INTERACTION STATES · 交互态"))
        .child(
            Element::row()
                .gap(10.0)
                .align(Align::Center)
                .child(ui.button("btn-hover", "Hover", Variant::Primary))
                .child(ui.button("btn-press", "Pressed", Variant::Primary))
                .child(ui.button("btn-focus", "Focus", Variant::Secondary))
                .child(ui.button("b12", "Disabled", Variant::Secondary).opacity(0.45)),
        )
}

// ---------------------------------------------------------------------------
// 表单
// ---------------------------------------------------------------------------

fn forms_card(ui: &Ui, theme: &Theme) -> Element {
    let t = theme;
    ui.card()
        .gap(14.0)
        .child(card_head(ui, "表单", "9 类控件", t))
        .child(ui.divider())
        .child(
            Element::row()
                .gap(10.0)
                .child(ui.text_field("field", "搜索组件…", None, Some(&icons::SEARCH)))
                .child(ui.text_field("field-focus", "", Some("Gesso"), None).grow(1.0)),
        )
        .child(
            Element::row()
                .gap(16.0)
                .align(Align::Center)
                .child(ui.toggle("tg1", true))
                .child(ui.toggle("tg2", false))
                .child(ui.vdivider(22.0))
                .child(ui.checkbox("ck1", "启用动效", true))
                .child(ui.checkbox("ck2", "减少动效", false)),
        )
        .child(
            Element::row()
                .gap(16.0)
                .align(Align::Center)
                .child(ui.radio("rd1", "跟随系统", true))
                .child(ui.radio("rd2", "始终浅色", false))
                .child(ui.spacer())
                .child(ui.badge_dot("自动保存", Tone::Success)),
        )
        .child(ui.divider())
        .child(
            Element::col()
                .gap(8.0)
                .child(
                    Element::row()
                        .align(Align::Center)
                        .child(ui.caption("圆角半径 · RADIUS"))
                        .child(ui.spacer())
                        .child(ui.text("28 px", &TextStyle::new(12.0, Weight::Semibold, t.accent).line_height(16.0))),
                )
                .child(ui.slider("sl1", 0.42)),
        )
        .child(ui.divider())
        .child(
            Element::row()
                .align(Align::Center)
                .gap(12.0)
                .child(ui.caption("分段控件"))
                .child(ui.spacer())
                .child(ui.segmented(&["7 天", "30 天", "90 天"], 1, "sg1")),
        )
        .child(
            Element::row()
                .align(Align::Center)
                .gap(12.0)
                .child(ui.caption("快捷键"))
                .child(ui.spacer())
                .child(ui.keycap("Ctrl"))
                .child(ui.keycap("K")),
        )
}

// ---------------------------------------------------------------------------
// 数据
// ---------------------------------------------------------------------------

fn data_card(ui: &Ui, theme: &Theme) -> Element {
    let t = theme;
    ui.card()
        .gap(14.0)
        .child(card_head(ui, "数据", "图表 / 指标", t))
        .child(ui.divider())
        .child(
            Element::row()
                .gap(12.0)
                .child(
                    ui.panel()
                        .pad(14.0)
                        .gap(6.0)
                        .grow(1.0)
                        .child(ui.caption("本月营收"))
                        .child(ui.text("¥128,430", &TextStyle::new(22.0, Weight::Bold, t.text).line_height(28.0).tracking(-0.4)))
                        .child(ui.sparkline(&[6.0, 9.0, 7.0, 12.0, 10.0, 15.0, 13.0, 18.0], 38.0, Tone::Accent)),
                )
                .child(
                    ui.panel()
                        .pad(14.0)
                        .gap(6.0)
                        .grow(1.0)
                        .child(ui.caption("活跃项目"))
                        .child(ui.text("32", &TextStyle::new(22.0, Weight::Bold, t.text).line_height(28.0).tracking(-0.4)))
                        .child(ui.sparkline(&[12.0, 10.0, 13.0, 11.0, 15.0, 14.0, 17.0, 16.0], 38.0, Tone::Success)),
                ),
        )
        .child(
            Element::row()
                .gap(18.0)
                .align(Align::Center)
                .child(ui.donut(
                    &[(0.46, t.accent), (0.28, t.accent_2), (0.16, t.info), (0.10, t.text_faint.alpha(0.75))],
                    126.0,
                    "24.6k",
                    "总访问",
                ))
                .child(
                    Element::col()
                        .gap(9.0)
                        .grow(1.0)
                        .child(legend(ui, t, "直接访问", "46%", t.accent))
                        .child(legend(ui, t, "自然搜索", "28%", t.accent_2))
                        .child(legend(ui, t, "社交媒体", "16%", t.info))
                        .child(legend(ui, t, "其他来源", "10%", t.text_faint.alpha(0.75))),
                ),
        )
        .child(ui.divider())
        .child(
            Element::col()
                .gap(10.0)
                .child(progress_row(ui, t, "设计系统覆盖率", 0.82, t.accent))
                .child(progress_row(ui, t, "组件测试通过率", 0.94, t.success)),
        )
}

fn legend(ui: &Ui, t: &Theme, name: &str, value: &str, color: Color) -> Element {
    Element::row()
        .gap(8.0)
        .align(Align::Center)
        .child(Element::stack().size(8.0, 8.0).radius(4.0).fill(color))
        .child(ui.text(name, &TextStyle::new(12.5, Weight::Regular, t.text_soft).line_height(18.0)))
        .child(ui.spacer())
        .child(ui.text(value, &TextStyle::new(12.5, Weight::Semibold, t.text).line_height(18.0)))
}

fn progress_row(ui: &Ui, t: &Theme, name: &str, v: f32, color: Color) -> Element {
    Element::col()
        .gap(7.0)
        .child(
            Element::row()
                .align(Align::Center)
                .child(ui.text(name, &TextStyle::new(12.0, Weight::Medium, t.text_soft).line_height(16.0)))
                .child(ui.spacer())
                .child(ui.text(&format!("{:.0}%", v * 100.0), &TextStyle::new(12.0, Weight::Semibold, t.text).line_height(16.0))),
        )
        .child(Element::stack().h(7.0).shape(move |canvas: &mut Canvas, rect: Rect, _ctx: &DrawCtx| {
            canvas.fill_round_rect(rect, Radius::all(3.5), &Paint::Solid(color.alpha(0.14)));
            canvas.fill_round_rect(
                Rect::new(rect.x, rect.y, rect.w * v, rect.h),
                Radius::all(3.5),
                &Paint::Solid(color),
            );
        }))
}

// ---------------------------------------------------------------------------
// 反馈
// ---------------------------------------------------------------------------

fn feedback_card(ui: &Ui, theme: &Theme) -> Element {
    let t = theme;
    ui.card()
        .gap(14.0)
        .child(card_head(ui, "反馈", "Toast / Alert", t))
        .child(ui.divider())
        .child(ui.toast("模板已保存到本地", &icons::CHECK, Tone::Success))
        .child(ui.alert("同步已完成", "共 24 个组件、8 个令牌被更新。", Tone::Success, &icons::CHECK))
        .child(ui.alert("即将弃用", "Variant::Link 将在 v0.2 移除。", Tone::Warning, &icons::BELL))
        .child(ui.divider())
        .child(ui.caption("TONES · 语义色"))
        .child(
            Element::row()
                .gap(8.0)
                .align(Align::Center)
                .child(ui.badge("Accent", Tone::Accent))
                .child(ui.badge("Success", Tone::Success))
                .child(ui.badge("Warning", Tone::Warning))
                .child(ui.badge("Danger", Tone::Danger))
                .child(ui.badge("Info", Tone::Info)),
        )
        .child(
            Element::row()
                .gap(8.0)
                .align(Align::Center)
                .child(ui.tooltip("这是一条提示"))
                .child(ui.chip("chip-1", "可选中", false))
                .child(ui.chip("chip-2", "已选中", true))
                .child(ui.spacer())
                .child(ui.counter_badge(9)),
        )
}

// ---------------------------------------------------------------------------
// 导航
// ---------------------------------------------------------------------------

fn nav_card(ui: &Ui, theme: &Theme) -> Element {
    let t = theme;
    ui.card()
        .gap(14.0)
        .child(card_head(ui, "导航", "Tabs / List", t))
        .child(ui.divider())
        .child(
            Element::col()
                .gap(2.0)
                .child(ui.nav_item("nv1", &icons::GRID, "总览", true, None))
                .child(ui.nav_item("nav-hover", &icons::CHART, "分析", false, None))
                .child(ui.nav_item("nv3", &icons::LAYERS, "组件库", false, Some(12)))
                .child(ui.nav_item("nv4", &icons::USERS, "团队", false, None)),
        )
        .child(ui.tabs(&["概览", "活动", "设置"], 0, "tb"))
        .child(ui.breadcrumb(&["工作台", "设计系统", "组件"]))
        .child(
            Element::row()
                .align(Align::Center)
                .gap(10.0)
                .child(ui.avatar_with_status("陈", t.accent, t.accent_2, 36.0, true))
                .child(
                    Element::col()
                        .gap(2.0)
                        .grow(1.0)
                        .child(ui.text("陈默", &TextStyle::new(13.0, Weight::Semibold, t.text).line_height(18.0)))
                        .child(ui.text("维护者 · 在线", &TextStyle::new(11.5, Weight::Regular, t.text_muted).line_height(15.0))),
                )
                .child(ui.badge("Admin", Tone::Accent)),
        )
        .child(ui.divider())
        .child(ui.list_row("lr1", &icons::MAIL, "新消息", "3 位协作者提到了你", ui.badge("NEW", Tone::Accent)))
}

fn icons_card(ui: &Ui, theme: &Theme) -> Element {
    let t = theme;
    let icons_list: Vec<&'static Icon> = vec![
        &icons::HOME,
        &icons::GRID,
        &icons::CHART,
        &icons::TREND,
        &icons::FOLDER,
        &icons::LAYERS,
        &icons::CALENDAR,
        &icons::MAIL,
        &icons::USER,
        &icons::USERS,
        &icons::BELL,
        &icons::SEARCH,
        &icons::FILTER,
        &icons::STAR,
        &icons::HEART,
        &icons::ZAP,
        &icons::SHIELD,
        &icons::COPY,
    ];
    let mut grid = Element::col().gap(10.0);
    for chunk in icons_list.chunks(9) {
        let mut row = Element::row().gap(10.0);
        for ic in chunk {
            row = row.child(
                Element::stack()
                    .size(42.0, 42.0)
                    .radius(12.0)
                    .center()
                    .bg(Background::new(Paint::Solid(t.surface_2)).radius(12.0).border(1.0, t.border))
                    .child(Element::icon(ic, 19.0, t.text_soft)),
            );
        }
        grid = grid.child(row);
    }
    ui.card().gap(14.0).child(card_head(ui, "图标", "18 / 24px", t)).child(grid)
}

fn palette_card(ui: &Ui, theme: &Theme) -> Element {
    let t = theme;
    let colors = [
        ("Brand", t.accent),
        ("Violet", t.accent_2),
        ("Success", t.success),
        ("Warning", t.warning),
        ("Danger", t.danger),
        ("Info", t.info),
        ("Surface", t.surface),
        ("Sunken", t.surface_2),
    ];
    let mut rows = Element::col().gap(12.0);
    for chunk in colors.chunks(4) {
        let mut row = Element::row().gap(10.0);
        for (name, c) in chunk {
            row = row.child(
                Element::col()
                    .gap(6.0)
                    .grow(1.0)
                    .child(swatch(*c, 44.0, 12.0))
                    .child(Element::text(name, TextStyle::new(11.0, Weight::Medium, t.text_soft).line_height(14.0)))
                    .child(Element::text(&c.hex_string(), TextStyle::new(10.0, Weight::Regular, t.text_faint).line_height(13.0))),
            );
        }
        rows = rows.child(row);
    }
    ui.card().gap(14.0).child(card_head(ui, "色板", "语义化令牌", t)).child(rows)
}

fn elevation_card(ui: &Ui, theme: &Theme) -> Element {
    let t = theme;
    let mut row = Element::row().gap(14.0);
    // 演示时按同一比例收一档，避免大模糊互相糊在一起
    let shrink = |sh: Shadow| Shadow::new(sh.color.alpha(sh.color.a * 0.9), sh.blur * 0.4, sh.dx, sh.dy * 0.4);
    for (name, sh) in [
        ("sm", shrink(t.shadow_1)),
        ("md", shrink(t.shadow_2)),
        ("lg", shrink(t.shadow_3)),
        ("xl", shrink(t.shadow_4)),
    ] {
        row = row.child(
            Element::col()
                .gap(10.0)
                .align(Align::Center)
                .grow(1.0)
                .child(
                    Element::stack()
                        .size(56.0, 56.0)
                        .radius(16.0)
                        .bg(Background::new(Paint::Solid(t.surface)).radius(16.0).shadow(sh).border(1.0, t.border)),
                )
                .child(Element::text(name, TextStyle::new(11.0, Weight::Medium, t.text_faint).line_height(14.0).align(TextAlign::Center))),
        );
    }
    ui.card()
        .gap(14.0)
        .child(card_head(ui, "阴影与圆角", "4 级高度", t))
        .child(ui.panel().pad(16.0).bg(Background::new(Paint::Solid(t.bg)).radius(t.radius_md)).child(row))
        .child(
            Element::row()
                .gap(10.0)
                .align(Align::Center)
                .child(ui.caption("圆角"))
                .child(round_bar(t, 4.0))
                .child(round_bar(t, 8.0))
                .child(round_bar(t, 12.0))
                .child(round_bar(t, 16.0))
                .child(round_bar(t, 999.0)),
        )
}


fn rules_card(ui: &Ui, theme: &Theme) -> Element {
    let t = theme;
    let items = [
        ("令牌先行", "颜色、间距、圆角、阴影全部走 Theme，不写魔法值"),
        ("声明式布局", "Row / Column / Stack + flex，同构描述任意尺寸"),
        ("零依赖", "字体、PNG、deflate 全在库内，只依赖 std"),
    ];
    let mut col = Element::col().gap(10.0);
    for (title, desc) in items {
        col = col.child(
            Element::row()
                .align(Align::Start)
                .gap(10.0)
                .child(
                    Element::stack()
                        .size(18.0, 18.0)
                        .radius(9.0)
                        .center()
                        .bg(Background::new(Paint::Solid(t.accent_soft)).radius(9.0))
                        .child(Element::icon(&icons::CHECK, 11.0, t.accent)),
                )
                .child(
                    Element::col()
                        .gap(1.0)
                        .grow(1.0)
                        .child(ui.text(title, &TextStyle::new(12.5, Weight::Semibold, t.text).line_height(17.0)))
                        .child(ui.text(desc, &TextStyle::new(11.5, Weight::Regular, t.text_muted).line_height(16.0))),
                ),
        );
    }
    ui.card().gap(14.0).child(card_head(ui, "约定", "3 条", t)).child(col)
}


// ---------------------------------------------------------------------------
// 树形 / AI
// ---------------------------------------------------------------------------

fn tree_card(ui: &Ui, theme: &Theme) -> Element {
    let t = theme;
    let files = TreeNode::new("src", "src")
        .icon(&icons::FOLDER)
        .open(true)
        .child(TreeNode::new("ai", "ai.rs").badge("new", Tone::Success))
        .child(TreeNode::new("canvas", "canvas.rs"))
        .child(TreeNode::new("layout", "layout.rs"))
        .child(TreeNode::new("tree", "tree.rs").badge("new", Tone::Success))
        .child(
            TreeNode::new("platform", "platform")
                .open(true)
                .child(TreeNode::new("x11", "x11.rs"))
                .child(TreeNode::new("win32", "win32.rs")),
        );
    let docs = TreeNode::new("docs", "docs")
        .icon(&icons::FOLDER)
        .open(true)
        .child(TreeNode::new("guide", "GUIDE.md"))
        .child(TreeNode::new("guide-en", "GUIDE.en.md"))
        .child(TreeNode::new("legacy", "旧版手册.md").dim(true));

    ui.card()
        .gap(12.0)
        .child(card_head(ui, "树形", "展开 / 引导线 / 下标 key", t))
        .child(ui.divider())
        .child(ui.tree().root(files).row_height(28.0).hover_keys("tree.").selected(Some("0.3")).build())
        .child(ui.divider())
        .child(ui.tree().root(docs).row_height(28.0).hover_keys("tree2.").indent(16.0).build())
        .child(
            Element::row()
                .gap(10.0)
                .child(gesso::tree::tree_status("已同步", Tone::Success, *ui))
                .child(gesso::tree::tree_status("2 待审", Tone::Warning, *ui)),
        )
}

fn ai_card(ui: &Ui, theme: &Theme) -> Element {
    let t = theme;
    let state = AiState {
        messages: vec![
            ChatMessage::user("把这一段改得更克制"),
            ChatMessage::assistant("已按 12 号字重写，删掉两个形容词，句长从 34 字压到 21 字。"),
            ChatMessage::assistant("需要再看一版对比吗"),
        ],
        status: Status::Streaming,
        draft: "再短一点".to_string(),
        system: None,
        suggestions: vec!["更短".to_string(), "更正式".to_string()],
        tokens: Some(96),
    };
    ui.card()
        .gap(12.0)
        .child(card_head(ui, "AI", "面板 / 流式 / 快捷入口", t))
        .child(ui.divider())
        .child(
            ui.ai_panel()
                .header(false)
                .state(&state)
                .size(400.0, 300.0)
                .build(),
        )
        .child(
            Element::row()
                .gap(8.0)
                .align(Align::Center)
                .child(ui.ai_action("ai.g", "让 AI 重写"))
                .child(ui.ai_badge("qwen3:4b", true)),
        )
}

fn footer(ui: &Ui, theme: &Theme) -> Element {
    let t = theme;
    Element::row()
        .align(Align::Center)
        .gap(10.0)
        .child(Element::icon(&icons::SPARKLE, 14.0, t.text_faint))
        .child(
            Element::text(
                "Gesso · 0.1.0 · MIT / Apache-2.0 · 纯 std 实现，无外部依赖",
                TextStyle::new(11.5, Weight::Regular, t.text_faint).line_height(16.0),
            ),
        )
        .child(ui.spacer())
        .child(
            Element::text(
                "软件光栅器 + TrueType 字形栅格化 · @2x 输出",
                TextStyle::new(11.5, Weight::Regular, t.text_faint).line_height(16.0),
            ),
        )
}

fn round_bar(t: &Theme, r: f32) -> Element {
    Element::row()
        .h(26.0)
        .grow(1.0)
        .bg(Background::new(Paint::Solid(t.surface_3)).radius(r).border(1.0, t.border))
}
