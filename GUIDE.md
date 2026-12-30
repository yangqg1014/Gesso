# Gesso 开发者指南

> 面向**使用这个框架写界面的人**。想看设计取舍与截图，读 `README.md`；想知道每个函数的确切签名，读第 16 节或直接看源码。
>
> 版本：0.1.0 ｜ MSRV 1.70 ｜ 依赖：**0 个** ｜ 许可：MIT OR Apache-2.0
>
> 🌐 English version: [`GUIDE.en.md`](GUIDE.en.md)

本文所有代码都来自 `examples/guide.rs`（能 `cargo run` 跑通并出图），第 9 节的自绘例子另有 `examples/snippets.rs` 专门校验，不是伪代码。

---

## 目录

1. [它是什么，什么时候该用](#1-它是什么什么时候该用)
2. [引入项目](#2-引入项目)
3. [心智模型](#3-心智模型)
4. [第一个界面](#4-第一个界面)
5. [布局](#5-布局)
6. [文本与字体](#6-文本与字体)
7. [主题与设计令牌](#7-主题与设计令牌)
8. [控件速查](#8-控件速查)
9. [自绘：自定义控件](#9-自绘自定义控件)
10. [表格](#10-表格)
11. [交互运行时](#11-交互运行时)
12. [窗口后端与接自己的宿主](#12-窗口后端与接自己的宿主)
13. [出图与集成](#13-出图与集成)
14. [常见坑（现象 → 原因 → 解法）](#14-常见坑现象--原因--解法)
15. [性能与调试](#15-性能与调试)
16. [API 索引](#16-api-索引)
17. [图标清单](#17-图标清单)

---

## 1. 它是什么，什么时候该用

Gesso 是一个**纯 `std` 实现的声明式 UI 工具包**。你描述一棵 `Element` 树，它负责布局、栅格化文字、画像素，最后交给画布（PNG 文件，或者一个真窗口）。

| 你可能想做的事 | Gesso 支持方式 |
| --- | --- |
| 把界面渲染成设计稿级 PNG（2×/3×） | `render()` + `canvas.save_png()` ✅ |
| 长图 / 详情页（高度自适应内容） | `measure_height()` 先量再画 ✅ |
| 桌面 App（真窗口、能点能滚） | `app::App` + `platform::run()` ✅ |
| 嵌进 wgpu / SDL / 自己的渲染管线 | 只取 `canvas.data()` 的 RGBA 缓冲 ✅ |
| 复杂文本编辑、IME、无障碍树 | ❌ 不做（`text_field` 只画，不收键盘） |
| 上万节点的深层表格/树 | 表格有虚拟滚动；其他控件要自己控制规模 ⚠️ |

一句话判断：**你要的是"画得准、画得好看，且不想为了一个卡片引入 300 个 crate"，用它；你要的是成熟应用框架，用 egui / iced。**

---

## 2. 引入项目

```toml
# Cargo.toml
[dependencies]
gesso = { path = "../gesso" }        # 或以后从 crates.io 拉
```

```rust
use gesso::prelude::*;
```

`prelude` 里有：`Canvas` `Color` `Element` `Dir` `Align` `Justify` `Content` `Scene` `Point` `Rect` `Size` `Radius` `EdgeInsets` `Paint` `Background` `Border` `Shadow` `stop` `Theme` `Tone` `space` `motion` `Fonts` `TextStyle` `Weight` `TextAlign` `Ui` `Variant` `ButtonSize` `Icon` `icons` `render` `render_on` `paint` `DrawCtx` `layout` `hit_test` `Table` `Cell` `ColumnWidth` `SortDir` `glass` `gradient_title` `swatch` `Image`。

运行时和窗口后端**不在** prelude 里（大多数纯出图场景用不上），按需显式引入：

```rust
use gesso::app::{App, Event, State};
use gesso::platform;
```

> ⚠️ **一定要 `--release`**。逐像素光栅化在 debug 下慢几十倍，一张 2× 大图能差 30 秒。

---

## 3. 心智模型

三个概念，记住就能用：

**① 视图是一棵树，不是对象。** 没有 `Widget` trait、没有 `impl`、没有生命周期。`Element` 是普通结构体，用链式方法改字段：

```rust
let el = Element::row()          // 方向：Row / Column / Stack
    .h(40.0)                     // 布局
    .pad_xy(12.0, 0.0)           // 内边距
    .gap(8.0)                    // 子元素间距
    .radius(10.0)                // 背景圆角
    .fill(theme.surface_2)       // 背景填充
    .key("my-row")               // 交互 key（可选）
    .child(ui.body("hi"));       // 子元素
```

**② 渲染是一条直线**，没有 diff、没有调度、没有脏标记：

```
构造 Element 树 → measure（量尺寸）→ arrange（定位置）→ paint（画像素）
```

`render()` 每次都会把整棵树重新量一遍、画一遍。所以"改状态"= 重新构造这棵树。

**③ 交互态是数据，不是回调。** `Scene` 里只记"谁在 hover / 谁按下了 / 谁聚焦"，控件自己根据它算颜色：

```rust
let scene = Scene::new().hover(&["btn"]).at(0.5);   // 静态稿：假装鼠标停在 btn 上
```

真实运行时由 `App` 帮你往 `Scene` 里填（见第 11 节）。这意味着**同一份控件代码，既能出静态设计稿，也能跑交互**。

---

## 4. 第一个界面

```rust
use gesso::prelude::*;

fn main() {
    let theme = Theme::light();
    let fonts = Fonts::load_system();
    let scene = Scene::new();
    let ui = Ui::new(&theme, &fonts, &scene);

    let mut root = Element::col()
        .size(420.0, 220.0)
        .pad(24.0)
        .gap(14.0)
        .fill(theme.surface)
        .child(ui.h2("你好，Gesso"))
        .child(ui.body("这是用纯 std 画出来的界面。"))
        .child(ui.button("cta", "开始", Variant::Primary));

    let canvas = render(&theme, &fonts, &scene, &mut root, 420.0, 220.0, 2.0);
    canvas.save_png("hello.png").unwrap();   // 实际输出 840×440
}
```

四个固定角色，几乎所有代码都在这四个变量里打转：

| 变量 | 作用 | 生命周期 |
| --- | --- | --- |
| `theme: Theme` | 颜色、字阶、圆角、阴影令牌 | 整个程序 |
| `fonts: Fonts` | 字面集合 + 字形缓存 | 整个程序（**别每帧新建**） |
| `scene: Scene` | hover / press / focus 状态 | 每帧一次 |
| `ui: Ui` | 控件工厂，持有上面三个的引用 | 每帧一次 |

---

## 5. 布局

### 5.1 三种容器

| 构造 | 主轴 | 交叉轴 | 典型用途 |
| --- | --- | --- | --- |
| `Element::row()` | 水平 | 垂直 | 工具栏、卡片头、表格行 |
| `Element::col()` | 垂直 | 水平 | 页面、卡片、列表 |
| `Element::stack()` | — | — | 层叠：背景+前景、图表+浮标、绝对定位 |

### 5.2 尺寸

```rust
.w(120.0) .h(40.0)            // 固定
.size(120.0, 40.0)            // 宽高一起
.min_w(80.0) .min_h(32.0)     // 下限（宽度不够时撑开）
.max_w(320.0)                 // 上限（长文本换行时有用）
.grow(1.0)                    // 吃主轴剩余空间的权重
```

规则：

- `grow` 只在**主轴**生效（Row 里影响宽度、Column 里影响高度）；`grow(0)` 是默认值，不参与分配。
- 剩余空间 = 父内容区主轴长度 − 所有子元素主轴尺寸 − `gap` 总和；按权重切。
- **交叉轴默认行为不同**：`Column` 的子元素默认 `Align::Stretch`（横向铺满），`Row` 的子元素默认 `Align::Start`（顶部对齐）。这是刻意对齐 CSS flex 的默认值。
- **显式指定交叉轴尺寸的元素不会被拉伸**。比如 Row 里 `.w(120.0).h(72.0)` 的方块，不会被拉成整行高。反过来，如果你发现"我的卡片没铺满"，加 `.grow(1.0)` 或显式 `.h()`。

### 5.3 对齐

```rust
.align(Align::Center)        // 父级：子元素在交叉轴上怎么放
.justify(Justify::End)       // 父级：子元素在主轴上的整体位置
.self_align(Align::End)      // 子元素：我自己在交叉轴上怎么放（覆盖父级的 align）
.center()                    // = align(Center) + justify(Center)
```

| 值 | 含义 |
| --- | --- |
| `Align::Start/Center/End` | 靠头 / 居中 / 靠尾 |
| `Align::Stretch` | 拉伸占满交叉轴（显式尺寸时无效） |
| `Justify::Start/Center/End` | 整体靠头 / 居中 / 靠尾 |
| `Justify::SpaceBetween` | 首尾贴边，中间均分 |
| `Justify::SpaceAround` | 每个元素两侧均分 |

最常用的一招：`child(ui.spacer())` 把后面的东西顶到右边。`spacer()` 就是 `row().grow(1.0).h(0.0)`。

### 5.4 内边距、间距、位移

```rust
.pad(16.0)                   // 四边
.pad_xy(12.0, 8.0)           // 水平 / 垂直
.pad_h(12.0) .pad_v(8.0)     // 单方向
.padding(EdgeInsets::new(8.0, 12.0, 8.0, 12.0))  // 上右下左
.gap(8.0)                    // 子元素之间
.offset(0.0, -2.0)           // 视觉位移，不影响布局（做入场动效/悬浮上浮）
.position(x, y)              // 绝对定位，只在 Stack 里生效
.opacity(0.4)                // 整体透明度（含子元素）
.clip()                      // 裁剪超出自身矩形的内容（虚拟滚动、滚动区域）
.wrap()                      // 文本换行（只对文字元素有意义）
```

`offset` 与 `position` 的区别很好记：**`offset` 只挪画面，`position` 挪的是"指定位置"这件事本身**（并且只在 Stack 里被解释）。

### 5.5 Stack 的定位规则

Stack 的子元素默认铺满内容区；定位按"三步走"：

```rust
Element::stack().size(200.0, 120.0)
    .child(底图层)                                   // 默认铺满
    .child(Element::row().self_align(Align::End))    // 靠右
    .child(Element::row().position(8.0, 8.0))        // 再偏移 8,8
```

1. 尺寸：子元素自己的 `w/h`，没写就用内容区尺寸；
2. 水平：`self_align`（没写就用父级的 `align`）；
3. 垂直：父级的 `justify`；
4. 最后叠加 `position`。

> 推论：**Stack 里的文字会铺满整个盒子、并从左上角画起**（文字按自身矩形左上对齐绘制，不认 `center()`）。
> 要居中就套一层 `Element::row().center()`——Row 里文字按自身宽度排布，`justify(Center)` 才生效。

### 5.6 滚动视口

滚动不是"重算布局"，而是一层绘制位移 + 裁剪：

```rust
// 底层原语：子元素整体上移 70，命中测试自动补偿
Element::col().h(240.0).clip().scroll_y(70.0).child(long_content);

// 现成控件（滑杆要内容高度才画得出来）
ui.scroll_view(240.0, offset, content);
ui.scroll_view_with_bar(240.0, offset, content_h, content);
```

- 内容按**自然高度**先布局、再被裁掉，所以内容可以比视口高，不需要任何测量技巧；
- `offset` 由你的 State 给（框架不持有滚动状态），通常就是轮子累积值，记得 clamp 到 `content_h - viewport_h`；
- 命中测试同时考虑 `clip` 与 `scroll`：滚出视口的点不到，视口顶部"半行可见"的那一行点得到。

### 5.7 排错清单

- 卡片没铺满父容器 → 加 `.grow(1.0)`。
- 图标/胶囊被拉成整行 → 不要给它 `.w()` 又指望被拉伸，二者互斥（显式宽度会关闭 Stretch）。
- 文字换行了但没按预期宽度 → 换行需要**父容器给宽度**：`.grow(1.0)` 或 `.w(320.0)`，否则它按文本宽度量。
- 子元素跑出容器还看得见 → 那是没 `.clip()`；`clip` 只裁绘制，不改布局（见 14.8）。

---

## 6. 文本与字体

### 6.1 字体集合

```rust
let fonts = Fonts::load_system();     // 探测系统字体：4 个拉丁字重 + 1 个 CJK
let fonts = Fonts::load(
    [regular, medium, semibold, bold], // 4 个拉丁字重的路径
    "/path/to/your-cjk.ttf",           // CJK 主字面
);
```

- 缺字回退：拉丁字面找不到某个字 → 落到 CJK 字面；都没有 → 画方框（`Face::has_glyph` 可预检）。
- `Fonts` 是**引用计数 + 字形缓存**，`clone()` 只复制 `Rc`，缓存重置。**在 `main` 里建一次，到处 clone**，绝不要每帧 `load_system()`（实测 1.5ms，但**字形缓存会被重置**：60 个字形冷画 0.93ms、暖画 0.11ms，字号字重越多差距越大）。
- 自定义字体文件不存在不会 panic，会退回系统默认。

### 6.2 `TextStyle`

```rust
TextStyle::new(13.5, Weight::Medium, theme.text)
    .line_height(20.0)      // 行高；不设则按字号 ×1.4
    .tracking(0.3)          // 字距（像素）
    .align(TextAlign::Right)// 多行对齐；单行请用容器 justify
    .paint(Paint::linear(100.0, vec![stop(0.0, c1), stop(1.0, c2)])) // 渐变文字
```

| 字段 | 说明 |
| --- | --- |
| `size` | 字号（逻辑像素） |
| `weight` | `Regular / Medium / Semibold / Bold`，对应 4 个拉丁字面槽位 |
| `color` | 单色 |
| `line_height` | 行盒高度；**字形在行盒内垂直居中**，所以按钮里行高给足不会贴顶 |
| `letter_spacing` | 字距 |
| `align` | 多行左/中/右 |
| `paint` | 设置后忽略 `color`，用渐变填充 |

### 6.3 主题字阶（推荐直接用）

```rust
ui.display("34/700")   ui.h1(..)   ui.h2(..)   ui.h3(..)
ui.body(..)            // 自动换行
ui.body_sm(..)         // 小号正文，自动换行
ui.label(..)           ui.caption(..)   ui.strong(..)
ui.mock_text("14/Regular", 14.0, color) // 临时样式
```

字阶来自 `theme.typography.{display,h1,h2,h3,body,body_sm,label,caption,number}`，改主题时一起改。

### 6.4 自己量文字、自己画文字

自绘里经常需要：

```rust
let w = fonts.measure("一段文字", &style, scale);        // 单行宽度（逻辑像素）
let lines = fonts.wrap("长文本", &style, 240.0, scale);  // 按宽度切行
fonts.draw(canvas, "单行", rect, &style);                // 画单行（左上对齐到 rect）
fonts.draw_lines(canvas, &lines, rect, &style);          // 画多行
let h = fonts.block_height(lines.len(), &style);         // 多行总高
```

---

## 7. 主题与设计令牌

### 7.1 两套内置主题

```rust
let theme = Theme::light();
let theme = Theme::dark();
let theme = Theme::light().with_accent(Color::hex(0x0EA5E9), Color::hex(0x6366F1)); // 换品牌色
```

`Theme` 字段（全部 `pub`，可以直接改）：

| 分组 | 字段 |
| --- | --- |
| 背景层次 | `bg` `surface` `surface_2` `surface_3` `overlay` |
| 文本层次 | `text` `text_soft` `text_muted` `text_faint` |
| 描边 | `border` `border_strong` |
| 品牌 | `accent` `accent_2` `accent_soft` `on_accent` |
| 语义 | `success` `warning` `danger` `info`（各有 `_soft` 变体） |
| 圆角 | `radius_sm/md/lg/xl/xxl/pill` |
| 阴影 | `shadow_1..shadow_4`（深色主题自动更重更暗） |
| 字阶 | `typography` |
| 元信息 | `name` `dark` |

辅助方法：`theme.hairline()`（1px 分隔线色）、`theme.card_shadow()`、`theme.top_highlight()`（顶部高光）、`theme.accent_glow()`、`theme.brand_paint()`、`theme.tone(Tone) -> (color, soft)`。

### 7.2 语义色 `Tone`

```rust
ui.badge("已完成", Tone::Success);
ui.progress(0.6, Tone::Accent);
Cell::value("+12%", Tone::Success);
```

`Tone::{Accent, Success, Warning, Danger, Info, Neutral}`，`theme.tone()` 会同时给你主色和浅底色，**不要自己混色**，深色主题下自动适配。

### 7.3 间距与动效

```rust
space::{XXS 2, XS 4, S 8, M 12, L 16, XL 24, XXL 32, HUGE 48, GIANT 72}
motion::{FAST 0.14, BASE 0.24, SLOW 0.42}     // 秒
motion::standard(t) / motion::enter(t) / motion::spring(t)   // 缓动曲线
```

动效靠自己插值（框架没有动画系统）：把时间塞进变量，算出一个 0..1 的 `t`，再喂 `offset` / `opacity` / 颜色混色。

### 7.4 换肤实战

```rust
let dark = theme.dark;
let bg   = if dark { theme.surface_2 } else { theme.surface };
let text = theme.text.with_alpha(0.7);
```

不需要写两套组件代码——**所有颜色都从 theme 里取**，自然就双主题了。想加"高对比度"主题：`Theme::light()` 之后覆盖几个字段即可。

---

## 8. 控件速查

所有控件都是 `Ui` 的方法，签名里的 `key` 是交互标识（要响应 hover/点击就必须给，且在整棵树里唯一）。

### 8.1 文字

| 方法 | 说明 |
| --- | --- |
| `ui.display/h1/h2/h3(s)` | 标题字阶 |
| `ui.body(s) / body_sm(s)` | 正文，自动换行 |
| `ui.label(s) / caption(s) / strong(s)` | 小标签 / 辅助说明 / 加粗正文 |
| `ui.text(s, &TextStyle)` | 任意样式 |

### 8.2 按钮

```rust
ui.button("save", "保存", Variant::Primary);
ui.button_sized("save", "保存", Variant::Primary, ButtonSize::Lg, Some(&icons::CHECK));
ui.icon_button("bell", &icons::BELL, Variant::Ghost, 34.0);
```

- `Variant`：`Primary / Secondary / Ghost / Subtle / Danger / Link`
- `ButtonSize`：`Sm / Md / Lg / Xl`（高度、字号、水平内边距按尺寸表走）
- 按钮自身会读 `scene.hovered(key)` / `pressed(key)` / `focused(key)`，你只管给 key。

### 8.3 表单

```rust
ui.text_field("q", "搜索", Some("已填内容"), Some(&icons::SEARCH));
ui.toggle("notify", true);
ui.checkbox("agree", "我已阅读协议", true);
ui.radio("plan", "按月付", false);
ui.slider("vol", 0.66);
ui.segmented(&["日", "周", "月"], 1, "range");   // tag 会拼成 range0/range1...
ui.tabs(&["概览", "成员", "设置"], 0, "tab");
```

> `text_field` **只画**：显示占位符、值、聚焦描边和光标色。键盘输入需要你自己在运行时里维护字符串（第 11 节给了做法）。

### 8.4 展示

```rust
ui.badge("新版", Tone::Accent);          ui.badge_dot("在线", Tone::Success);
ui.chip("only_mine", "只看我的", false); // 第三个参数是 active
ui.counter_badge(12);                    ui.keycap("Ctrl K");
ui.avatar("CM", c0, c1, 32.0);           ui.avatar_with_status("CM", c0, c1, 32.0, true);
ui.icon_tile(&icons::ZAP, Tone::Warning, 40.0);
ui.progress(0.72, Tone::Accent);
ui.tooltip("深色小气泡");                 ui.toast("已保存", &icons::CHECK, Tone::Success);
ui.alert("注意", "这是一段说明", Tone::Warning, &icons::SHIELD);
```

### 8.5 数据可视化

```rust
ui.stat_card("MRR", "¥482K", Some((12.4, Tone::Success)), &[0.3, 0.5, 0.4, 0.8], Tone::Accent);
ui.sparkline(&[0.2, 0.5, 0.34, 0.7], 40.0, Tone::Accent);
ui.area_chart(&[12.0, 18.0, 15.0, 24.0, 30.0], 180.0, &["一", "二", "三", "四", "五"], Some(4), "k");
ui.bar_chart(&[0.4, 0.7, 0.5, 0.9], &["一", "二", "三", "四"], 160.0);
ui.donut(&[(0.5, theme.accent), (0.3, theme.success), (0.2, theme.surface_3)], 140.0, "68%", "完成率");
```

这些图表都是 `Shape` 自绘的，参数换了尺寸自适应；`area_chart` 的最后一个浮标会按主题取底色，深色下不会糊。

### 8.6 导航与容器

```rust
ui.nav_item("nav.0", &icons::HOME, "概览", true, Some(3));
ui.list_row("me", &icons::USER, "沈知白", "产品设计", ui.badge("Pro", Tone::Accent));
ui.breadcrumb(&["首页", "项目", "设置"]);

ui.scroll_view(h, offset, content);                            // 滚动视口（无滑杆）
ui.scroll_view_with_bar(h, offset, content_h, content);        // 滚动视口 + 右侧滑杆
ui.tree();            // 树形（见 8.7）
ui.ai_panel();        // AI 对话面板（见 8.8）
ui.card();            // 白底 + 圆角 + 阴影 + 描边，pad 24，gap 12
ui.panel();           // 次级底色，pad 16
ui.section("标题", "说明");
ui.divider();  ui.vdivider(24.0);  ui.spacer();
```


### 8.7 树形

```rust
let files = TreeNode::new("src", "src")
    .icon(&icons::FOLDER)
    .open(true)                                   // 静态出图时写在数据里
    .child(TreeNode::new("ai", "ai.rs").badge("new", Tone::Success))
    .child(TreeNode::new("table", "table.rs"))
    .child(TreeNode::new("zip", "0.1.0.zip").dim(true));   // 灰色不可点

let el = ui.tree()
    .root(files)                  // 或 .nodes(vec![...]) 开一片森林
    .row_height(30.0)
    .indent(18.0)                 // 每层缩进
    .hover_keys("tree.")          // 行 key = tree.0 / tree.0.1 / tree.0.1.2
    .selected(Some("0.1"))
    .guides(true)                 // 缩进引导线（├ └）
    .build();
```

| 方法 | 作用 |
| --- | --- |
| `root(TreeNode)` / `nodes(Vec<TreeNode>)` | 单根 / 多根 |
| `row_height(px)` / `indent(px)` | 行高 / 每层缩进 |
| `hover_keys("tree.")` | 行 key 前缀，默认就是 `tree.` |
| `selected(Option<&str>)` | 选中行的**下标路径**（`"0.1.2"`） |
| `guides(bool)` | 缩进引导线，默认开 |
| `viewport(h)` / `offset(px)` | 虚拟视口 + 滚动（命中自动补偿） |
| `expanded(Fn(&str) -> bool)` | 展开判定（交互时用它） |
| `w(px)` | 固定宽度 |

`TreeNode` 的链式：`new(id, label)` / `icon` / `badge(text, tone)` / `sub(text)` / `open(bool)` / `dim(bool)` / `child` / `children` / `has_children()` / `count()`。

**关键点：行 key 是下标路径，不是 label。** `tree.0.2` 表示"第 0 个根的第 2 个孩子"，label 改字不会让点击错位。

**交互怎么接**（展开态是你的状态，不是控件的）：

```rust
use std::collections::HashSet;

let mut open: HashSet<String> = HashSet::from(["0".to_string(), "0.0".to_string()]);

// 事件循环里：
if let Event::Down(..) = ev {
    if let Some(path) = st.focus.as_deref().and_then(tree::path_of_key) {
        if !open.remove(path) {
            open.insert(path.to_string());
        }
        need_repaint = true;
    }
}

// view 里：
ui.tree().root(files())
    .expanded(|p| open.contains(p))     // 闭包借用 open
    .selected(st.focus.as_deref().and_then(tree::path_of_key))
    .build()
```

`tree::path_of_key("tree.0.1")` → `Some("0.1")`，`tree::parse_path("0.1")` → `Some([0, 1])`。

小配件：`tree::tree_card(ui, "标题", body)`（带标题的树容器）、`tree::tree_status("已同步", Tone::Success, ui)`（小圆点状态行）。

> 万行级的树：用 `.viewport(h).offset(px)`，视口外的行连 `Element` 都不会构造，和表格的 `.virtual_rows()` 同一套思路。

### 8.8 AI 控件

```rust
ui.ai_panel()                                     // 完整对话面板
    .title("Gesso Copilot")
    .model("qwen3:4b", true)                      // true = 本地（绿点）
    .state(&ai_state)                             // 消息 / 状态 / 草稿 / 建议一次给全
    .size(430.0, 520.0)
    .build();

ui.ai_action("ai.rewrite", "让 AI 改写这段话");    // 渐变 + 闪光的行动按钮
ui.ai_suggestion("s0", "总结变更");               // 建议片（点一下填进输入框）
ui.ai_badge("gpt-4o-mini", false);                // 模型徽章
```

面板里能出四种角色（`Role::User/Assistant/System/Tool`）、`Status::{Idle,Thinking,Streaming,Error}`、流式光标（按同一套换行规则贴到最后一行末尾，块绘制、随 `scene.time` 呼吸）、"思考中"三点、空态、出错条。

单独复用这些零件：`ai::bubble(ui, &msg, streaming)`、`ai::thinking(ui)`、`ai::error_row(ui, "…")`、`ai::empty_state(ui, "标题")`、`ai::caret(ui)`。

> 面板高度是**固定**的：消息区高度 = 面板高 − 头部 52 − 建议片 34 − 输入行 64。所以别再给面板套 `grow(1)`，也别期望它随内容长高；要自适应就把外层 `Element` 的高度算好传进来。

---

## 9. 自绘：自定义控件

内置控件不够用时，任何形状都能自己画——**一个闭包换掉元素的内容**：

```rust
let el = Element::stack().h(120.0).shape(|canvas: &mut Canvas, rect: Rect, ctx: &DrawCtx| {
    let t = ctx.theme;
    canvas.fill_round_rect(rect, Radius::all(12.0), &Paint::Solid(t.surface_2));
    canvas.ring(rect.center(), 24.0, 6.0, t.surface_3);
    canvas.arc(rect.center(), 24.0, 6.0, 0.0, 2.2, t.accent);   // 弧度：从 12 点顺时针 2.2
});
```

也可以从零构造：`Element::canvas_shape(f)`。

### 9.1 闭包的三条约束

1. **必须是 `'static`**：不能借用 `&Theme` / `&Fonts` / 局部变量。要么把 `Color`（`Copy`）拷进去，要么用闭包参数里的 `ctx`：
   ```rust
   // ❌ 编译不过：借用 theme
   .shape(|c, r, _| c.fill(r, &Paint::Solid(theme.accent)))
   // ✅ 用 ctx
   .shape(|c, r, ctx| c.fill(r, &Paint::Solid(ctx.theme.accent)))
   // ✅ 或者拷一份 Color 进去
   let accent = theme.accent;
   .shape(move |c, r, _| c.fill(r, &Paint::Solid(accent)))
   ```
2. `rect` 是**布局算好的最终矩形**（绝对坐标，已含 padding 与位移），直接用。
3. 闭包每帧都会被调用一次；不要在里面分配巨大 `Vec`（小数组没问题），也不要持有可变状态。

### 9.2 `Canvas` 绘制 API

| 方法 | 用途 |
| --- | --- |
| `fill(color)` | 整块填充（一般只在最外层用） |
| `fill_rect(rect, color)` | 直角矩形 |
| `fill_round_rect(rect, Radius, &Paint)` | 圆角矩形，支持渐变 |
| `stroke_round_rect(rect, Radius, width, &Paint)` | 圆角描边 |
| `hairline(rect, color)` | 1px 细线 |
| `circle(center, r, &Paint)` | 实心圆 |
| `ring(center, r, width, color)` | 圆环 |
| `arc(center, r, width, from, to, color)` | 圆弧，`from/to` 是**弧度**，`0` 在 12 点方向、顺时针 |
| `arc_paint(.., &Paint)` | 渐变圆弧 |
| `stroke_polyline(&[Point], width, color, closed)` | 折线/多边形描边 |
| `fill_area(&[Point], bottom, &Paint)` | 折线下方填充（面积图） |
| `line(x0,y0,x1,y1,width,color)` | 直线 |
| `dashed_line(p0, p1, width, dash, gap, color)` | 虚线 |
| `shadow(rect, Radius, &Shadow)` | 外阴影 |
| `glow(center, r, color)` | 径向发光 |
| `blur_region(rect, sigma)` | 区域模糊（**按矩形，不认圆角**，见 14.7） |
| `grain(rect, intensity)` | 噪点（纸质/胶片质感） |
| `draw_image(&Image, rect, alpha)` | 贴位图，最近邻采样（像素风、缩放很小或很大时用） |
| `draw_image_smooth(&Image, rect, alpha)` | 贴位图，双线性采样（一般缩放用这个） |
| `push_clip(rect, Radius)` / `pop_clip()` / `with_clip(rect, radius, f)` | 手工裁剪 |
| `blend_mask(x, y, w, h, &[u8], &dyn Fn(f32,f32)->Color)` | 用覆盖率蒙版混色（高级） |

坐标系：全部是**逻辑像素**，`Canvas` 内部乘 `scale` 到物理像素，所以 2× 出图时不用改任何绘制代码。

### 9.3 完整例子：环形进度

```rust
fn ring_progress(theme: &Theme, value: f32, size: f32, label: &str) -> Element {
    let (accent, track) = (theme.accent, theme.surface_3);
    let stroke = size * 0.09;
    let text = theme.text;
    Element::stack()
        .size(size, size)
        .shape(move |canvas, rect, _ctx| {
            let r = rect.w * 0.5 - stroke;
            canvas.ring(rect.center(), r, stroke, track);
            // arc 用弧度：0 在 12 点，顺时针
            canvas.arc(rect.center(), r, stroke, 0.0, std::f32::consts::TAU * value.clamp(0.0, 1.0), accent);
        })
        // 文字叠一层放中间；注意要套 row 才居得中（见 9.4）
        .child(Element::row().center().child(Element::text(
            label,
            TextStyle::new(15.0, Weight::Bold, text).line_height(20.0),
        )))
}
```

### 9.4 自绘 + 子元素：图层顺序

`.shape(f)` 加的是**一层自绘**，位置在背景/边框之上、子元素之下，可以和 `child()` 共存：

```rust
let track = Color::rgba(0, 0, 0, 0.08);                          // 任意 Copy 的颜色都行
Element::stack().size(120.0, 120.0)
    .shape(move |c, r, _| c.ring(r.center(), 40.0, 8.0, track))   // 先画
    .child(Element::row().center().child(ui.h3("68%")))          // 后画，压在上面
```

自绘层只有画布，没有文本排版，所以文字要么叠成子元素、要么自己画：

```rust
ctx.fonts.draw(canvas, "68%", rect, &style);   // 在闭包里直接画一行字
```

> ⚠️ **Stack 里的文字要包一层 `row` 才居得中。** Stack 的子元素默认铺满父容器内容区，
> 而文字是在自己的盒子里**左上对齐**绘制的——所以 `Element::stack().center().child(ui.h3("68%"))`
> 的 `center()` 对文字不起作用，字会贴在左上角。改成 `Element::row().center().child(ui.h3("68%"))`：
> Row 里文字按自身宽度排布，`justify(Center)` 才真正把它推到中间。

### 9.5 让自绘元素能交互

给它 `.key("xxx")`，然后在闭包里读 `ctx.scene`：

```rust
Element::stack().key("heatmap").h(120.0).shape(|canvas, rect, ctx| {
    if ctx.hovered("heatmap") {
        // 悬浮态
    }
})
```

---

### 9.6 位图：解码 PNG 并贴上画布

`Image` 是一块 RGBA8 缓冲，能从 PNG 字节流解出来，也能手工拼：

```rust
use gesso::prelude::*;

// 从 PNG 解码（支持 8 位、非隔行的灰度/RGB/灰度A/RGBA）
let bytes = std::fs::read("logo.png").unwrap();
let logo = Image::from_png(&bytes).expect("解码失败");

// 或者自己造：纯色 / 手搓像素
let bar = Image::filled(64, 8, Color::rgba(120, 90, 255, 255));
let mut dots = Image::filled(16, 16, Color::rgba(0, 0, 0, 0));
dots.px[0..4].copy_from_slice(&[255, 255, 255, 255]);   // 左下角一个白点
```

贴到画布上（`rect` 是目标区域，图片会拉伸到这里；`alpha` 是整体不透明度）：

```rust
Element::stack().size(160.0, 120.0).shape(move |c, r, _| {
    c.push_clip(r, Radius::all(12.0));       // 圆角靠裁剪，贴图本身不做圆角
    c.draw_image_smooth(&logo, r, 1.0);
    c.pop_clip();
})
```

三个注意点：

1. **解码是加载期的一次性成本**。1180×780 的截图解一次约 40 ms，别每帧解——在 `main` 里解好，用 `move` 闭包捕获 `Image::clone()`（内部是 `Vec<u8>`，克隆 3.7 MB，贵；推荐包 `std::sync::Arc<Image>` 再捕获）。
2. **圆角、描边、阴影要自己套**。`draw_image` 只做采样 + 混合，圆角用 `push_clip`（见 9.2）。
3. **缩放别超过 4 倍**。双线性在 6× 放大时会明显发虚；要清晰大图就准备两套素材。

两种采样怎么选：

| 场景 | 用哪个 |
| --- | --- |
| 图标、截图、照片缩略图 | `draw_image_smooth` |
| 像素画、1px 线条、UI 像素对齐的素材 | `draw_image`（最近邻，不糊） |
| 放大 2× 以内 | 差别不大，`draw_image` 更快（约 4 倍） |

解码器只认 8 位通道、非隔行；调色板 PNG 与 16 位 PNG 会返回 `Err("png: 只支持 …")`——用 `convert in.png -type TrueColor PNG24:out.png` 转一道就行。

---

## 10. 表格

### 10.1 静态表格

```rust
let table = ui.table()
    .col("成员", ColumnWidth::Flex(1.4))            // 吃剩余宽度
    .col("进度", ColumnWidth::Fixed(150.0))
    .col_center("状态", ColumnWidth::Fixed(92.0))   // 居中对齐列
    .col_right("金额", ColumnWidth::Fixed(96.0))    // 右对齐（数字必用）
    .sort_on(3, SortDir::Desc)                      // 表头排序箭头
    .row_height(44.0)
    .header_height(38.0)
    .zebra(true)                                    // 斑马纹
    .hover_row(1)                                   // 静态稿里高亮某行
    .separator(true)                                // 行间 1px 分隔线（默认开）
    .pad_x(16.0)                                    // 左右内边距
    .row(vec![Cell::mono("#00001"), Cell::text("…")])
    .row(vec![…])
    .build();
```

优先级：**选中行 > 悬浮行 > 斑马纹**。

### 10.2 单元格类型

| 构造 | 渲染 |
| --- | --- |
| `Cell::Empty` | 空占位 |
| `Cell::text(s) / soft(s) / strong(s)` | 正文 / 弱化 / 加粗 |
| `Cell::mono(s)` | 等宽（编号、ID） |
| `Cell::value(s, Tone)` | 数值 + 语义色 |
| `Cell::badge(s, Tone)` | 胶囊徽章 |
| `Cell::dot(s, Color)` | 圆点 + 文字 |
| `Cell::person(initials, name, sub, c0, c1)` | 头像 + 主标题 + 副标题 |
| `Cell::progress(v, Tone)` | 进度条 + 百分比 |
| `Cell::spark(&[f32], Tone)` | 迷你走势 |
| `Cell::icon(&'static Icon, Color)` | 图标 |
| `Cell::node(Element)` | 任意自定义元素（逃生舱口） |

> `Cell` 不是 `Clone`、`Element` 也不是。想复用一组单元格，就存**数据**、每次重新 `vec![...]` 构造，别想着 clone 表。

### 10.3 虚拟滚动（上万行）

```rust
let start = (scroll_px / ROW_H) as usize;          // 你自己算起始行
let table = ui.table()
    .col("编号", ColumnWidth::Fixed(90.0))
    .col("成员", ColumnWidth::Flex(1.2))
    .row_height(ROW_H)
    .hover_keys("row.")                            // 行自动带 key → hover/点击直接命中
    .selected(Some(sel))                           // 选中行刷强调底色
    .viewport(480.0)                               // 视口高（必须给）
    .virtual_rows(1_000_000, start, move |i| vec![
        Cell::mono(format!("#{i:06}")),
        Cell::text(format!("成员 {}", i % 37)),
    ])
    .build();
```

实现细节（调的时候会用到）：

- 只构造 `ceil(视口高 / 行高) + 1` 行（多 1 行是为了像素级滚动的过渡行），其余被 `.clip()` 裁掉；
- **表头在视口外面**，所以天然固定，不用 sticky；
- 右侧滚动条浮在视口边缘（6px 宽），滑块高度 = `视口高 × (视口高 / 内容总高)`，最小 30px；内容不满一屏时不画；
- 起始行由你给，框架不替你存滚动位置——运行时把它放进 `State.wheel` 最省事（第 11.4 节）；
- 行高必须显式给，因为虚拟模式不测量未构造的行。

### 10.4 大表格性能

| 做法 | 效果 |
| --- | --- |
| `.virtual_rows()` 而不是全量 `.row()` | 决定性的：10 万行 → 每帧 ~11 行 |
| `row_height` 固定 | 避免全表测量 |
| 单元格只用 `Cell::text/mono/badge`，别塞 `Cell::node(复杂树)` | 每行元素数从 30 降到 6 |
| 悬浮用 `.hover_keys()`，别自己算坐标 | 少一次命中计算 |
| 1× 渲染（交互窗口）+ 2× 只在出图时用 | 像素数差 4 倍 |

---

## 11. 交互运行时

### 11.1 三个类型

```rust
pub struct State {
    pub pointer: Point,          // 指针位置（逻辑像素）
    pub hover: Option<String>,   // 当前命中的 key
    pub press: Option<String>,   // 按下的 key
    pub focus: Option<String>,   // 聚焦的 key（点击即聚焦）
    pub wheel: f32,              // 滚轮累计位移（正数向下）
    pub frames: u64,             // 已渲染帧数
    pub width: f32, pub height: f32,
}

pub enum Event { Pointer(f32,f32), Down(f32,f32), Up(f32,f32), Leave, Wheel(f32), Key(Key), Resize(f32,f32), Close }

pub enum Key {
    Char(char),                       // 可打印字符（ASCII 20..7F）
    Backspace, Enter, Tab, Escape, Delete,
    Left, Right, Up, Down, Home, End, PageUp, PageDown,
}
```

### 11.2 最小可运行 App

```rust
use gesso::app::{App, Event, State};

fn view(ui: &Ui, st: &State) -> Element {
    let t = ui.theme;
    let start = ((st.wheel / 44.0).max(0.0) as usize).min(999_000);
    Element::col()
        .size(st.width, st.height)
        .pad(24.0)
        .gap(12.0)
        .fill(t.bg)
        .child(ui.h2("任务"))
        .child(ui.table()
            .col("编号", ColumnWidth::Fixed(90.0))
            .row_height(44.0)
            .hover_keys("row.")
            .viewport(st.height - 120.0)
            .virtual_rows(1_000_000, start, |i| vec![Cell::mono(format!("#{i}"))])
            .build())
}

fn main() {
    let mut app = App::new(900.0, 600.0, 1.0, Theme::light(), Fonts::load_system(), view);
    app.render();                                    // 先画一帧（建立命中用的树）
    app.dispatch(Event::Wheel(88.0));                // 也可以脚本化回放
    app.render();
    gesso::platform::run(&mut app, "任务").unwrap();  // 开真窗口，直到关闭
}
```

`App::new(宽, 高, scale, theme, fonts, view)`；`scale` 是渲染倍数（交互用 1.0，出图用 2.0）。

### 11.3 一帧里发生了什么

```
pump 事件 → dispatch 改 State → render:
    ├─ 用 State 组 Scene（hover/press/focus）
    ├─ 调 view() 构造树
    ├─ layout（measure + arrange）
    ├─ paint 到 Canvas
    └─ 用新布局重算 hover，若与刚才不同 → 重建一次（最多两遍）
```

**为什么要两遍**：事件比渲染先到，`dispatch` 只能拿"上一帧"的树做命中。如果同一批事件里既有滚轮又有移动，行位置全变了，一遍渲染就会把高亮画到滚走之前的那一行上。两遍收敛保证画面里的高亮永远和指针一致。

### 11.4 常见交互怎么写

**滚动（列表 / 表格）**

```rust
let start = ((st.wheel / ROW_H).max(0.0) as usize).min(total.saturating_sub(visible));
// 滚轮事件由后端转成 Event::Wheel，State.wheel 自动累加，你只负责解释它
```

**选中行 / 选中项**

```rust
let selected = st.focus.as_deref()
    .and_then(|k| k.strip_prefix("row."))
    .and_then(|s| s.parse::<usize>().ok());
// 点击时 App 会把 press 写进 focus，所以"点了哪一行"就是 focus 里的 key
```

`focus` 只是"最后一次点到的控件"，适合「选中项」这种幂等的状态；它分不出
「同一个控件被连点两次」。要真正处理动作，用点击回调：

```rust
// 方式一：挂回调，一次「按下 + 抬起」在同一个控件上就回调一次
app.on_click(|key| {
    match key {
        "btn-new" => open_new_task(),
        "nav.3" => switch_page(3),
        k if k.starts_with("row.") => select_row(k),
        _ => {}
    }
});

// 方式二：自己轮询，一次点击只会被取走一次
while running {
    for ev in backend.pump() { app.dispatch(ev); }
    while let Some(key) = app.take_click() {
        // 连点同一个控件会来 N 次
    }
    // ...
}
```

要点：

- 抬起点必须还落在按下的那个控件上，才算一次点击（拖到别处松手 = 取消）。
- `State.clicked` 是这一轮还没被取走的点击，`press` 只在按住期间有效（用于"按下高亮"）。
- 两个后端都会把 `Down` 和 `Up` 放在同一轮 `pump()` 里返回，所以**不要**在宿主循环里靠 `press` 判断点击。

**Tab / Segmented 切换**

```rust
// tabs / segmented 的 key 是「tag + 序号」，所以 tag 传 "tab" 就是 tab0 / tab1 ...
let tab = st.focus.as_deref()
    .and_then(|k| k.strip_prefix("tab"))
    .and_then(|s| s.parse::<usize>().ok())
    .unwrap_or(0);
ui.tabs(&["概览", "成员", "设置"], tab, "tab");
```

**悬停高亮**：给元素 key，控件自己读 `Scene`；表格用 `.hover_keys("row.")`，然后 `st.hover` 就是 `Some("row.12")`。

**键盘输入**

框架把按键翻译成 `Event::Key(Key)`，但**不替你存文本**——文本状态属于你的应用。给 `App` 挂一个处理器：

```rust
static QUERY: Mutex<String> = Mutex::new(String::new());

fn main() {
    let mut app = App::new(1180.0, 780.0, 1.0, Theme::light(), Fonts::load_system(), view);
    app.on_key(|k| {
        let mut q = QUERY.lock().unwrap();
        match k {
            Key::Char(c) => {
                if c.is_ascii_digit() { q.push(c); }        // 只收数字时自己过滤
            }
            Key::Backspace => { q.pop(); }
            Key::Escape => { q.clear(); }
            _ => {}
        }
    });
    app.render();
    gesso::platform::run(&mut app, "任务").unwrap();
}

fn view(ui: &Ui, st: &State) -> Element {
    let q = QUERY.lock().unwrap().clone();               // 在 view 里读同一份文本
    ui.text_field("q", "试试输入", Some(&q), None)
}
```

要点：

- `Key::Char` 给可打印的 BMP 字符（`0x20..0xFFFF`），**中文也能进**——Win32 后端已在真机上用中文输入验证过（`WM_CHAR` 拿到汉字直接变 `Key::Char`）。不在范围内的是：IME 的**合成串**（拼音还没上屏那一段）、以及 emoji 这类非 BMP 字符（走 UTF-16 代理对）。要这两样，就在宿主层接平台输入法：X11 走 `XOpenIM`/`XFilterEvent`/`Xutf8LookupString`，Win32 收 `WM_IME_*` 并自己拼代理对。
- `Enter` / `Tab` / 方向键都已映射，可以直接做"回车提交""Tab 跳下一项""上下键换行"。
- X11 用 `XLookupString` 取字符（受键盘布局影响，会应用 Shift/CapsLock），Win32 用 `TranslateMessage` 生成 `WM_CHAR`。
- 松键、组合键（Ctrl+C）目前不送：`Event::Key` 只有按下。"Ctrl 组合键"可以在宿主层自己判定（X11 读 `state & 4`，Win32 读 `GetKeyState`）。

### 11.5 命中规则

- 命中用 `layout::hit_test_key(&root, point)`：深度优先、**从后往前**遍历子元素（后画的在上层），返回最近的带 `key` 的元素。
- 点在 `clip()` 区域外仍然可能命中原元素（`clip` 只影响绘制，不影响 `rect`）。需要严格裁剪命中时，自己在 `view` 里判断指针是否在视口矩形内。
- 父元素有 key、子元素也有 key → 命中子元素（更近）。


### 11.6 把 AI 接进来

控件只负责画，**请求由你发**——框架不替你决定用哪个模型、密钥放哪、要不要流式。但它把"发请求 → 拿增量 → 重绘"这条链路的三块都给了：`AiState`（状态机）、`OpenAiCompat`（客户端）、`Transport`（逃生口）。

**1. 状态机：`AiState`**

```rust
let mut ai = AiState::new("")                 // 草稿
    .system("你是一个严谨的技术文档编辑")        // 系统提示词
    .suggestions(&["总结变更", "写一节日志"]);

ai.push_user("把 11.4 那节改短");              // 压入用户消息，状态转 Thinking，清空草稿
ai.begin_assistant();                          // 收到第一个增量：插入一条空 assistant
ai.push_delta("正在重写");                      // 流式追加（每来一段调一次）
ai.push_delta("……");
ai.finish();                                   // 回到 Idle
// 出错：ai.fail("HTTP 401")
```

`ai.busy()` 判断是否在请求中（用它禁用发送按钮）。`ai.request_body("模型名")` 直接给你一段 OpenAI 协议的 JSON。

**2. 客户端：`OpenAiCompat`（走 `curl`，零 crate 依赖）**

```rust
use gesso::ai::{AiState, OpenAiCompat};

// 远端
let client = OpenAiCompat::new(
    "https://api.openai.com/v1/chat/completions",
    std::env::var("OPENAI_KEY").unwrap_or_default(),
    "gpt-4o-mini",
);

// 本地 Ollama（同一个协议，不用密钥）
let client = OpenAiCompat::ollama("http://127.0.0.1:11434", "qwen3:4b");

let mut ai = AiState::new("").system("简洁回答");
ai.push_user("一句话介绍 Rust 的所有权");

// 一次性
match client.chat(&ai) {
    Ok(text) => ai.push_reply(text),
    Err(e) => ai.fail(e),
}

// 或者流式（阻塞在调用线程里，`on_delta` 每段回调一次）
let r = client.chat_stream(&ai, |delta| {
    ai.push_delta(delta);      // 注意：这里要 &mut，实际用法请把状态放进 RefCell/Mutex
    // 然后请求重绘
});
```

> 为什么用 `curl`：零依赖 = 没有 TLS。`curl` 在 Linux/macOS 自带、Windows 10+ 自带 `curl.exe`，一条命令就通了。**不要**在 UI 线程里同步调用它——放到工作线程，回来用 channel 把增量送回主循环（`App` 的 `State` 只要求"改状态 + 重绘"）。

**3. 逃生口：`Transport`**

宿主已经有 HTTP 栈（reqwest / ureq / 平台 fetch / 内部 SDK）就实现这个 trait，面板不用改一行：

```rust
struct MyHttp { /* ... */ }
impl gesso::ai::Transport for MyHttp {
    fn complete(&self, st: &gesso::ai::AiState) -> Result<String, String> {
        let body = st.request_body("my-model");     // OpenAI 协议 JSON，直接用
        // 用你自己的客户端 POST，取 choices[0].message.content
        gesso::ai::json_pick(&my_http_call(&body)?, "content").ok_or("空响应".into())
    }
}
```

`ai::json_str` / `ai::json_pick` 是两个小工具（转义 / 从 JSON 里抠字符串字段），够取 `content`、`delta.content`，不建语法树。

**4. 一个能跑的完整骨架**

```rust
use std::sync::mpsc::channel;
use gesso::prelude::*;
use gesso::app::{App, Event, Key};
use gesso::ai::{AiState, Status};

static AI: std::sync::Mutex<Option<AiState>> = std::sync::Mutex::new(None);

fn main() {
    *AI.lock().unwrap() = Some(AiState::new("").system("简洁回答"));
    let (tx, rx) = channel::<Result<String, String>>();

    let mut app = App::new(760.0, 640.0, 1.0, Theme::dark(), Fonts::load_system(),
        |ui: &Ui, st: &State| {
            let mut g = AI.lock().unwrap();
            let ai = g.as_mut().unwrap();
            ui.ai_panel().state(ai).size(520.0, 560.0).build()
        });

    app.on_key(move |k| {
        let mut g = AI.lock().unwrap();
        let ai = g.as_mut().unwrap();
        match k {
            Key::Char(c) => ai.draft.push(c),
            Key::Backspace => { ai.draft.pop(); }
            Key::Enter if !ai.draft.trim().is_empty() => {
                let text = ai.draft.clone();
                ai.push_user(&text);
                let body = ai.request_body("qwen3:4b").replace("}", ",\"stream\":false}");
                let tx = tx.clone();
                std::thread::spawn(move || {
                    let out = std::process::Command::new("curl")
                        .args(["-sS", "-H", "Content-Type: application/json", "-d", &body,
                               "http://127.0.0.1:11434/v1/chat/completions"])
                        .output();
                    let reply = out.map(|o| String::from_utf8_lossy(&o.stdout).to_string())
                        .map_err(|e| e.to_string());
                    tx.send(reply).ok();
                });
            }
            _ => {}
        }
    });

    // 主循环里每帧收一次结果
    std::thread::spawn(move || loop {
        // 把 rx 转成"往 AI 里塞回复"的动作（省略：用 channel + 自己的状态即可）
        std::thread::sleep(std::time::Duration::from_millis(16));
    });
    app.render();
    gesso::platform::run(&mut app, "Gesso · AI").unwrap();
}
```

上面这段是**骨架**：真要用就把 `rx` 接到你自己的循环里（`try_recv` 拿到就 `ai.push_reply(...)` / `ai.push_delta(...)`），并在收到增量后触发重绘。重点是三件事分开：`AiState` 管显示、`OpenAiCompat`/你的 HTTP 管请求、`thread + channel` 管线程边界。

---

## 12. 窗口后端与接自己的宿主

### 12.1 内置两个后端

```rust
if let Some(mut backend) = gesso::platform::open(1180, 780, "标题") {
    // 自己掌控循环
    loop {
        for ev in backend.pump() { app.dispatch(ev); }
        let c = app.render();
        backend.present(c);
    }
}
```

| 后端 | 实现方式 | 依赖 | 状态 |
| --- | --- | --- | --- |
| `x11` | `dlopen("libX11.so.6")` → `XCreateSimpleWindow` + `XPutImage` | 运行时有 libX11 即可，编译期不链接 | Linux 实测：开窗 / 悬浮 / 点击 / 滚轮 |
| `win32` | `LoadLibraryA("user32.dll" / "gdi32.dll")` + `GetProcAddress` → 预置类 `STATIC` + 子类化调用 `DefWindowProcW` + `StretchDIBits` | 系统自带（`kernel32` 由 `std` 链接） | Windows 实测：开窗 / 点击（同控件连点计数正确）/ 拖标题栏 / 拉边框改尺寸 / 中文键盘输入 / 最小化还原不白屏 |

两个模块都按 `#[cfg]` 分平台编译（`#[cfg(target_os = "linux")]` / `#[cfg(target_os = "windows")]`），**不要**同时编进来：X11 的 `c_ulong` 在 Windows（LLP64）上是 32 位，与 Linux（LP64）的 64 位 `Atom` 不等价，混编必炸。

Win32 侧不 `dlopen`：`user32` / `gdi32` 用 `LoadLibraryA` 拿模块句柄，再 `GetProcAddress` 取函数指针，仍然是运行时解析、不写 `#[link]`。找不到库返回 `None`，调用方可以退回离屏出图。像素格式转换（RGBA → BGRA）后端已处理。

**Win32 必须子类化窗口过程**（0.1.5 起）。用系统预置的 `STATIC` 类省掉了 `WNDCLASSW` 注册，但它的原始过程对非客户区一律返回 `HTTRANSPARENT`，于是：标题栏拖不动、边框拉不动、第一次点击被"激活"吃掉（点一下只激活窗口，第二下才进客户区）。做法是用 `SetWindowLongPtrW(GWLP_WNDPROC)` 挂自己的过程，只做三件事：

- 非客户区消息（`0x0081–0x0088`、`0x00A0–0x00A9`，含 `WM_NCHITTEST` / `WM_NCLBUTTONDOWN`）交给 `DefWindowProcW`，由它按窗口样式算出 `HTCAPTION` / `HTBOTTOMRIGHT`，拖拽和缩放流程才进得去；
- `WM_PAINT` 先 `ValidateRect` 再置标志位，主循环下一轮补一次 `Event::Repaint`（不确认脏区就会不停重投，`pump()` 永不返回、界面卡死；被遮挡后露出、最小化还原也不白屏）；
- `WM_CLOSE` 只置标志位、不立刻销毁窗口，其余消息原样 `CallWindowProcW` 转发给原来的过程。

配套还有三条：`WM_MOUSEACTIVATE` 返回 `MA_ACTIVATE`（首击即可用）、按住时 `SetCapture` / 松开 `ReleaseCapture`（拖到窗口外不丢 `Up`）、未识别消息必须 `DispatchMessageW`（不派发窗口过程就收不到 `WM_PAINT`，键盘焦点也拿不到）。

**Win32 的 `WM_SIZE` 仍然靠轮询**：它是 `SetWindowPos` **同步 SendMessage** 给窗口过程的，不进消息队列，所以 `pump()` 每轮自己量一次 `GetClientRect`，变了才补 `Event::Resize`；`CreateWindowExW` 期间也一样（客户区总比外框小，1180×780 外框 → 1164×741 客户区，不补这一步首帧右下会被裁掉）。反过来，`platform::run` 在首帧前会把 `app` 的尺寸对齐到 `backend.size()`，宿主换自定义后端也自动受益。

**标题编码**：X11 除了老的 `XStoreName`（Latin-1），还会设 `_NET_WM_NAME` + `UTF8_STRING`，所以 `"Gesso · 任务队列"` 这种中文/项目符号标题不会显示成 `Gesso Â· â...`。

**键盘**：两个后端都把按键翻成 `Event::Key`——X11 用 `XLookupString`（走键盘布局与 Shift/CapsLock），Win32 在 `WM_KEYDOWN` 时先 `TranslateMessage` 再收 `WM_CHAR`。可打印字符（含中文，只要有输入法把字符送进 `WM_CHAR`）走 `Key::Char`，编辑/导航键走专用变体；IME 的合成串（还没上屏的拼音）不在范围内（见 11.4）。

**一键盘真机自检**（Windows，框架升级后先跑它再看别的）：

```bash
cargo run --release --example window -- --selftest
```

它开后窗后用**真实鼠标**（`SetCursorPos` + `SendInput`，和人手一样，不走 `PostMessage`）逐项验证：

| 检查 | 判定 |
| --- | --- |
| 点侧栏同一项两次 | 两次都派发（`take_click()` 各有一次，`on_click` 计数 +2） |
| 拖标题栏 (+120,+60) | 窗口位移等于 (+120,+60)，容差 ±4px |
| 拉右下角边框 (+140,+70) | 窗口尺寸变化等于 (+140,+70)，且收到 `Event::Resize` |

退出码：`0` 全过、`1` 有失败（会打印实际数值）、`2` 开不了窗、`3` 环境不可交互（锁屏时 `OpenInputDesktop` 为 0，此时不冤枉框架，直接跳过）。拖动要进系统的 modal 循环、会阻塞当前线程，所以输入脚本走独立线程发，主线程只负责 `pump()`——同一个线程既进循环又发"抬起"会互锁。

### 12.2 `Backend` trait（接自己的窗口）

```rust
pub trait Backend {
    fn size(&self) -> (f32, f32);
    fn pump(&mut self) -> Vec<gesso::app::Event>;   // 非阻塞取事件
    fn present(&mut self, canvas: &gesso::canvas::Canvas);
    fn name(&self) -> &'static str;
}
```

### 12.3 接 wgpu / SDL / 任何图形 API

只要三行搬运：

```rust
let (w, h) = canvas.logical_size();          // 逻辑尺寸
let px = canvas.data();                       // &[u8]，RGBA8，长度 = w*scale*h*scale*4
// texture.write_texture(..., px, ...)        // 上传成纹理，全屏 quad 画出去
```

注意：

- `data()` 是 **RGBA8、行优先、无 padding**；
- 物理尺寸 = `canvas.width × canvas.height`（已含 scale），别用 `logical_size()` 当纹理尺寸；
- 颜色空间是 sRGB 数值，但框架内部是线性浮点混色后转到 8bit，直接当 sRGB 纹理用即可。

### 12.4 DPI 与缩放

- `scale = 1.0` 交互窗口（像素 = 逻辑像素 × 1）；
- `scale = 2.0` 出高清图 / 高分屏；
- 布局全部用逻辑像素，绘制时自动乘 scale；
- 窗口尺寸变化会触发 `Event::Resize`，`App` 会重建 Canvas。

---

## 13. 出图与集成

### 13.1 三个入口

```rust
// ① 一到位：新建画布 + 布局 + 绘制（背景用 theme.bg）
let canvas = render(&theme, &fonts, &scene, &mut root, 800.0, 600.0, 2.0);

// ② 画到已有画布（自定义背景、叠层、往同一张图上继续画）
let mut canvas = Canvas::new(800.0, 600.0, 2.0);
canvas.fill(Color::hex(0x0B0B12));
render_on(&mut canvas, &theme, &fonts, &scene, &mut root);

// ③ 先量高度再画（长图 / 详情页 / 文档截图）
let w = 1200.0;
let h = gesso::layout::measure_height(&mut root, w, &fonts, 2.0);
let canvas = render(&theme, &fonts, &scene, &mut root, w, h, 2.0);

canvas.save_png("out.png")?;                  // PNG（自写编码器，无依赖）
```

### 13.2 尺寸与内存

| 逻辑尺寸 | scale | 输出像素 | 缓冲大小 |
| --- | --- | --- | --- |
| 1600×1000 | 1.0 | 1600×1000 | 6.4 MB |
| 1600×1000 | 2.0 | 3200×2000 | 25.6 MB |
| 1360×976 | 2.0 | 2720×1952 | 21.2 MB |
| 1560×2240（长图） | 2.0 | 3120×4480 | 55.9 MB |

`Canvas` 持有的是一整块 `Vec<u8>`，长图 + 2× 很容易上百 MB，别同时在内存里留好几张。

### 13.3 输出到别处

```rust
canvas.data()            // &[u8] RGBA8
canvas.width/height      // 物理像素
canvas.logical_size()    // (f32, f32) 逻辑尺寸
canvas.scale()           // 倍数
```

---

## 14. 常见坑（现象 → 原因 → 解法）

**14.1 元素被拉满 / 没铺满**

- 现象：Row 里放了 `.w(120.0)` 的方块，却被拉成整行高；或者卡片没铺满父容器。
- 原因：交叉轴 `Align::Stretch` 只在**没有显式交叉轴尺寸**时生效；反之显式尺寸会关掉拉伸。
- 解法：要拉伸就别写死那一维；要不拉伸就显式写 `.h()` / `.w()`；卡片没铺满加 `.grow(1.0)`。

**14.2 `position()` 不生效**

只在 `Stack` 里生效。Row / Column 里请用 `offset()`（不影响布局）或改用 `spacer()` + `justify`。

**14.3 Shape 闭包借用编译不过**

闭包是 `'static`。不要捕获 `&theme` / `&fonts` / 局部 `String`；用闭包参数 `ctx.theme` / `ctx.fonts`，或把 `Copy` 的颜色拷进去，需要文本就先 `to_string()` 再 `move`。

**14.4 每帧 `Fonts::load_system()` 导致卡顿**

`Fonts` 建一次、`clone()` 到处传（`clone` 只复制 `Rc`，不动字形缓存内容）。一次 `load_system()` 在冷启动时是百毫秒级。

**14.5 文字贴顶 / 挤在一起**

行高就是行盒高度：`line_height` 给足（字号 ×1.3~1.5）时字形会自动在行盒内垂直居中；`line_height < 字号` 时行会互相重叠。

**14.6 胶囊（pill）画成方形 / 圆角条有缺口**

半径会被自动钳到 `min(宽,高) / 2`，所以 `.radius(999.0)` 是安全的；如果你看到圆角缺口，检查是不是 `radius` 大于元素本身尺寸（例如 8px 高的进度条给 `radius(10)`）。

**14.7 用 `blur_region` 做毛玻璃，圆角处露方边**

`blur_region` 按矩形处理，不认圆角。要毛玻璃质感请用 `glass(&theme, radius, alpha)`（半透明 + 亮边 + 柔和投影，不开模糊），边缘一定干净。

**14.8 自己用 `offset()` 做滚动，点到的和看到的不一致**

`offset()` 只移动像素，**不移动 `rect`**：拿它当滚动位移用时，画面滚了、命中测试还停在原位，点谁中谁靠运气。
改用 `.scroll(x, y)`——同样只影响绘制，但 `hit_test` 会把测试点反向补偿；再配 `.clip()` 就是标准滚动视口（直接用 `ui.scroll_view` 更省事）。

**14.9 表格底部露出半行**

视口高不是"行高 + 分隔线"的整数倍。把视口算成 `n * (row_h + 1.0)`，或者干脆留半行作为"还能滚"的暗示。

**14.10 `Cell` / `Element` clone 报错**

两者都故意不实现 `Clone`（`Icon` 引用、`Shape` 是 `Box<dyn Fn>`、字体缓存不可复制）。复用数据而不是复用节点。

**14.11 交互高亮慢一帧**

`App` 已经用两遍收敛解决。如果你自己写渲染循环（不用 `App`），记得"先渲染 → 重算 hover → 若变了再渲染一次"。

**14.12 `Stack` 里写 `grow()` 没反应**

`Stack` 没有主轴，所以不分配剩余空间。子元素尺寸靠自己的 `w/h`，没写就铺满内容区。

**14.13 深色主题下颜色发灰、对比度不够**

别自己 `mix` / `lighten` 造语义色，用 `theme.tone(Tone::X)`——它同时给主色和浅底色，并按 `theme.dark` 换过一版。自己混出来的颜色在深色底上几乎必然偏灰。

**14.14 虚拟滚动里用 `hover_row` 高亮错了行**

`hover_row(i)` 是**全局下标**，视口一滚，同一个下标就对应到别的数据了。交互场景用 `hover_keys("row.")`，让运行时给出"指针在哪一行"。

**14.15 `measure_height` 量完又改了树**

高度是按当时的树量出来的。量完再 `child()` / 改文案，就得重新量一次，否则内容会被截断或留白。

**14.16 绘制顺序 = 子元素顺序**

后加的子元素画在上层，命中判定也是从后往前。想做"浮层盖住内容"，把它 `child()` 到最后；想被盖住就放前面。

---

## 15. 性能与调试

**分阶段计时**

```rust
let t0 = std::time::Instant::now();
let mut root = view(&ui, &st);
let t1 = t0.elapsed();
let canvas = render(&theme, &fonts, &scene, &mut root, w, h, 2.0);
let t2 = t1.elapsed();
eprintln!("构造 {:?} · 布局+绘制 {:?}", t1, t2);
```

实测（2 核虚拟机、release、`examples/bench.rs`，1180×780 侧栏 + 10 万行虚拟表）：构造 0.05ms，测量+布局+绘制 **3.6ms @1×、12.1ms @2×**。绘制占 99%，瓶颈永远是光栅器。

单图元（200×200 区域 @2×）：纯色圆角矩形 0.34ms、渐变 3.4ms、`shadow` blur 40 约 6ms、`blur_region` σ12 约 5.4ms、60 字形文字 0.07ms（暖缓存）。要压帧时间就压阴影与模糊。

位图（2360×1560 的 PNG 当素材）：`Image::from_png` 43ms（**加载期一次，别每帧解**）；贴到 590×390 逻辑区 @2×，最近邻 4.1ms、双线性 17.9ms（约 4 倍，因为每个像素取 4 个邻居）。同一张图要在很多位置重复贴时，先贴进离屏 `Canvas` 缓存一份，别每帧重复采样。

**提速手段**

| 手段 | 收益 |
| --- | --- |
| `--release` | 30× 起 |
| 交互用 `scale = 1.0` | 4× |
| 表格虚拟滚动 | 与数据量解耦 |
| 少用 `shadow` / `blur_region` / `glow` | 单个就 5–6ms，一个页面十个阴影就是一帧 |
| 纯色优于渐变 | 实测 0.34ms vs 3.4ms（10×） |
| 渐变改成纯色 | 每像素少一次插值 |
| 复用一个 `Canvas`（`render_on`） | 省一次分配 |
| 位图用 `draw_image` 而非 `_smooth` | 4×（放大 ≤2× 时肉眼几乎无差） |
| 解码结果缓存成 `Arc<Image>` | 免去每帧 `clone` 几 MB |

**调试技巧**

- 把局部单独出图：`render(&theme, &fonts, &scene, &mut card, 400.0, 300.0, 2.0)`，比在大图里找快得多。
- 查命中：`layout::hit_test_key(&root, p)` 打印 key，确认"我以为的 key"和"实际的 key"一致。
- 查尺寸：布局之后 `el.rect`（最终矩形）和 `el.measured`（测量尺寸）都有效，`spi()` 返回测量高度。
- 查颜色：`canvas.data()` 取某点像素，比肉眼判断深浅可靠。

---

## 16. API 索引

### `element`

```
Element::new(Dir) / row() / col() / stack() / text(&str, TextStyle) / icon(&Icon, size, color)
Element::canvas_shape(f)
.new / key / child / with_children / bg / fill / radius / radii / shadow / border / outline
.pad / pad_xy / pad_h / pad_v / padding / gap
.scroll(x, y) / scroll_y(y)   （只改绘制位移，命中自动补偿）
.w / h / size / min_w / min_h / max_w / grow
.align / justify / self_align / center / position / offset / opacity / wrap / clip
.spi() / children() / text_of()
Scene::new() / hover(&[..]) / press(&[..]) / focus(&[..]) / at(t) / hovered(k) / pressed(k) / focused(k)
```

### `layout`

```
layout(&mut Element, Size, &Fonts, scale)
measure_height(&mut Element, width, &Fonts, scale) -> f32
hit_test(&Element, Point) -> Option<&Element>   // 认 clip 与 scroll
hit_test_key(&Element, Point) -> Option<&str>   // 认 clip 与 scroll
hit_test_key_root(Option<&Element>, x, y) -> Option<String>
```

### `render`

```
render(&Theme, &Fonts, &Scene, &mut Element, w, h, scale) -> Canvas
render_on(&mut Canvas, &Theme, &Fonts, &Scene, &mut Element)
paint(&Element, &mut Canvas, &DrawCtx, alpha, dx, dy)
draw_icon(&mut Canvas, Rect, &Icon, Color, size, stroke)
DrawCtx { theme, fonts, scene } + hovered/pressed/focused
```

### `canvas`

见 9.2 表格；另外：`Canvas::new(w, h, scale)`、`scale()`、`logical_size()`、`data()`、`save_png(path)`。
贴图：`draw_image(&Image, rect, alpha)`（最近邻）、`draw_image_smooth(&Image, rect, alpha)`（双线性）。

### `image` / `inflate`

```
Image { w: u32, h: u32, px: Vec<u8> }            // RGBA8，行主序，alpha 非预乘
Image::from_rgba8(w, h, Vec<u8>) -> Option<Image>  // 长度不符给 None
Image::filled(w, h, Color) -> Image
Image::from_png(&[u8]) -> Result<Image, &'static str>
Image::at(x, y) -> [u8; 4]                        // 越界返回全 0
inflate::zlib_decompress(&[u8]) -> Result<Vec<u8>, &'static str>
```

PNG 支持：8 位通道、非隔行，灰度为 (0) / RGB(2) / 灰度A(4) / RGBA(6)，5 种行滤波全支持。调色板与 16 位返回 `Err`。

### `text`

```
Fonts::load_system() / load([4 拉丁], cjk) / font_names() / font_count() / clone()
Fonts::measure(&str, &TextStyle, scale) / wrap(&str, &TextStyle, max_w, scale)
Fonts::measure_line(&TextStyle) / block_height(lines, &TextStyle) / line_height(size)
Fonts::draw(&mut Canvas, &str, Rect, &TextStyle) / draw_lines(&mut Canvas, &[String], Rect, &TextStyle)
Face::load(path) / from_bytes(name, bytes) / has_glyph(char) / glyph_index(char) / advance(gid) / outline(gid)
TextStyle::new(size, Weight, color) + line_height / tracking / align / paint / color
Weight::{Regular, Medium, Semibold, Bold}
TextAlign::{Left, Center, Right}
```

### `theme`

```
Theme::light() / dark() / with_accent(c0, c1)
theme.hairline() / card_shadow() / top_highlight() / accent_glow() / brand_paint() / tone(Tone)
Tone::{Accent, Success, Warning, Danger, Info, Neutral}
space::{XXS..GIANT}   motion::{FAST, BASE, SLOW, standard, enter, spring}
Typography::{display, h1, h2, h3, body, body_sm, label, caption, number}
```

### `color`

```
Color::new(r,g,b,a) / rgb / rgba / hex(u32) / TRANSPARENT / BLACK / WHITE
.alpha / with_alpha / opaque / mix(other, t) / lighten / darken / luminance
.contrast_text() / hex_string() / to_rgba8() / over(src, dst)
```

### `paint`

```
Paint::solid(c) / linear(angle_deg, stops) / vertical(stops) / horizontal(stops)
     / radial(stops, (cx, cy), r) / two(c0, c1) / brand(c0, c1) / with_alpha(a)
stop(t, color)
Shadow::new(color, blur, dx, dy) / soft(color, blur, dy)
       / shadow_sm() / md() / lg() / xl() / glow(color, blur, dy) / mix_shadow(a, b, t)
Border::solid(width, color)
Background::none() / new(Paint) / color(c) / gradient(p)
          .radius / radii / shadow / border / inner_shadow / blur
```

`Paint::linear` 的角度是**度数**：`0` = 从左到右，`90` = 从上到下。

### `geom`

```
Point::new / ZERO / lerp / len / dist
Size::new / splat / ZERO / max_with / is_zero
Rect::new / from_ltrb / ZERO / size / right / bottom / center / origin / is_empty
     / inset / offset / translate / expand / with_width / with_height / contains
     / intersect / union / center_x
EdgeInsets::all / symmetric / xy / new / ZERO / horizontal / vertical
Radius::all / top / bottom / new / ZERO
lerp(a, b, t)
gesso::geom::{ease_linear, ease_out_cubic, ease_in_out_cubic, ease_out_quint,
              ease_out_expo, ease_out_back, ease_out_bezier(t, x1,y1,x2,y2)}
```

### `table`

```
ui.table() -> Table
.col / col_right / col_center / sort_on / row / filter_row / row_height / header_height
.zebra / hover_row / separator / pad_x / selected / hover_keys
.virtual_rows(total, start, f) / viewport(h) / build()
Cell::{Empty, text, soft, strong, mono, value, badge, dot, person, progress, spark, icon, node}
ColumnWidth::{Fixed(f32), Flex(f32)}   SortDir::{Asc, Desc}
```

### `tree`

```
TreeNode::new(id, label) / icon / badge(text, Tone) / sub / open / dim / child / children / has_children / count
ui.tree() -> Tree: root / nodes / row_height / indent / hover_keys / selected / guides / expanded / viewport / offset / w / build
tree::path_of_key("tree.0.1") -> Option<&str>
tree::parse_path("0.1.2") -> Option<Vec<usize>>
tree::tree_card(ui, title, body) / tree::tree_status(label, Tone, ui)
```

行 key = `{前缀}{下标路径}`：`tree.0`、`tree.0.1`、`tree.0.1.2`。

### `ai`

```
AiState { messages, status, draft, system, suggestions, tokens }
  new(draft) / system / suggestions / push_user / begin_assistant / push_delta / push_reply / finish / fail / busy / request_body(model)
ChatMessage::user/assistant/system/tool(text)          Role::{User, Assistant, System, Tool}
Status::{Idle, Thinking, Streaming, Error(String)}
OpenAiCompat::new(endpoint, key, model) / ollama(host, model) / chat(&AiState) / chat_stream(&AiState, on_delta)
trait Transport { fn complete(&self, &AiState) -> Result<String, String> }
ai::json_str(s) / ai::json_pick(json, key)
ui.ai_panel() -> AiPanel: title / model(name, local) / messages / state / status / draft / suggestions /
                          input_key / send_key / size / header / placeholder / auto_scroll / scroll / build
ai::bubble / thinking / error_row / empty_state / caret / ai_action / ai_suggestion / ai_badge
```

### `app` / `platform`

```
App::new(w, h, scale, Theme, Fonts, view) / size / canvas / dispatch(Event) / render / sync_hit
    / on_key(handler) / on_click(handler) / take_click() -> Option<String>
Event::{Pointer, Down, Up, Leave, Wheel, Key(Key), Resize, Repaint, Close}
Key::{Char(char), Backspace, Enter, Tab, Escape, Delete, Left, Right, Up, Down, Home, End, PageUp, PageDown}
State { pointer, hover, press, clicked, focus, wheel, frames, width, height } + hovered/focused
platform::open(w, h, title) -> Option<Box<dyn Backend>>
platform::run(&mut App, title) -> io::Result<()>
trait Backend { size, pump, present, name }
```

### `widgets`（`Ui`）

见第 8 节；另外三个自由函数：`glass(&Theme, radius, alpha) -> Background`、`gradient_title(&Theme, text, TextStyle)`、`swatch(Color, size, radius)`、`border_of(&Theme)`。

---

## 17. 图标清单

`icons::` 下共 34 个 24×24 线性图标，直接用 `&icons::NAME`：

```
CHEVRON_RIGHT CHEVRON_LEFT CHEVRON_DOWN CHEVRON_UP
ARROW_RIGHT ARROW_UP_RIGHT ARROW_DOWN_RIGHT
CHECK PLUS MINUS CLOSE
SEARCH COPY EXTERNAL FILTER PLAY HELP UPLOAD
HOME GRID CHART TREND FOLDER LAYERS CALENDAR
MAIL USER USERS BELL SPARKLE STAR HEART ZAP SHIELD TUNE DOTS
```

```rust
Element::icon(&icons::ZAP, 18.0, theme.accent)
// 尺寸改 stroke = (size / 24 * 1.9).max(1.25)，小图标不会糊
```

要加图标：在 `src/icons.rs` 里照着现有条目写 `pub static NAME: Icon = ...`（stroke 折线 + 圆点描点组合），不需要注册。

---

## 附：许可

`MIT OR Apache-2.0`，任选其一（`LICENSE-MIT` / `LICENSE-APACHE`）。第三方情况（运行时系统组件、字体、算法出处）见 `THIRD-PARTY.md`；`OpenAiCompat` 只是"兼容 OpenAI Chat Completions 协议"的意思，与 OpenAI 无关联。

---

## 附：跑一遍本文的示例

```bash
cargo run --release --example guide     # 本文所有片段 → screenshots/guide-basics.png、guide-table.png
cargo run --release --example snippets  # 第 9 节自绘片段 → target/snippet-9-3.png
cargo run --release --example gallery   # 全控件总览
cargo run --release --example window    # 真窗口 + 10 万行虚拟滚动
```

有疑问先翻第 14 节，那里每一条都是这个框架实际踩出来并修掉的坑。
