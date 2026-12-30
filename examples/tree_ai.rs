// SPDX-License-Identifier: MIT OR Apache-2.0
// SPDX-FileCopyrightText: 2026 The Gesso Authors
//! 树形控件 + AI 控件：出图（默认）与可交互真窗口（`--live`）。
//!
//! ```bash
//! cargo run --release --example tree_ai              # 输出 screenshots/gesso-{tree,ai}.png
//! cargo run --release --example tree_ai -- --live     # 真窗口：点文件夹展开/收起
//! ```

use std::collections::HashSet;
use std::sync::Mutex;

use gesso::app::{App, Event, Key, State};
use gesso::prelude::*;
use gesso::tree;
use gesso::ai;
use gesso::layout;
use gesso::platform;

// 交互状态：展开的节点（下标路径）与选中项
static OPEN: Mutex<Option<HashSet<String>>> = Mutex::new(None);
static SEL: Mutex<Option<String>> = Mutex::new(None);

fn open_set() -> HashSet<String> {
    let mut g = OPEN.lock().unwrap();
    if g.is_none() {
        let mut s = HashSet::new();
        for p in ["0", "0.0", "0.2"] {
            s.insert(p.to_string());
        }
        *g = Some(s);
    }
    g.clone().unwrap()
}

fn store(s: HashSet<String>) {
    *OPEN.lock().unwrap() = Some(s);
}

fn project() -> TreeNode {
    TreeNode::new("gesso", "gesso")
        .icon(&icons::FOLDER)
        .child(
            TreeNode::new("src", "src")
                .icon(&icons::FOLDER)
                .child(TreeNode::new("ai", "ai.rs").badge("new", Tone::Success))
                .child(TreeNode::new("app", "app.rs"))
                .child(TreeNode::new("canvas", "canvas.rs"))
                .child(TreeNode::new("element", "element.rs"))
                .child(TreeNode::new("image", "image.rs").badge("new", Tone::Success))
                .child(TreeNode::new("inflate", "inflate.rs"))
                .child(TreeNode::new("render", "render.rs"))
                .child(TreeNode::new("table", "table.rs"))
                .child(TreeNode::new("tree", "tree.rs").badge("new", Tone::Success))
                .child(TreeNode::new("widgets", "widgets.rs")),
        )
        .child(
            TreeNode::new("examples", "examples")
                .icon(&icons::FOLDER)
                .child(TreeNode::new("gallery", "gallery.rs"))
                .child(TreeNode::new("window", "window.rs"))
                .child(TreeNode::new("tree_ai", "tree_ai.rs").badge("new", Tone::Success)),
        )
        .child(
            TreeNode::new("docs", "文档")
                .icon(&icons::FOLDER)
                .child(TreeNode::new("guide", "GUIDE.md"))
                .child(TreeNode::new("guide-en", "GUIDE.en.md")),
        )
        .child(TreeNode::new("zip", "gesso-0.1.0.zip").dim(true))
}

fn team() -> Vec<TreeNode> {
    vec![
        TreeNode::new("design", "设计系统")
            .icon(&icons::LAYERS)
            .open(true)
            .child(TreeNode::new("tokens", "设计令牌").badge("12", Tone::Neutral))
            .child(TreeNode::new("icons", "图标集").badge("34", Tone::Neutral))
            .child(
                TreeNode::new("components", "控件")
                    .open(true)
                    .child(TreeNode::new("table", "表格").badge("13", Tone::Neutral))
                    .child(TreeNode::new("tree", "树").badge("1", Tone::Accent))
                    .child(TreeNode::new("ai", "AI 面板").badge("1", Tone::Accent)),
            ),
    ]
}

fn view_tree(ui: &Ui, st: &State) -> Element {
    let t = ui.theme;
    let sel = SEL.lock().unwrap().clone();
    let open = open_set();

    let explorer = Element::col()
        .w(320.0)
        .gap(10.0)
        .pad(14.0)
        .radii(Radius::all(t.radius_lg))
        .bg(Background::new(Paint::Solid(t.surface)).radii(Radius::all(t.radius_lg)))
        .border(1.0, t.hairline())
        .child(
            Element::row()
                .align(Align::Center)
                .gap(8.0)
                .child(ui.caption("资源管理器"))
                .child(ui.spacer())
                .child(ui.counter_badge(15)),
        )
        .child(
            ui.tree()
                .root(project())
                .row_height(28.0)
                .hover_keys("tree.")
                .selected(sel.as_deref())
                .expanded(move |p| open.contains(p))
                .build(),
        );

    let forest = Element::col()
        .w(300.0)
        .gap(10.0)
        .pad(14.0)
        .radii(Radius::all(t.radius_lg))
        .bg(Background::new(Paint::Solid(t.surface)).radii(Radius::all(t.radius_lg)))
        .border(1.0, t.hairline())
        .child(ui.caption("多根 · 深色语义"))
        .child(ui.tree().nodes(team()).row_height(28.0).hover_keys("forest.").build())
        .child(
            Element::row()
                .gap(10.0)
                .child(tree::tree_status("已同步", Tone::Success, *ui))
                .child(tree::tree_status("2 待审", Tone::Warning, *ui))
                .child(tree::tree_status("1 冲突", Tone::Danger, *ui)),
        );

    Element::col()
        .w(st.width)
        .pad(24.0)
        .gap(14.0)
        .fill(t.bg)
        .child(ui.h2("树形控件"))
        .child(ui.body_sm("点文件夹展开/收起，点文件选中；缩进引导线跟着层级走"))
        .child(Element::row().gap(14.0).align(Align::Start).child(explorer).child(forest))
}

fn shot_tree() {
    let theme = Theme::light();
    let fonts = Fonts::load_system();
    let scene = Scene::new();
    let ui = Ui::new(&theme, &fonts, &scene);
    let st = State {
        pointer: Point::new(-100.0, -100.0),
        hover: None,
        press: None,
        clicked: None,
        focus: None,
        wheel: 0.0,
        frames: 0,
        width: 680.0,
        height: 300.0,
    };
    let mut root = view_tree(&ui, &st);
    let h = layout::measure_height(&mut root, 680.0, &fonts, 2.0);
    let c = render(&theme, &fonts, &scene, &mut root, 680.0, h, 2.0);
    c.save_png("screenshots/gesso-tree.png").unwrap();
    println!("树：{}×{}", c.width, c.height);

    // 命中验证：拿第 3 行（src）、第 4 行（ai.rs）的 key
    for (label, y) in [("gesso", 130.0), ("src", 158.0), ("ai.rs", 186.0), ("zip", 438.0)] {
        let k = layout::hit_test_key(&root, Point::new(60.0, y));
        println!("  hit y={y:<6} → {k:?}   ({label})");
    }
    println!("  path_of_key(\"tree.0.1\") = {:?}", tree::path_of_key("tree.0.1"));
    println!("  parse_path(\"0.1.2\") = {:?}", tree::parse_path("0.1.2"));
}

fn ai_messages() -> Vec<ChatMessage> {
    vec![
        ChatMessage::system("会话开始 · 上下文 3 条"),
        ChatMessage::user("把 docs 里的 GUIDE 拆成中英两份目录，顺便检查有没有过时的 API"),
        ChatMessage::tool("read GUIDE.md · 1239 行"),
        ChatMessage::assistant(
            "已按 17 个章节对齐，发现两处过时描述：11.4 还写着\"Event 里没有 Key 变体\"，9.2 的绘制表少了 draw_image。其余 14 处 API 名称与源码一致。",
        ),
        ChatMessage::user("那就都改，再补一节位图"),
    ]
}

fn view_ai(ui: &Ui, st: &State, streaming: bool) -> Element {
    let t = ui.theme;
    let mut msgs = ai_messages();
    if streaming {
        msgs.push(ChatMessage::assistant("已经补上 §9.6 位图一节，把"));
    }
    let state = AiState {
        messages: msgs,
        status: if streaming { Status::Streaming } else { Status::Idle },
        draft: if streaming { "继续，再补个例子".to_string() } else { String::new() },
        system: None,
        suggestions: vec!["补一个示例".to_string(), "检查英文版".to_string(), "导出 zip".to_string()],
        tokens: Some(1284),
    };

    let panel = ui
        .ai_panel()
        .title("Gesso Copilot")
        .model("qwen3:4b", true)
        .state(&state)
        .size(430.0, 520.0)
        .build();

    let panel2 = ui
        .ai_panel()
        .title("还没有对话")
        .model("gpt-4o-mini", false)
        .size(330.0, 520.0)
        .status(Status::Idle)
        .suggestions(&["这块怎么做".to_string(), "给我个例子".to_string()].iter().map(|s| s.as_str()).collect::<Vec<_>>().as_slice())
        .build();

    Element::col()
        .w(st.width)
        .pad(24.0)
        .gap(14.0)
        .fill(t.bg)
        .child(ui.h2("AI 控件"))
        .child(ui.body_sm("面板 / 流式光标 / 思考中 / 建议片 / 模型徽章 + 一行接入任意 OpenAI 协议端点"))
        .child(
            Element::row()
                .gap(14.0)
                .align(Align::Start)
                .child(panel)
                .child(
                    Element::col()
                        .gap(14.0)
                        .child(panel2)
                        .child(
                            Element::col()
                                .gap(8.0)
                                .pad(14.0)
                                .w(330.0)
                                .radii(Radius::all(t.radius_lg))
                                .bg(Background::new(Paint::Solid(t.surface)).radii(Radius::all(t.radius_lg)))
                                .border(1.0, t.hairline())
                                .child(ui.caption("快捷入口"))
                                .child(ui.ai_action("ai.action", "让 AI 改写这段话"))
                                .child(
                                    Element::row()
                                        .gap(6.0)
                                        .child(ui.ai_suggestion("s0", "总结变更"))
                                        .child(ui.ai_suggestion("s1", "写文档")),
                                )
                                .child(ui.divider())
                                .child(ui.caption("思考中 / 出错"))
                                .child(ai::thinking(*ui))
                                .child(ai::error_row(*ui, "HTTP 401 · 检查 api_key 是否过期")),
                        ),
                ),
        )
}

fn shot_ai() {
    let theme = Theme::dark();
    let fonts = Fonts::load_system();
    let scene = {
        let mut sc = Scene::new();
        sc.time = 0.42;
        sc
    };
    let ui = Ui::new(&theme, &fonts, &scene);
    let st = State {
        pointer: Point::new(-100.0, -100.0),
        hover: None,
        press: None,
        clicked: None,
        focus: None,
        wheel: 0.0,
        frames: 0,
        width: 830.0,
        height: 300.0,
    };
    let mut root = view_ai(&ui, &st, true);
    let h = layout::measure_height(&mut root, 830.0, &fonts, 2.0);
    let c = render(&theme, &fonts, &scene, &mut root, 830.0, h, 2.0);
    c.save_png("screenshots/gesso-ai.png").unwrap();
    println!("AI：{}×{}", c.width, c.height);
}

fn live() {
    let mut app = App::new(
        1000.0,
        560.0,
        1.0,
        Theme::light(),
        Fonts::load_system(),
        |ui: &Ui, st: &State| {
            let sel = SEL.lock().unwrap().clone();
            let set = open_set();
            let tree_el = ui
                .tree()
                .root(project())
                .row_height(28.0)
                .hover_keys("tree.")
                .selected(sel.as_deref())
                .expanded(move |p| set.contains(p))
                .build();
            Element::col()
                .size(st.width, st.height)
                .pad(24.0)
                .gap(12.0)
                .fill(ui.theme.bg)
                .child(ui.h2("树：点一下试试"))
                .child(ui.body_sm("点文件夹展开 / 收起，点文件选中；也可以用方向键 Space 回车（示例只处理点击）"))
                .child(tree_el)
        },
    );
    // 用 Backspace 收起全部，方便反复试
    app.on_key(|k| {
        if let Key::Escape = k {
            let mut s = HashSet::new();
            s.insert("0".to_string());
            store(s);
        }
    });
    app.render();

    let mut backend = match platform::open(1000, 560, "Gesso · 树形控件") {
        Some(b) => b,
        None => {
            eprintln!("没有可用的窗口后端");
            return;
        }
    };
    loop {
        for ev in backend.pump() {
            match &ev {
                Event::Down(_, _) => {
                    if let Some(k) = app.state.hover.clone() {
                        if let Some(path) = k.strip_prefix("tree.") {
                            let mut set = open_set();
                            if set.contains(path) {
                                set.remove(path);
                            } else {
                                set.insert(path.to_string());
                            }
                            store(set);
                            *SEL.lock().unwrap() = Some(path.to_string());
                            println!("click {k} → open={:?}", open_set().len());
                        }
                    }
                }
                Event::Close => return,
                _ => {}
            }
            app.dispatch(ev);
        }
        let c = app.render();
        backend.present(&c);
        std::thread::sleep(std::time::Duration::from_millis(16));
    }
}

fn main() {
    if std::env::args().any(|a| a == "--live") {
        live();
        return;
    }
    shot_tree();
    shot_ai();
}
