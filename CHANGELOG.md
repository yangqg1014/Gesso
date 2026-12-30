# 变更记录

格式参照 [Keep a Changelog](https://keepachangelog.com/zh-CN/1.1.0/)，版本号遵循 [语义化版本](https://semver.org/lang/zh-CN/)。

## [0.1.5] - 2026-12-30

这一版只解决「窗口能用起来」的问题：Win32 后端换了窗口过程，点击不再丢。

### 修复

- **标题栏拖不动、边框拉不动、首击被吃掉**：后端沿用系统预置 `STATIC` 类且没有子类化，原始过程对整个非客户区返回 `HTTRANSPARENT`，鼠标事件穿透到桌面。现在用 `SetWindowLongPtrW(GWLP_WNDPROC)` 挂自己的窗口过程，把非客户区消息（`0x0081–0x0088`、`0x00A0–0x00A9`，含 `WM_NCHITTEST` / `WM_NCLBUTTONDOWN`）交给 `DefWindowProcW` 按窗口样式判定，其余转发原过程。
- **点击没反应**：`WM_LBUTTONDOWN` 和 `WM_LBUTTONUP` 常落在同一轮 `pump()`，`State.press` 刚写就被清掉，宿主下一轮读到空值。现在按下时记住命中项，抬起时校验落点一致后写入 `State.clicked`，由 `take_click()` 或 `on_click` 回调派发一次。
- **遮挡 / 最小化还原后白屏或卡死**：`WM_PAINT` 现在先 `ValidateRect` 再置标志位，主循环补一个 `Event::Repaint` 触发重绘（脏区不确认会被无限重投，`pump()` 不再返回）。
- **窗口不真正激活、键盘焦点拿不到**：未识别消息现在都 `DispatchMessageW`；`WM_MOUSEACTIVATE` 返回 `MA_ACTIVATE`，第一下点击就能用。
- **拖到窗口外丢事件**：按下 `SetCapture`、抬起 `ReleaseCapture`。
- `WM_CLOSE` 改为只置标志位，不再让窗口在自己的过程里先被销毁。

### 新增

- `App::on_click(|key| ...)` 点击回调、`App::take_click() -> Option<String>` 轮询接口。
- `State.clicked`：本轮尚未被取走的点击。
- `Event::Repaint`：系统要求重画（遮挡后露出、最小化还原）。
- `WM_CHAR` 全 BMP 可打印字符直接进 `Key::Char`，中文输入可用（Win32 实测）。

### 文档

- `README.md` / `GUIDE.md` / `GUIDE.en.md`：Win32 子类化原理、点击派发规则、新增 API 与截图证据。

## [0.1.4] - 2026-12-28

### 修复

- `src/platform/mod.rs` 里 x11 / win32 未按 `#[cfg]` 隔离，Windows 上编译失败（LLP64 与 LP64 的 `c_ulong` 宽度不同）。
- `win32.rs` 用 POSIX `dlopen` 打开 `user32.dll`，Windows 上永远失败 → 改 `LoadLibraryA` + `GetProcAddress`。
- 字体候选只有 Linux 路径，且 `faces` 为空仍被下标访问导致 panic → 补 Windows 候选（Segoe UI / 微软雅黑 / 黑体 / 宋体 / 等线）+ 目录扫描兜底 + 判空。
- `WM_SIZE` 是同步 `SendMessage`，收不到 → 开窗后立刻量客户区，`pump()` 每轮比对，`platform::run` 首帧前对齐尺寸。
- `examples/bench.rs` 写死 `/tmp/bench.png` → `std::env::temp_dir()`。

### 新增

- CI 矩阵加 `windows-latest`（`cargo check --all-targets` + `cargo test`）。

## [0.1.3] - 2026-12-25

### 新增

- 树形控件（可选展开态、虚拟视口、引导线、多根森林）。
- AI 控件与接入层（`AiState` 状态机、`Transport`、`OpenAiCompat`）。
- 表格虚拟滚动、固定表头、行 key 命中。

## [0.1.2] - 2026-12-20

### 新增

- 中英双语文档 `GUIDE.md` / `GUIDE.en.md`。
- 设计令牌主题、`Tone` 语义色、玻璃与渐变背景。

## [0.1.1] - 2026-12-18

### 新增

- `examples/window.rs`：10 万行虚拟滚动表格真窗口示例。
- X11 后端（`dlopen`，运行时取符号）。

## [0.1.0] - 2026-12-16

首个版本：零依赖渲染内核。

- 自写软件光栅器：SDF 圆角 / 描边 / 圆环、线性与径向渐变、盒式模糊、投影、内阴影、发光、噪点、遮罩。
- 自写 TrueType 解析 + 4 子扫描线栅格化 + 字形缓存，中英混排回退。
- 自写 PNG 编解码（deflate / inflate、5 种行滤波）。
- 弹性布局、20+ 控件、`app::App` 交互运行时。

[0.1.5]: https://github.com/yangqg1014/Gesso/compare/v0.1.4...v0.1.5
[0.1.4]: https://github.com/yangqg1014/Gesso/compare/v0.1.3...v0.1.4
[0.1.3]: https://github.com/yangqg1014/Gesso/compare/v0.1.2...v0.1.3
[0.1.2]: https://github.com/yangqg1014/Gesso/compare/v0.1.1...v0.1.2
[0.1.1]: https://github.com/yangqg1014/Gesso/compare/v0.1.0...v0.1.1
[0.1.0]: https://github.com/yangqg1014/Gesso/releases/tag/v0.1.0
