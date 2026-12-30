# Gesso

> 零依赖 · 声明式 · 像素级精致的 Rust UI 工具包

[![CI](https://github.com/yangqg1014/Gesso/actions/workflows/ci.yml/badge.svg)](https://github.com/yangqg1014/Gesso/actions/workflows/ci.yml)
[![crates.io](https://img.shields.io/crates/v/gesso.svg)](https://crates.io/crates/gesso)
[![downloads](https://img.shields.io/crates/d/gesso.svg)](https://crates.io/crates/gesso)
[![docs.rs](https://docs.rs/gesso/badge.svg)](https://docs.rs/gesso)
[![license](https://img.shields.io/crates/l/gesso.svg)](#10-许可)
[![MSRV](https://img.shields.io/badge/MSRV-1.70-blue.svg)](#)
[![dependencies](https://img.shields.io/badge/dependencies-0-brightgreen.svg)](#)

```bash
cargo add gesso
```

![Gesso 组件总览（浅色主题）](https://cdn.jsdelivr.net/gh/yangqg1014/Gesso@main/screenshots/gesso-hero-light.png)

**English** — *Gesso is a dependency-free, `std`-only declarative UI toolkit for Rust: flex layout, design tokens, 30+ widgets (virtualized table, tree, AI panel), TrueType rasterization, a software rasterizer, a PNG codec, and runtime-loaded X11 / Win32 window backends (both verified on real machines). The same `Element` tree renders to a pixel-perfect PNG or runs in a real window. Full manual: [GUIDE.en.md](https://github.com/yangqg1014/Gesso/blob/main/GUIDE.en.md).*

---

## 它是什么

一套**只用 `std` 写出来**的声明式 UI 框架：自带弹性布局、设计令牌、控件库（含虚拟滚动表格）、TrueType 字形栅格化与软件光栅器，外加一个最小事件循环和两个运行时加载的窗口后端（X11 / Win32，都已在真机跑通）。既能直接输出 2× 高清 PNG，也能开真窗口跑起来——两条路用的是同一棵 `Element` 树。

```
cargo run --release --example gallery     # 组件总览（浅色 + 深色，自动高度）
cargo run --release --example dashboard   # SaaS 控制台（1600×1000，双主题）
cargo run --release --example hero        # 产品落地页 Hero（1600×1000，双主题）
cargo run --release --example smoke       # 冒烟测试：字体 / 图标 / 控件
cargo run --release --example window      # 真窗口 + 10 万行虚拟滚动（需要 X11 / Win32）
cargo run --release --example tree_ai      # 树形 + AI 面板出图；`-- --live` 开窗点树展开
cargo run --release --example bench       # 光栅/布局微基准（文档里的性能数字都出自这里）
```

> 一定要用 `--release`：逐像素光栅化在 debug 下慢几十倍。

**想直接上手写界面？读 [`GUIDE.md`](https://github.com/yangqg1014/Gesso/blob/main/GUIDE.md)（[English](https://github.com/yangqg1014/Gesso/blob/main/GUIDE.en.md)）**——那是面向使用者的完整手册（布局 / 文本 / 主题 / 30+ 控件 / 自绘 / 表格 / 交互运行时 / 接自己的窗口 / 16 条常见坑 / API 索引）。本 README 讲的是它为什么长这样。

---

## 0. 为什么叫 Gesso

**Gesso** 是画家在动笔前刷在画布上的那层石膏底料：它自己不是画，但决定了后面每一笔能不能挂得住、颜色会不会发灰。

这个框架想干的正是这件事——先把设计令牌、栅格和排版打底，界面才有稳定的质感。名字也刻意避开了市面上一眼就能对上号的那批命名（`egui` / `iced` / `slint` / `dioxus` / `makepad` / `floem` / `freya` / `xilem` / `vizia` 都是"短字母组合 + 音译"，且都绑定窗口与事件循环）。

| | 市面主流 Rust GUI | Gesso |
| --- | --- | --- |
| 定位 | 应用运行时（窗口 + 事件循环 + 平台适配） | **渲染内核 + 极简运行时**（画准、画好看，也能开窗） |
| 依赖 | 通常几十个 crate（wgpu / winit / cosmic-text…） | **0 个**，只有 `std`（`Cargo.lock` 仅 `gesso` 一条） |
| 输出 | 屏幕像素 | 屏幕像素 **或** 2× 高清 PNG |
| 字形 | 多数依赖 cosmic-text / swash | 自写 TrueType 解析 + 扫描线栅格化 |
| 主题 | 各家自定义 | 设计令牌化，浅/深同一套 API |
| 名字 | 短词缩写 | 艺术材料词，与上述全部不撞名（crates.io 上 `gesso` 未被占用） |

运行时只有"事件 → 状态 → 重建 → 重绘"这一条直线，没有 diff、没有布局缓存、没有 IME（键盘给到可打印 ASCII + 编辑/导航键，中文输入留给宿主）。要上生产级桌面 App 仍然建议 `egui` / `iced`；Gesso 的取舍是**把设计还原度做到极致**，顺便把窗口后端压到"能跑、能点、能滚、能打字"。

备选名（同样在 crates.io 上未被占用，想换随时可以全局替换）：**Inkstone**（砚台，磨墨打底）、**Lazurite**（青金石，群青颜料的矿物）、**Encaustic**（蜡画）。

---

## 1. 为什么是"零依赖"

`Cargo.toml` 里没有任何 `[dependencies]`。为了不引入第三方库，下面这些轮子全是自己写的：

| 能力 | 实现 |
| --- | --- |
| 抗锯齿圆角矩形、描边、圆环、弧线 | SDF（有符号距离场）+ 覆盖率求交，无 MSAA 也能干净 |
| 渐变 / 投影 / 内阴影 / 发光 | 线性 & 径向渐变、高斯近似盒式模糊、多层叠加 |
| 字形栅格化 | 自写 TrueType 解析（`glyf`/`loca`/`cmap` 4+12/`hmtx`、复合字形递归）＋ 4 子扫描线覆盖率 |
| PNG 编码 | 自写 deflate（固定 Huffman + LZ77 32K 窗口）＋ adler32/CRC32 ＋ 逐行自适应滤波 |
| PNG 解码 / 位图 | 自写 inflate（stored / fixed / dynamic Huffman）＋ 5 种行滤波反解 ＋ `Canvas::draw_image(_smooth)` 双采样 |
| 键盘 / 鼠标 | X11 `XLookupString` / Win32 `TranslateMessage`+`WM_CHAR` → `Event::Key`（含中文，编辑导航键齐全）；点击走 `on_click` / `take_click` 一次点位一次 |
| 布局 | Row / Column / Stack，flex grow、gap、padding、align/justify/self_align、绝对定位、文本换行测量 |
| 字体 | 直接读系统 TTF/TTC，中英混排自动回退（Latin 用 Lato，CJK 用 DroidSansFallback） |

窗口和输入也是自己接的：`app.rs` 是运行时（状态 + 事件 + 命中测试 + 两遍收敛的重绘），`platform/` 里两个后端分别用 `dlopen` 摸 `libX11`、用 `LoadLibraryA` 摸 `user32`/`gdi32`，运行时库不在就返回 `None`，退化成离屏渲染。

---

## 2. 快速上手

`Cargo.toml`：

```toml
[dependencies]
gesso = { path = "gesso" }   # lib 名是 gesso
```

最小可运行示例：

```rust
use gesso::prelude::*;

fn main() {
    let theme = Theme::light();          // 或 Theme::dark()
    let fonts = Fonts::load_system();    // 读系统字体，含中文回退
    let scene = Scene::new()             // 交互态：谁在 hover / 按下 / 获得焦点
        .hover(&["cta"])
        .press(&[]);

    let ui = Ui::new(&theme, &fonts, &scene);
    let mut root = ui
        .card()
        .size(420.0, 250.0)
        .gap(14.0)
        .child(ui.h1("你好，Gesso"))
        .child(ui.body("用 Rust 描述界面，用像素验证设计。"))
        .child(
            Element::row()
                .gap(10.0)
                .child(ui.button("cta", "开始构建", Variant::Primary))
                .child(ui.button("ok", "稍后", Variant::Ghost)),
        );

    // 逻辑坐标 420×250，输出 2 倍高清
    let canvas = render(&theme, &fonts, &scene, &mut root, 420.0, 250.0, 2.0);
    canvas.save_png("hello.png").unwrap();
}
```

如果要"内容多高、画布多高"（适合长图 / 组件总览），先量再画：

```rust
let h = gesso::layout::measure_height(&mut root, 1200.0, &fonts, 2.0);
let mut canvas = Canvas::new(1200.0, h, 2.0);
canvas.fill(theme.bg);
render_on(&mut canvas, &theme, &fonts, &scene, &mut root);
canvas.save_png("long.png").unwrap();
```

---

## 3. 架构

```
src/
├── geom.rs      Point / Size / Rect / EdgeInsets / Radius + 缓动曲线
├── color.rs     Color（hex、混色、明暗、luminance、alpha 合成）
├── paint.rs     Solid / Linear / Radial 渐变、Shadow、Border、Background
├── canvas.rs    软件光栅器：SDF 圆角、描边、圆环、弧、折线、面积填充、
│                模糊、噪点、clip、遮罩混合、save_png
├── png.rs       PNG 编码（deflate / adler32 / CRC32 / 自适应滤波）
├── inflate.rs   zlib/DEFLATE 解码（stored / fixed / dynamic Huffman）
├── image.rs     位图：PNG 解码（反滤波）+ RGBA8 缓冲，配 canvas 的 draw_image
├── text.rs      TrueType 解析 + 扫描线栅格化 + 字形缓存 + 排版（换行/字距/伪粗体）
├── theme.rs     Theme（light/dark）+ Tone + 间距/圆角/阴影/动效令牌
├── icons.rs     24×24 线性图标集（stroke + dot 描述，可任意缩放）
├── layout.rs    measure → arrange → hit_test，支持 grow / align / position
├── element.rs   Element 链式构造树（虚拟 DOM 的"静"版本）
├── render.rs    绘制流水线：阴影 → 填充 → 顶部高光 → 内阴影 → 描边 → focus ring → 内容
├── table.rs     Table（列宽 / 排序 / 虚拟滚动 / 固定表头 / 13 种单元格）
├── tree.rs      Tree（层级缩进 · 展开收起 · 引导线 · 虚拟视口 · 下标路径 key）
├── ai.rs        AI 控件：对话面板 / 思考中 / 流式光标 + OpenAiCompat（curl）与 Transport
├── app.rs       运行时：State + Event + Key + 每帧重建（含两遍收敛的 hover）
├── platform/    窗口后端：x11.rs（dlopen libX11，UTF-8 标题 + XLookupString）、
│                win32.rs（LoadLibraryA user32/gdi32，子类化 WndProc，TranslateMessage/WM_CHAR）
└── widgets.rs   Ui：30+ 控件的构造函数
```

数据流很短：**构造 Element 树 → measure → arrange → paint**。没有 diff 算法、没有生命周期负担，每个 `Element` 都是普通结构体，渲染就是一次深度遍历。

---

## 4. 设计令牌

所有视觉常量集中在 `Theme`，换主题只改一处：

```rust
let t = Theme::light()
    .with_accent(Color::hex(0x5B5BF0), Color::hex(0x8B5CF6));  // 换品牌色
```

- 颜色：`bg / surface(2,3) / text(text_soft, muted, faint) / accent / accent_2 / success / warning / danger / info`
- 字阶：`Typography` 提供 display / h1 / h2 / h3 / body / body_sm / label / caption / number
- 密度：`space::{XS,S,M,L,XL}`，`radius_{sm,md,lg,xl,xxl,pill}`
- 高度：`shadow_1..4`，深色主题自动换成更重、更暗的一组
- 动效：`motion::{FAST,BASE,SLOW}` 与 `ease_out_cubic/quint/expo/back`、`ease_out_bezier`（对齐 CSS cubic-bezier）

---

## 5. 控件清单

| 分类 | 控件 |
| --- | --- |
| 操作 | `button` / `button_sized`（6 变体 × 4 尺寸）/ `icon_button` |
| 表单 | `text_field`（含占位符、光标、图标）/ `toggle` / `checkbox` / `radio` / `slider` / `segmented` |
| 展示 | `badge` / `badge_dot` / `chip` / `counter_badge` / `tooltip` / `keycap` / `avatar(_with_status)` / `icon_tile` / `progress` |
| 数据 | `stat_card` / `sparkline` / `area_chart`（含标记点浮标）/ `bar_chart` / `donut` |
| 表格 | `table`（列宽固定/弹性 · 排序标记 · 斑马纹 · **虚拟滚动 + 固定表头** · 选中行 · 13 种单元格） |
| 树 | `tree`（层级缩进 · 展开/收起 · 引导线 ├└ · 徽章 · 选中 · **虚拟视口** · 下标路径 key） |
| AI | `ai_panel`（消息气泡 / 思考中 / 流式光标 / 建议片 / 空态 / 出错）· `ai_action` · `ai_suggestion` · `ai_badge` |
| 滚动 | `scroll_view` / `scroll_view_with_bar`（+ `Element::scroll()` 原语：只改绘制位移，命中自动补偿） |
| 导航 | `nav_item` / `tabs` / `breadcrumb` / `list_row` |
| 反馈 | `toast` / `alert` |
| 容器 | `card` / `panel` / `section` / `divider` / `vdivider` / `spacer` |

交互态不是写死的：`Scene` 里声明谁在 hover / 按下 / 聚焦，控件自己算颜色、阴影和 focus ring。所以同一套控件既能画静态设计稿，也能在真实事件循环里逐帧重绘。

### 表格怎么写

列宽只有两种：固定像素或按权重分配剩余空间；单元格是数据描述，不是手工拼的 `Element`：

```rust
let table = ui
    .table()
    .col("成员", ColumnWidth::Flex(1.4))          // 吃掉剩余宽度
    .col("进度", ColumnWidth::Fixed(170.0))
    .col("状态", ColumnWidth::Fixed(104.0))
    .col_right("成本", ColumnWidth::Fixed(96.0))   // 右对齐，数字对齐
    .sort_on(3, SortDir::Desc)                    // 表头排序箭头
    .row_height(48.0)
    .zebra(true)                                  // 斑马纹
    .hover_row(1)                                 // 静态图里高亮某行
    .row(vec![
        Cell::person("CM", "陈默", "设计系统重构", theme.accent, theme.accent_2),
        Cell::progress(0.86, Tone::Accent),
        Cell::badge("进行中", Tone::Accent),
        Cell::strong("¥48,200"),
    ])
    .build();
```

可用的单元格：`Text` / `Soft` / `Strong` / `Mono` / `Value(色)` / `Badge` / `Dot` / `Person(头像+标题+副标题)` / `Progress` / `Spark` / `Icon` / `Node(任意 Element)` / `Empty`。

分页、筛选这些交给外层：表格只负责"表头 + 行 + 分隔线"，外面包一张 `card()`，底部加一行 `caption + icon_button` 就是分页条（见 `examples/dashboard.rs`）。

### 虚拟滚动 + 固定表头

行数上万时不要一次把行都塞进去，换成"给我第 i 行"的函数：

```rust
let start = (scroll_px / 44.0) as usize;        // 你自己算起始行
let table = ui
    .table()
    .col("编号", ColumnWidth::Fixed(88.0))
    .col("成员", ColumnWidth::Flex(1.5))
    .col_right("金额", ColumnWidth::Fixed(104.0))
    .row_height(44.0)
    .hover_keys("row.")                          // 行自带 key：hover / click 直接命中
    .selected(Some(12))                          // 选中行刷强调底色
    .viewport(484.0)                             // 视口高，表头在视口外 → 永远固定
    .virtual_rows(100_000, start, |i| row_cells(i))
    .build();
```

- 只有 `ceil(视口高 / 行高) + 1` 行会被构造，10 万行也只画十来行；
- 表头不在裁剪区内，滚动时不动；
- 右侧滚动条自动按"起点 / 总数"算滑块位置，内容不满一屏就不画；
- 需要固定列、列拖拽仍然不做（见第 8 节）。

---

## 6. 自定义控件

不需要继承、不需要注册，任何控件都是一个 `Element` + 一个绘制闭包：

```rust
// 迷你柱状条：任意形状都能这样画
let bar = Element::stack().h(96.0).shape(|canvas: &mut Canvas, rect: Rect, ctx: &DrawCtx| {
    canvas.fill_round_rect(rect, Radius::all(12.0), &Paint::vertical(vec![
        stop(0.0, ctx.theme.accent_2),
        stop(1.0, ctx.theme.accent),
    ]));
});
```

`Canvas` 的能力（节选）：`fill_round_rect` / `stroke_round_rect` / `circle` / `ring` / `arc` / `stroke_polyline` / `fill_area` / `shadow` / `glow` / `blur_region` / `grain` / `dashed_line` / `push_clip` / `blend_mask`。

---

## 7. 跑起来：运行时 + 窗口后端

前面所有例子都是"渲染成 PNG"。要真窗口、真交互，用 `App` + `platform`：

```rust
use gesso::prelude::*;
use gesso::app::{App, Event, State};

// 视图是纯函数：给状态，吐一棵树
fn view(ui: &Ui, st: &State) -> Element {
    let start = (st.wheel / 44.0) as usize;      // 滚轮累计位移 → 起始行
    ui.card()
        .pad(0.0)
        .child(ui.table()
            .col("编号", ColumnWidth::Fixed(88.0))
            .hover_keys("row.")
            .viewport(480.0)
            .virtual_rows(100_000, start, |i| vec![Cell::mono(format!("#{i}"))])
            .build())
        .child(ui.button("cta", "导出", Variant::Primary))
}

fn main() {
    let theme = Theme::light();
    let fonts = Fonts::load_system();
    let mut app = App::new(1180.0, 780.0, 1.0, theme, fonts, view);
    gesso::platform::run(&mut app, "Gesso").unwrap();   // 打开真窗口跑到关闭
}
```

`App` 提供的东西：

- `State { pointer, hover, press, clicked, focus, wheel, frames, width, height }` —— 视图只读，运行时维护；
- `Event { Pointer / Down / Up / Leave / Wheel / Key / Resize / Repaint / Close }`；
- `dispatch(event) -> bool`（要不要重绘）、`render() -> &Canvas`（重建 + 布局 + 绘制）；
- `on_key(handler)` / `on_click(handler)` / `take_click()` —— 键盘与点击都交给宿主，框架不替你存状态；
- **一次点击必定派发一次**：`Down` 和 `Up` 常常落在同一轮 `pump()` 里，所以点击结果存在 `State.clicked`、由 `take_click()` 取走（或直接交给 `on_click` 回调），同一个控件连点 N 次就是 N 次；
- **两遍收敛**：画完立刻按新布局重算 hover，变了就再画一遍。所以同时来"滚轮 + 移动"时高亮也不会慢一帧；
- 命中测试走 `layout::hit_test_key`，返回元素上最近的 `key`，按钮 / 行 / 导航项都直接可用。

`platform::run` 按目标平台选后端（Linux → X11，Windows → Win32），拿不到就返回错误（可以退回离屏出图）：

| 后端 | 做法 | 状态 |
| --- | --- | --- |
| `x11.rs` | `dlopen("libX11.so.6")` + `XCreateSimpleWindow` + `XPutImage` | Linux 实测：开窗、悬浮、点击选中、滚轮 |
| `win32.rs` | `LoadLibraryA("user32.dll" / "gdi32.dll")` + 预置类 `STATIC` + 子类化 `DefWindowProcW` + `StretchDIBits` | Windows 真机实测（真实鼠标键盘）：开窗、点击（同控件连点计数正确）、拖标题栏、拉边框改尺寸重排、中文输入、最小化还原不白屏、关窗正常退出 |

两个后端都是运行时取符号：X11 走 `dlopen`，Win32 走 `LoadLibraryA` + `GetProcAddress`（`kernel32` 由 `std` 保证已链接）。不写 `build.rs`、不加 `#[link]`，没有库就返回 `None`。像素格式是 RGBA → BGRA 转换，窗口尺寸变化时会重建 `XImage` / `DIB`。

三处平台细节是踩出来的，值得记住：

- **平台模块必须按 `#[cfg]` 隔开**。X11 的 `c_ulong` 在 Windows（LLP64）上是 32 位，跟 Linux（LP64）的 64 位 `Atom` 不等价，混编直接编译失败。
- **Win32 必须子类化窗口过程**。预置 `STATIC` 类的原始过程对整个非客户区返回 `HTTRANSPARENT`：标题栏拖不动、边框拉不动、首击被"激活"吃掉。用 `SetWindowLongPtrW(GWLP_WNDPROC)` 挂自己的过程，把非客户区消息（`0x0081–0x0088`、`0x00A0–0x00A9`）和未识别消息交回 `DefWindowProcW`；`WM_PAINT` 先 `ValidateRect` 再请求重绘；`WM_CLOSE` 只置标志位。
- **`WM_SIZE` 收不到**。它是 `SetWindowPos` 同步发给窗口过程的，不是投递到消息队列；所以 `pump()` 每轮自己量一次 `GetClientRect`，变了才补一个 `Event::Resize`。同理，`CreateWindowExW` 期间的 `WM_SIZE` 也拿不到，开窗后必须立刻量一次客户区，否则首帧会按外框尺寸画、右下一截被裁掉。

```bash
cargo run --release --example window            # 开窗（X11 / Win32）
cargo run --release --example window -- --selftest   # Windows 真机自检：点控件 / 拖标题栏 / 拉右下角边框，逐项打印 PASS/FAIL
cargo run --release --example bench             # 帧时间拆解 + 单图元微基准
cargo run --release --example tree_ai           # 树 + AI 面板出图
cargo run --release --example tree_ai -- --live # 真窗口：点文件夹展开/收起
cargo run --release --example window -- --shot out.png --scale 2 --hover 600,240 --wheel 900
```

---

## 8. 截图

`examples/` 里四个例子会自动把图写到 `screenshots/`（2× 分辨率）：

| 文件 | 说明 |
| --- | --- |
| `gesso-gallery-light.png` / `-dark.png` | 组件总览，自动高度 |
| `gesso-dashboard-light.png` / `-dark.png` | SaaS 控制台 1600×1000 |
| `gesso-hero-light.png` / `-dark.png` | 落地页 Hero 1600×1000 |
| `smoke.png` | 字体/图标/控件冒烟页 |
| `window-{light,dark}.png` | 交互 demo（虚拟滚动 10 万行 + 悬浮 / 选中） |
| `window-x11.png` | X11 真窗口截屏（后端实测证据） |
| `gesso-win32-window.png` | Windows 真窗口截屏（Win32 后端实测证据，1164×741 客户区） |
| `gesso-win32-resized.png` | 同一窗口拖到 904×601：弹性重排 + 列自动收起 |
| `gesso-win32-click.png` | Win32 悬停 / 点击侧栏切换 / 滚轮 144px 之后的一帧 |
| `gesso-win32-downstream.png` | **从 crates.io 装 0.1.4 的下游项目**在 Windows 开窗实拍（悬停 `nav.3` + 滚轮 48px） |
| `gesso-win32-clicks.png` | 0.1.5 真实鼠标连点侧栏同一项两次：HUD「点击 2 次 · 最后 nav.2」 |
| `gesso-win32-drag.png` | 0.1.5 真实鼠标拖标题栏：(80,60) → (200,120)，位移正好 +120/+60 |
| `gesso-win32-cn-input.png` | 0.1.5 `SendInput` 的 `KEYEVENTF_UNICODE` 打「设计 2026」，中文进输入框 |
| `gesso-win32-restore.png` | 0.1.5 最小化再还原：整窗重绘，没有白屏（`WM_PAINT` → `Event::Repaint`） |
| `guide-basics.png` / `guide-table.png` | `GUIDE.md` / `GUIDE.en.md` 的示例页（`examples/guide.rs` 输出） |
| `guide-scroll.png` | 滚动视口：视口 240 / offset 70，顶部露出半行（`examples/snippets.rs` 输出） |
| `guide-image.png` | 位图：PNG 解码 → 最近邻 / 双线性 / 圆角裁剪（`examples/snippets.rs` 输出） |
| `gesso-tree.png` | 树形控件：资源管理器 + 多根森林（`examples/tree_ai.rs` 输出） |
| `gesso-ai.png` | AI 面板：消息 / 流式光标 / 空态 / 思考中 / 出错（`examples/tree_ai.rs` 输出） |

`screenshots/gallery-*.png` 等是 2× 原图，`gesso-*.png` 是 1× 交付版。

---

## 9. 已知边界 & Roadmap

当前版本（0.1.x）刻意只做"渲染内核"，所以：

- [x] 运行时（`app::App` + `Event` + 两遍 hover 收敛）与窗口后端（X11、Win32 均已在真机实测：开窗 / 悬浮 / 点击 / 滚轮 / 改尺寸重排 / 关窗退出）
- [x] 点击派发（`on_click` / `take_click`：一次按下抬起算一次，同控件连点不丢）与 Win32 窗口过程子类化（标题栏可拖、边框可拉、首击可用、遮挡还原不白屏）
- [x] 表格虚拟滚动、固定表头、行 key 命中、选中行
- [x] 树形控件（展开态由应用持有，行 key 用下标路径；虚拟视口 + 引导线）
- [x] AI 控件 + 接入层（`AiState` 状态机、`OpenAiCompat` 走 curl、`Transport` 可换自己的 HTTP）
- [ ] 树没有拖拽排序、多选、懒加载子节点回调
- [ ] AI 面板不做 Markdown 渲染、不做 token 计费，也不内置模型调用线程（只给状态机与传输层）
- [ ] 表格仍没有列拖拽、列固定（左/右冻结）、多选与横向滚动
- [ ] 没有渐变描边、没有 SVG 解析、没有阴影贴图
- [ ] 文本仅支持单语种回退，不处理复杂字形（连字、竖排、双向文本）
- [ ] 背景模糊按矩形范围处理，圆角处会露方边（因此 `glass()` 默认不开模糊）
- [x] 键盘：可打印 BMP 字符（含中文）+ `Enter/Tab/Esc/Delete/方向/Home/End/PageUp/PageDown`（`App::on_key`），文本状态留在你自己的程序里
- [x] 位图：PNG 解码（8 位、非隔行、灰度/RGB/灰度A/RGBA，5 种行滤波）+ `Canvas::draw_image` / `draw_image_smooth`
- [ ] 没有 IME 合成（拼音上屏前的合成串、emoji 这类非 BMP 字符要在宿主层接平台输入法）
- [ ] 位图不做圆角/描边/阴影（要自己 `push_clip`），调色板与 16 位 PNG 需先转码
- [ ] 每帧全量重建（不做 diff），单个视口级别的界面够用，超大页面需要自己做缓存
- [ ] 目标：winit/wgpu 后端、组件状态机、热重载预览

## 10. 许可

MIT OR Apache-2.0 双许可，任选其一：

- [`LICENSE-MIT`](https://github.com/yangqg1014/Gesso/blob/main/LICENSE-MIT)
- [`LICENSE-APACHE`](https://github.com/yangqg1014/Gesso/blob/main/LICENSE-APACHE)

每个源文件头部带 `SPDX-License-Identifier: MIT OR Apache-2.0`，方便下游做许可证扫描。

**和 GPL 的关系**：Gesso 自身不含 GPL/AGPL 代码，也不会把 GPL 传染给你的项目。反向使用时——GPLv3/AGPLv3 项目取任一支都行；**GPLv2-only 项目请取 MIT 那一支**（Apache-2.0 与 GPLv2 不兼容）。详见 `THIRD-PARTY.md` 第 6 节。

**第三方情况**：编译期零依赖（`Cargo.lock` 里只有 `gesso` 自己），仓库里不含任何第三方源码、二进制或字体文件；运行时只会 `dlopen` 系统的 `libX11` / `user32`，字体从系统目录读取，AI 客户端可选地调用 `curl`。细节（含字体许可、算法出处、商标说明）见 [`THIRD-PARTY.md`](https://github.com/yangqg1014/Gesso/blob/main/THIRD-PARTY.md)。
