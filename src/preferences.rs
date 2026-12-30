//! Changes preview live and save on close. Only Cancel restores the last applied settings.
use super::*;
use ui::*;

// Tab label, icon and extra search terms.
const PAGES: [(&str, &str, &str); 6] = [
    (
        "Appearance",
        "palette",
        "color theme colors accent editor font family size line height spacing notebook cells corner corners radius syntax typography icons file folder",
    ),
    (
        "Editor",
        "square-pen",
        "word wrap notebook auto save autosave delay minimap plots style matplotlib seaborn writing harper grammar spelling proofreading",
    ),
    (
        "Files",
        "folder-open",
        "search workspace explorer hidden directory folders sidebar width",
    ),
    (
        "Terminal",
        "square-terminal",
        "default shell sessions scrollback history height panel",
    ),
    (
        "Lens",
        "waypoints",
        "neural network recording memory events limit snapshot budget operations",
    ),
    ("Keymap", "keyboard", "keyboard shortcuts keybindings"),
];

const ACCENTS: [(&str, u32); 7] = [
    ("Lime", 0xb2ef44),
    ("Mint", 0x75dcb2),
    ("Sky", 0x76c8ff),
    ("Iris", 0x9faaff),
    ("Lilac", 0xcba4ff),
    ("Rose", 0xff93ad),
    ("Apricot", 0xffb46b),
];
const BINDINGS: &[(&str, &str)] = &[
    ("Open folder", "Ctrl K   Ctrl O"),
    ("Open file", "Ctrl O"),
    ("Focus explorer", "Ctrl Shift E"),
    ("Quick open", "Ctrl P"),
    ("Find in current file", "Ctrl F"),
    ("Search in files", "Ctrl Shift F"),
    ("Git source control", "Ctrl Shift G"),
    ("Commit staged files in Git message field", "Ctrl Enter"),
    ("Toggle sidebar", "Ctrl B"),
    ("Rename item", "F2"),
    ("Move to Trash", "Delete"),
    ("Next / previous tab", "Ctrl Tab  /  Ctrl Shift Tab"),
    ("Reopen tab", "Ctrl Shift T"),
    ("Save all", "Ctrl K   S"),
    ("Keyboard shortcuts", "Ctrl K   Ctrl S"),
    ("Terminal", "Ctrl `"),
    ("Settings", "Ctrl ,"),
    ("Format", "Ctrl Shift I"),
    ("Run cell", "Ctrl Enter"),
    ("Markdown preview", "Ctrl Shift V"),
    ("Markdown preview to side", "Ctrl K   V"),
    ("Harper suggestions", "Ctrl ."),
    ("Visualize", "Ctrl Shift V"),
];

fn pages(query: &str) -> Vec<usize> {
    PAGES
        .iter()
        .enumerate()
        .filter_map(|(index, (name, _, terms))| {
            let mut keywords = format!("{} {terms}", name.to_lowercase());
            if index == 0 {
                keywords.push(' ');
                keywords.push_str(&theme::THEMES.join(" ").to_lowercase());
                keywords.push(' ');
                keywords.push_str(&symbols::THEMES.join(" ").to_lowercase());
                for (name, _) in ACCENTS {
                    keywords.push(' ');
                    keywords.push_str(&name.to_lowercase());
                }
            }
            let hit = query.split_whitespace().all(|word| keywords.contains(word))
                || index == 5
                    && BINDINGS
                        .iter()
                        .any(|(name, keys)| binding_match(name, keys, query));
            hit.then_some(index)
        })
        .collect()
}
fn binding_match(name: &str, keys: &'static str, query: &str) -> bool {
    let text = format!("{name} {keys} {}", shortcut_label(keys)).to_lowercase();
    query.split_whitespace().all(|word| text.contains(word))
}
pub struct Preferences {
    sample: Entity<EditorState>,
    pub(super) scroll: ScrollHandle,
    #[cfg(feature = "ui-smoke")]
    pub(super) appearance_rows: ScrollHandle,
    baseline: Settings,
    original_mini: bool,
    pub(super) page: usize,
    filter: Entity<InputState>,
}
fn heading(name: &'static str) -> Div {
    label(name, palette().text)
        .font_weight(FontWeight::SEMIBOLD)
        .text_size(px(14.))
        .flex_none()
}

fn section(name: &'static str) -> Div {
    heading(name).pt_5().pb_2()
}

fn setting(name: &'static str, detail: &'static str, control: impl IntoElement) -> Div {
    let p = palette();
    row()
        .flex_none()
        .min_h(px(if detail.is_empty() { 46. } else { 58. }))
        .py_1()
        .gap_3()
        .when(!detail.is_empty(), |d| {
            d.border_b_1().border_color(rgb(p.border))
        })
        .child(
            col()
                .flex_1()
                .gap_1()
                .child(label(name, p.text))
                .when(!detail.is_empty(), |c| {
                    c.child(
                        label(shortcut_label(detail), p.sub)
                            .text_size(px(12.))
                            .line_height(px(18.)),
                    )
                }),
        )
        .child(control)
}

fn field() -> Div {
    let p = palette();
    row()
        .gap_2()
        .px_3()
        .h(px(32.))
        .rounded(px(8.))
        .bg(rgb(p.raised))
        .border_1()
        .border_color(rgb(p.border))
        .flex_none()
}

fn choose(cmd: &'static str, value: &str, cx: &Context<Axon>) -> Stateful<Div> {
    let p = palette();
    field()
        .id(cmd)
        .cursor_pointer()
        .hover(move |r| r.border_color(rgb(p.sub)))
        .child(label(value.to_owned(), p.text).max_w(px(156.)).truncate())
        .child(icon("chevron-down", p.sub).size(px(13.)))
        .on_click(cx.listener(move |s, _, w, cx| s.action(cmd, w, cx)))
}

fn toggle(key: &'static str, on: bool, cx: &Context<Axon>) -> Stateful<Div> {
    let p = palette();
    row()
        .id(key)
        .flex_none()
        .w(px(38.))
        .h(px(22.))
        .px(px(3.))
        .rounded_full()
        .bg(rgb(if on { p.accent } else { p.selected }))
        .when(on, |d| d.justify_end())
        .cursor_pointer()
        .hover(|r| r.opacity(0.8))
        .child(
            div()
                .rounded_full()
                .size(px(16.))
                .bg(rgb(if on { p.bg } else { p.sub })),
        )
        .on_click(cx.listener(move |s, _, w, cx| s.adjust(key, 1, w, cx)))
}

fn stepper(key: &'static str, value: String, cx: &Context<Axon>) -> Div {
    let p = palette();
    let step = |delta: i32| {
        hit(format!("{key}-{delta}"))
            .size(px(30.))
            .p_0()
            .justify_center()
            .child(icon(if delta < 0 { "minus" } else { "plus" }, p.sub).size(px(13.)))
            .on_click(cx.listener(move |s, _, w, cx| s.adjust(key, delta, w, cx)))
    };
    field()
        .px_0()
        .gap_0()
        .child(step(-1))
        .child(
            label(value, p.text)
                .font_family(theme::FONT)
                .text_size(px(12.))
                .min_w(px(60.))
                .text_center(),
        )
        .child(step(1))
}

impl Axon {
    pub fn show_settings(&mut self, keymap: bool, w: &mut Window, cx: &mut Context<Self>) {
        self.message.clear();
        let sample = cx.new(|cx| EditorState::new(w, cx)
            .language("python").line_number(true).folding(true).soft_wrap(false)
            .default_value("def forward(self, x):\n    h = torch.tanh(self.hidden(x))\n    logits = self.output(h) / 0.8\n    return logits.softmax(dim=-1)"));
        let field = cx.new(|cx| InputState::new(w, cx).placeholder("Search settings…"));
        cx.subscribe(&field, |s, field, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change)
                && let Some(prefs) = &mut s.prefs
            {
                let q = field.read(cx).value().to_lowercase();
                let matches = pages(&q);
                if let Some(&first) = matches.first()
                    && !matches.contains(&prefs.page)
                {
                    prefs.page = first;
                }
                prefs.scroll.set_offset(point(px(0.), px(0.)));
                cx.notify()
            }
        })
        .detach();
        self.prefs = Some(Preferences {
            sample,
            scroll: ScrollHandle::new(),
            #[cfg(feature = "ui-smoke")]
            appearance_rows: ScrollHandle::new(),
            baseline: self.settings.clone(),
            original_mini: self.mini,
            page: if keymap { 5 } else { 0 },
            filter: field,
        });
        self.current().editing = false;
        self.focus.focus(w, cx);
        cx.notify();
    }
    pub fn apply_interface(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        theme::apply(&self.settings, cx);
        for t in &mut self.tabs {
            t.list.remeasure();
            t.mini_cache.borrow_mut().clear();
        }
        w.refresh();
        cx.notify()
    }
    pub fn save_settings(&mut self) -> bool {
        let saved = toml::to_string_pretty(&self.settings)
            .map_err(anyhow::Error::from)
            .and_then(|s| atomic(&home().join("settings.toml"), s.as_bytes(), None));
        match saved {
            Ok(()) => {
                self.message = "Settings saved".into();
                true
            }
            Err(e) => {
                self.message = format!("Could not save settings • {e}");
                false
            }
        }
    }
    pub fn finish_settings(&mut self, cmd: &str, w: &mut Window, cx: &mut Context<Self>) {
        let Some(mut prefs) = self.prefs.take() else {
            return;
        };
        if cmd == "Cancel" {
            self.settings = prefs.baseline;
            self.mini = prefs.original_mini;
            self.message.clear();
        } else if self.settings != prefs.baseline && !self.save_settings() {
            self.prefs = Some(prefs);
            cx.notify();
            return;
        } else if cmd == "Apply" {
            prefs.baseline = self.settings.clone();
            prefs.original_mini = self.mini;
            self.prefs = Some(prefs);
        }
        self.apply_interface(w, cx);
        self.update_wrap(w, cx);
        self.refresh_project(false, cx);
        self.focus.focus(w, cx);
    }
    fn update_wrap(&self, w: &mut Window, cx: &mut Context<Self>) {
        for tab in &self.tabs {
            for cell in &tab.book.cells {
                if let Some(editor) = tab.editors.get(&cell.key) {
                    let wrap = self.settings.wrap || (!tab.is_text() && cell.kind() != "code");
                    editor.update(cx, |e, cx| e.set_soft_wrap(wrap, w, cx));
                }
            }
        }
    }
    pub fn adjust(&mut self, key: &str, delta: i32, w: &mut Window, cx: &mut Context<Self>) {
        self.message.clear();
        let d = delta as f32;
        let cfg = &mut self.settings;
        match key {
            "Font size" => cfg.font_size = (cfg.font_size + d).clamp(9., 32.),
            "Line height" => {
                cfg.line_height = ((cfg.line_height * 10.).round() + d).clamp(10., 30.) / 10.
            }
            "Corners" => cfg.cell_radius = (cfg.cell_radius + 2. * d).clamp(0., 24.),
            "Explorer width" => cfg.left = (cfg.left + d * 12.).clamp(170., 460.),
            "Autosave" => cfg.autosave_ms = if cfg.autosave_ms == 0 { 1800 } else { 0 },
            "Delay" => {
                cfg.autosave_ms = cfg
                    .autosave_ms
                    .saturating_add_signed(delta as i64 * 200)
                    .clamp(200, 60000)
            }
            "Minimap" => {
                self.mini = !self.mini;
                cfg.show_minimap = self.mini
            }
            "Wrap" => {
                cfg.wrap = !cfg.wrap;
                self.update_wrap(w, cx)
            }
            "Harper" => cfg.harper = !cfg.harper,
            "Hidden" => {
                cfg.hidden = !cfg.hidden;
                self.refresh_project(false, cx)
            }
            "Scrollback" => {
                cfg.scrollback = cfg
                    .scrollback
                    .saturating_add_signed(delta as isize * 1000)
                    .clamp(0, 100_000)
            }
            "Height" => cfg.terminal_height = (cfg.terminal_height + d * 20.).clamp(115., 1200.),
            "Events" => {
                cfg.trace_ops = cfg
                    .trace_ops
                    .saturating_add_signed(delta as isize * 64)
                    .clamp(64, 4096)
            }
            "Memory" => {
                cfg.trace_mb = cfg
                    .trace_mb
                    .saturating_add_signed(delta as isize * 32)
                    .clamp(32, 2048)
            }
            "Reset page" => {
                let defaults = Settings::default();
                match self.prefs.as_ref().map(|p| p.page) {
                    Some(0) => {
                        cfg.theme = defaults.theme;
                        cfg.icon_theme = defaults.icon_theme;
                        cfg.font_family = defaults.font_family;
                        cfg.font_size = defaults.font_size;
                        cfg.line_height = defaults.line_height;
                        cfg.cell_radius = defaults.cell_radius;
                        cfg.syntax.clear();
                        cfg.primary = defaults.primary;
                    }
                    Some(1) => {
                        cfg.plot_style = defaults.plot_style;
                        cfg.wrap = defaults.wrap;
                        cfg.harper = defaults.harper;
                        cfg.autosave_ms = defaults.autosave_ms;
                        self.mini = true;
                        cfg.show_minimap = true;
                        self.update_wrap(w, cx)
                    }
                    Some(2) => {
                        cfg.left = defaults.left;
                        cfg.hidden = false;
                        self.refresh_project(false, cx)
                    }
                    Some(3) => {
                        cfg.shell.clear();
                        cfg.terminal_height = defaults.terminal_height;
                        cfg.scrollback = defaults.scrollback;
                    }
                    Some(4) => {
                        cfg.trace_mb = defaults.trace_mb;
                        cfg.trace_ops = defaults.trace_ops;
                    }
                    _ => {}
                }
            }
            _ => {}
        }
        self.apply_interface(w, cx)
    }
    pub fn settings_key(&mut self, e: &KeyDownEvent, w: &mut Window, cx: &mut Context<Self>) {
        let key = e.keystroke.key.as_str();
        let m = e.keystroke.modifiers;
        let shortcut = m.control || m.secondary(cx);
        let prefs = self.prefs.as_mut().unwrap();
        let query = prefs.filter.read(cx).value().to_lowercase();
        let matches = pages(&query);
        match key {
            "escape" if !query.is_empty() => {
                prefs.filter.update(cx, |f, cx| f.set_value("", w, cx))
            }
            "escape" => self.finish_settings("OK", w, cx),
            "enter" if prefs.filter.focus_handle(cx).is_focused(w) => self.focus.focus(w, cx),
            "enter" if !matches.is_empty() => self.finish_settings("OK", w, cx),
            "s" if shortcut => self.finish_settings("Apply", w, cx),
            "f" if shortcut => prefs.filter.update(cx, |f, cx| f.focus(w, cx)),
            "e" if shortcut && m.shift => self.focus.focus(w, cx),
            "down" | "up" if !matches.is_empty() => {
                let i = matches.iter().position(|i| *i == prefs.page).unwrap_or(0);
                let n = matches.len();
                prefs.page = matches[(i + if key == "up" { n - 1 } else { 1 }) % n];
                prefs.scroll.set_offset(point(px(0.), px(0.)));
            }
            _ => return,
        }
        cx.stop_propagation();
        w.prevent_default();
        cx.notify();
    }

    fn theme_gallery(&self, narrow: bool, cx: &Context<Self>) -> Div {
        let p = palette();
        row()
            .gap_3()
            .flex_none()
            .when(narrow, |d| d.flex_wrap().gap_2())
            .children(theme::THEMES.into_iter().map(|name| {
                let colors = theme::Palette::named(name);
                let selected = name == self.settings.theme;
                let line = |indent, segments: &[(f32, u32)]| {
                    row()
                        .pl(px(indent))
                        .gap_1()
                        .children(segments.iter().map(|&(width, color)| {
                            div()
                                .rounded_full()
                                .h(px(4.))
                                .w(relative(width))
                                .bg(rgb(color))
                        }))
                };
                let swatch = col()
                    .rounded_t(px(9.))
                    .bg(rgb(colors.paper))
                    .h(px(74.))
                    .justify_center()
                    .gap(px(6.))
                    .px_3()
                    .child(line(
                        0.,
                        &[
                            (0.18, colors.purple),
                            (0.28, colors.blue),
                            (0.14, colors.text),
                        ],
                    ))
                    .child(line(
                        10.,
                        &[(0.2, colors.text), (0.24, colors.cyan), (0.32, colors.gold)],
                    ))
                    .child(line(10., &[(0.4, colors.blue), (0.2, colors.number)]))
                    .child(line(10., &[(0.2, colors.purple), (0.36, colors.green)]))
                    .child(line(0., &[(0.26, colors.comment)]));
                col()
                    .id(name)
                    .flex_1()
                    .when(narrow, |d| d.flex_none().w(px(116.)))
                    .rounded(px(10.))
                    .overflow_hidden()
                    .border_1()
                    .border_color(rgb(if selected { p.accent } else { p.border }))
                    .bg(rgb(colors.bg))
                    .cursor_pointer()
                    .hover(move |d| d.border_color(rgb(p.text)))
                    .when(!narrow, |d| d.child(swatch))
                    .child(
                        row()
                            .px_2()
                            .h(px(34.))
                            .text_size(px(12.))
                            .child(label(name, colors.text).truncate().flex_1())
                            .when(selected, |d| {
                                d.child(
                                    row()
                                        .justify_center()
                                        .rounded_full()
                                        .bg(rgb(p.accent))
                                        .size(px(16.))
                                        .child(icon("check", p.bg).size(px(12.))),
                                )
                            }),
                    )
                    .on_click(cx.listener(move |s, _, w, cx| {
                        s.message.clear();
                        s.appearance("Color theme", name.to_owned(), w, cx)
                    }))
            }))
    }

    fn accents(&self, cx: &Context<Self>) -> Div {
        let p = palette();
        let current = self.settings.primary;
        let swatch = |name: &'static str, value: u32, color: u32| {
            row()
                .id(name)
                .size(px(28.))
                .rounded_full()
                .justify_center()
                .border_1()
                .border_color(if current == value {
                    rgb(p.accent)
                } else {
                    rgba(0)
                })
                .cursor_pointer()
                .hover(move |d| d.border_color(rgb(p.text)))
                .child(
                    row()
                        .justify_center()
                        .size(px(20.))
                        .rounded_full()
                        .bg(rgb(color))
                        .when(current == value, |d| {
                            d.child(icon("check", p.bg).size(px(14.)))
                        }),
                )
                .tooltip(move |w, cx| component::tooltip::Tooltip::new(name).build(w, cx))
                .on_click(cx.listener(move |s, _, w, cx| {
                    s.message.clear();
                    s.settings.primary = value;
                    s.apply_interface(w, cx);
                }))
        };
        row()
            .flex_none()
            .py_4()
            .flex_wrap()
            .gap_2()
            .child(heading("Accent color").mr_2())
            .child(
                row()
                    .gap_1()
                    .child(swatch(
                        "Follow theme",
                        THEME_ACCENT,
                        theme::Palette::named(&self.settings.theme).accent,
                    ))
                    .child(div().w(px(1.)).h(px(16.)).mx_1().bg(rgb(p.border)))
                    .children(
                        ACCENTS
                            .into_iter()
                            .map(|(name, color)| swatch(name, color, color)),
                    ),
            )
            .child(
                label(
                    if current == THEME_ACCENT {
                        "Theme default".to_string()
                    } else {
                        format!("#{:06X}", current & 0xffffff)
                    },
                    p.sub,
                )
                .text_size(px(12.)),
            )
    }

    pub fn edit_token_color(&mut self, token: &str, w: &mut Window, cx: &mut Context<Self>) {
        self.prompt(
            &format!("Color · {token}"),
            vec![],
            &format!("#{:06x}", theme::token_color(&self.settings, token)),
            w,
            cx,
        );
    }

    fn appearance_controls(&self, prefs: &Preferences, stacked: bool, cx: &Context<Self>) -> Div {
        let p = palette();
        let cfg = &self.settings;
        let controls = col()
            .when(!stacked, |d| d.flex_1())
            .child(heading("Text & cells").mb_2())
            .child(setting(
                "Font family",
                "",
                choose("Font family", &cfg.font_family, cx),
            ))
            .child(setting(
                "Font size",
                "",
                stepper("Font size", format!("{} px", cfg.font_size), cx),
            ))
            .child(setting(
                "Line height",
                "",
                stepper("Line height", format!("{:.1}×", cfg.line_height), cx),
            ))
            .child(setting(
                "Corner radius",
                "",
                stepper("Corners", format!("{} px", cfg.cell_radius), cx),
            ))
            .child(setting(
                "File icons",
                "",
                choose("Icon theme", &cfg.icon_theme, cx),
            ));
        #[cfg(feature = "ui-smoke")]
        let controls = controls
            .id("appearance-rows")
            .track_scroll(&prefs.appearance_rows);
        let cell = col()
            .relative()
            .flex_none()
            .rounded(px(cfg.cell_radius))
            .overflow_hidden()
            .bg(rgb(p.paper))
            .border_1()
            .border_color(rgb(p.border))
            .pb_2()
            .child(
                row()
                    .h(px(30.))
                    .px_3()
                    .gap_2()
                    .child(icon("play", p.green).size(px(13.)))
                    .child(
                        label("[1]", p.sub)
                            .font_family(cfg.font_family.clone())
                            .text_size(px(11.)),
                    ),
            )
            .child(
                Editor::new(&prefs.sample)
                    .appearance(false)
                    .bordered(false)
                    .font_family(cfg.font_family.clone())
                    .text_size(px(cfg.font_size))
                    .line_height(relative(cfg.line_height))
                    .h(px(cfg.font_size * cfg.line_height * 4. + 16.)),
            )
            .child(div().absolute().inset_0().occlude());
        let preview =
            col()
                .when(!stacked, |d| d.flex_1().flex_grow(1.2))
                .child(
                    row()
                        .mb_3()
                        .gap_2()
                        .child(heading("Live preview").flex_1())
                        .child(symbols::icon(
                            &cfg.icon_theme,
                            Path::new("model.ipynb"),
                            None,
                        ))
                        .child(label("model.ipynb", p.sub).text_size(px(12.))),
                )
                .child(col().p_3().rounded(px(12.)).bg(rgb(p.bg)).child(cell))
                .child(
                    row()
                        .mt_2()
                        .gap_2()
                        .child("Syntax colors")
                        .child(row().gap_0().children(
                            ["keyword", "function", "string", "number"].map(|token| {
                                hit(token)
                                    .p_1()
                                    .child(
                                        div()
                                            .size(px(11.))
                                            .rounded_full()
                                            .bg(rgb(theme::token_color(cfg, token))),
                                    )
                                    .tooltip(move |w, cx| {
                                        component::tooltip::Tooltip::new(format!(
                                            "Edit {token} color"
                                        ))
                                        .build(w, cx)
                                    })
                                    .on_click(cx.listener(move |s, _, w, cx| {
                                        s.edit_token_color(token, w, cx)
                                    }))
                            }),
                        ))
                        .child(div().flex_1())
                        .child(choose(
                            "Syntax colors",
                            if cfg.syntax.is_empty() {
                                "Default"
                            } else {
                                "Custom"
                            },
                            cx,
                        )),
                );
        row()
            .flex_none()
            .items_start()
            .gap_6()
            .pt_5()
            .border_t_1()
            .border_color(rgb(p.border))
            .when(stacked, |d| d.flex_col().items_stretch())
            .child(controls)
            .child(preview)
    }

    pub fn preferences(&self, w: &Window, cx: &Context<Self>) -> AnyElement {
        let p = palette();
        let prefs = self.prefs.as_ref().unwrap();
        let cfg = &self.settings;
        let changed = cfg != &prefs.baseline || prefs.original_mini != self.mini;
        let query = prefs.filter.read(cx).value().to_lowercase();
        let matches = pages(&query);
        let dims = w.viewport_size();
        let width = (f32::from(dims.width) - 32.).clamp(300., 860.);
        let narrow = width < 650.;
        let pad = px(if narrow { 14. } else { 26. });
        let header = row()
            .flex_none()
            .px(pad)
            .h(px(70.))
            .gap_3()
            .child(
                label("Settings", p.text)
                    .text_size(px(21.))
                    .font_weight(FontWeight::SEMIBOLD),
            )
            .child(div().flex_1())
            .child(
                row()
                    .h(px(34.))
                    .w(px(248.))
                    .min_w_0()
                    .rounded(px(9.))
                    .bg(rgb(p.bg))
                    .border_1()
                    .border_color(rgb(if prefs.filter.focus_handle(cx).is_focused(w) {
                        p.accent
                    } else {
                        p.border
                    }))
                    .child(
                        Input::new(&prefs.filter)
                            .appearance(false)
                            .bordered(false)
                            .prefix(icon("search", p.sub).size(px(15.)))
                            .cleanable(true),
                    )
                    .when(query.is_empty() && !narrow, |d| {
                        d.child(
                            label(shortcut_label("Ctrl F"), p.sub)
                                .text_size(px(11.))
                                .whitespace_nowrap()
                                .mr_3(),
                        )
                    }),
            )
            .child(
                hit("pref-close")
                    .p_2()
                    .flex_none()
                    .child(icon("x", p.sub).size(px(16.)))
                    .tooltip(|w, cx| {
                        component::tooltip::Tooltip::new("Save and close").build(w, cx)
                    })
                    .on_click(cx.listener(|s, _, w, cx| s.finish_settings("OK", w, cx))),
            );
        let tabs = row()
            .flex_none()
            .px(pad)
            .gap_2()
            .border_b_1()
            .border_color(rgb(p.border))
            .children(matches.iter().map(|&i| {
                let (title, symbol, _) = PAGES[i];
                let active = i == prefs.page;
                let color = if active { p.accent } else { p.sub };
                row()
                    .id(("category", i))
                    .h(px(42.))
                    .gap_2()
                    .justify_center()
                    .when(matches.len() == PAGES.len(), |d| d.flex_1())
                    .when(matches.len() < PAGES.len(), |d| d.px_2())
                    .cursor_pointer()
                    .text_color(rgb(color))
                    .border_b_2()
                    .border_color(if active { rgb(p.accent) } else { rgba(0) })
                    .hover(move |d| d.bg(rgb(p.raised)).text_color(rgb(p.text)))
                    .child(icon(symbol, color).size(px(16.)))
                    .when(!narrow || matches.len() == 1, |d| d.child(title))
                    .tooltip(move |w, cx| component::tooltip::Tooltip::new(title).build(w, cx))
                    .on_click(cx.listener(move |s, _, w, cx| {
                        let prefs = s.prefs.as_mut().unwrap();
                        prefs.page = i;
                        prefs.scroll.set_offset(point(px(0.), px(0.)));
                        s.focus.focus(w, cx);
                        s.message.clear();
                        cx.notify();
                    }))
            }));
        let mut content = col()
            .id(("preference-page", prefs.page))
            .overflow_y_scroll()
            .track_scroll(&prefs.scroll)
            .flex_1()
            .min_h_0()
            .px(pad)
            .pb_5();
        if matches.is_empty() {
            content = content.child(
                col()
                    .items_center()
                    .justify_center()
                    .flex_1()
                    .gap_2()
                    .child(icon("search", p.sub).size(px(24.)))
                    .child(heading("No matching settings"))
                    .child(label("Try another search or press Esc to clear.", p.sub)),
            );
        } else {
            match prefs.page {
                0 => {
                    content = content
                        .child(section("Color theme"))
                        .child(self.theme_gallery(narrow, cx))
                        .child(self.accents(cx))
                        .child(self.appearance_controls(prefs, width < 754., cx));
                }
                1 => {
                    content = content
                        .child(section("Editing"))
                        .child(setting(
                            "Word wrap",
                            "Wrap long lines in files and code cells.",
                            toggle("Wrap", cfg.wrap, cx),
                        ))
                        .child(setting(
                            "Auto save",
                            "Save named files automatically after you stop typing.",
                            toggle("Autosave", cfg.autosave_ms != 0, cx),
                        ))
                        .when(cfg.autosave_ms != 0, |r| {
                            r.child(
                                setting(
                                    "Save delay",
                                    "Time since the last edit.",
                                    stepper("Delay", format!("{} ms", cfg.autosave_ms), cx),
                                ),
                            )
                        })
                        .child(section("Notebooks"))
                        .child(setting(
                            "Minimap",
                            "Show an overview of the notebook beside the cells.",
                            toggle("Minimap", self.mini, cx),
                        ))
                        .child(setting(
                            "Plot style",
                            "Style Matplotlib and Seaborn figures on the next run.",
                            choose("Plot style", &cfg.plot_style, cx),
                        ))
                        .child(section("Writing"))
                        .child(setting(
                            "Harper",
                            "Check English spelling and grammar locally. Press Ctrl+. for suggestions.",
                            toggle("Harper", cfg.harper, cx),
                        ));
                }
                2 => {
                    content = content
                        .child(section("Explorer"))
                        .child(setting(
                            "Show hidden files",
                            "Include dotfiles in the explorer and workspace search.",
                            toggle("Hidden", cfg.hidden, cx),
                        ))
                        .child(setting(
                            "Explorer width",
                            "Width of the project sidebar.",
                            stepper("Explorer width", format!("{} px", cfg.left as u32), cx),
                        ))
                        .child(section("Open folders"))
                        .when(self.project.roots.is_empty(), |r| {
                            r.child(label("No folders open", p.sub).pt_3())
                        })
                        .children(self.project.roots.iter().map(|root| {
                            let title = ui::display_path(root);
                            label(title, p.text).pt_3().truncate()
                        }));
                }
                3 => {
                    let shell = if cfg.shell.is_empty() {
                        "Login shell"
                    } else {
                        &cfg.shell
                    };
                    content = content
                        .child(section("Sessions"))
                        .child(setting(
                            "Default shell",
                            "Start new terminal sessions with this shell.",
                            choose("Terminal shell", shell, cx),
                        ))
                        .child(setting(
                            "Scrollback",
                            "Lines of terminal history per new session.",
                            stepper("Scrollback", cfg.scrollback.to_string(), cx),
                        ))
                        .child(section("Layout"))
                        .child(setting(
                            "Panel height",
                            "Height of the docked terminal.",
                            stepper("Height", format!("{} px", cfg.terminal_height as u32), cx),
                        ));
                }
                4 => {
                    content = content
                        .child(section("Recording"))
                        .child(setting(
                            "Operations",
                            "Limit the number of operations in each recording.",
                            stepper("Events", cfg.trace_ops.to_string(), cx),
                        ))
                        .child(setting(
                            "Snapshot budget",
                            "Limit memory reserved for snapshots per recording.",
                            stepper("Memory", format!("{} MiB", cfg.trace_mb), cx),
                        ));
                }
                _ => {
                    content = content.child(section("Default shortcuts"));
                    let filter = BINDINGS
                        .iter()
                        .any(|(name, keys)| binding_match(name, keys, &query));
                    for &(name, keys) in BINDINGS {
                        if filter && !binding_match(name, keys, &query) {
                            continue;
                        }
                        content = content.child(
                            row()
                                .flex_none()
                                .h(px(38.))
                                .border_b_1()
                                .border_color(rgb(p.border))
                                .child(name)
                                .child(div().flex_1())
                                .child(
                                    label(shortcut_label(keys), p.text)
                                        .font_family(theme::FONT)
                                        .text_size(px(12.))
                                        .bg(rgb(p.raised))
                                        .rounded(px(5.))
                                        .px_2()
                                        .py_1(),
                                ),
                        );
                    }
                }
            }
        }
        let action = |cmd: &'static str| {
            let enabled = cmd != "Apply" || changed;
            field()
                .id(format!("pref-{cmd}"))
                .justify_center()
                .w(px(if narrow { 60. } else { 76. }))
                .px_0()
                .when(!enabled, |b| b.opacity(0.45))
                .when(cmd == "Cancel", |b| b.bg(rgba(0)).border_color(rgba(0)))
                .when(cmd == "OK", |b| {
                    b.bg(rgb(p.accent))
                        .border_color(rgb(p.accent))
                        .text_color(rgb(p.bg))
                        .font_weight(FontWeight::SEMIBOLD)
                })
                .when(enabled, |b| {
                    b.cursor_pointer()
                        .hover(move |r| r.border_color(rgb(p.sub)))
                        .on_click(cx.listener(move |s, _, w, cx| s.finish_settings(cmd, w, cx)))
                })
                .child(if cmd == "OK" { "Done" } else { cmd })
        };
        let status = if !self.message.is_empty() {
            self.message.clone()
        } else if changed {
            "Changes save on close".to_owned()
        } else {
            String::new()
        };
        let footer = row()
            .border_t_1()
            .border_color(rgb(p.border))
            .px(pad)
            .h(px(64.))
            .flex_none()
            .gap_2()
            .text_color(rgb(p.sub))
            .when(prefs.page != 5 && !matches.is_empty(), |r| {
                r.child(
                    hit("pref-default")
                        .p_1()
                        .gap_2()
                        .child(icon("rotate-ccw", p.sub))
                        .when(!narrow, |d| d.child("Reset tab"))
                        .tooltip(|w, cx| {
                            component::tooltip::Tooltip::new("Restore defaults for this tab")
                                .build(w, cx)
                        })
                        .on_click(cx.listener(|s, _, w, cx| s.adjust("Reset page", 1, w, cx))),
                )
            })
            .child(
                hit("edit-settings-file")
                    .p_1()
                    .gap_2()
                    .child(icon("file-code", p.sub))
                    .when(!narrow, |d| d.child("settings.toml"))
                    .tooltip(|w, cx| {
                        component::tooltip::Tooltip::new("Save and edit settings.toml").build(w, cx)
                    })
                    .on_click(cx.listener(|s, _, w, cx| {
                        s.finish_settings("OK", w, cx);
                        if s.prefs.is_none() {
                            s.open(home().join("settings.toml"), cx);
                        }
                    })),
            )
            .child(
                label(
                    if narrow {
                        String::new()
                    } else {
                        status.clone()
                    },
                    p.sub,
                )
                .text_size(px(12.))
                .text_center()
                .flex_1()
                .min_w_0()
                .truncate(),
            )
            .child(action("Cancel"))
            .child(action("Apply"))
            .child(action("OK"));
        let modal = col()
            .rounded(px(18.))
            .overflow_hidden()
            .border_1()
            .border_color(rgb(p.border))
            .shadow_lg()
            .bg(rgb(p.side))
            .text_size(px(13.))
            .text_color(rgb(p.text))
            .w(px(width))
            .h(px(
                (f32::from(dims.height) - titlebar::inset(w) - 40.).clamp(260., 700.)
            ))
            .child(header)
            .when(!matches.is_empty(), |d| d.child(tabs))
            .child(col().relative().flex_1().min_h_0().child(content).child(
                component::scroll::Scrollbar::vertical(&prefs.scroll).viewport_from_layout(),
            ))
            .when(narrow && !status.is_empty(), |d| {
                d.child(
                    label(status, p.sub)
                        .text_size(px(12.))
                        .px(pad)
                        .py_1()
                        .truncate()
                        .flex_none(),
                )
            })
            .child(footer);
        titlebar::backdrop(w)
            .bg(rgba(0x00000088))
            .flex()
            .items_center()
            .justify_center()
            .when(titlebar::windows_ui(), |bg| {
                bg.child(
                    div()
                        .id("settings-dismiss")
                        .absolute()
                        .inset_0()
                        .on_click(cx.listener(|s, _, w, cx| {
                            cx.stop_propagation();
                            s.finish_settings("OK", w, cx);
                        })),
                )
            })
            .child(modal.when(titlebar::windows_ui(), |p| p.occlude()))
            .into_any_element()
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn search_matches_commands_and_settings() {
        assert_eq!(super::pages("font family"), [0]);
        assert_eq!(super::pages("ayu dark"), [0]);
        assert_eq!(super::pages("symbols"), [0]);
        assert_eq!(super::pages("line height"), [0]);
        assert_eq!(super::pages("accent lilac"), [0]);
        assert_eq!(super::pages("open folder"), [5]);
        #[cfg(target_os = "macos")]
        assert_eq!(super::pages("cmd enter"), [5]);
        assert!(super::pages("xyz123").is_empty());
        assert_eq!(super::pages(""), [0, 1, 2, 3, 4, 5]);
    }
}
