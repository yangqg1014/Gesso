# 第三方组件与出处说明 / Third-party notices

Gesso 本体是**原创代码**，采用 `MIT OR Apache-2.0` 双许可（见 `LICENSE-MIT`、`LICENSE-APACHE`）。
本文件说明"用到了别人的什么"——只有运行时系统组件、字体和算法出处三类，**没有任何第三方源码或二进制被打包进本仓库**。

Gesso itself is original code dual-licensed `MIT OR Apache-2.0` (see `LICENSE-MIT`, `LICENSE-APACHE`).
This file records everything third-party that Gesso touches. **No third-party source code or binaries are vendored in this repository.**

---

## 1. 编译期依赖

**无。** `Cargo.toml` 的 `[dependencies]` 为空，`Cargo.lock` 里只有 `gesso` 自己。
标准库以外的所有能力（字体解析、光栅化、PNG 编解码、窗口、事件）都是本仓库内实现的。

## 2. 运行时系统组件（不随仓库分发）

| 组件 | 用途 | 许可 | 说明 |
| --- | --- | --- | --- |
| `libX11.so.6` | Linux 窗口与键盘（`src/platform/x11.rs`） | MIT / X11 许可 | 通过 `dlopen` 在运行时按需加载，编译期不链接、不分发 |
| `user32.dll` / `gdi32.dll` | Windows 窗口与按键（`src/platform/win32.rs`） | 随 Windows 操作系统授权 | 用 `LoadLibraryA` 打开、`GetProcAddress` 取符号（`kernel32` 由 `std` 链接），仅调用公开 Win32 API |
| `curl`（可选） | `src/ai.rs` 的 `OpenAiCompat` 用它发 HTTPS 请求 | curl 许可（MIT 类） | 子进程调用，不分发；只有在启用 AI 客户端时才需要 |

这些组件都由**最终用户的系统**提供，Gesso 只是调用它们，不构成再分发，因此不产生随附许可文本的义务。

## 3. 字体（不随仓库分发）

`Fonts::load_system()` 在运行时读取系统字体目录里的 TTF，仓库中**不含任何字体文件**（`find . -name "*.ttf"` 为空）。
默认回退链里的常见字体及其许可：

| 字体（`src/text.rs` 候选链） | 许可 | 随包分发的可行性 |
| --- | --- | --- |
| Lato | SIL OFL 1.1 | 可（随附 OFL 文本，改名后才能改字形） |
| DejaVu Sans | Bitstream Vera（类 MIT） | 可（随附声明） |
| Liberation Sans | SIL OFL 1.1 | 可 |
| Droid Sans Fallback | Apache 2.0 | 可（随附许可 + 保留声明） |
| Noto Sans CJK | SIL OFL 1.1 | 可 |
| **Segoe UI / Arial / 微软雅黑 / 黑体 / 宋体 / 等线**（Windows 候选，`C:\Windows\Fonts\`） | **Microsoft 专有** | **不可**：只能运行时读本机文件，绝不能打进安装包 |
| **WenQuanYi Zen Hei**（`wqy-zenhei.ttc`） | **GPL-2.0 + 字体嵌入例外** | 谨慎：分发须随附许可与源；例外条款保证"用字体排出来的东西"不染 GPL |
| **AR PL UMing**（`uming.ttc`） | **Arphic Public License**（copyleft；2010 修订版限非商业） | 谨慎：FSF 认为其与 GPL 不兼容，商业发行前须自行确认 |

候选顺序是**故意排的**：微软字体只在 Windows 上能被读到（读不到就跳过），跨平台优先落 Apache / OFL，GPL / Arphic 的排后面，使默认行为尽量落在宽松许可上。

- **把界面渲染成 PNG（`save_png`）不构成字体再分发**：OFL 与 Bitstream Vera 许可都对"用字体排出来的文档/图像"没有额外限制，`screenshots/` 里的图可以自由分发。
- **如果你要把字体文件和 App 一起打包分发**（例如把 Lato 复制进自己的发行版），那就必须随附该字体的许可文本并遵守其条款（OFL 还要求改名后才能修改字形）。这一步是**使用方**的义务，不是 Gesso 的。

## 4. 算法出处（只有思想，没有代码）

以下实现是照着**公开规范**独立写的，未复制任何项目的源码，因此不构成衍生作品：

| 模块 | 依据 |
| --- | --- |
| `src/inflate.rs`（DEFLATE 解码） | RFC 1950 / RFC 1951；zlib 的 `puff.c` 是同一套 canonical Huffman 表的**在先技术**，本实现只是沿用公开算法（按码长分桶 + 偏移表），代码独立编写 |
| `src/png.rs`（PNG 编码） | PNG 规范（ISO/IEC 15948）、RFC 1951；CRC32 表**运行时由多项式 `0xEDB88320` 生成**，不是抄来的常量表 |
| `src/image.rs`（PNG 解码） | PNG 规范第 9 节的行滤波（含 Paeth 预测器） |
| `src/text.rs`（TrueType 解析与栅格化） | OpenType/TrueType 规范（`glyf`/`loca`/`cmap`/`hmtx`）；4 子扫描线覆盖率是图形学通用做法 |
| `src/canvas.rs`（SDF 圆角抗锯齿） | 有符号距离场，公开图形学技术 |
| `src/icons.rs`（36 个线性图标） | **手写的 24×24 折线坐标**，未摘录 Feather / Lucide / Material 等图标库的数据 |

如果将来引入任何第三方代码片段，请在此处补充"项目名 + 文件 + 许可 + 改动说明"，并在该文件头部加上相应的版权声明。

## 5. 商标与名义使用

- "Rust" 是 Rust 基金会的商标，本项目只作"用 Rust 写的"描述性使用，不使用其 Logo。
- 文档与代码里的 `OpenAI` / `GPT` / `Ollama` 仅用于说明**协议兼容性**（`OpenAiCompat` 指"兼容 OpenAI Chat Completions 协议的端点"），不表示与 OpenAI 或任何厂商存在关联、赞助或背书。
- `Gesso` 是本项目的名字，取自绘画的"石膏底料"；发布到 crates.io 前请自行确认目标命名空间与商标可用性。

## 6. 关于 GPL（专章）

### 6.1 本项目自身不含 GPL

全仓库扫描：没有任何 GPL / AGPL / LGPL 代码片段，没有 GPL 图标或字体被 vendored，`Cargo.lock` 只有 `gesso` 一条。所以要担心"传染"的前提——链接或拷贝 GPL 代码——根本不存在。

### 6.2 运行时会碰到 copyleft 的地方（只有字体）

| 情况 | 是否产生 GPL 义务 |
| --- | --- |
| 运行时从系统读取 GPL 字体（如 `wqy-zenhei`）并渲染 | **不产生**。没有分发字体副本；且该字体自带字体嵌入例外，渲染产物不受 GPL 约束 |
| 用该字体渲染出 PNG 并随仓库分发（`screenshots/`） | **不产生**。图片是"用字体排出来的作品"，不是字体的衍生 |
| 把字体文件打进你的安装包一起分发 | **产生**。这时按字体的许可走：GPL 字体要随附许可与源，Arphic 字体商用前要确认条款 |

这就是为什么 `src/text.rs` 把 Apache（Droid）与 OFL（Noto）排在候选链前面——**默认路径落在宽松许可上**。

### 6.3 反向：Gesso 能不能进 GPL 项目

| 你的项目许可 | 能否用 Gesso | 该取哪一支 |
| --- | --- | --- |
| GPL-3.0 / AGPL-3.0 | 能 | MIT 或 Apache-2.0 都行（Apache-2.0 与 GPLv3 兼容，还额外给你专利授权） |
| **GPL-2.0 only** | 能 | **必须取 MIT 那一支**——Apache-2.0 与 GPLv2 不兼容（专利与赔偿条款），MIT 与 GPLv2 完全兼容 |
| GPL-2.0-or-later | 能 | 取 MIT 最省事 |
| LGPL / MPL / EPL | 能 | 任选 |
| 闭源商用 | 能 | 任选，静态链接也可以 |

写 `MIT OR Apache-2.0` 而不是单 Apache-2.0，价值就在这里：把"GPLv2-only 的项目也能用"这条路留出来了。

### 6.4 Gesso 对下游提什么要求

宽松许可，几乎不提要求：可闭源、可静态链接、可改名、可商用、可再许可。Apache 那一支要求保留版权与许可声明、标注你改过的文件、传递 NOTICE（本项目**刻意不建 NOTICE 文件**，就是为了不给下游增加这条负担）。

### 6.5 什么情况会真的出事

1. 把 `wqy-zenhei` / `uming` 打进商业安装包却不遵守它们的条款；
2. 以后从 GPL 项目往 `gesso` 里拷代码或资源——例如换成 **GNOME Adwaita 图标（LGPL-3 / CC-BY-SA）**、**GNU Unifont（GPL + 例外）**、**GNU FreeFont（GPL + 例外）**；
3. 认为"MIT 项目里贴一段 GPL 代码没事"——那会让整个作品只能按 GPL 分发。

### 6.6 建议的门禁

一旦引入依赖或更换资源，跑一次：

```bash
cargo install cargo-deny
cargo deny check licenses        # 配 deny.toml：allow = ["MIT","Apache-2.0","OFL-1.1","BSD-3-Clause","Unicode-3.0"]
```

现在 0 依赖，这条命令必然通过；它的意义是把"以后某次 PR 拉进 GPL"挡在 CI 里。

---

最后核对：本仓库不含 GPL / AGPL / LGPL 代码，也不含任何"许可不明"的资源文件，因此 `MIT OR Apache-2.0` 的下游用户可以自由地闭源使用、静态链接与再分发。
