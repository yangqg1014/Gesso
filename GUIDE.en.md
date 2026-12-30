# Gesso Developer Guide

> **English version of [`GUIDE.md`](GUIDE.md).** The Chinese file is the source of truth; this is a full translation.
> 🌐 中文原版：[`GUIDE.md`](GUIDE.md)
>
> For design rationale and screenshots read `README.md`. For exact signatures read section 16, or just read the source.
>
> Version 0.1.0 ｜ MSRV 1.70 ｜ Dependencies: **zero** ｜ License: MIT OR Apache-2.0

Every snippet below mirrors `examples/guide.rs`, which compiles and renders real images (`cargo run --release --example guide`); the section 9 drawing snippet is additionally compiled by `examples/snippets.rs`. Only the UI copy inside the snippets is localized to English; the screenshots in `README.md` and `screenshots/` still show the Chinese copy.

---

## Contents

1. [What it is, and when to use it](#1-what-it-is-and-when-to-use-it)
2. [Adding it to your project](#2-adding-it-to-your-project)
3. [Mental model](#3-mental-model)
4. [Your first screen](#4-your-first-screen)
5. [Layout](#5-layout)
6. [Text and fonts](#6-text-and-fonts)
7. [Theme and design tokens](#7-theme-and-design-tokens)
8. [Widget cheat sheet](#8-widget-cheat-sheet)
9. [Custom drawing](#9-custom-drawing)
10. [Table](#10-table)
11. [Interaction runtime](#11-interaction-runtime)
12. [Window backends and host integration](#12-window-backends-and-host-integration)
13. [Rendering output and integration](#13-rendering-output-and-integration)
14. [Pitfalls (symptom → cause → fix)](#14-pitfalls-symptom--cause--fix)
15. [Performance and debugging](#15-performance-and-debugging)
16. [API index](#16-api-index)
17. [Icon list](#17-icon-list)

---

## 1. What it is, and when to use it

Gesso is a **declarative UI toolkit written in nothing but `std`**. You describe a tree of `Element`s; it lays them out, rasterizes glyphs, paints pixels, and hands you a canvas — either a PNG file or an actual window.

| What you might want | How Gesso does it |
| --- | --- |
| Render a pixel-perfect PNG (2×/3×) | `render()` + `canvas.save_png()` ✅ |
| Long, auto-height images (detail pages, docs) | `measure_height()` then render ✅ |
| A desktop app (real window, clicks, wheel) | `app::App` + `platform::run()` ✅ |
| Plug into wgpu / SDL / your own pipeline | Consume `canvas.data()` (RGBA8) ✅ |
| Rich text editing, IME, accessibility tree | ❌ out of scope (`text_field` paints, it does not take keyboard input) |
| Deep trees / tables with tens of thousands of nodes | Tables have virtual scrolling; everything else you scale yourself ⚠️ |

Rule of thumb: **use it when you want "accurate and beautiful" without pulling 300 crates in for one card.** If you want a mature application framework, use egui or iced.

---

## 2. Adding it to your project

```toml
# Cargo.toml
[dependencies]
gesso = { path = "../gesso" }        # or crates.io once published
```

```rust
use gesso::prelude::*;
```

`prelude` exports: `Canvas` `Color` `Element` `Dir` `Align` `Justify` `Content` `Scene` `Point` `Rect` `Size` `Radius` `EdgeInsets` `Paint` `Background` `Border` `Shadow` `stop` `Theme` `Tone` `space` `motion` `Fonts` `TextStyle` `Weight` `TextAlign` `Ui` `Variant` `ButtonSize` `Icon` `icons` `render` `render_on` `paint` `DrawCtx` `layout` `hit_test` `Table` `Cell` `ColumnWidth` `SortDir` `glass` `gradient_title` `swatch` `Image`.

The runtime and window backends are **not** in the prelude — most render-to-PNG code never needs them:

```rust
use gesso::app::{App, Event, Key, State};
use gesso::platform;
```

> ⚠️ **Always `--release`.** Per-pixel rasterization is dozens of times slower in debug builds; a single 2× hero image can go from 1s to 30s.

---

## 3. Mental model

Three ideas and you can use the whole thing.

**① The view is a tree, not a set of objects.** No `Widget` trait, no `impl` blocks, no lifetimes. `Element` is a plain struct with chainable setters:

```rust
let el = Element::row()          // direction: Row / Column / Stack
    .h(40.0)                     // layout
    .pad_xy(12.0, 0.0)           // padding
    .gap(8.0)                    // space between children
    .radius(10.0)                // background radius
    .fill(theme.surface_2)       // background fill
    .key("my-row")               // interaction key (optional)
    .child(ui.body("hi"));       // children
```

**② Rendering is one straight line.** No diffing, no scheduler, no dirty flags:

```
build Element tree → measure → arrange → paint
```

`render()` re-measures and re-paints the whole tree every time. So "changing state" means "building the tree again".

**③ Interaction state is data, not callbacks.** `Scene` only records who is hovered / pressed / focused; widgets derive their own colors from it:

```rust
let scene = Scene::new().hover(&["btn"]).at(0.5);   // static mock: pretend the cursor rests on "btn"
```

At runtime `App` fills the `Scene` for you (section 11). That is why **the same widget code produces both static design mockups and live interactive UI**.

---

## 4. Your first screen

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
        .child(ui.h2("Hello, Gesso"))
        .child(ui.body("This UI is drawn with nothing but std."))
        .child(ui.button("cta", "Get started", Variant::Primary));

    let canvas = render(&theme, &fonts, &scene, &mut root, 420.0, 220.0, 2.0);
    canvas.save_png("hello.png").unwrap();   // writes 840×440
}
```

Four long-lived roles cover almost every piece of code you will write:

| Value | Purpose | Lifetime |
| --- | --- | --- |
| `theme: Theme` | colors, type scale, radii, shadows | whole program |
| `fonts: Fonts` | faces + glyph cache | whole program (**never rebuild per frame**) |
| `scene: Scene` | hover / press / focus state | one frame |
| `ui: Ui` | widget factory borrowing the three above | one frame |

---

## 5. Layout

### 5.1 The three containers

| Constructor | Main axis | Cross axis | Typical use |
| --- | --- | --- | --- |
| `Element::row()` | horizontal | vertical | toolbars, card headers, table rows |
| `Element::col()` | vertical | horizontal | pages, cards, lists |
| `Element::stack()` | — | — | layering: backdrop + content, chart + marker, absolute positioning |

### 5.2 Sizing

```rust
.w(120.0) .h(40.0)            // fixed
.size(120.0, 40.0)            // both
.min_w(80.0) .min_h(32.0)     // lower bounds (widen when content is bigger)
.max_w(320.0)                 // upper bound (useful for wrapped text)
.grow(1.0)                    // share of the remaining main-axis space
```

Rules:

- `grow` only affects the **main axis** (width inside a Row, height inside a Column). `grow(0)` is the default and does not participate.
- Remaining space = parent content box on the main axis − sum of children sizes − total `gap`; it is split by weight.
- **Cross-axis defaults differ**: children of a `Column` default to `Align::Stretch` (fill the width); children of a `Row` default to `Align::Start` (top aligned). This deliberately matches CSS flex defaults.
- **A child with an explicit cross-axis size is not stretched.** A `.w(120.0).h(72.0)` tile inside a Row keeps its 72px height. Conversely, if a card "doesn't fill", add `.grow(1.0)` or an explicit `.h()`.

### 5.3 Alignment

```rust
.align(Align::Center)        // parent: how children sit on the cross axis
.justify(Justify::End)       // parent: where children sit along the main axis
.self_align(Align::End)      // child: override the parent's align for myself
.center()                    // = align(Center) + justify(Center)
```

| Value | Meaning |
| --- | --- |
| `Align::Start/Center/End` | leading / centered / trailing |
| `Align::Stretch` | fill the cross axis (ignored when an explicit size is set) |
| `Justify::Start/Center/End` | pack at start / center / end |
| `Justify::SpaceBetween` | first and last flush, even gaps between |
| `Justify::SpaceAround` | equal space on both sides of each child |

The workhorse trick: `child(ui.spacer())` pushes everything after it to the far end. `spacer()` is just `row().grow(1.0).h(0.0)`.

### 5.4 Padding, gaps, displacement

```rust
.pad(16.0)                   // all sides
.pad_xy(12.0, 8.0)           // horizontal / vertical
.pad_h(12.0) .pad_v(8.0)     // one axis
.padding(EdgeInsets::new(8.0, 12.0, 8.0, 12.0))  // top right bottom left
.gap(8.0)                    // between children
.offset(0.0, -2.0)           // visual shift, no layout impact (hover lift, entry animation)
.position(x, y)              // absolute position, Stack only
.opacity(0.4)                // whole subtree alpha
.clip()                      // clip overflowing content (scroll viewports)
.wrap()                      // wrap text (text elements only)
```

`offset` vs `position`: **`offset` only moves pixels; `position` changes where the element is placed** (and is only interpreted by a Stack).

### 5.5 How Stack positions children

Children fill the content box by default, then are positioned in three steps:

```rust
Element::stack().size(200.0, 120.0)
    .child(backdrop)                                  // fills
    .child(Element::row().self_align(Align::End))     // pinned right
    .child(Element::row().position(8.0, 8.0))         // then offset by 8,8
```

1. Size: the child's own `w/h`, otherwise the content box;
2. Horizontal: `self_align` (falling back to the parent's `align`);
3. Vertical: the parent's `justify`;
4. Finally `position` is added on top.

> Corollary: **text inside a Stack fills the whole box and draws from its top-left corner** (text is drawn top-left aligned in its rect and ignores `center()`). To center it, wrap it in `Element::row().center()` — in a Row the text is laid out at its natural width, so `justify(Center)` works.

### 5.6 Scroll viewport

Scrolling is a paint-time displacement plus clipping — it never re-runs layout:

```rust
// the primitive: children shift up by 70, hit testing compensates
Element::col().h(240.0).clip().scroll_y(70.0).child(long_content);

// ready-made widgets (the bar needs the content height)
ui.scroll_view(240.0, offset, content);
ui.scroll_view_with_bar(240.0, offset, content_h, content);
```

- Content is laid out at its **natural height** first and then clipped, so it can be taller than the viewport with no measuring tricks;
- `offset` comes from your own state (the framework holds no scroll state) — usually the wheel accumulator, clamped to `content_h - viewport_h`;
- Hit testing accounts for both `clip` and `scroll`: rows scrolled out are not clickable, and the half-visible row at the top edge is.

### 5.7 Troubleshooting checklist

- Card doesn't fill its parent → add `.grow(1.0)`.
- Icon or pill stretched across the row → don't set `.w()` and expect stretching; the two are mutually exclusive.
- Text didn't wrap at the width you expected → wrapping needs a width from the parent: `.grow(1.0)` or `.w(320.0)`, otherwise it measures as one long line.
- Children visibly escape the container → you didn't `.clip()`; note `clip` only affects painting, not layout (14.8).

---

## 6. Text and fonts

### 6.1 Font sets

```rust
let fonts = Fonts::load_system();     // probe the system: 4 Latin weights + 1 CJK face
let fonts = Fonts::load(
    [regular, medium, semibold, bold], // paths, one per Latin weight
    "/path/to/your-cjk.ttf",           // primary CJK face
);
```

- Fallback: if a Latin face lacks a glyph, the CJK face is used; if nobody has it you get a box (`Face::has_glyph` lets you check ahead of time).
- `Fonts` is reference-counted with a glyph cache; `clone()` copies the `Rc`s and starts a fresh cache. **Build it once in `main`, clone it everywhere** — never call `load_system()` per frame (measured 1.5ms — but it **throws the glyph cache away**: 60 glyphs take 0.93ms cold vs 0.11ms warm, and the gap grows with the number of sizes and weights).
- A missing custom font file does not panic; it silently falls back to the system default.

### 6.2 `TextStyle`

```rust
TextStyle::new(13.5, Weight::Medium, theme.text)
    .line_height(20.0)      // defaults to size × 1.4
    .tracking(0.3)          // letter spacing in pixels
    .align(TextAlign::Right)// multi-line alignment
    .paint(Paint::linear(100.0, vec![stop(0.0, c1), stop(1.0, c2)])) // gradient text
```

| Field | Notes |
| --- | --- |
| `size` | font size in logical pixels |
| `weight` | `Regular / Medium / Semibold / Bold` — maps to the 4 Latin face slots |
| `color` | solid color |
| `line_height` | line box height; **glyphs are vertically centered inside the box**, so generous line heights never push text to the top |
| `letter_spacing` | tracking |
| `align` | left / center / right for multi-line text |
| `paint` | when set, overrides `color` with a gradient |

### 6.3 The theme's type scale (preferred)

```rust
ui.display("34/700")   ui.h1(..)   ui.h2(..)   ui.h3(..)
ui.body(..)            // wraps automatically
ui.body_sm(..)         // smaller body, wraps automatically
ui.label(..)           ui.caption(..)   ui.strong(..)
ui.mock_text("14/Regular", 14.0, color) // ad-hoc style
```

The scale lives in `theme.typography.{display,h1,h2,h3,body,body_sm,label,caption,number}` and moves with the theme.

### 6.4 Measuring and drawing text yourself

Custom drawing often needs this:

```rust
let w = fonts.measure("some text", &style, scale);        // single-line width (logical px)
let lines = fonts.wrap("long text", &style, 240.0, scale);// split into lines by width
fonts.draw(canvas, "one line", rect, &style);             // draw one line, top-left aligned to rect
fonts.draw_lines(canvas, &lines, rect, &style);           // draw multiple lines
let h = fonts.block_height(lines.len(), &style);          // total height of N lines
```

---

## 7. Theme and design tokens

### 7.1 Two built-in themes

```rust
let theme = Theme::light();
let theme = Theme::dark();
let theme = Theme::light().with_accent(Color::hex(0x0EA5E9), Color::hex(0x6366F1)); // rebrand
```

`Theme` fields (all `pub`, mutate them directly):

| Group | Fields |
| --- | --- |
| Surfaces | `bg` `surface` `surface_2` `surface_3` `overlay` |
| Text | `text` `text_soft` `text_muted` `text_faint` |
| Borders | `border` `border_strong` |
| Brand | `accent` `accent_2` `accent_soft` `on_accent` |
| Semantic | `success` `warning` `danger` `info` (each with a `_soft` variant) |
| Radii | `radius_sm/md/lg/xl/xxl/pill` |
| Shadows | `shadow_1..shadow_4` (dark theme ships a heavier, darker set) |
| Type | `typography` |
| Meta | `name` `dark` |

Helpers: `theme.hairline()` (1px separator color), `theme.card_shadow()`, `theme.top_highlight()` (inner top gloss), `theme.accent_glow()`, `theme.brand_paint()`, `theme.tone(Tone) -> (color, soft)`.

### 7.2 Semantic `Tone`

```rust
ui.badge("Done", Tone::Success);
ui.progress(0.6, Tone::Accent);
Cell::value("+12%", Tone::Success);
```

`Tone::{Accent, Success, Warning, Danger, Info, Neutral}`. `theme.tone()` returns both the solid and the soft background, already adapted for dark mode — **don't hand-mix these colors.**

### 7.3 Spacing and motion

```rust
space::{XXS 2, XS 4, S 8, M 12, L 16, XL 24, XXL 32, HUGE 48, GIANT 72}
motion::{FAST 0.14, BASE 0.24, SLOW 0.42}     // seconds
motion::standard(t) / motion::enter(t) / motion::spring(t)   // easing curves
```

Animation is yours to drive (there is no animation system): put time in a variable, compute a 0..1 `t`, then feed `offset` / `opacity` / color interpolation.

### 7.4 Reskinning in practice

```rust
let dark = theme.dark;
let bg   = if dark { theme.surface_2 } else { theme.surface };
let text = theme.text.with_alpha(0.7);
```

You don't write two sets of components — **every color comes from the theme**, so both themes come for free. To add a "high contrast" theme, start from `Theme::light()` and override a handful of fields.

---

## 8. Widget cheat sheet

Every widget is a method on `Ui`. The `key` argument is the interaction identity: you need one (unique in the tree) if the widget should react to hover or clicks.

### 8.1 Text

| Method | Description |
| --- | --- |
| `ui.display/h1/h2/h3(s)` | heading scale |
| `ui.body(s) / body_sm(s)` | body copy, wraps |
| `ui.label(s) / caption(s) / strong(s)` | small label / helper text / bold body |
| `ui.text(s, &TextStyle)` | arbitrary style |

### 8.2 Buttons

```rust
ui.button("save", "Save", Variant::Primary);
ui.button_sized("save", "Save", Variant::Primary, ButtonSize::Lg, Some(&icons::CHECK));
ui.icon_button("bell", &icons::BELL, Variant::Ghost, 34.0);
```

- `Variant`: `Primary / Secondary / Ghost / Subtle / Danger / Link`
- `ButtonSize`: `Sm / Md / Lg / Xl` (height, font size and horizontal padding come from a size table)
- Buttons read `scene.hovered(key)` / `pressed(key)` / `focused(key)` themselves — you only supply the key.

### 8.3 Forms

```rust
ui.text_field("q", "Search", Some("value"), Some(&icons::SEARCH));
ui.toggle("notify", true);
ui.checkbox("agree", "I accept the terms", true);
ui.radio("plan", "Monthly", false);
ui.slider("vol", 0.66);
ui.segmented(&["Day", "Week", "Month"], 1, "range");   // keys become range0 / range1 ...
ui.tabs(&["Overview", "Members", "Settings"], 0, "tab");
```

> `text_field` **only paints**: placeholder, value, focus ring and caret color. Keyboard input is your job at the runtime level (see 11.4).

### 8.4 Display

```rust
ui.badge("New", Tone::Accent);           ui.badge_dot("Online", Tone::Success);
ui.chip("only_mine", "Only mine", false);// third argument is `active`
ui.counter_badge(12);                    ui.keycap("Ctrl K");
ui.avatar("CM", c0, c1, 32.0);           ui.avatar_with_status("CM", c0, c1, 32.0, true);
ui.icon_tile(&icons::ZAP, Tone::Warning, 40.0);
ui.progress(0.72, Tone::Accent);
ui.tooltip("small dark bubble");          ui.toast("Saved", &icons::CHECK, Tone::Success);
ui.alert("Heads up", "Some explanation", Tone::Warning, &icons::SHIELD);
```

### 8.5 Data visualization

```rust
ui.stat_card("MRR", "$482K", Some((12.4, Tone::Success)), &[0.3, 0.5, 0.4, 0.8], Tone::Accent);
ui.sparkline(&[0.2, 0.5, 0.34, 0.7], 40.0, Tone::Accent);
ui.area_chart(&[12.0, 18.0, 15.0, 24.0, 30.0], 180.0, &["Mon", "Tue", "Wed", "Thu", "Fri"], Some(4), "k");
ui.bar_chart(&[0.4, 0.7, 0.5, 0.9], &["Mon", "Tue", "Wed", "Thu"], 160.0);
ui.donut(&[(0.5, theme.accent), (0.3, theme.success), (0.2, theme.surface_3)], 140.0, "68%", "done");
```

All of these are `Shape`-based and adapt to their box. `area_chart`'s marker bubble picks its colors from the theme, so it stays readable on dark.

### 8.6 Navigation and containers

```rust
ui.nav_item("nav.0", &icons::HOME, "Overview", true, Some(3));
ui.list_row("me", &icons::USER, "Shen Zhibai", "Product design", ui.badge("Pro", Tone::Accent));
ui.breadcrumb(&["Home", "Project", "Settings"]);

ui.scroll_view(h, offset, content);                            // viewport, no bar
ui.scroll_view_with_bar(h, offset, content_h, content);        // viewport + right-hand bar
ui.tree();            // tree (see 8.7)
ui.ai_panel();        // AI chat panel (see 8.8)
ui.card();            // surface + radius + shadow + border, padding 24, gap 12
ui.panel();           // secondary surface, padding 16
ui.section("Title", "Description");
ui.divider();  ui.vdivider(24.0);  ui.spacer();
```


### 8.7 Tree

```rust
let files = TreeNode::new("src", "src")
    .icon(&icons::FOLDER)
    .open(true)                                   // the static default, stored in the data
    .child(TreeNode::new("ai", "ai.rs").badge("new", Tone::Success))
    .child(TreeNode::new("table", "table.rs"))
    .child(TreeNode::new("zip", "0.1.0.zip").dim(true));   // grey, inert

let el = ui.tree()
    .root(files)                  // or .nodes(vec![...]) for a forest
    .row_height(30.0)
    .indent(18.0)                 // pixels per level
    .hover_keys("tree.")          // row keys: tree.0 / tree.0.1 / tree.0.1.2
    .selected(Some("0.1"))
    .guides(true)                 // indent guides (├ └)
    .build();
```

| Method | Effect |
| --- | --- |
| `root(TreeNode)` / `nodes(Vec<TreeNode>)` | one root / several |
| `row_height(px)` / `indent(px)` | row height / pixels per level |
| `hover_keys("tree.")` | key prefix (defaults to `tree.`) |
| `selected(Option<&str>)` | selected **index path** (`"0.1.2"`) |
| `guides(bool)` | indent guides, on by default |
| `viewport(h)` / `offset(px)` | virtual viewport + scroll (hit-testing compensates) |
| `expanded(Fn(&str) -> bool)` | expansion predicate (use this when interactive) |
| `w(px)` | fixed width |

`TreeNode` chain: `new(id, label)` / `icon` / `badge(text, tone)` / `sub(text)` / `open(bool)` / `dim(bool)` / `child` / `children` / `has_children()` / `count()`.

**Key point: row keys are index paths, not labels.** `tree.0.2` means "the 3rd child of the 1st root", so renaming a label never shifts selection.

**Wiring interaction** (expansion is your state, not the widget's):

```rust
use std::collections::HashSet;

let mut open: HashSet<String> = HashSet::from(["0".to_string(), "0.0".to_string()]);

// in your event loop:
if let Event::Down(..) = ev {
    if let Some(path) = st.focus.as_deref().and_then(tree::path_of_key) {
        if !open.remove(path) {
            open.insert(path.to_string());
        }
        need_repaint = true;
    }
}

// in the view:
ui.tree().root(files())
    .expanded(|p| open.contains(p))     // the closure borrows open
    .selected(st.focus.as_deref().and_then(tree::path_of_key))
    .build()
```

`tree::path_of_key("tree.0.1")` → `Some("0.1")`, `tree::parse_path("0.1")` → `Some([0, 1])`.

Extras: `tree::tree_card(ui, "Title", body)` (titled container) and `tree::tree_status("Synced", Tone::Success, ui)` (dot + label).

> Trees with tens of thousands of nodes: `.viewport(h).offset(px)` skips building off-screen rows entirely — same idea as the table's `.virtual_rows()`.

### 8.8 AI widgets

```rust
ui.ai_panel()                                     // full chat panel
    .title("Gesso Copilot")
    .model("qwen3:4b", true)                      // true = local (green dot)
    .state(&ai_state)                             // messages / status / draft / suggestions in one go
    .size(430.0, 520.0)
    .build();

ui.ai_action("ai.rewrite", "Rewrite with AI");    // gradient + sparkle action button
ui.ai_suggestion("s0", "Summarise changes");      // chip that fills the input when clicked
ui.ai_badge("gpt-4o-mini", false);                // model badge
```

The panel renders four roles (`Role::User/Assistant/System/Tool`), `Status::{Idle,Thinking,Streaming,Error}`, a streaming caret (placed at the end of the last wrapped line, drawn as a block so no glyph is needed, breathing off `scene.time`), thinking dots, an empty state and an error row.

The parts also work standalone: `ai::bubble(ui, &msg, streaming)`, `ai::thinking(ui)`, `ai::error_row(ui, "…")`, `ai::empty_state(ui, "Title")`, `ai::caret(ui)`.

> The panel height is **fixed**: message area = panel height − 52 (header) − 34 (suggestion strip) − 64 (composer). Don't wrap it in `grow(1)` and don't expect it to grow with content; compute the outer height yourself if you need that.

---

## 9. Custom drawing

When the built-in widgets aren't enough, any shape can be drawn by hand — **one closure replaces the element's content**:

```rust
let el = Element::stack().h(120.0).shape(|canvas: &mut Canvas, rect: Rect, ctx: &DrawCtx| {
    let t = ctx.theme;
    canvas.fill_round_rect(rect, Radius::all(12.0), &Paint::Solid(t.surface_2));
    canvas.ring(rect.center(), 24.0, 6.0, t.surface_3);
    canvas.arc(rect.center(), 24.0, 6.0, 0.0, 2.2, t.accent);
});
```

Or construct from scratch: `Element::canvas_shape(f)`.

### 9.1 Three constraints on the closure

1. **It must be `'static`**: you cannot borrow `&Theme`, `&Fonts` or locals. Either copy a `Color` (`Copy`) into it, or use the `ctx` argument:
   ```rust
   // ❌ won't compile: borrows theme
   .shape(|c, r, _| c.fill(r, &Paint::Solid(theme.accent)))
   // ✅ use ctx
   .shape(|c, r, ctx| c.fill(r, &Paint::Solid(ctx.theme.accent)))
   // ✅ or copy a Color in
   let accent = theme.accent;
   .shape(move |c, r, _| c.fill(r, &Paint::Solid(accent)))
   ```
2. `rect` is the **final laid-out rectangle** (absolute coordinates, padding and offsets already applied). Use it directly.
3. The closure runs once per frame. Don't allocate big `Vec`s inside (small arrays are fine), and don't hold mutable state.

### 9.2 `Canvas` drawing API

| Method | Purpose |
| --- | --- |
| `fill(color)` | fill everything (usually only on the root) |
| `fill_rect(rect, color)` | sharp rectangle |
| `fill_round_rect(rect, Radius, &Paint)` | rounded rect, gradients supported |
| `stroke_round_rect(rect, Radius, width, &Paint)` | rounded stroke |
| `hairline(rect, color)` | 1px line |
| `circle(center, r, &Paint)` | filled circle |
| `ring(center, r, width, color)` | annulus |
| `arc(center, r, width, from, to, color)` | **radians**, `0` at 12 o'clock, clockwise |
| `arc_paint(.., &Paint)` | gradient arc |
| `stroke_polyline(&[Point], width, color, closed)` | polyline / polygon outline |
| `fill_area(&[Point], bottom, &Paint)` | fill under a polyline (area charts) |
| `line(x0,y0,x1,y1,width,color)` | straight line |
| `dashed_line(p0, p1, width, dash, gap, color)` | dashed line |
| `shadow(rect, Radius, &Shadow)` | outer shadow |
| `glow(center, r, color)` | radial glow |
| `blur_region(rect, sigma)` | area blur (**rect only, ignores corner radius** — see 14.7) |
| `grain(rect, intensity)` | noise (paper / film texture) |
| `draw_image(&Image, rect, alpha)` | blit a bitmap, nearest-neighbour (pixel art, extreme zoom) |
| `draw_image_smooth(&Image, rect, alpha)` | blit a bitmap, bilinear (the default choice for scaling) |
| `push_clip(rect, Radius)` / `pop_clip()` / `with_clip(rect, radius, f)` | manual clipping |
| `blend_mask(x, y, w, h, &[u8], &dyn Fn(f32,f32)->Color)` | coverage-mask blending (advanced) |

Coordinates are always **logical pixels**; `Canvas` multiplies by `scale` internally, so 2× output requires zero changes to drawing code.

### 9.3 Full example: a ring progress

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
            // arc takes radians: 0 is 12 o'clock, clockwise
            canvas.arc(rect.center(), r, stroke, 0.0, std::f32::consts::TAU * value.clamp(0.0, 1.0), accent);
        })
        // Stack the label on top; it needs a row wrapper to actually center (see 9.4)
        .child(Element::row().center().child(Element::text(
            label,
            TextStyle::new(15.0, Weight::Bold, text).line_height(20.0),
        )))
}
```

### 9.4 Custom drawing + children: layer order

`.shape(f)` adds a **drawing layer** that sits above the background/border and below the children, so it coexists with `child()`:

```rust
let track = Color::rgba(0, 0, 0, 0.08);                          // any Copy color will do
Element::stack().size(120.0, 120.0)
    .shape(move |c, r, _| c.ring(r.center(), 40.0, 8.0, track))   // painted first
    .child(Element::row().center().child(ui.h3("68%")))          // painted on top
```

A drawing layer has a canvas but no text layout, so text is either stacked as a child or drawn by hand:

```rust
ctx.fonts.draw(canvas, "68%", rect, &style);   // draw one line inside the closure
```

> ⚠️ **Inside a Stack, text needs a `row` wrapper to center.** Stack children fill the parent's content box, and text is drawn **top-left aligned inside its own box** — so `Element::stack().center().child(ui.h3("68%"))` leaves the label in the top-left corner; the `center()` does nothing for text. Write `Element::row().center().child(ui.h3("68%"))` instead: in a Row the text takes its natural width and `justify(Center)` really does push it to the middle.

### 9.5 Making a custom drawing interactive

Give it a `.key("...")` and read `ctx.scene` inside the closure:

```rust
Element::stack().key("heatmap").h(120.0).shape(|canvas, rect, ctx| {
    if ctx.hovered("heatmap") {
        // hover state
    }
})
```

---

### 9.6 Bitmaps: decode a PNG and blit it

`Image` is an RGBA8 buffer. It can come from a PNG byte stream or be built by hand:

```rust
use gesso::prelude::*;

// Decode a PNG (8-bit, non-interlaced grayscale / RGB / gray+alpha / RGBA)
let bytes = std::fs::read("logo.png").unwrap();
let logo = Image::from_png(&bytes).expect("decode failed");

// Or build one: solid fill, or hand-written pixels
let bar = Image::filled(64, 8, Color::rgba(120, 90, 255, 255));
let mut dots = Image::filled(16, 16, Color::rgba(0, 0, 0, 0));
dots.px[0..4].copy_from_slice(&[255, 255, 255, 255]);   // one white pixel
```

Blit onto the canvas (`rect` is the destination, the image stretches to fit; `alpha` is a global opacity):

```rust
Element::stack().size(160.0, 120.0).shape(move |c, r, _| {
    c.push_clip(r, Radius::all(12.0));       // rounding comes from clipping, not from the blit
    c.draw_image_smooth(&logo, r, 1.0);
    c.pop_clip();
})
```

Three things to know:

1. **Decoding is a load-time cost.** A 1180×780 screenshot takes ~40 ms to decode — never do it per frame. Decode in `main` and capture the `Image` with a `move` closure. `Image::clone()` copies the whole buffer (3.7 MB), so wrap it in `std::sync::Arc<Image>` when several closures share it.
2. **Rounded corners, borders and shadows are yours to draw.** `draw_image` only samples and blends; round the corners with `push_clip` (see 9.2).
3. **Do not scale beyond ~4×.** Bilinear gets visibly soft at 6× up. Ship a second asset instead.

Which sampler:

| Case | Use |
| --- | --- |
| Icons, screenshots, photo thumbnails | `draw_image_smooth` |
| Pixel art, 1px lines, pixel-aligned UI assets | `draw_image` (nearest, stays crisp) |
| Upscaling by 2× or less | barely differs, and `draw_image` is ~4× faster |

The decoder only handles 8-bit channels and non-interlaced files; palette and 16-bit PNGs return `Err` — convert once with `convert in.png -type TrueColor PNG24:out.png`.

---

## 10. Table

### 10.1 Static table

```rust
let table = ui.table()
    .col("Member", ColumnWidth::Flex(1.4))          // takes the leftover width
    .col("Progress", ColumnWidth::Fixed(150.0))
    .col_center("Status", ColumnWidth::Fixed(92.0)) // center-aligned column
    .col_right("Cost", ColumnWidth::Fixed(96.0))    // right-aligned (always for numbers)
    .sort_on(3, SortDir::Desc)                      // header sort arrow
    .row_height(44.0)
    .header_height(38.0)
    .zebra(true)                                    // zebra stripes
    .hover_row(1)                                   // highlight a row in static mockups
    .separator(true)                                // 1px separators (on by default)
    .pad_x(16.0)                                    // horizontal padding
    .row(vec![Cell::mono("#00001"), Cell::text("…")])
    .row(vec![…])
    .build();
```

Precedence: **selected > hovered > zebra**.

### 10.2 Cell types

| Constructor | Renders |
| --- | --- |
| `Cell::Empty` | blank spacer |
| `Cell::text(s) / soft(s) / strong(s)` | body / muted / bold |
| `Cell::mono(s)` | monospaced (IDs, numbers) |
| `Cell::value(s, Tone)` | value in a semantic color |
| `Cell::badge(s, Tone)` | pill badge |
| `Cell::dot(s, Color)` | dot + label |
| `Cell::person(initials, name, sub, c0, c1)` | avatar + title + subtitle |
| `Cell::progress(v, Tone)` | progress bar + percentage |
| `Cell::spark(&[f32], Tone)` | sparkline |
| `Cell::icon(&'static Icon, Color)` | icon |
| `Cell::node(Element)` | any custom element (escape hatch) |

> Neither `Cell` nor `Element` implements `Clone`. To "reuse" cells, keep the **data** and rebuild `vec![...]` — don't try to clone a table.

### 10.3 Virtual scrolling (tens of thousands of rows)

```rust
let start = (scroll_px / ROW_H) as usize;          // you own the start row
let table = ui.table()
    .col("ID", ColumnWidth::Fixed(90.0))
    .col("Member", ColumnWidth::Flex(1.2))
    .row_height(ROW_H)
    .hover_keys("row.")                            // rows get keys → hover/click just work
    .selected(Some(sel))                           // selected row gets the accent tint
    .viewport(480.0)                               // viewport height (required)
    .virtual_rows(1_000_000, start, move |i| vec![
        Cell::mono(format!("#{i:06}")),
        Cell::text(format!("Member {}", i % 37)),
    ])
    .build();
```

Implementation details you'll want while tuning:

- Only `ceil(viewport / row_height) + 1` rows are built (the extra row supports pixel-level scrolling); the rest is clipped by `.clip()`;
- **The header sits outside the viewport**, so it is pinned for free — no sticky hacks;
- A scrollbar is overlaid on the right edge (6px wide); thumb height = `viewport × (viewport / content_height)`, minimum 30px, and it is not drawn when everything fits;
- The start row is yours to compute — the widget keeps no scroll state. Easiest is to map it from `State.wheel` (11.4);
- Row height must be explicit, because virtual mode never measures unbuilt rows.

### 10.4 Large-table performance

| Technique | Effect |
| --- | --- |
| `.virtual_rows()` instead of full `.row()` | decisive: 100k rows → ~11 per frame |
| Fixed `row_height` | avoids measuring the whole table |
| Stick to `Cell::text/mono/badge`, avoid `Cell::node(complex tree)` | 30 elements per row → 6 |
| Hover via `.hover_keys()`, not your own coordinate math | one less hit test |
| 1× for interactive windows, 2× only for output | 4× fewer pixels |

---

## 11. Interaction runtime

### 11.1 The three types

```rust
pub struct State {
    pub pointer: Point,          // cursor position (logical px)
    pub hover: Option<String>,   // key currently under the cursor
    pub press: Option<String>,   // key being pressed
    pub focus: Option<String>,   // focused key (click focuses)
    pub wheel: f32,              // accumulated wheel delta (positive = down)
    pub frames: u64,             // frames rendered
    pub width: f32, pub height: f32,
}

pub enum Event { Pointer(f32,f32), Down(f32,f32), Up(f32,f32), Leave, Wheel(f32), Key(Key), Resize(f32,f32), Close }

pub enum Key {
    Char(char),                       // printable ASCII (0x20..0x7F)
    Backspace, Enter, Tab, Escape, Delete,
    Left, Right, Up, Down, Home, End, PageUp, PageDown,
}
```

### 11.2 Minimal runnable app

```rust
use gesso::app::{App, Event, Key, State};

fn view(ui: &Ui, st: &State) -> Element {
    let t = ui.theme;
    let start = ((st.wheel / 44.0).max(0.0) as usize).min(999_000);
    Element::col()
        .size(st.width, st.height)
        .pad(24.0)
        .gap(12.0)
        .fill(t.bg)
        .child(ui.h2("Tasks"))
        .child(ui.table()
            .col("ID", ColumnWidth::Fixed(90.0))
            .row_height(44.0)
            .hover_keys("row.")
            .viewport(st.height - 120.0)
            .virtual_rows(1_000_000, start, |i| vec![Cell::mono(format!("#{i}"))])
            .build())
}

fn main() {
    let mut app = App::new(900.0, 600.0, 1.0, Theme::light(), Fonts::load_system(), view);
    app.render();                                    // first frame builds the hit-test tree
    app.dispatch(Event::Wheel(88.0));                // events can also be replayed as a script
    app.render();
    gesso::platform::run(&mut app, "Tasks").unwrap();// open the window until it closes
}
```

`App::new(width, height, scale, theme, fonts, view)`; `scale` is the render multiplier (1.0 interactive, 2.0 for output).

### 11.3 What happens in one frame

```
pump events → dispatch updates State → render:
    ├─ build a Scene from State (hover/press/focus)
    ├─ call view() to build the tree
    ├─ layout (measure + arrange)
    ├─ paint into the Canvas
    └─ recompute hover from the new layout; if it changed → rebuild once (max two passes)
```

**Why two passes:** events arrive before painting, so `dispatch` can only hit-test against *last* frame's tree. If one batch contains both a wheel scroll and a pointer move, every row moves — a single pass would highlight the row that used to be under the cursor. Two passes guarantee the highlight always matches the pointer.

### 11.4 Common recipes

**Scrolling (lists / tables)**

```rust
let start = ((st.wheel / ROW_H).max(0.0) as usize).min(total.saturating_sub(visible));
// the backend turns wheel events into Event::Wheel; State.wheel accumulates, you interpret it
```

**Row / item selection**

```rust
let selected = st.focus.as_deref()
    .and_then(|k| k.strip_prefix("row."))
    .and_then(|s| s.parse::<usize>().ok());
// on click App writes press into focus, so "which row was clicked" is in focus
```

`focus` is only "the last widget clicked", which is fine for idempotent selection state, but
it cannot tell that the *same* widget was clicked twice. To act on clicks, use a click handler:

```rust
// Option 1: a handler. One "down + up on the same widget" = one call.
app.on_click(|key| {
    match key {
        "btn-new" => open_new_task(),
        "nav.3" => switch_page(3),
        k if k.starts_with("row.") => select_row(k),
        _ => {}
    }
});

// Option 2: poll. Each click is taken exactly once.
while running {
    for ev in backend.pump() { app.dispatch(ev); }
    while let Some(key) = app.take_click() {
        // clicking the same widget N times yields N takes
    }
    // ...
}
```

Rules:

- The release must land on the widget that received the press, otherwise it is not a click
  (drag off and let go = cancelled).
- `State.clicked` holds the click until it is taken; `press` exists only while the button is
  held (that is what drives the pressed visual).
- Both backends return `Down` and `Up` from the same `pump()`, so never detect clicks in your
  host loop by watching `press`.

**Tabs / segmented switching**

```rust
// tabs / segmented keys are "tag + index", so tag "tab" gives tab0 / tab1 ...
let tab = st.focus.as_deref()
    .and_then(|k| k.strip_prefix("tab"))
    .and_then(|s| s.parse::<usize>().ok())
    .unwrap_or(0);
ui.tabs(&["Overview", "Members", "Settings"], tab, "tab");
```

**Hover highlighting**: give an element a key and the widget reads the `Scene` itself; for tables use `.hover_keys("row.")`, then `st.hover` is `Some("row.12")`.

**Keyboard input**

The backend translates keys into `Event::Key(Key)`, but the framework **does not own your text** — that state belongs to your app. Attach a handler:

```rust
static QUERY: Mutex<String> = Mutex::new(String::new());

fn main() {
    let mut app = App::new(1180.0, 780.0, 1.0, Theme::light(), Fonts::load_system(), view);
    app.on_key(|k| {
        let mut q = QUERY.lock().unwrap();
        match k {
            Key::Char(c) => {
                if c.is_ascii_digit() { q.push(c); }        // filter to digits yourself
            }
            Key::Backspace => { q.pop(); }
            Key::Escape => { q.clear(); }
            _ => {}
        }
    });
    app.render();
    gesso::platform::run(&mut app, "Tasks").unwrap();
}

fn view(ui: &Ui, st: &State) -> Element {
    let q = QUERY.lock().unwrap().clone();               // the view reads the same text
    ui.text_field("q", "Type something", Some(&q), None)
}
```

Notes:

- `Key::Char` carries any printable BMP character (`0x20..0xFFFF`), including CJK — verified by typing Chinese into the `window` example on Windows. Out of scope: IME *composition* strings (the pinyin before it is committed) and non-BMP characters such as emoji, which arrive as UTF-16 surrogate pairs; handle those in your host layer (X11: `XOpenIM` / `XFilterEvent` / `Xutf8LookupString`; Win32: `WM_IME_*` and surrogate pairing).
- `Enter`, `Tab` and the arrow keys are mapped, so submit-on-enter, tab-to-next-field and arrow-key row navigation are one match away.
- X11 uses `XLookupString` (layout- and modifier-aware, Shift/CapsLock applied); Win32 calls `TranslateMessage` so `WM_CHAR` arrives.
- Key releases and chords (Ctrl+C) are not delivered — `Event::Key` is key-down only. Handle chords in the host layer (X11: `state & 4`; Win32: `GetKeyState`).

### 11.5 Hit-testing rules

- Hit testing uses `layout::hit_test_key(&root, point)`: depth-first, **children in reverse order** (last painted is on top), returning the nearest element that has a `key`.
- A point outside a `clip()` region may still hit the original element (`clip` affects painting, not `rect`). For strict clipping, test the pointer against the viewport rect inside `view`.
- If both a parent and a child have keys, the child wins (it is nearer).


### 11.6 Bringing AI in

The widgets only draw. **You make the request** — the framework does not decide which model, where the key lives, or whether to stream. But it hands you all three pieces of the "request → deltas → repaint" chain: `AiState` (state machine), `OpenAiCompat` (client) and `Transport` (escape hatch).

**1. The state machine: `AiState`**

```rust
let mut ai = AiState::new("")                 // draft
    .system("You are a rigorous technical editor")   // system prompt
    .suggestions(&["Summarise changes", "Write a changelog"]);

ai.push_user("Shorten section 11.4");          // push the user message, go to Thinking, clear draft
ai.begin_assistant();                          // first delta arrived: insert an empty assistant message
ai.push_delta("Rewriting");                    // stream: call this per delta
ai.push_delta("…");
ai.finish();                                   // back to Idle
// on failure: ai.fail("HTTP 401")
```

`ai.busy()` tells you whether a request is in flight (use it to disable the send button). `ai.request_body("model")` returns an OpenAI-protocol JSON body for you.

**2. The client: `OpenAiCompat` (shells out to `curl`, zero crate deps)**

```rust
use gesso::ai::{AiState, OpenAiCompat};

// remote
let client = OpenAiCompat::new(
    "https://api.openai.com/v1/chat/completions",
    std::env::var("OPENAI_KEY").unwrap_or_default(),
    "gpt-4o-mini",
);

// local Ollama (same protocol, no key)
let client = OpenAiCompat::ollama("http://127.0.0.1:11434", "qwen3:4b");

let mut ai = AiState::new("").system("Answer briefly");
ai.push_user("Explain Rust ownership in one sentence");

// one shot
match client.chat(&ai) {
    Ok(text) => ai.push_reply(text),
    Err(e) => ai.fail(e),
}

// or streaming (blocks the calling thread; `on_delta` fires per chunk)
let r = client.chat_stream(&ai, |delta| {
    ai.push_delta(delta);      // needs &mut — in real code keep the state in a RefCell/Mutex
    // then request a repaint
});
```

> Why `curl`: zero dependencies means no TLS. `curl` ships with Linux/macOS and with Windows 10+, so one subprocess does it. **Never** call it on the UI thread — run it on a worker and send deltas back through a channel (`App` only needs "mutate state + repaint").

**3. Escape hatch: `Transport`**

If your host already has an HTTP stack (reqwest / ureq / platform fetch / an internal SDK), implement this trait and the panel stays untouched:

```rust
struct MyHttp { /* ... */ }
impl gesso::ai::Transport for MyHttp {
    fn complete(&self, st: &gesso::ai::AiState) -> Result<String, String> {
        let body = st.request_body("my-model");     // OpenAI-protocol JSON, ready to POST
        // POST with your own client, then read choices[0].message.content
        gesso::ai::json_pick(&my_http_call(&body)?, "content").ok_or("empty response".into())
    }
}
```

`ai::json_str` / `ai::json_pick` are two small helpers (escape / pull a string field out of JSON) — enough for `content` and `delta.content`, no syntax tree.

**4. A runnable skeleton**

```rust
use gesso::prelude::*;
use gesso::app::{App, Event, Key};
use gesso::ai::AiState;

static AI: std::sync::Mutex<Option<AiState>> = std::sync::Mutex::new(None);

fn main() {
    *AI.lock().unwrap() = Some(AiState::new("").system("Answer briefly"));

    let mut app = App::new(760.0, 640.0, 1.0, Theme::dark(), Fonts::load_system(),
        |ui: &Ui, _st: &State| {
            let mut g = AI.lock().unwrap();
            ui.ai_panel().state(g.as_mut().unwrap()).size(520.0, 560.0).build()
        });

    app.on_key(|k| {
        let mut g = AI.lock().unwrap();
        let ai = g.as_mut().unwrap();
        match k {
            Key::Char(c) => ai.draft.push(c),
            Key::Backspace => { ai.draft.pop(); }
            Key::Enter if !ai.draft.trim().is_empty() => {
                let text = ai.draft.clone();
                ai.push_user(&text);
                // hand ai.request_body(model) to your worker thread here
            }
            _ => {}
        }
    });

    app.render();
    gesso::platform::run(&mut app, "Gesso · AI").unwrap();
}
```

That is deliberately a **skeleton**: wire your worker's `mpsc::Receiver` into the loop (`try_recv` → `ai.push_reply(...)` / `ai.push_delta(...)`) and repaint when a delta lands. The point is the separation: `AiState` owns what is on screen, `OpenAiCompat`/your HTTP owns the wire, `thread + channel` owns the boundary.

---

## 12. Window backends and host integration

### 12.1 The two built-in backends

```rust
if let Some(mut backend) = gesso::platform::open(1180, 780, "Title") {
    // you own the loop
    loop {
        for ev in backend.pump() { app.dispatch(ev); }
        let c = app.render();
        backend.present(c);
    }
}
```

| Backend | How | Dependency | Status |
| --- | --- | --- | --- |
| `x11` | `dlopen("libX11.so.6")` → `XCreateSimpleWindow` + `XPutImage` | libX11 at runtime only; nothing linked at build time | verified on Linux: window, hover, click, wheel |
| `win32` | `LoadLibraryA("user32.dll" / "gdi32.dll")` + `GetProcAddress` → predefined `STATIC` class, subclassed over `DefWindowProcW` + `StretchDIBits` | ships with Windows (`kernel32` is linked by `std`) | verified on Windows with a real mouse/keyboard: window, clicks (repeat clicks on one widget all counted), title-bar drag, border resize, CJK keyboard input, minimize/restore without a blank frame |

Both modules are compiled per target (`#[cfg(target_os = "linux")]` / `#[cfg(target_os = "windows")]`) — keep them apart. On Windows (LLP64) `c_ulong` is 32-bit, so X11's 64-bit `Atom` on Linux (LP64) is not the same type; compiling both breaks the build.

Win32 does not use `dlopen`: `user32` / `gdi32` are opened with `LoadLibraryA`, symbols fetched with `GetProcAddress`. Still runtime-resolved, still no `#[link]`. If a library is missing the backend returns `None` and you can fall back to offscreen rendering. Pixel conversion (RGBA → BGRA) is handled inside the backends.

**Win32 must subclass the window procedure** (since 0.1.5). Reusing the predefined `STATIC` class saves registering a `WNDCLASSW`, but its original procedure answers `HTTRANSPARENT` for the whole non-client area, which means: the title bar cannot be dragged, the borders cannot be resized, and the first click is eaten by activation (click once to focus, twice to reach the client area). Fix: install our own procedure with `SetWindowLongPtrW(GWLP_WNDPROC)` that only does three things:

- Non-client messages (`0x0081–0x0088`, `0x00A0–0x00A9`, including `WM_NCHITTEST` / `WM_NCLBUTTONDOWN`) go to `DefWindowProcW`, which computes `HTCAPTION` / `HTBOTTOMRIGHT` from the window style — that is what lets the system's drag and resize loops start;
- `WM_PAINT` validates the rect, then raises a flag so the loop emits one `Event::Repaint` next round (without validating, the dirty region is re-posted forever, `pump()` never returns and the UI freezes; and without the repaint, uncovering or restoring after minimize leaves a blank frame);
- `WM_CLOSE` only raises a flag instead of destroying the window; everything else is forwarded to the original procedure via `CallWindowProcW`.

Three companions: `WM_MOUSEACTIVATE` returns `MA_ACTIVATE` (usable on the first click), `SetCapture` on press / `ReleaseCapture` on release (no lost `Up` when dragging outside), and unhandled messages must still be passed to `DispatchMessageW` (otherwise the window procedure never sees `WM_PAINT`, and the window never really activates or takes keyboard focus).

**`WM_SIZE` is still polled**: `SetWindowPos` sends it *synchronously* to the window procedure instead of queueing it, so `pump()` re-reads `GetClientRect` every round and emits `Event::Resize` only when it changed — and the same holds during `CreateWindowExW`, where a 1180×780 outer window has a 1164×741 client area (skip it and the first frame is clipped bottom-right). `platform::run` also syncs `app`'s size to `backend.size()` before the first frame, which benefits custom backends too.

**One-command self-check on Windows** (run it first after touching the backend):

```bash
cargo run --release --example window -- --selftest
```

It opens the demo window and drives it with a **real mouse** (`SetCursorPos` + `SendInput`, exactly like a human — never `PostMessage`):

| Check | Verdict |
| --- | --- |
| Click the same sidebar item twice | both dispatched (two `take_click()`, `on_click` count +2) |
| Drag the title bar by (+120,+60) | window offset delta equals (+120,+60), tolerance ±4px |
| Drag the bottom-right border by (+140,+70) | client size delta equals (+140,+70) and `Event::Resize` arrives |

Exit codes: `0` all pass, `1` a check failed (actual numbers are printed), `2` no window backend, `3` not verifiable here (when the machine is locked `OpenInputDesktop` returns 0 — the run is skipped instead of blaming the framework). Dragging enters the system's modal loop and blocks the calling thread, so the input script runs on its own thread while the main thread only pumps — sending the button-up from the same thread deadlocks.

### 12.2 The `Backend` trait (bring your own window)

```rust
pub trait Backend {
    fn size(&self) -> (f32, f32);
    fn pump(&mut self) -> Vec<gesso::app::Event>;   // non-blocking
    fn present(&mut self, canvas: &gesso::canvas::Canvas);
    fn name(&self) -> &'static str;
}
```

### 12.3 wgpu / SDL / any graphics API

Three lines of plumbing:

```rust
let (w, h) = canvas.logical_size();          // logical size
let px = canvas.data();                       // &[u8], RGBA8, length = w*scale * h*scale * 4
// texture.write_texture(..., px, ...)        // upload and draw a full-screen quad
```

Notes:

- `data()` is **RGBA8, row-major, unpadded**;
- physical size is `canvas.width × canvas.height` (already includes scale) — don't use `logical_size()` as a texture size;
- blending happens in linear float and is converted to 8-bit, so treat the buffer as sRGB.

### 12.4 DPI and scaling

- `scale = 1.0` for interactive windows (1 device px per logical px);
- `scale = 2.0` for crisp output / HiDPI;
- all layout uses logical pixels; painting multiplies by scale;
- window resizes arrive as `Event::Resize`, and `App` rebuilds the canvas.

---

## 13. Rendering output and integration

### 13.1 Three entry points

```rust
// ① one-shot: new canvas + layout + paint (background = theme.bg)
let canvas = render(&theme, &fonts, &scene, &mut root, 800.0, 600.0, 2.0);

// ② paint into an existing canvas (custom backdrop, layering, incremental drawing)
let mut canvas = Canvas::new(800.0, 600.0, 2.0);
canvas.fill(Color::hex(0x0B0B12));
render_on(&mut canvas, &theme, &fonts, &scene, &mut root);

// ③ measure first, then paint (long images, detail pages, doc screenshots)
let w = 1200.0;
let h = gesso::layout::measure_height(&mut root, w, &fonts, 2.0);
let canvas = render(&theme, &fonts, &scene, &mut root, w, h, 2.0);

canvas.save_png("out.png")?;                  // PNG via the built-in encoder
```

### 13.2 Sizes and memory

| Logical | scale | Output pixels | Buffer |
| --- | --- | --- | --- |
| 1600×1000 | 1.0 | 1600×1000 | 6.4 MB |
| 1600×1000 | 2.0 | 3200×2000 | 25.6 MB |
| 1360×976 | 2.0 | 2720×1952 | 21.2 MB |
| 1560×2240 (long page) | 2.0 | 3120×4480 | 55.9 MB |

A `Canvas` holds one flat `Vec<u8>`; long pages at 2× easily reach hundreds of MB, so don't keep several alive at once.

### 13.3 Getting pixels out

```rust
canvas.data()            // &[u8] RGBA8
canvas.width/height      // device pixels
canvas.logical_size()    // (f32, f32) logical size
canvas.scale()           // multiplier
```

---

## 14. Pitfalls (symptom → cause → fix)

**14.1 Elements stretch unexpectedly / don't fill**

- Symptom: a `.w(120.0)` tile in a Row becomes full height; or a card doesn't fill its parent.
- Cause: cross-axis `Align::Stretch` only applies when the child has **no explicit cross-axis size**; conversely an explicit size disables stretching.
- Fix: omit the dimension you want stretched; set `.h()` / `.w()` explicitly when you don't want stretching; add `.grow(1.0)` when a card doesn't fill.

**14.2 `position()` does nothing**

It only works inside a `Stack`. In Row / Column use `offset()` (no layout effect) or `spacer()` + `justify`.

**14.3 A Shape closure won't compile because of borrows**

Closures are `'static`. Don't capture `&theme` / `&fonts` / a local `String`; use `ctx.theme` / `ctx.fonts`, copy `Copy` colors in, or `to_string()` + `move` when you need text.

**14.4 Calling `Fonts::load_system()` every frame stalls the app**

Build `Fonts` once and `clone()` it (clone only copies `Rc`s). A cold `load_system()` costs ~1.5ms, but a fresh clone also drops the glyph cache (0.93ms per 60 cold glyphs vs 0.11ms warm).

**14.5 Text sticks to the top / lines collide**

`line_height` *is* the line box. Give it room (size × 1.3–1.5) and glyphs are centered vertically inside the box; set `line_height < size` and lines overlap.

**14.6 Pills render as rectangles / rounded bars show notches**

Radii are clamped to `min(w, h) / 2`, so `.radius(999.0)` is safe. If you see notches, the radius is larger than the element itself (e.g. `radius(10)` on an 8px-tall progress track).

**14.7 `blur_region` leaks square corners on frosted glass**

`blur_region` is rectangular and ignores the corner radius. For a frosted look use `glass(&theme, radius, alpha)` (translucent fill + bright edge + soft shadow, no blur), which always has clean edges.

**14.8 Scrolling with `offset()` makes clicks land where the content used to be**

`offset()` moves pixels but **not `rect`**: use it as a scroll delta and the picture moves while hit testing stays behind. Use `.scroll(x, y)` instead — also paint-only, but `hit_test` compensates the test point; pair it with `.clip()` and you have a real scroll viewport (or just call `ui.scroll_view`).

**14.9 The table shows a half row at the bottom**

The viewport height isn't a multiple of (row height + separator). Size it as `n * (row_h + 1.0)`, or keep the half row as a deliberate "there's more" hint.

**14.10 `Cell` / `Element` won't clone**

Both deliberately skip `Clone` (`Icon` references, `Box<dyn Fn>` shapes, an uncopyable glyph cache). Reuse the data, not the nodes.

**14.11 Hover highlight lags one frame**

`App` already solves this with the two-pass render. If you write your own loop, remember: paint → recompute hover → repaint if it changed.

**14.12 `grow()` does nothing inside a `Stack`**

A Stack has no main axis, so there is no leftover space to distribute. Size children with their own `w/h`; without one they fill the content box.

**14.13 Colors look washed out in dark mode**

Don't hand-mix semantic colors with `mix` / `lighten`; use `theme.tone(Tone::X)`, which returns the solid and soft variants already adapted to `theme.dark`. Hand-mixed colors almost always go grey on dark surfaces.

**14.14 `hover_row` highlights the wrong row in a virtual table**

`hover_row(i)` is a **global index**; once the viewport scrolls, that index refers to different data. For interactive tables use `hover_keys("row.")` and let the runtime tell you which row the pointer is on.

**14.15 Mutating the tree after `measure_height`**

The height was measured against the tree as it was. If you add children or change copy afterwards, measure again — otherwise content is cut off or padded.

**14.16 Paint order = child order**

Later children paint on top, and hit testing walks them front-to-back. To make an overlay cover content, `child()` it last; to be covered, put it first.

---

## 15. Performance and debugging

**Phase timings**

```rust
let t0 = std::time::Instant::now();
let mut root = view(&ui, &st);
let t1 = t0.elapsed();
let canvas = render(&theme, &fonts, &scene, &mut root, w, h, 2.0);
let t2 = t1.elapsed();
eprintln!("build {:?} · layout+paint {:?}", t1, t2);
```

Measured (2-core VM, release, `examples/bench.rs`, 1180×780 sidebar + 100k-row virtual table): build 0.05ms, measure + layout + paint **3.6ms @1×, 12.1ms @2×**. Painting is 99% of it — the rasterizer is always the bottleneck.

Single primitives (200×200 area @2×): solid rounded rect 0.34ms, gradient 3.4ms, `shadow` blur 40 ≈ 6ms, `blur_region` σ12 ≈ 5.4ms, 60 glyphs of text 0.07ms (warm cache). Shadows and blurs are what you cut first.

Bitmaps (using a 2360×1560 PNG as source): `Image::from_png` 43ms (**a load-time cost — never per frame**); blitting into a 590×390 logical box @2× costs 4.1ms nearest and 17.9ms bilinear (~4×, since every pixel pulls four neighbours). Re-blit the same image in many places by caching it into an offscreen `Canvas` instead of resampling each frame.

**Speed-ups**

| Technique | Gain |
| --- | --- |
| `--release` | 30× and up |
| `scale = 1.0` while interactive | 4× |
| Virtual table rows | decouples cost from row count |
| Fewer `shadow` / `blur_region` / `glow` | 5–6ms each; ten shadows on a page is a whole frame |
| Solid over gradient | measured 0.34ms vs 3.4ms (10×) |
| Replace gradients with solid colors | one less interpolation per pixel |
| Reuse a `Canvas` via `render_on` | one less allocation |
| `draw_image` instead of `_smooth` | 4× (indistinguishable up to 2× zoom) |
| Cache decoded images in `Arc<Image>` | no multi-MB copy per frame |

**Debugging**

- Render a subtree on its own: `render(&theme, &fonts, &scene, &mut card, 400.0, 300.0, 2.0)` beats hunting inside a big image.
- Check hits: print `layout::hit_test_key(&root, p)` and confirm the key you expected is the key you got.
- Check sizes: after layout both `el.rect` (final) and `el.measured` (measured) are valid; `spi()` returns the measured height.
- Check colors: read the pixel out of `canvas.data()` instead of eyeballing.

---

## 16. API index

### `element`

```
Element::new(Dir) / row() / col() / stack() / text(&str, TextStyle) / icon(&Icon, size, color)
Element::canvas_shape(f)
.new / key / child / with_children / bg / fill / radius / radii / shadow / border / outline
.pad / pad_xy / pad_h / pad_v / padding / gap
.scroll(x, y) / scroll_y(y)   (paint-only; hit testing compensates)
.w / h / size / min_w / min_h / max_w / grow
.align / justify / self_align / center / position / offset / opacity / wrap / clip
.spi() / children() / text_of()
Scene::new() / hover(&[..]) / press(&[..]) / focus(&[..]) / at(t) / hovered(k) / pressed(k) / focused(k)
```

### `layout`

```
layout(&mut Element, Size, &Fonts, scale)
measure_height(&mut Element, width, &Fonts, scale) -> f32
hit_test(&Element, Point) -> Option<&Element>   // respects clip and scroll
hit_test_key(&Element, Point) -> Option<&str>   // respects clip and scroll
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

See the table in 9.2; plus `Canvas::new(w, h, scale)`, `scale()`, `logical_size()`, `data()`, `save_png(path)`.
Blitting: `draw_image(&Image, rect, alpha)` (nearest), `draw_image_smooth(&Image, rect, alpha)` (bilinear).

### `image` / `inflate`

```
Image { w: u32, h: u32, px: Vec<u8> }            // RGBA8, row-major, non-premultiplied
Image::from_rgba8(w, h, Vec<u8>) -> Option<Image>  // None on length mismatch
Image::filled(w, h, Color) -> Image
Image::from_png(&[u8]) -> Result<Image, &'static str>
Image::at(x, y) -> [u8; 4]                        // out of bounds gives all zeros
inflate::zlib_decompress(&[u8]) -> Result<Vec<u8>, &'static str>
```

PNG support: 8-bit channels, non-interlaced, color types 0 / 2 / 4 / 6, all five row filters. Palette and 16-bit files return `Err`.

### `text`

```
Fonts::load_system() / load([4 latin paths], cjk) / font_names() / font_count() / clone()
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

`Paint::linear` takes **degrees**: `0` = left to right, `90` = top to bottom.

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

Row keys are `{prefix}{index path}`: `tree.0`, `tree.0.1`, `tree.0.1.2`.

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

### `widgets` (`Ui`)

See section 8; plus four free functions: `glass(&Theme, radius, alpha) -> Background`, `gradient_title(&Theme, text, TextStyle)`, `swatch(Color, size, radius)`, `border_of(&Theme)`.

---

## 17. Icon list

34 line icons (24×24) under `icons::`, used as `&icons::NAME`:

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
// stroke = (size / 24 * 1.9).max(1.25), so small icons stay legible
```

To add one, append a `pub static NAME: Icon = ...` in `src/icons.rs` (stroke polylines plus dot markers). No registry, no build step.

---

## Appendix: license

`MIT OR Apache-2.0`, pick either (`LICENSE-MIT` / `LICENSE-APACHE`). Third-party details (runtime system components, fonts, algorithm provenance) live in `THIRD-PARTY.md`. `OpenAiCompat` means "compatible with the OpenAI Chat Completions protocol" — there is no affiliation with OpenAI.

---

## Appendix: run the examples

```bash
cargo run --release --example guide     # every snippet here → screenshots/guide-basics.png, guide-table.png
cargo run --release --example snippets  # the 9.3 drawing snippet → target/snippet-9-3.png
cargo run --release --example gallery   # full widget gallery
cargo run --release --example window    # real window + 100k-row virtual table
```

If something looks wrong, check section 14 first — every item there is a bug this framework actually hit and fixed.
