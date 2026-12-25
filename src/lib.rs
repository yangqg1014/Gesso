// SPDX-License-Identifier: MIT OR Apache-2.0
// SPDX-FileCopyrightText: 2026 The Gesso Authors
//! # Gesso
//!
//! 一套零依赖的 Rust 声明式 UI 工具包：自带弹性布局、设计令牌、控件库
//! （含虚拟滚动表格）、TrueType 字形栅格化与软件光栅器。既能把界面渲染成
//! 高清 PNG，也能用 `app::App` + `platform::run` 开真窗口跑起来。
//!
//! ```no_run
//! use gesso::prelude::*;
//!
//! let theme = Theme::light();
//! let fonts = Fonts::load_system();
//! let scene = Scene::new();
//! let ui = Ui::new(&theme, &fonts, &scene);
//!
//! let mut root = ui
//!     .card()
//!     .size(420.0, 240.0)
//!     .gap(16.0)
//!     .child(ui.h1("你好，Gesso"))
//!     .child(ui.body("零依赖的 Rust UI 工具包。"))
//!     .child(ui.button("cta", "开始构建", Variant::Primary));
//!
//! let canvas = render(&theme, &fonts, &scene, &mut root, 520.0, 340.0, 2.0);
//! canvas.save_png("hello.png").unwrap();
//! ```

pub mod app;
pub mod ai;
pub mod canvas;
pub mod color;
pub mod element;
pub mod geom;
pub mod icons;
pub mod image;
pub mod inflate;
pub mod layout;
pub mod paint;
pub mod platform;
pub mod png;
pub mod render;
pub mod table;
pub mod text;
pub mod theme;
pub mod tree;
pub mod widgets;

pub mod prelude {
    pub use crate::canvas::Canvas;
    pub use crate::color::Color;
    pub use crate::element::{Align, Content, Dir, Element, Justify, Scene};
    pub use crate::geom::{lerp, EdgeInsets, Point, Radius, Rect, Size};
    pub use crate::icons::{self, Icon};
    pub use crate::image::Image;
    pub use crate::layout::{hit_test, layout};
    pub use crate::paint::{stop, Background, Border, Paint, Shadow};
    pub use crate::render::{layout_root, paint, paint_root, render, render_on, DrawCtx};
    pub use crate::ai::{AiPanel, AiState, ChatMessage, OpenAiCompat, Role, Status};
    pub use crate::table::{Cell, ColumnWidth, SortDir, Table};
    pub use crate::tree::{parse_path, path_of_key, TreeNode, Tree};
    pub use crate::text::{Fonts, TextAlign, TextStyle, Weight};
    pub use crate::theme::{motion, space, Theme, Tone};
    pub use crate::widgets::{glass, gradient_title, swatch, ButtonSize, Ui, Variant};
}

/// 版本号
pub const VERSION: &str = "0.1.0";

/// 一句话简介
pub const TAGLINE: &str = "零依赖 · 声明式 · 像素级精致的 Rust UI 工具包";
