pub(crate) mod preflight;
use super::*;
pub use theme::palette;

/// Translate shortcut hints only. Stored keymap entries keep their portable names.
pub fn shortcut_label(text: &'static str) -> SharedString {
    // macOS reserves Command-Tab and Command-` for switching apps and windows.
    if cfg!(target_os = "macos")
        && text.contains("Ctrl")
        && !text.starts_with("Ctrl Tab")
        && text != "Ctrl `"
    {
        text.replace("Ctrl", "Cmd").into()
    } else {
        text.into()
    }
}

/// Keep the original path for filesystem operations and session keys.
pub fn display_path(path: &Path) -> String {
    #[cfg(windows)]
    let path = dunce::simplified(path);
    path.display().to_string()
}

#[cfg(all(windows, test))]
mod path_tests {
    use super::{Path, display_path};

    #[test]
    fn windows_path_labels() {
        assert_eq!(
            display_path(Path::new(r"\\?\C:\café\demo.ipynb")),
            r"C:\café\demo.ipynb"
        );
        for path in [
            r"src\main.rs",
            r"\\server\share\demo",
            r"\\?\C:\name.",
            r"\\.\pipe\axon",
        ] {
            assert_eq!(display_path(Path::new(path)), path);
        }
        let long = format!(r"\\?\C:\{}", "folder\\".repeat(40));
        assert_eq!(display_path(Path::new(&long)), long);
    }
}

const LOGO: &[u8] = include_bytes!("../assets/axon.svg");

fn logo() -> Img {
    static IMAGE: std::sync::LazyLock<Arc<Image>> =
        std::sync::LazyLock::new(|| Arc::new(Image::from_bytes(ImageFormat::Svg, LOGO.to_vec())));
    img(IMAGE.clone()).size(px(24.)).flex_none()
}

// X11 expects straight RGBA pixels. Wayland uses the desktop entry via app_id.
#[cfg(target_os = "linux")]
pub fn window_icon() -> Option<Arc<image::RgbaImage>> {
    let tree = resvg::usvg::Tree::from_data(LOGO, &Default::default()).ok()?;
    let size = tree.size().to_int_size();
    let mut pixels = resvg::tiny_skia::Pixmap::new(size.width(), size.height())?;
    resvg::render(&tree, Default::default(), &mut pixels.as_mut());
    image::RgbaImage::from_raw(size.width(), size.height(), pixels.take_demultiplied())
        .map(Arc::new)
}

pub fn row() -> Div {
    div().flex().flex_row().items_center().gap_1()
}
pub fn col() -> Div {
    div().flex().flex_col().min_w_0()
}
pub fn island() -> Div {
    let p = palette();
    col()
        .rounded(px(13.))
        .overflow_hidden()
        .bg(rgb(p.side))
        .when(matches!(p.name, theme::AYU_DARK | theme::CARBON), |d| {
            d.border_1().border_color(rgb(p.border))
        })
}
pub fn icon(name: &str, color: u32) -> Svg {
    svg()
        .path(format!("icons/{name}.svg"))
        .size(px(15.))
        .flex_none()
        .text_color(rgb(color))
}
pub fn label(text: impl Into<SharedString>, color: u32) -> Div {
    div().text_color(rgb(color)).child(text.into())
}
pub fn hit(id: impl Into<SharedString>) -> Stateful<Div> {
    row()
        .id(id.into())
        .rounded(px(7.))
        .px_2()
        .py_1()
        .cursor_pointer()
        .hover(|d| d.bg(rgb(palette().border)).text_color(rgb(palette().text)))
}
pub fn button(
    cmd: &'static str,
    name: &str,
    text: &str,
    color: u32,
    cx: &Context<Axon>,
) -> Stateful<Div> {
    let mut b = hit(format!("{cmd}-{text}"))
        .text_color(rgb(color))
        .tooltip(move |w, cx| component::tooltip::Tooltip::new(cmd).build(w, cx))
        .flex_none()
        .whitespace_nowrap();
    if !name.is_empty() {
        b = b.child(icon(name, color))
    }
    if !text.is_empty() {
        b = b.child(text.to_string())
    }
    b.on_click(cx.listener(move |s, _, w, cx| s.action(cmd, w, cx)))
}
#[derive(Clone)]
struct CellDrag(usize, String);
impl Render for CellDrag {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        label("Move cell", palette().text)
            .bg(rgb(palette().border))
            .p_2()
            .rounded_sm()
    }
}
#[derive(Default)]
pub struct ScrollMotion {
    top: Option<ListOffset>,
    pub(crate) settle: Option<Task<()>>,
    last_move: Option<Instant>,
    rows: std::collections::VecDeque<ScrollRow>,
    syntax: Option<component::highlighter::SyntaxHighlighter>,
    #[cfg(feature = "ui-smoke")]
    pub(crate) previews: usize,
}

struct ScrollRow {
    data: std::sync::Weak<V>,
    source: SharedString,
    numbers: SharedString,
    lines: usize,
    highlights: Vec<(std::ops::Range<usize>, HighlightStyle)>,
    gutter: Pixels,
}

impl ScrollMotion {
    #[cfg(feature = "ui-smoke")]
    pub fn check_highlighting(settings: &Settings, w: &Window, cx: &App) {
        let mut shared = Self::default();
        for source in [
            "x = 1",
            "def café(x):\n    return '🙂'\n",
            "# comment",
            "",
            "a = (",
            "print(2)",
        ] {
            let cell = Cell::new("code", source);
            let mut fresh = Self::default();
            let expected = fresh.preview(&cell, settings, w, cx).unwrap();
            let actual = shared.preview(&cell, settings, w, cx).unwrap();
            assert_eq!(actual.highlights, expected.highlights, "{source:?}");
        }
    }

    fn preview(
        &mut self,
        c: &Cell,
        settings: &Settings,
        w: &Window,
        cx: &App,
    ) -> Option<&ScrollRow> {
        use component::{ActiveTheme, highlighter::SyntaxHighlighter, input::Rope};
        if let Some(index) = self
            .rows
            .iter()
            .position(|r| r.data.as_ptr() == Arc::as_ptr(&c.data))
        {
            return self.rows.get(index);
        }
        let source = c.source();
        let lines = source.split('\n').count();
        if source.len() > 4096 || lines > 32 || source.contains(['\t', '\r']) {
            return None;
        }
        // Compiling a Python query per new row stalls the UI thread. Reuse
        // the grammar, but replace the entire previous cell in the parse tree.
        let syntax = self
            .syntax
            .get_or_insert_with(|| SyntaxHighlighter::new("python"));
        let edit = syntax.tree().map(|tree| tree_sitter::InputEdit {
            start_byte: 0,
            old_end_byte: syntax.text().len(),
            new_end_byte: source.len(),
            start_position: tree_sitter::Point::new(0, 0),
            old_end_position: tree.root_node().end_position(),
            new_end_position: tree_sitter::Point::new(
                lines - 1,
                source
                    .rsplit_once('\n')
                    .map_or(source.len(), |(_, last)| last.len()),
            ),
        });
        let highlights = if syntax.update(
            edit,
            &Rope::from(source.as_str()),
            Some(Duration::from_millis(1)),
        ) {
            syntax.styles(&(0..source.len()), &*cx.theme().highlight_theme)
        } else {
            // A timed-out parser retains the old tree. Never paint it on a different cell.
            self.syntax = None;
            Vec::new()
        };
        if self.rows.len() >= 48 {
            self.rows.pop_front();
        }
        #[cfg(feature = "ui-smoke")]
        {
            self.previews += 1;
        }
        // Match GPUI Kit's three-digit gutter, 6px inset, 6px gap and 18px fold area.
        let font_id = w
            .text_system()
            .resolve_font(&font(settings.font_family.clone()));
        let digit = ('0'..='9')
            .map(|ch| {
                w.text_system()
                    .layout_width(font_id, px(settings.font_size), ch)
            })
            .fold(px(0.), Pixels::max);
        self.rows.push_back(ScrollRow {
            gutter: digit * 3.,
            data: Arc::downgrade(&c.data),
            source: source.into(),
            numbers: (1..=lines)
                .map(|n| n.to_string())
                .collect::<Vec<_>>()
                .join("\n")
                .into(),
            lines,
            highlights,
        });
        self.rows.back()
    }
}

pub struct Miniature {
    source: std::sync::Weak<V>,
    lines: Arc<Vec<(usize, u32)>>,
}
impl Axon {
    fn cell(&mut self, i: usize, w: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let t = self.tab();
        let c = t.book.cells[i].clone();
        let k = c.key.clone();
        let carbon = palette().name == theme::CARBON;
        let code = c.kind() == "code";
        let selected = t.selection().contains(&i);
        let active = i == t.current;
        let preparing = t.inflight.as_ref().is_some_and(|run| run.key == k) && t.running.is_empty();
        let running = t.running == k || preparing;
        let border = if running {
            palette().gold
        } else if selected && carbon {
            0x515156
        } else if selected {
            palette().accent
        } else {
            palette().border
        };
        let count = if preparing {
            "…".to_owned()
        } else if running {
            "•".to_owned()
        } else {
            c.data["execution_count"]
                .as_u64()
                .map_or(" ".to_owned(), |n| n.to_string())
        };
        let folded = t.folds.input.contains(&k);
        let hide = t.folds.output.contains(&k);
        let mut head = row()
            .h(px(if carbon { 30. } else { 33. }))
            .px_2()
            .gap_1()
            .text_size(px(11.))
            .text_color(rgb(palette().sub));
        let btn = |cmd: &'static str, name: &str, title: &str, color| {
            hit(format!("{cmd}-{i}"))
                .px_1()
                .rounded(px(6.))
                .when(cmd != "Guard training cell", |b| {
                    b.tooltip(move |w, cx| component::tooltip::Tooltip::new(cmd).build(w, cx))
                })
                .text_color(rgb(color))
                .when(!name.is_empty(), |d| d.child(icon(name, color)))
                .child(title.to_owned())
                .on_click(cx.listener(move |s, e: &ClickEvent, w, cx| {
                    let t = s.current();
                    if !t.selection().contains(&i) {
                        t.anchor = None
                    }
                    t.current = i;
                    if e.modifiers().shift {
                        t.anchor = Some(i)
                    }
                    s.action(cmd, w, cx)
                }))
        };
        if c.heading().is_some() {
            head = head.child(btn(
                "Fold section",
                if t.folds.section.contains(&k) {
                    "chevron-right"
                } else {
                    "chevron-down"
                },
                "",
                palette().purple,
            ))
        }
        if code {
            head = head.child(btn("Run", "play", "", palette().green)).child(
                label(format!("[{count}]"), palette().sub)
                    .font_family(self.settings.font_family.clone()),
            )
        } else {
            head = head.child(label(
                if c.kind() == "markdown" {
                    "Markdown"
                } else {
                    "Raw"
                },
                palette().purple,
            ))
        }
        if let Some(d) = t.times.get(&k) {
            head = head.child(label(
                format!("  {d:.2}s"),
                if carbon {
                    palette().sub
                } else {
                    palette().green
                },
            ))
        }
        if code && t.lens.study.guards.contains_key(&k) {
            let state = preflight::status(t.lens.study.checks.get(&k));
            head = head.child(
                btn("Guard training cell", state.icon, "", state.color).tooltip(move |w, cx| {
                    component::tooltip::Tooltip::new(format!("Pre-flight · {}", state.title))
                        .build(w, cx)
                }),
            );
        }
        if t.stale.contains(&k) {
            head = head.child(label("  stale?", palette().gold))
        }
        head = head.child(
            div()
                .id(("grip", i))
                .h_full()
                .flex()
                .items_center()
                .justify_center()
                .flex_1()
                .when(active, |g| {
                    g.child(icon("grip-horizontal", palette().comment))
                })
                .cursor_move()
                .on_drag(CellDrag(t.id, k.clone()), |value, _, _, cx| {
                    cx.new(|_| value.clone())
                }),
        );
        if active {
            head = head
                .child(btn("Move up", "arrow-up", "", palette().sub))
                .child(btn("Move down", "arrow-down", "", palette().sub))
                .child(btn("Duplicate", "copy", "", palette().sub))
                .child(btn("Insert below", "plus", "", palette().sub))
                .child(btn("Delete", "trash", "", palette().sub));
        }
        if c.kind() == "markdown" && !folded {
            head = head.child(if active && t.editing {
                btn("Command mode", "check", "Preview", palette().green)
            } else {
                btn("Edit", "pencil", "Edit", palette().sub)
            });
        }
        if !c.outputs().is_empty() {
            head = head.child(btn(
                "Fold output",
                if hide { "eye-off" } else { "eye" },
                "Output",
                palette().sub,
            ))
        }
        head = head.child(btn(
            "Fold input",
            if folded { "chevron-down" } else { "chevron-up" },
            "",
            palette().sub,
        ));
        let footer = (t.visible.last() == Some(&i)).then(|| {
            row()
                .id(("cell-footer", i))
                .pt_3()
                .pb_5()
                .gap_2()
                .child(btn("Insert below", "plus", "Code", palette().sub))
                .child(btn(
                    "Add Markdown",
                    "text-cursor",
                    "Markdown",
                    palette().sub,
                ))
        });
        let mut card = col()
            .id(format!("cell-{i}"))
            .on_drop(cx.listener(move |s, drag: &CellDrag, w, cx| {
                let t = s.current();
                if t.id == drag.0
                    && let Some(from) = t.book.cells.iter().position(|c| c.key == drag.1)
                    && from != i
                {
                    t.checkpoint();
                    let c = t.book.cells.remove(from);
                    t.book.cells.insert(i, c);
                    t.refresh();
                    t.jump(i);
                    s.focus.focus(w, cx);
                    s.dirty(s.active, cx);
                    cx.notify()
                }
            }))
            .w_full()
            .border_1()
            .border_color(rgb(border))
            .rounded(px(self.settings.cell_radius.clamp(0., 24.)))
            .overflow_hidden()
            .bg(rgb(palette().paper))
            .when(carbon && !code && !active && !folded, |c| {
                c.bg(rgb(palette().side)).border_color(rgb(palette().side))
            })
            .pb_2()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |s, e: &MouseDownEvent, w, cx| {
                    // Child editors own caret placement, selection and keyboard focus.
                    if w.default_prevented() {
                        return;
                    }
                    let t = s.current();
                    if e.modifiers.shift {
                        t.anchor = Some(t.anchor.unwrap_or(t.current))
                    } else {
                        t.anchor = None
                    }
                    if t.current != i || !t.editing {
                        t.editing = false;
                        t.current = i;
                        s.focus.focus(w, cx)
                    }
                    cx.notify()
                }),
            )
            .on_mouse_down(
                MouseButton::Right,
                cx.listener(move |s, event: &MouseDownEvent, w, cx| {
                    s.current().current = i;
                    s.inspect_at(Some(event.position), false, w, cx)
                }),
            )
            .child(head);
        if folded {
            card = card.child(
                label(
                    format!("…   {} lines", c.source().lines().count()),
                    palette().sub,
                )
                .px_3(),
            );
        } else if c.kind() == "markdown" && !(active && t.editing) {
            let empty = c.source().trim().is_empty();
            card = card.child(
                div()
                    .id(format!("md{i}"))
                    .px_5()
                    .pt_1()
                    .pb_2()
                    .text_size(px(16.))
                    .line_height(relative(1.5))
                    .on_click(cx.listener(move |s, e: &ClickEvent, w, cx| {
                        s.current().current = i;
                        if empty || e.click_count() >= 2 {
                            cx.stop_propagation();
                            s.action("Edit", w, cx)
                        }
                    }))
                    .child(if empty {
                        label("Write Markdown…", palette().sub)
                            .cursor_text()
                            .into_any_element()
                    } else {
                        self.markdown_cell(&c, cx)
                    }),
            )
        } else if code
            && !selected
            && !self.settings.wrap
            && !t.touched.contains(&k)
            && self.motion.settle.is_some()
            && let Some(preview) = self.motion.preview(&c, &self.settings, w, cx)
        {
            // Only fixed-height, untouched rows can skip editor layout during motion.
            let fs = self.settings.font_size;
            let lh = self.settings.line_height;
            let text = StyledText::new(preview.source.clone())
                .with_highlights(preview.highlights.iter().cloned());
            let layout = text.layout().clone();
            let family = self.settings.font_family.clone();
            card = card.child(
                row()
                    .gap_0()
                    .px_2()
                    .py_2()
                    .overflow_hidden()
                    .h(px(preview.lines as f32 * fs * lh + 16.))
                    .text_size(px(fs))
                    .line_height(relative(lh))
                    .font_family(family)
                    .whitespace_nowrap()
                    .cursor_text()
                    .child(
                        div()
                            .flex_none()
                            .ml(px(6.))
                            .w(preview.gutter)
                            .text_right()
                            .text_color(rgb(palette().sub))
                            .child(preview.numbers.clone()),
                    )
                    .child(div().ml(px(24.)).flex_none().child(text))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |s, event: &MouseDownEvent, w, cx| {
                            cx.stop_propagation();
                            let offset = layout
                                .index_for_position(event.position)
                                .unwrap_or_else(|ix| ix);
                            let t = s.current();
                            t.current = i;
                            t.anchor = None;
                            t.editing = true;
                            if let Some(editor) = s.ensure_editor(i, w, cx) {
                                editor.update(cx, |e, cx| {
                                    e.set_selected_range(offset..offset, cx);
                                    e.focus(w, cx);
                                });
                            }
                            cx.notify();
                        }),
                    ),
            );
        } else {
            let e = self.ensure_editor(i, w, cx).unwrap();
            let state = e.read(cx);
            // Before first layout the editor has no display map. After layout
            // use visual rows, including soft wrapping and collapsed Python blocks.
            let rows = if state.line_height().is_some() {
                state.display_map().display_row_count()
            } else {
                c.source().split('\n').count()
            };
            // Bound shaping work for enormous pasted cells. The editor retains
            // its own scrollbar only above this many displayed rows.
            let minimum = if c.kind() == "markdown" { 3 } else { 1 };
            let fit = move |rows: usize| rows.clamp(minimum, 512);
            let height =
                px(fit(rows) as f32 * self.settings.font_size * self.settings.line_height + 16.);
            let editor = e.clone();
            let last_caret = self.tab().last_caret.clone();
            let owner = cx.weak_entity();
            let tab_id = self.tab().id;
            card = card.child(
                div()
                    .on_children_prepainted(move |_, w, cx| {
                        if fit(editor.read(cx).display_map().display_row_count()) != fit(rows) {
                            // GPUI holds the list during prepaint. Invalidate this
                            // row after layout, preserving its absolute scroll offset.
                            let owner = owner.clone();
                            cx.defer(move |cx| {
                                let _ = owner.update(cx, |s, cx| {
                                    let t = s.tab();
                                    if t.id == tab_id
                                        && let Some(j) = t.visible.iter().position(|&n| n == i)
                                    {
                                        t.list.remeasure_items(j..j + 1);
                                        cx.notify();
                                    }
                                });
                            });
                        }
                        // Only reveal a moving caret. Repainting on a wheel event
                        // must never pull the viewport back to the active line.
                        let state = editor.read(cx);
                        if state.focus_handle(cx).is_focused(w)
                            && let Some(geometry) = state.prepaint_caret_geometry()
                        {
                            let caret = Some((editor.entity_id(), state.cursor()));
                            if last_caret.replace(caret) != caret {
                                w.request_autoscroll(geometry.cursor_bounds().dilate(px(8.)));
                            }
                        }
                    })
                    .id(format!("source-{}", c.key))
                    // GPUI dispatches bound editor actions before raw key listeners.
                    // Keep plain Enter in the editor and route execution to the notebook.
                    .capture_action(cx.listener(|s, enter: &component::input::Enter, w, cx| {
                        if enter.shift {
                            s.shortcut("shift-enter", "Advance", w, cx);
                        } else if enter.secondary {
                            s.shortcut("ctrl-enter", "Run", w, cx);
                        }
                    }))
                    .capture_action(cx.listener(|s, _: &component::input::Escape, w, cx| {
                        if !s.completion_open(w, cx) {
                            s.shortcut("escape", "Command mode", w, cx);
                        }
                    }))
                    .px_2()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |s, event: &MouseDownEvent, w, cx| {
                            cx.stop_propagation();
                            let t = s.current();
                            t.anchor = None;
                            t.current = i;
                            t.editing = true;
                            if let Some(editor) = t.editors.get(&t.book.cells[i].key)
                                && !editor.focus_handle(cx).is_focused(w)
                            {
                                editor.update(cx, |e, cx| e.focus(w, cx));
                            }
                            if t.pid != 0 && t.state == "Idle" && s.right && !s.zen && code {
                                s.inspect_at(Some(event.position), true, w, cx)
                            }
                            cx.notify()
                        }),
                    )
                    .child(
                        Editor::new(&e)
                            .appearance(false)
                            .bordered(false)
                            .text_size(px(self.settings.font_size))
                            .line_height(relative(self.settings.line_height))
                            .h(height),
                    ),
            );
        }
        if !hide && !c.outputs().is_empty() {
            card = card.child(self.outputs(&c, i, cx))
        }
        let row_item = col()
            .w_full()
            .items_center()
            .px_4()
            .pt(px(if i == 0 { 18. } else { 13. }))
            .child(card)
            .children(footer);
        row_item.into_any_element()
    }
    fn sidebar(&self, cx: &Context<Self>) -> AnyElement {
        if self.side == 4 {
            return self.git_sidebar(cx);
        }
        if self.side == 1 {
            return self.explorer(cx);
        }
        let t = self.tab();
        let section = [
            "",
            "EXPLORER",
            "OUTLINE",
            "VARIABLES",
            "SOURCE CONTROL",
            "LANGUAGE",
        ][self.side];
        let mut area = col()
            .id("sidebar")
            .size_full()
            .overflow_y_scroll()
            .gap_1()
            .px_2();
        let mut head = row()
            .px_3()
            .py_2()
            .text_size(px(11.))
            .text_color(rgb(palette().sub))
            .font_weight(FontWeight::SEMIBOLD)
            .child(section)
            .child(div().flex_1());
        match self.side {
            2 => {
                for (i, c) in t.book.cells.iter().enumerate() {
                    if let Some((depth, name)) = c.heading() {
                        area = area.child(
                            hit(format!("head-{i}"))
                                .pl(px(depth as f32 * 9.))
                                .child(label(format!("H{depth}"), palette().purple))
                                .child(name)
                                .on_click(cx.listener(move |s, _, w, cx| {
                                    s.current().jump(i);
                                    s.focus.focus(w, cx);
                                    cx.notify()
                                })),
                        )
                    }
                }
            }
            3 => {
                head = head
                    .child(button(
                        "Sort variables",
                        "arrow-down-up",
                        "",
                        palette().sub,
                        cx,
                    ))
                    .child(button("Search variables", "search", "", palette().sub, cx))
                    .child(button("Variables", "refresh-cw", "", palette().sub, cx));
                if t.lens.vars.is_empty() {
                    area = area.child(label("Run a cell to explore its variables.", palette().sub))
                }
                let mut variables = t.lens.vars.iter().enumerate().collect::<Vec<_>>();
                match t.lens.sort {
                    1 => variables.sort_by_key(|(_, v)| v["name"].as_str()),
                    2 => variables.sort_by_key(|(_, v)| v["type"].as_str()),
                    3 => variables.sort_by_key(|(_, v)| std::cmp::Reverse(v["bytes"].as_u64())),
                    _ => {}
                }
                for (i, v) in variables {
                    let name = v["name"].as_str().unwrap_or("").to_owned();
                    let kind = v["type"].as_str().unwrap_or("");
                    if !format!("{name} {kind}")
                        .to_lowercase()
                        .contains(&t.lens.filter.to_lowercase())
                    {
                        continue;
                    }
                    let detail = if v["shape"].is_array() && v["bytes"].is_null() {
                        v["shape"].to_string()
                    } else if v["shape"].is_array() {
                        format!(
                            "{}   {}   {} B",
                            v["shape"],
                            v["device"].as_str().unwrap_or(""),
                            v["bytes"]
                        )
                    } else {
                        v["preview"].as_str().unwrap_or("").into()
                    };
                    area = area.child(
                        hit(format!("var-{i}"))
                            .child(
                                col()
                                    .overflow_hidden()
                                    .child(
                                        row()
                                            .child(label(name.clone(), palette().cyan))
                                            .child(label(kind.to_string(), palette().sub))
                                            .when(v["grad"] == true, |r| {
                                                r.child(label("∇", palette().purple))
                                            }),
                                    )
                                    .child(
                                        label(detail, palette().sub).text_size(px(11.)).truncate(),
                                    ),
                            )
                            .on_click(cx.listener(move |s, _, _, cx| {
                                s.current().lens.grad = false;
                                s.send(json!({"cmd":"inspect","name":name}), cx)
                            })),
                    )
                }
            }
            5 => {
                for (i, issue) in self.issues.iter().enumerate() {
                    let idx = issue["index"].as_u64().unwrap_or(0) as usize;
                    area = area.child(
                        hit(format!("issue-{i}"))
                            .child(label(lines(&issue["label"]), palette().gold))
                            .on_click(cx.listener(move |s, _, w, cx| {
                                s.current().jump(idx);
                                s.focus.focus(w, cx);
                                cx.notify()
                            })),
                    );
                }
            }
            _ => {}
        }
        island()
            .h_full()
            .flex_none()
            .w(px(self.settings.left))
            .child(head)
            .child(area)
            .into_any_element()
    }
    fn minimap(&self, cx: &Context<Self>) -> AnyElement {
        let t = self.tab();
        let n = t.visible.len().max(1);
        let list = t.list.clone();
        // Keep short notebooks together at the top. Use the same geometry
        // for painting, navigation and hover previews.
        let map_height = move |height: Pixels| height.min(px(38. * n as f32));
        let stride = (n / 350).max(1);
        let mut cache = t.mini_cache.borrow_mut();
        let data = t
            .visible
            .iter()
            .enumerate()
            .filter_map(|(j, &i)| {
                let c = &t.book.cells[i];
                let running = t.running == c.key;
                let outputs = c.outputs();
                let error = outputs.iter().any(|v| v["output_type"] == "error");
                // Keep exceptional rows even when sampling a dense notebook.
                if j % stride != 0 && i != t.current && !running && !error {
                    return None;
                }
                let status = if running {
                    palette().gold
                } else if error {
                    palette().red
                } else if c.data["execution_count"].is_number() {
                    palette().green
                } else {
                    palette().sub
                };
                let lines = if t.folds.input.contains(&c.key) {
                    Arc::new(vec![(4, palette().sub)])
                } else if let Some(entry) = cache.get(&c.key)
                    && entry.source.as_ptr() == Arc::as_ptr(&c.data)
                {
                    entry.lines.clone()
                } else {
                    let code = c.kind() == "code";
                    let lines = Arc::new(
                        c.source()
                            .lines()
                            .take(9)
                            .map(|s| {
                                (
                                    s.len().clamp(2, 48),
                                    if !code {
                                        palette().purple
                                    } else if s.trim().starts_with('#') {
                                        palette().sub
                                    } else if s.contains("import") || s.contains("def ") {
                                        palette().blue
                                    } else if s.contains('=') {
                                        palette().cyan
                                    } else {
                                        palette().comment
                                    },
                                )
                            })
                            .collect::<Vec<_>>(),
                    );
                    cache.insert(
                        c.key.clone(),
                        Miniature {
                            source: Arc::downgrade(&c.data),
                            lines: lines.clone(),
                        },
                    );
                    lines
                };
                Some((j, lines, status, !outputs.is_empty(), i == t.current))
            })
            .collect::<Vec<_>>();
        let go = move |s: &mut Self, y: Pixels, w: &mut Window, cx: &mut Context<Self>| {
            let bounds = s.tab().list.viewport_bounds();
            if y - bounds.origin.y > map_height(bounds.size.height) {
                return;
            }
            let f = ((y - bounds.origin.y) / map_height(bounds.size.height)).clamp(0., 0.9999);
            let idx = (n as f32 * f) as usize;
            if let Some(&i) = s.tab().visible.get(idx) {
                s.current().jump(i);
                s.focus.focus(w, cx);
                cx.notify()
            }
        };
        div()
            .id("map")
            .tooltip({
                let entity = cx.weak_entity();
                move |w, cx| {
                    let text = entity
                        .upgrade()
                        .and_then(|s| {
                            let t = s.read(cx).tab();
                            let bounds = t.list.viewport_bounds();
                            if w.mouse_position().y - bounds.origin.y
                                > map_height(bounds.size.height)
                            {
                                return None;
                            }
                            let fraction = ((w.mouse_position().y - bounds.origin.y)
                                / map_height(bounds.size.height))
                            .clamp(0., 0.9999);
                            let i = *t
                                .visible
                                .get((fraction * t.visible.len() as f32) as usize)?;
                            let preview = t.book.cells[i]
                                .source()
                                .chars()
                                .take(120)
                                .collect::<String>();
                            Some(format!("Cell {}   ·   {}", i + 1, preview))
                        })
                        .unwrap_or_default();
                    component::tooltip::Tooltip::new(text).build(w, cx)
                }
            })
            .w(px(self.settings.minimap))
            .h_full()
            .flex_none()
            .cursor_pointer()
            .bg(rgb(palette().side))
            .border_l_1()
            .border_color(rgb(palette().border))
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(move |s, e: &MouseDownEvent, w, cx| go(s, e.position.y, w, cx)),
            )
            .on_mouse_move(cx.listener(move |s, e: &MouseMoveEvent, w, cx| {
                if e.pressed_button == Some(MouseButton::Left) {
                    go(s, e.position.y, w, cx)
                }
            }))
            .child(
                canvas(
                    |_, _, _| (),
                    // All minimap quads share a layer, so GPUI can order the map
                    // against the rest of the scene once instead of per line.
                    move |bounds, _, w, _| {
                        w.paint_layer(|w| {
                            let step = map_height(bounds.size.height) / n as f32;
                            let width = bounds.size.width;
                            let top = list.logical_scroll_top().item_ix;
                            let mut end = top;
                            while end < n
                                && list
                                    .bounds_for_item(end)
                                    .is_some_and(|b| b.origin.y < bounds.bottom())
                            {
                                end += 1
                            }
                            let rect = Bounds::new(
                                bounds.origin + point(px(0.), step * top as f32),
                                size(width, (step * (end - top).max(1) as f32).max(px(3.))),
                            );
                            w.paint_quad(fill(rect, rgb(palette().paper)));
                            w.paint_quad(fill(
                                Bounds::new(rect.origin, size(width, px(1.))),
                                rgb(palette().border),
                            ));
                            w.paint_quad(fill(
                                Bounds::new(
                                    point(rect.origin.x, rect.bottom() - px(1.)),
                                    size(width, px(1.)),
                                ),
                                rgb(palette().border),
                            ));
                            for &(j, ref lines, status, output, active) in &data {
                                let p = bounds.origin + point(px(0.), step * j as f32);
                                let mut paint =
                                    |x: f32, y: Pixels, b: Pixels, h: Pixels, color: u32| {
                                        w.paint_quad(fill(
                                            Bounds::new(p + point(px(x), y), size(b, h)),
                                            rgb(color),
                                        ))
                                    };
                                if active {
                                    paint(0., px(0.), width, step.min(px(45.)), palette().selected)
                                }
                                paint(0., px(0.), px(2.), step.min(px(34.)), status);
                                if step <= px(3.)
                                    && let Some((n, color)) = lines.first()
                                {
                                    paint(
                                        5.,
                                        px(0.),
                                        (width - px(8.)) * (*n as f32 / 48.),
                                        (step * stride as f32).max(px(0.75)),
                                        *color,
                                    )
                                }
                                for (l, (len, color)) in lines.iter().enumerate() {
                                    let y = px(3. + l as f32 * 3.);
                                    if y >= step {
                                        break;
                                    }
                                    paint(
                                        6.,
                                        y,
                                        (width - px(9.)) * (*len as f32 / 48.),
                                        px(1.5),
                                        *color,
                                    )
                                }
                                if output && step > px(10.) {
                                    paint(
                                        6.,
                                        step.min(px(35.)) - px(3.),
                                        width * 0.6,
                                        px(2.),
                                        palette().comment,
                                    )
                                }
                            }
                        })
                    },
                )
                .size_full(),
            )
            .into_any_element()
    }
    pub fn sidebar_visible(&self, width: f32) -> bool {
        !self.zen
            && self.side != 0
            && (!self.right || width > self.sidebar_width() + self.lens_width(width) + 490.)
    }
    fn carbon_bar(&self, width: f32, show_side: bool, cx: &Context<Self>) -> Div {
        let p = palette();
        let t = self.tab();
        let mut modes = row()
            .occlude()
            .gap_0()
            .p(px(2.))
            .rounded(px(7.))
            .bg(rgb(p.side))
            .border_1()
            .border_color(rgb(p.border));
        for (lens, title) in [(false, "Code"), (true, "Lens")] {
            let selected = lens == self.right;
            modes = modes.child(
                hit(format!("workspace-{title}"))
                    .py(px(3.))
                    .rounded(px(5.))
                    .child(label(title, if selected { p.text } else { p.sub }))
                    .when(selected, |b| {
                        b.bg(rgb(p.raised)).font_weight(FontWeight::MEDIUM)
                    })
                    .on_click(cx.listener(move |s, _, w, cx| {
                        if s.right != lens {
                            s.action("Lens", w, cx)
                        }
                    })),
            );
        }
        let project = self
            .dir
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        let config = self
            .session
            .versions
            .get(&t.python)
            .map(|v| {
                format!(
                    "Python {}",
                    v.split('.').take(2).collect::<Vec<_>>().join(".")
                )
            })
            .unwrap_or_else(|| environments::short(&t.python));
        row()
            .h(px(43.))
            .flex_none()
            .px_3()
            .gap_2()
            .text_size(px(12.))
            .child(
                titlebar::button("Sidebar", "", "", p.text, cx)
                    .id("axon-logo")
                    .px_1()
                    .child(logo()),
            )
            .child(modes)
            .when(width > 765., |r| {
                r.child(
                    titlebar::button("Quick open", "", "", p.text, cx)
                        .bg(rgb(p.side))
                        .border_1()
                        .border_color(rgb(p.border))
                        .py(px(5.))
                        .gap_2()
                        .child(label(project, p.text).max_w(px(188.)).truncate())
                        .child(icon("chevron-down", p.sub).size(px(12.))),
                )
            })
            .child(
                titlebar::button("Commands", "menu", "", p.sub, cx)
                    .px_1()
                    .id("carbon-menu"),
            )
            .child(div().flex_1())
            .when(width > 690., |r| {
                r.child(
                    titlebar::button("Python environment", "braces", "", p.gold, cx)
                        .bg(rgb(p.side))
                        .border_1()
                        .border_color(rgb(p.border))
                        .py(px(5.))
                        .gap_2()
                        .child(label(config, p.text).max_w(px(136.)).truncate())
                        .child(icon("chevron-down", p.sub).size(px(12.))),
                )
                .child(div().h(px(15.)).w(px(1.)).bg(rgb(p.border)))
            })
            .child(
                titlebar::button(
                    "Sidebar",
                    "panel-left",
                    "",
                    if show_side { p.text } else { p.sub },
                    cx,
                )
                .px_1(),
            )
            .child(
                titlebar::button(
                    "Terminal",
                    "panel-bottom",
                    "",
                    if self.dock.visible { p.text } else { p.sub },
                    cx,
                )
                .px_1()
                .id("carbon-terminal"),
            )
            .child(
                titlebar::button(
                    "Lens",
                    "panel-right",
                    "",
                    if self.right { p.text } else { p.sub },
                    cx,
                )
                .px_1()
                .id("carbon-lens"),
            )
    }
    fn resize(&self, side: usize) -> Stateful<Div> {
        div()
            .id(("resize", side))
            .w(px(7.))
            .h_full()
            .flex_none()
            .cursor_col_resize()
            .bg(rgb(palette().bg))
            .hover(|s| s.bg(rgb(palette().blue)))
    }
}
impl Render for Axon {
    fn render(&mut self, w: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let top = self.tab().list.logical_scroll_top();
        if self.rendered_tab != self.tab().id {
            self.motion = ScrollMotion::default();
            if !self.tab().is_text() {
                let tab = self.tab().id;
                cx.spawn(async move |weak, cx| {
                    let syntax = cx
                        .background_executor()
                        .spawn(async { component::highlighter::SyntaxHighlighter::new("python") })
                        .await;
                    let _ = weak.update(cx, |s, _| {
                        if s.tab().id == tab && s.motion.syntax.is_none() {
                            s.motion.syntax = Some(syntax);
                        }
                    });
                })
                .detach();
            }
        }
        if self
            .motion
            .top
            .replace(top)
            .is_some_and(|previous| previous != top)
        {
            // One timer per gesture. New wheel ticks only move the deadline.
            self.motion.last_move = Some(Instant::now());
            if self.motion.settle.is_none() {
                self.motion.settle = Some(cx.spawn(async move |weak, cx| {
                    let idle = Duration::from_millis(100);
                    let mut wait = idle;
                    loop {
                        cx.background_executor().timer(wait).await;
                        let Ok(Some(remaining)) = weak.update(cx, |s, cx| {
                            if let Some(last) = s.motion.last_move
                                && let Some(left) = idle.checked_sub(last.elapsed())
                            {
                                return Some(left);
                            }
                            s.motion.rows.clear();
                            s.motion.settle = None;
                            cx.notify();
                            None
                        }) else {
                            break;
                        };
                        wait = remaining;
                    }
                }));
            }
        }
        // An asynchronous file open can replace an editor that still holds focus.
        if self.rendered_tab != self.tab().id {
            self.rendered_tab = self.tab().id;
            self.prime_markdown(cx);
            if self.dialog.is_none()
                && self.prefs.is_none()
                && !self.envs.open
                && self.viewer.is_none()
                && !self.tab().live.open
                && !self.terminal_focus.is_focused(w)
                && !self.project.focus.is_focused(w)
            {
                self.focus.focus(w, cx);
                self.current().editing = false;
            }
        }
        if self
            .project
            .pending
            .as_ref()
            .is_some_and(|hit| self.tab().path.as_ref() == Some(&hit.path))
            && self.dialog.is_none()
            && self.prefs.is_none()
            && !self.envs.open
            && self.viewer.is_none()
            && !self.tab().live.open
        {
            let hit = self.project.pending.take().unwrap();
            self.reveal_match(&hit, w, cx);
        }
        if !self.tab().is_markdown() {
            self.current().markdown_mode = MarkdownMode::Source;
            self.current().document_preview = None;
        }
        let mode = self.tab().markdown_mode;
        let preview = (mode != MarkdownMode::Source).then(|| self.markdown_file(cx));
        let text_editor = if self.tab().is_text() && mode != MarkdownMode::Preview {
            self.ensure_editor(0, w, cx)
        } else {
            None
        };
        self.update_harper(cx);
        self.refresh_shapes(w, cx);
        // File tabs have no notebook command mode. Return keyboard input to the
        // editor after opening a file or dismissing a modal, respecting other panes.
        if let Some(editor) = &text_editor
            && self.dialog.is_none()
            && self.prefs.is_none()
            && !self.envs.open
            && self.viewer.is_none()
            && !self.tab().live.open
            && self.project.menu.is_none()
            && !(self.side == 4 && self.git.reviewing())
            && self.focus.is_focused(w)
        {
            editor.update(cx, |e, cx| e.focus(w, cx));
        }
        if self.tab().prompt.is_some()
            && self.dialog.is_none()
            && self.prefs.is_none()
            && !self.envs.open
            && self.viewer.is_none()
        {
            self.prompt(
                if self.tab().password {
                    "Password"
                } else {
                    "Input"
                },
                vec![],
                "",
                w,
                cx,
            )
        }
        let parameter_hints = self.parameter_hints(w, cx);
        let t = self.tab();
        let current = t.current;
        let p = palette();
        let width = f32::from(w.viewport_size().width);
        let carbon = p.name == theme::CARBON;
        let lens_width = self.lens_width(width);
        let overlay_lens = self.right && !self.zen && t.lens.wide && width < 835.;
        let side_width = self.sidebar_width();
        let show_side = self.sidebar_visible(width);
        let available = width
            - if show_side { side_width + 7. } else { 0. }
            - if self.right && !self.zen && !overlay_lens {
                lens_width + 7.
            } else {
                0.
            }
            - 64.;
        let compact = available < 710.;
        let mut tabs = row()
            .id("tabs")
            .flex_1()
            .min_w_0()
            .overflow_x_scroll()
            .h_full();
        for (j, tab) in self.tabs.iter().enumerate() {
            tabs = tabs.child(
                hit(format!("tab-{j}"))
                    .flex_none()
                    .h(px(31.))
                    .gap_2()
                    .px_2()
                    .rounded(px(8.))
                    .when(carbon, |d| {
                        d.text_size(px(12.)).h(px(28.)).gap_1().rounded(px(6.))
                    })
                    .text_color(rgb(p.sub))
                    .when(j == self.active, |d| {
                        d.bg(rgb(if carbon { p.raised } else { p.selected }))
                            .text_color(rgb(p.text))
                    })
                    .child(symbols::icon(
                        &self.settings.icon_theme,
                        tab.path.as_deref().unwrap_or(Path::new("Untitled.ipynb")),
                        None,
                    ))
                    .child(format!(
                        "{}{}",
                        tab.title(),
                        if tab.dirty { " •" } else { "" }
                    ))
                    .child(
                        hit(format!("close-{j}"))
                            .px_1()
                            .child(icon("x", palette().sub))
                            .on_click(cx.listener(move |s, _, w, cx| {
                                cx.stop_propagation();
                                s.active = j;
                                s.action("Close tab", w, cx)
                            })),
                    )
                    .on_click(cx.listener(move |s, _, w, cx| {
                        s.active = j;
                        s.reveal_tab(cx);
                        s.focus.focus(w, cx);
                        s.current().editing = false;
                        cx.notify()
                    })),
            )
        }
        let toolbar_width = titlebar::toolbar_width(w);
        let top = if carbon {
            self.carbon_bar(toolbar_width, show_side, cx)
        } else {
            row()
                .h(px(45.))
                .px_2()
                .gap_2()
                .flex_none()
                .child(
                    row()
                        .pl_2()
                        .gap_2()
                        .flex_1()
                        .overflow_hidden()
                        .child(
                            titlebar::button("Sidebar", "", "", p.text, cx)
                                .id("axon-logo")
                                .px_1()
                                .gap_2()
                                .child(logo())
                                .child(label("AXON", p.text).font_weight(FontWeight::BOLD)),
                        )
                        .when(toolbar_width > 850., |r| {
                            r.child(label(" / ", p.comment)).child(
                                label(
                                    self.dir
                                        .file_name()
                                        .unwrap_or_default()
                                        .to_string_lossy()
                                        .into_owned(),
                                    p.sub,
                                )
                                .truncate(),
                            )
                        }),
                )
                .child(
                    titlebar::button("Commands", "search", "Search commands", p.sub, cx)
                        .px_3()
                        .h(px(29.))
                        .w(px((toolbar_width * 0.34).clamp(190., 450.)))
                        .gap_2()
                        .bg(rgb(p.paper))
                        .border_1()
                        .border_color(rgb(p.border))
                        .child(div().flex_1())
                        .when(toolbar_width > 700., |r| {
                            r.child(label(shortcut_label("Ctrl Shift P"), p.sub).text_size(px(11.)))
                        }),
                )
                .child(
                    row()
                        .flex_1()
                        .justify_end()
                        .gap_1()
                        .when(toolbar_width > 970., |r| {
                            r.child(
                                titlebar::button("Python environment", "braces", "", p.text, cx)
                                    .bg(rgb(p.paper))
                                    .border_1()
                                    .border_color(rgb(p.border))
                                    .gap_2()
                                    .child(
                                        label(
                                            self.session
                                                .versions
                                                .get(&t.python)
                                                .map(|v| {
                                                    format!(
                                                        "Python {}",
                                                        v.split('.')
                                                            .take(2)
                                                            .collect::<Vec<_>>()
                                                            .join(".")
                                                    )
                                                })
                                                .unwrap_or_else(|| {
                                                    format!(
                                                        "Python · {}",
                                                        environments::short(&t.python)
                                                    )
                                                }),
                                            p.text,
                                        )
                                        .max_w(px(105.))
                                        .truncate(),
                                    )
                                    .child(icon("chevron-down", p.sub)),
                            )
                        })
                        .child(titlebar::button(
                            "Sidebar",
                            "panel-left",
                            "",
                            if show_side { p.accent } else { p.sub },
                            cx,
                        ))
                        .child(titlebar::button(
                            "Terminal",
                            "panel-bottom",
                            "",
                            if self.dock.visible { p.accent } else { p.sub },
                            cx,
                        ))
                        .child(
                            titlebar::button(
                                "Lens",
                                "brain-circuit",
                                if toolbar_width > 820. { "Lens" } else { "" },
                                p.cyan,
                                cx,
                            )
                            .when(self.right, |b| b.bg(rgb(p.selected))),
                        ),
                )
        };
        let filebar = row()
            .h(px(if carbon { 36. } else { 43. }))
            .px_2()
            .flex_none()
            .child(tabs)
            .when(!carbon, |r| {
                r.child(button("Open folder", "folder-open", "", p.sub, cx))
            });
        let tools = row()
            .px_3()
            .h(px(if carbon { 36. } else { 41. }))
            .when(carbon, |r| r.text_size(px(11.)).gap(px(3.)))
            .flex_none()
            .border_b_1()
            .border_color(rgb(p.border))
            .when(!carbon, |r| {
                r.child(
                    button("Run", "play", "Run", p.green, cx)
                        .bg(rgba((p.green << 8) | 24))
                        .px_3(),
                )
            })
            .child(button(
                "Run all",
                "fast-forward",
                if available < 570. { "" } else { "Run all" },
                p.text,
                cx,
            ))
            .when(!carbon, |r| {
                r.child(button(
                    "Interrupt",
                    "square",
                    "",
                    if t.inflight.is_some() { p.red } else { p.sub },
                    cx,
                ))
            })
            .child(button("Restart", "rotate-cw", "", p.sub, cx))
            .child(div().mx_1().h(px(16.)).w(px(1.)).bg(rgb(p.border)))
            .when(available > 390., |r| {
                let study = &t.lens.study;
                let state = t
                    .book
                    .cells
                    .get(current)
                    .filter(|c| study.guards.contains_key(&c.key))
                    .map(|c| preflight::status(study.checks.get(&c.key)));
                let (glyph, color) = state
                    .as_ref()
                    .map_or(("shield-plus", p.cyan), |s| (s.icon, s.color));
                let tip = state.map_or_else(
                    || "Pre-flight · Guard training cell".to_string(),
                    |s| format!("Pre-flight · {}", s.title),
                );
                r.child(
                    hit("preflight-toolbar")
                        .flex_none()
                        .text_color(rgb(color))
                        .child(icon(glyph, color))
                        .when(available > 700., |b| b.child("Pre-flight"))
                        .on_click(cx.listener(|s, _, w, cx| s.action("Guard training cell", w, cx)))
                        .bg(rgba((color << 8) | 22))
                        .tooltip(move |w, cx| {
                            component::tooltip::Tooltip::new(tip.clone()).build(w, cx)
                        }),
                )
            })
            .when(available > 390., |r| {
                let color = t.live.color();
                r.child(
                    button(
                        "Live training",
                        "activity",
                        if available > 815. {
                            "Live training"
                        } else {
                            ""
                        },
                        color,
                        cx,
                    )
                    .when(t.live.attached(), |b| b.bg(rgba((color << 8) | 28))),
                )
            })
            .child(div().flex_1())
            .when(available > 470., |r| {
                r.child(button(
                    "Minimap",
                    "map",
                    "",
                    if self.mini { p.accent } else { p.sub },
                    cx,
                ))
            })
            .child(button("Zen", "maximize", "", p.sub, cx));
        let mut rail = col()
            .h_full()
            .w(px(49.))
            .flex_none()
            .items_center()
            .pt_1()
            .gap_2();
        for (cmd, name, active) in [
            ("Files", "files", 1),
            ("Search in files", "search", 9),
            ("Outline", "list-tree", 2),
            ("Variables", "boxes", 3),
            ("Source Control", "git-branch", 4),
        ] {
            let on = show_side && self.side == active;
            let color = if on { p.accent } else { p.sub };
            rail = rail.child(
                button(cmd, "", "", color, cx)
                    .size(px(35.))
                    .justify_center()
                    .rounded(px(10.))
                    .when(on, |b| b.bg(rgb(p.selected)))
                    .child(icon(name, color).size(px(19.))),
            );
        }
        rail = rail
            .child(div().flex_1())
            .child(
                button("Terminal", "", "", p.sub, cx)
                    .id("rail-terminal")
                    .when(self.dock.visible, |b| b.bg(rgb(p.selected)))
                    .size(px(35.))
                    .justify_center()
                    .child(icon("square-terminal", p.sub).size(px(19.))),
            )
            .child(
                button("Settings", "", "", p.sub, cx)
                    .size(px(35.))
                    .justify_center()
                    .child(icon("settings", p.sub).size(px(19.))),
            );
        let entity = cx.entity();
        let items = list(t.list.clone(), move |pos, w, cx| {
            entity.update(cx, |s, cx| {
                if let Some(&i) = s.tab().visible.get(pos) {
                    s.cell(i, w, cx)
                } else {
                    div().into_any_element()
                }
            })
        })
        .size_full();
        let mut center = island().flex_1().h_full();
        if !self.zen {
            center = center.child(filebar);
            if t.is_text() {
                let path = t.path.as_ref().unwrap_or(&t.snapshot);
                center = center.child(
                    row()
                        .px_3()
                        .h(px(32.))
                        .border_b_1()
                        .border_color(rgb(p.border))
                        .flex_none()
                        .child(button("Reveal active file", "locate", "", p.sub, cx))
                        .child(
                            label(
                                display_path(path.strip_prefix(&self.dir).unwrap_or(path)),
                                p.sub,
                            )
                            .flex_1()
                            .truncate(),
                        )
                        .when(t.is_markdown(), |mut r| {
                            for (which, cmd, glyph, title) in [
                                (MarkdownMode::Source, "Markdown source", "code", "Source"),
                                (
                                    MarkdownMode::Split,
                                    "Markdown preview to side",
                                    "columns-2",
                                    "Split",
                                ),
                                (MarkdownMode::Preview, "Markdown preview", "eye", "Preview"),
                            ] {
                                let active = mode == which;
                                r = r.child(
                                    button(
                                        cmd,
                                        glyph,
                                        if compact { "" } else { title },
                                        if active { p.accent } else { p.sub },
                                        cx,
                                    )
                                    .gap_1()
                                    .text_size(px(12.))
                                    .when(active, |b| b.bg(rgb(p.selected))),
                                );
                            }
                            r
                        })
                        .when(t.book.cells[0].kind() == "code", |r| {
                            r.child(button("Format", "braces", "Format", p.blue, cx))
                        })
                        .child(button("Find", "search", "", p.sub, cx)),
                );
            } else {
                center = center.child(tools)
            }
        }
        #[cfg(windows)]
        if !self.zen
            && !t.is_text()
            && t.path.is_none()
            && t.book.cells.len() == 1
            && t.book.cells[0].kind() == "code"
            && t.book.cells[0].source().is_empty()
        {
            center = center.child(
                row()
                    .px_3()
                    .py_1()
                    .gap_2()
                    .flex_wrap()
                    .child(button(
                        "Get started",
                        "book-open",
                        "Get started",
                        p.accent,
                        cx,
                    ))
                    .child(button("Open", "file", "Open", p.text, cx))
                    .when(!compact, |r| {
                        r.child(label("Type below and press Ctrl+Enter to run", p.sub))
                    }),
            );
        }
        #[cfg(not(windows))]
        if !carbon
            && t.path.is_none()
            && t.book.cells.len() == 1
            && t.book.cells[0].source().is_empty()
            && !self.zen
        {
            center = center.child(
                row()
                    .px_5()
                    .pt_4()
                    .pb_1()
                    .gap_3()
                    .child(
                        label("Write. Execute. Visualize. Understand.", palette().text)
                            .text_size(px(16.)),
                    )
                    .child(div().flex_1())
                    .child(
                        label(
                            shortcut_label("Ctrl+Enter   Run     /     Ctrl+Shift+P   Commands"),
                            palette().sub,
                        )
                        .text_size(px(11.)),
                    ),
            );
        }
        if t.is_text() {
            let mut panes = row().gap_0().flex_1().min_h_0().w_full().bg(rgb(p.paper));
            if let Some(editor) = text_editor {
                panes = panes.child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .h_full()
                        .overflow_hidden()
                        .pt_2()
                        .child(
                            Editor::new(&editor)
                                .appearance(false)
                                .bordered(false)
                                .text_size(px(self.settings.font_size))
                                .h(relative(1.)),
                        ),
                );
            }
            if let Some(view) = preview {
                panes = panes.child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .h_full()
                        .overflow_hidden()
                        .when(mode == MarkdownMode::Split, |r| {
                            r.border_l_1().border_color(rgb(p.border))
                        })
                        .px_5()
                        .py_3()
                        .text_size(px(self.settings.font_size + 1.))
                        .child(view),
                );
            }
            center = center.child(panes);
        } else if t.visible.is_empty() {
            center = center.child(button(
                "Insert below",
                "plus",
                "Insert first cell",
                palette().blue,
                cx,
            ))
        } else {
            center = center.child(
                row()
                    .gap_0()
                    .flex_1()
                    .min_h_0()
                    .child(div().h_full().flex_1().min_w_0().child(items))
                    .when(self.mini && !self.zen && available > 570., |r| {
                        r.child(self.minimap(cx))
                    }),
            )
        }
        let mut body = row().gap_0().flex_1().min_h_0().w_full().pr_2();
        if !self.zen {
            if !carbon || show_side {
                body = body.child(rail)
            } else {
                body = body.pl_2()
            }
            if show_side {
                body = body
                    .child(self.sidebar(cx))
                    .child(self.resize(0).on_mouse_down(
                        MouseButton::Left,
                        cx.listener(|s, e: &MouseDownEvent, _, _| {
                            s.drag = Some((0, e.position.x.into(), s.sidebar_width()))
                        }),
                    ))
            }
        }
        let mut workspace = col().h_full().flex_1().min_w_0();
        if !self.dock.visible || !self.dock.expanded {
            if show_side && self.side == 4 && self.git.reviewing() {
                center = self.git_diff(cx);
            }
            workspace = workspace.child(div().flex_1().min_h_0().child(center));
        }
        if self.dock.visible {
            workspace = workspace.child(self.terminal_panel(w, cx))
        }
        body = body.child(workspace);
        if overlay_lens {
            body = body.relative().child(
                div()
                    .absolute()
                    .right_2()
                    .top_0()
                    .h_full()
                    .occlude()
                    .child(self.panel(lens_width, cx)),
            );
        } else if self.right && !self.zen {
            body = body
                .child(self.resize(1).on_mouse_down(
                    MouseButton::Left,
                    cx.listener(move |s, e: &MouseDownEvent, _, _| {
                        s.current().lens.wide = false;
                        s.drag = Some((1, e.position.x.into(), lens_width))
                    }),
                ))
                .child(self.panel(lens_width, cx))
        }
        let cursor = t
            .book
            .cells
            .get(current)
            .and_then(|c| t.editors.get(&c.key))
            .map(|e| {
                let p = e.read(cx).cursor_position();
                format!("Ln {}   Col {}", p.line + 1, p.character + 1)
            })
            .unwrap_or_default();
        let python_label = if t.python.chars().count() > 36 {
            let suffix = t.python.chars().rev().take(33).collect::<String>();
            format!("…{}", suffix.chars().rev().collect::<String>())
        } else {
            t.python.clone()
        };
        let status = row()
            .h(px(if carbon { 31. } else { 29. }))
            .when(carbon, |r| {
                r.child(
                    button("Files", "folder", "", p.sub, cx)
                        .px_1()
                        .id("status-files"),
                )
                .when(width > 900., |r| {
                    r.child(
                        label(
                            self.dir
                                .file_name()
                                .unwrap_or_default()
                                .to_string_lossy()
                                .into_owned(),
                            p.sub,
                        )
                        .max_w(px(155.))
                        .truncate(),
                    )
                    .child(icon("chevron-right", p.comment).size(px(12.)))
                    .child(label(t.title(), p.text).truncate().max_w(px(190.)))
                    .child(div().w(px(1.)).h(px(12.)).bg(rgb(p.border)))
                })
            })
            .flex_none()
            .px_3()
            .gap_3()
            .bg(rgb(p.bg))
            .text_size(px(11.))
            .text_color(rgb(palette().sub))
            .when(width > 650., |r| r.child(self.git_status(cx)))
            .when(!t.is_text(), |r| {
                r.child(label(
                    format!("●  {}", t.state),
                    match t.state.as_str() {
                        "Busy" | "Starting" | "Preparing" | "Recording" | "Inspecting"
                        | "Training" | "Tracking" => palette().gold,
                        "Idle" => palette().green,
                        _ => palette().sub,
                    },
                ))
                .when(!carbon, |r| {
                    r.child(
                        button(
                            "Python environment",
                            "braces",
                            &python_label,
                            palette().sub,
                            cx,
                        )
                        .max_w(px(330.))
                        .overflow_hidden(),
                    )
                })
                .child(self.rss.clone())
            })
            .when(t.is_text(), |r| {
                r.child(icon("file-text", p.sub))
                    .child(if t.is_markdown() {
                        "Markdown"
                    } else if t.book.cells[0].kind() == "code" {
                        "Python"
                    } else {
                        "Plain Text"
                    })
                    .child("UTF-8")
            })
            .child(
                label(
                    self.message.clone(),
                    if self.message.starts_with("Capture limit •") {
                        p.sub
                    } else {
                        p.gold
                    },
                )
                .flex_1()
                .truncate(),
            )
            .when_some(self.harper_status(), |r, status| {
                r.child(
                    button("Harper suggestions", "spell-check", &status, p.sub, cx)
                        .gap_1()
                        .px_1(),
                )
            })
            .when(mode != MarkdownMode::Preview, |r| r.child(cursor))
            .when(!t.is_text(), |r| {
                r.child(format!(
                    "Cell {} / {}",
                    (current + 1).min(t.book.cells.len()),
                    t.book.cells.len()
                ))
            })
            .child(label(
                if self.dock.visible && self.terminal_focus.is_focused(w) {
                    "Terminal"
                } else if self.project.focus.is_focused(w) {
                    "Explorer"
                } else if mode == MarkdownMode::Preview {
                    "Preview"
                } else if t.editing || t.is_text() {
                    "Edit"
                } else {
                    "Command"
                },
                p.blue,
            ));
        let mut root = col()
            .id("axon")
            .size_full()
            .relative()
            .track_focus(&self.focus)
            .bg(rgb(palette().bg))
            .text_color(rgb(palette().text))
            .text_size(px(if carbon { 12. } else { 13. }))
            .on_drop(cx.listener(|s, paths: &ExternalPaths, _, cx| {
                if s.dialog.is_some()
                    || s.prefs.is_some()
                    || s.envs.open
                    || s.viewer.is_some()
                    || s.tab().live.open
                {
                    return;
                }
                for path in &paths.0 {
                    s.open(path.clone(), cx)
                }
            }))
            .capture_action(cx.listener(|s, _: &component::input::Escape, w, cx| {
                if !s.completion_open(w, cx) && s.signature.dismiss() {
                    cx.stop_propagation();
                    w.prevent_default();
                    cx.notify();
                }
            }))
            .capture_action(cx.listener(|s, _: &component::input::Search, w, cx| {
                // Editors handle Ctrl+F before raw key events reach the window.
                if s.dialog.as_ref().is_some_and(|d| d.search.is_some()) {
                    cx.stop_propagation();
                    s.open_search("Find", w, cx);
                } else if s.dialog.is_none()
                    && s.prefs.is_none()
                    && !s.envs.open
                    && s.viewer.is_none()
                    && !s.tab().live.open
                    && s.tab()
                        .editors
                        .values()
                        .any(|e| e.focus_handle(cx).is_focused(w))
                {
                    s.shortcut("ctrl-f", "Find", w, cx);
                }
            }))
            .capture_action(
                cx.listener(|s, _: &component::input::ToggleCodeActions, w, cx| {
                    if s.dialog.is_none() && s.prefs.is_none() && s.harper_status().is_some() {
                        s.shortcut("ctrl-.", "Harper suggestions", w, cx);
                    }
                }),
            )
            .capture_action(cx.listener(|s, _: &component::input::IndentInline, w, cx| {
                if s.completion_open(w, cx) {
                    cx.stop_propagation();
                    w.prevent_default();
                    w.dispatch_action(
                        Box::new(component::input::Enter {
                            secondary: false,
                            shift: false,
                        }),
                        cx,
                    );
                }
            }))
            .capture_key_down(cx.listener(Self::key))
            .on_mouse_move(cx.listener(|s, e: &MouseMoveEvent, _, cx| {
                if s.dock.resize_panes(e) {
                    cx.notify();
                    return;
                }
                if let Some((side, start, width)) = s.drag {
                    if e.pressed_button.is_none() {
                        s.drag = None;
                        return;
                    }
                    let dx = f32::from(e.position.x) - start;
                    if side == 2 {
                        s.settings.terminal_height =
                            (width + start - f32::from(e.position.y)).clamp(115., 1200.);
                    } else if side == 0 {
                        s.settings.left = (width + dx).clamp(150., 460.)
                    } else {
                        s.settings.right = (width - dx).clamp(270., 760.)
                    }
                    cx.notify()
                }
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|s, _, _, _| {
                    s.drag = None;
                    s.dock.end_resize()
                }),
            );
        #[cfg(target_os = "macos")]
        {
            root = root.on_action(cx.listener(|s, _: &crate::macos::Quit, w, cx| {
                if s.should_close(w, cx) {
                    w.remove_window();
                }
            }));
        }
        let integrated = titlebar::enabled(w);
        if integrated {
            let blocked = self.dialog.is_some()
                || self.prefs.is_some()
                || self.viewer.is_some()
                || self.tab().live.open
                || self.envs.open
                || self.project.menu.is_some();
            root = root.child(titlebar::frame(top, self.zen, blocked, w, cx));
        } else if !self.zen {
            root = root.child(top)
        }
        root = root.child(body).child(status).children(parameter_hints);
        if self.zen && !integrated {
            root = root.child(div().absolute().top_1().right_2().child(button(
                "Zen",
                "minimize",
                "Exit Zen",
                palette().sub,
                cx,
            )))
        }
        if self.prefs.is_some() {
            root = root.child(self.preferences(w, cx))
        }
        if self.viewer.is_some() {
            root = root.child(self.plot_panel(w, cx))
        }
        if self.tab().live.open {
            root = root.child(self.live_panel(w, cx))
        }
        if self.envs.open {
            root = root.child(self.env_panel(w, cx))
        }
        if let Some(pos) = self.project.menu {
            root = root.child(self.file_menu(pos, w, cx))
        }
        if let Some(d) = &self.dialog {
            if let Some(search) = &d.search {
                return root.child(search.picker(d, w, cx));
            }
            let guard = d.kind == "Guard training cell";
            let hint = match d.kind.as_str() {
                "Guard training cell" => "Pre-flight",
                "Close window" if self.dock.has_shells() => {
                    "Closing AXON ends the active shell sessions"
                }
                "Settings" => "Appearance and terminal",
                "Git confirmation" => "Confirm Git action",
                "Git switch branch" => "Switch to a local branch or track a remote branch",
                "Git repositories" => "Select a workspace folder",
                "Git filter commits" => "Show commits reachable from a branch",
                "Git publish branch" => "Choose a remote for this branch",
                "Open path" => "Open file or folder by path",
                "Folder path" => "Enter a folder path",
                "Open" => "Open file",
                "Recover" => "Compare a snapshot with this tab · newest first",
                "Recovery comparison" => "Source changes · − current tab   + recovery",
                "Compare with disk" => "Source changes · − disk   + current tab",
                "Terminal shell" => "Default shell for new terminals · Choose or type a path",
                "Syntax colors" => "Syntax colors · Type to filter tokens",
                k if k.starts_with("Color · ") => k,
                "Font family" => "Editor and terminal font",
                "Font size" => "Editor and terminal size in pixels",
                "Cell corners" => "Cell corner radius in pixels",
                "Input" | "Password" => t.prompt.as_deref().unwrap_or("Input"),
                "Plot actions" => "No figures yet · Run a plotting cell or open the example",
                "Export figure" => "Save original image · path relative to workspace",
                "Interpreter path" => "Select a Python interpreter",
                "New uv environment" => "New folder and optional Python version · e.g. .venv 3.13",
                "New Python venv" => "New folder · uses the selected Python",
                "Install packages" => "Trusted packages · e.g. numpy pandas==3.0.0",
                "Switch Python?" => "Switch Python for this notebook?",
                "Plot style" => "Plot style · applies to the next run",

                "Visualize" => "Record",
                other => other,
            };
            let mut dialog =
                col()
                    .w(px((width - 44.).clamp(220., if d.comparison.is_some() { 810. } else { 530. })))
                    .p_3()
                    .gap_2()
                    .bg(rgb(palette().paper))
                    .border_1()
                    .border_color(rgb(palette().border))
                    .rounded(px(14.))
                    .shadow_lg()
                    .child(
                        row()
                            .when(guard, |r| r.gap_2().child(preflight::emblem("shield", p.cyan)))
                            .child(
                                label(hint.to_owned(), palette().accent)
                                    .when(guard, |r| r.text_size(px(16.)))
                                    .font_weight(FontWeight::SEMIBOLD),
                            )
                            .when(guard, |r| r.child(label(format!("Cell {}", current + 1), p.sub)))
                            .child(div().flex_1())
                            .child(hit("cancel-modal").child(icon("x", p.sub)).on_click(
                                |_, w, cx| {
                                    w.dispatch_keystroke(Keystroke::parse("escape").unwrap(), cx);
                                },
                            )),
                    )
                    .when_some(self.project.active_prompt.as_ref(), |r, path| {
                        r.child(label(display_path(path), p.sub).truncate())
                    })
                    .when_some(d.comparison.as_ref(), |r, data| {
                        let mut preview = col().id("source-comparison")
                            .max_h(px((f32::from(w.viewport_size().height) - titlebar::inset(w) - 390.).clamp(70., 360.)))
                            .overflow_y_scroll().bg(rgb(p.bg)).p_2()
                            .font_family(self.settings.font_family.clone());
                        for line in &data.lines {
                            let color = match line.chars().next() {
                                Some('+') => p.green,
                                Some('-') => p.red,
                                Some('@') => p.accent,
                                _ => p.text,
                            };
                            preview = preview.child(label(line.clone(), color).flex_none());
                        }
                        r.child(preview).child(label(if data.recovered {
                            "Opens a separate copy. Outputs and metadata are hidden here."
                        } else {
                            "Reload replaces the entire file in this tab and disconnects its kernel. Unsaved edits go to Recover."
                        }, p.sub))
                    })
                    .map(|r| if guard {
                        r.child(preflight::setup(d, &t.lens.vars, f32::from(w.viewport_size().height) - titlebar::inset(w), cx))
                    } else if d.kind == "Interpreter path" {
                        r.child(row().gap_2()
                            .child(div().flex_1().min_w_0().child(Input::new(&d.field)))
                            .child(hit("browse-python").flex_none().h(px(32.)).gap_2().bg(rgb(p.raised))
                                .child(icon("folder-open", p.sub)).child("Browse…")
                                .on_click(cx.listener(|s, _, w, cx| s.browse_python(w, cx)))))
                            .child(label("Inspect runs the selected Python to read its packages. Choose a trusted environment.", p.sub).text_size(px(12.)))
                            .child(row().justify_end().child(hit("inspect-python").bg(rgb(p.accent))
                                .text_color(rgb(p.bg)).child("Inspect")
                                .on_click(cx.listener(|s, _, w, cx| s.submit(None, w, cx)))))
                    } else if d.kind == "Switch Python?" {
                        r.child(label("This stops the current kernel and clears its live variables. Saved code and cell outputs stay in the notebook.", p.sub))
                            .child(label(display_path(Path::new(&self.envs.selected)), p.text).truncate())
                    } else {
                        r.child(Input::new(&d.field))
                    })
                    .when(d.kind.starts_with("Color · "), |r| {
                        r.child(label(
                            "Use #RRGGBB. Clear the field to restore the theme color.",
                            p.sub,
                        ))
                    });
            let mut results = col()
                .id("command-results")
                .gap_1()
                .max_h(px((f32::from(w.viewport_size().height)
                    - titlebar::inset(w)
                    - 225.)
                    .clamp(90., 380.)))
                .overflow_y_scroll()
                .track_scroll(&d.scroll);
            for (j, value) in self.choices(cx).into_iter().enumerate() {
                let mut item = hit(format!("pick-{j}"))
                    .flex_none()
                    .h(px(32.))
                    .gap_2()
                    .overflow_hidden()
                    .when(d.index == j, |b| b.bg(rgb(p.selected)));
                if d.kind == "Syntax colors" {
                    let color = theme::token_color(&self.settings, &value);
                    item = item
                        .child(div().size(px(14.)).rounded(px(4.)).bg(rgb(color)))
                        .child(label(value.clone(), color))
                        .child(div().flex_1())
                        .child(
                            label(format!("#{color:06x}"), p.sub)
                                .font_family(self.settings.font_family.clone()),
                        );
                } else if d.kind == "Icon theme" {
                    item = item.child(div().flex_1().truncate().child(value.clone()));
                    for (name, folder) in [
                        ("src", Some(false)),
                        ("train.ipynb", None),
                        ("model.py", None),
                        ("data.csv", None),
                        ("notes.md", None),
                        ("weights.pt", None),
                    ]
                    .into_iter()
                    .take(if width < 430. { 3 } else { 6 })
                    {
                        item = item.child(
                            row()
                                .w(px(18.))
                                .flex_none()
                                .justify_center()
                                .child(symbols::icon(&value, Path::new(name), folder)),
                        );
                    }
                    item = item.child(
                        div()
                            .w(px(15.))
                            .flex_none()
                            .when(self.settings.icon_theme == value, |r| {
                                r.child(icon("check", p.accent))
                            }),
                    );
                } else if d.kind == "Color theme" {
                    let scheme = theme::Palette::named(&value);
                    item = item.child(value.clone()).child(div().flex_1());
                    for color in [
                        scheme.blue,
                        scheme.green,
                        scheme.red,
                        scheme.purple,
                        scheme.gold,
                    ] {
                        item = item.child(div().size(px(13.)).rounded_full().bg(rgb(color)));
                    }
                    if self.settings.theme == value {
                        item = item.child(icon("check", p.accent))
                    }
                } else {
                    let title = match d.kind.as_str() {
                        "Recent" | "Recent folders" | "Git repositories" => {
                            display_path(Path::new(&value))
                        }
                        _ => value.clone(),
                    };
                    item = item
                        .child(div().flex_1().truncate().child(title))
                        .when(d.kind == "Font family", |r| {
                            r.child(label("Aa 123  =>", p.sub).font_family(value.clone()))
                        });
                }
                results =
                    results.child(item.on_click(
                        cx.listener(move |s, _, w, cx| s.submit(Some(value.clone()), w, cx)),
                    ))
            }
            if !guard {
                dialog = dialog.child(results);
            }
            root = root.child(
                titlebar::backdrop(w)
                    .bg(rgba(0x05070c88))
                    .flex()
                    .justify_center()
                    .items_start()
                    .pt(px(62.))
                    .when(
                        titlebar::windows_ui() && !matches!(d.kind.as_str(), "Input" | "Password"),
                        |bg| bg.child(titlebar::dismiss_layer("dialog-dismiss")),
                    )
                    .child(dialog.when(titlebar::windows_ui(), |p| p.occlude())),
            )
        }
        root
    }
}
