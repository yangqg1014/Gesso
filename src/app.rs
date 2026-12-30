// SPDX-License-Identifier: MIT OR Apache-2.0
// SPDX-FileCopyrightText: 2026 The Gesso Authors
//! 运行时：状态 + 事件 + 每帧重建。
//!
//! Gesso 的视图是纯函数 `Fn(&Ui, &State) -> Element`，运行时负责三件事：
//! 收事件 → 改状态 → 重建树并重绘。没有反射、没有 diff，重建一棵树在
//! 60fps 下完全够用（虚拟滚动保证只构造可见行）。


use crate::canvas::Canvas;
use crate::element::Element;
use crate::geom::Point;
use crate::layout;
use crate::text::Fonts;
use crate::theme::Theme;
use crate::widgets::Ui;

/// 键盘输入。
///
/// 只有 ASCII 可打印字符 + 编辑/导航键；**没有 IME**，中文输入要走宿主自己的输入法
/// （见 GUIDE「已知边界」）。
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    /// 可打印字符（已按 Shift / CapsLock 换算过）
    Char(char),
    Backspace,
    Enter,
    Tab,
    Escape,
    Delete,
    Left,
    Right,
    Up,
    Down,
    Home,
    End,
    PageUp,
    PageDown,
}

/// 输入事件
#[derive(Clone, Copy, Debug)]
pub enum Event {
    /// 指针移动（逻辑像素）
    Pointer(f32, f32),
    /// 按下左键
    Down(f32, f32),
    /// 抬起左键
    Up(f32, f32),
    /// 离开窗口
    Leave,
    /// 滚轮（正数向下）
    Wheel(f32),
    /// 键盘（先用 [`App::on_key`] 装一个处理器，否则会被忽略）
    Key(Key),
    /// 窗口尺寸变化
    Resize(f32, f32),
    /// 系统要求重画（`WM_PAINT`：被遮挡后露出、最小化还原、被别的窗口盖过）
    Repaint,
    /// 关闭窗口
    Close,
}

/// 交互状态：由运行时维护，视图只读
#[derive(Clone, Debug)]
pub struct State {
    pub pointer: Point,
    /// 指针当前命中的控件 key
    pub hover: Option<String>,
    /// 按下时命中的控件 key
    pub press: Option<String>,
    /// 这一次「按下 → 抬起」算作一次点击的控件 key。
    ///
    /// 后端的一轮 `pump()` 里经常同时拿到 `Down` 和 `Up`：`press` 会被立刻清掉，
    /// 宿主循环下一轮再去读就什么也没有了（表现就是"点了没反应"）。所以点击
    /// 结果单独放在这里，由 [`App::take_click`] 取走，或者交给 [`App::on_click`]。
    pub clicked: Option<String>,
    /// 获得焦点的控件 key（点击即聚焦）
    pub focus: Option<String>,
    /// 滚轮累计位移，视图自己决定怎么解释
    pub wheel: f32,
    /// 已绘制的帧数
    pub frames: u64,
    pub width: f32,
    pub height: f32,
}

impl State {
    pub fn new(width: f32, height: f32) -> State {
        State {
            pointer: Point::new(-1.0, -1.0),
            hover: None,
            press: None,
            clicked: None,
            focus: None,
            wheel: 0.0,
            frames: 0,
            width,
            height,
        }
    }

    pub fn hovered(&self, key: &str) -> bool {
        self.hover.as_deref() == Some(key)
    }

    pub fn focused(&self, key: &str) -> bool {
        self.focus.as_deref() == Some(key)
    }
}

/// 应用：把「视图函数 + 状态」跑起来
pub struct App {
    pub theme: Theme,
    pub fonts: Fonts,
    pub state: State,
    build: Box<dyn Fn(&Ui, &State) -> Element>,
    canvas: Option<Canvas>,
    scale: f32,
    /// 上一帧重建的树：事件比渲染先到，命中判定要查它
    last_root: Option<Element>,
    /// 键盘处理器：框架不持有文本状态，由宿主在这里改自己的数据
    on_key: Option<Box<dyn FnMut(Key)>>,
    /// 点击处理器：一次「按下 + 抬起」触发一次，参数是命中控件的 key
    on_click: Option<Box<dyn FnMut(&str)>>,
}

impl App {
    pub fn new(
        width: f32,
        height: f32,
        scale: f32,
        theme: Theme,
        fonts: Fonts,
        build: impl Fn(&Ui, &State) -> Element + 'static,
    ) -> App {
        App {
            theme,
            fonts,
            state: State::new(width, height),
            build: Box::new(build),
            canvas: None,
            scale,
            last_root: None,
            on_key: None,
            on_click: None,
        }
    }

    pub fn size(&self) -> (f32, f32) {
        (self.state.width, self.state.height)
    }

    pub fn canvas(&self) -> Option<&Canvas> {
        self.canvas.as_ref()
    }

    /// 处理一个事件，返回是否需要重绘
    pub fn dispatch(&mut self, ev: Event) -> bool {
        match ev {
            Event::Pointer(x, y) => {
                if (self.state.pointer.x - x).abs() < 0.01 && (self.state.pointer.y - y).abs() < 0.01 {
                    return false;
                }
                self.state.pointer = Point::new(x, y);
                // 用上一帧的布局立刻算命中，避免高亮慢一帧
                self.state.hover = layout::hit_test_key_root(self.last_root.as_ref(), x, y);
                true
            }
            Event::Down(x, y) => {
                self.state.pointer = Point::new(x, y);
                self.state.press = layout::hit_test_key_root(self.last_root.as_ref(), x, y);
                self.state.focus = self.state.press.clone();
                true
            }
            Event::Up(x, y) => {
                self.state.pointer = Point::new(x, y);
                // 抬起点必须还落在按下时的那个控件上，才算一次点击
                // （按住拖到别的控件再松手 = 取消操作，不是点击）
                let up_hit = layout::hit_test_key_root(self.last_root.as_ref(), x, y);
                let pressed = self.state.press.take();
                let clicked = match (pressed, up_hit) {
                    (Some(p), Some(u)) if p == u => Some(p),
                    _ => None,
                };
                if let Some(k) = clicked {
                    self.state.clicked = Some(k.clone());
                    if let Some(handler) = self.on_click.as_mut() {
                        handler(&k);
                    }
                }
                true
            }
            Event::Leave => {
                self.state.pointer = Point::new(-1.0, -1.0);
                self.state.hover = None;
                true
            }
            Event::Wheel(d) => {
                self.state.wheel += d;
                true
            }
            Event::Resize(w, h) => {
                if (self.state.width - w).abs() < 0.5 && (self.state.height - h).abs() < 0.5 {
                    return false;
                }
                self.state.width = w;
                self.state.height = h;
                self.canvas = None;
                true
            }
            Event::Key(k) => match self.on_key.as_mut() {
                Some(handler) => {
                    handler(k);
                    true
                }
                None => false,
            },
            Event::Repaint => true,
            Event::Close => true,
        }
    }

    /// 装键盘处理器。框架不存文本状态：在里面改你自己的 `Rc<RefCell<String>>`
    /// 或别的容器，视图函数读同一份即可。
    pub fn on_key(&mut self, handler: impl FnMut(Key) + 'static) {
        self.on_key = Some(Box::new(handler));
    }

    /// 装点击处理器：一次完整的「按下 → 抬起」在同一个控件上，就回调一次。
    ///
    /// 回调里可以直接改你自己的状态（比如 `Rc<RefCell<usize>>` 里的选中项），
    /// 视图函数读到新值，下一帧就变。同一个控件连点多次也会收到多次回调。
    pub fn on_click(&mut self, handler: impl FnMut(&str) + 'static) {
        self.on_click = Some(Box::new(handler));
    }

    /// 取走这次点击命中的控件 key（轮询风格，配合宿主自己的循环用）。
    ///
    /// 装了 [`App::on_click`] 也照样能取：回调负责干活，这个负责让宿主知道
    /// "刚点的是谁"。取一次就清空，同一次点击不会被派发两遍。
    pub fn take_click(&mut self) -> Option<String> {
        self.state.clicked.take()
    }

    /// 重建 + 布局 + 绘制，返回这一帧的画布。
    ///
    /// 内部最多重建两次：第一次画完后如果命中结果变了（比如同时来了滚轮和
    /// 移动，行的位置全变了），就带着新的 hover 重建一次，保证画面里的高亮
    /// 永远和指针一致，不会慢一帧。
    pub fn render(&mut self) -> &Canvas {
        let App {
            theme,
            fonts,
            state,
            build,
            canvas,
            scale,
            last_root,
            on_key: _,
            on_click: _,
        } = self;

        let (w, h) = (state.width.max(1.0), state.height.max(1.0));
        let need_new = match canvas {
            Some(c) => c.logical_size() != (w, h),
            None => true,
        };
        if need_new {
            *canvas = Some(Canvas::new(w, h, *scale));
        }

        // 收敛：只布局 + 命中，不画。
        // 事件永远比这一帧的布局早到，所以可能要按新的 hover 重建一次；
        // 但绘制不必参与收敛——画最后那一遍就够了。
        let mut pass = 0;
        let mut root = loop {
            let scene = scene_for(state);
            let ui = Ui::new(theme, fonts, &scene);
            let mut candidate = (build)(&ui, state);
            crate::render::layout_root(&mut candidate, w, h, fonts, *scale);

            let hit = if state.pointer.x >= 0.0 {
                crate::layout::hit_test_key(&candidate, state.pointer).map(|s| s.to_string())
            } else {
                None
            };
            let settled = hit == state.hover || pass >= 1;
            state.hover = hit;
            if settled {
                break candidate;
            }
            pass += 1;
        };

        // 只画一遍（Shape 闭包在绘制时读 scene，所以按最终状态重建一次）
        let scene = scene_for(state);
        let c = canvas.as_mut().unwrap();
        c.fill(theme.bg);
        crate::render::paint_root(c, theme, fonts, &scene, &mut root);

        *last_root = Some(root);
        state.frames += 1;
        canvas.as_ref().unwrap()
    }

    /// 强制先布局一遍（收到 Down 事件时如果还没渲染过，用它补一次命中判定）
    pub fn sync_hit(&mut self) {
        if self.last_root.is_none() {
            self.render();
        }
    }
}

/// 把交互状态摊成这一帧的 [`Scene`]。
fn scene_for(state: &State) -> crate::element::Scene {
    let mut scene = crate::element::Scene::new();
    scene.time = state.frames as f32 / 60.0;
    if let Some(k) = &state.hover {
        scene.hover.insert(k.clone());
    }
    if let Some(k) = &state.press {
        scene.press.insert(k.clone());
    }
    if let Some(k) = &state.focus {
        scene.focus.insert(k.clone());
    }
    scene
}
