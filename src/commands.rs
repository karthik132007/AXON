use super::*;
pub const COMMANDS: &[&str] = &[
    "New",
    #[cfg(windows)]
    "Get started",
    "Open",
    "Open folder",
    "Add folder to workspace",
    "Remove folder from workspace",
    "Recent folders",
    "Open path",
    "Folder path",
    "New notebook",
    "New file",
    "New folder",
    "Rename",
    "Move to Trash",
    "Copy path",
    "Copy relative path",
    "Show in file manager",
    "Open in terminal",
    "Quick open",
    "Search in files",
    "Focus explorer",
    "Reveal active file",
    "Collapse folders",
    "Refresh explorer",
    "Next tab",
    "Previous tab",
    "Reopen closed tab",
    "Close all tabs",
    "Save all",
    "Recent",
    #[cfg(not(axon_store))]
    "Check for updates",
    "Save",
    "Save As",
    "Recover",
    "Compare with disk",
    "Reload from disk",
    "Export Python",
    "Export stripped copy",
    "Close tab",
    "Python environment",
    "Plot style",
    "Live training",
    "Plots",
    "Open plotting example",
    "Open ML example",
    "Run",
    "Run selected",
    "Run all",
    "Run above",
    "Run below",
    "Restart and run all",
    "Interrupt",
    "Restart",
    "Inspect",
    "Inspect run",
    "Compare tensors",
    "ML inspector",
    "Evaluate classification",
    "Evaluate probabilities",
    "Evaluate regression",
    "Check gradients",
    "Track metrics",
    "Training intent",
    "Objective direction",
    "Prediction shape",
    "Optimizer scope",
    "Training curves",
    "Audit dataset",
    "Register dataset",
    "Guard training cell",
    "Remove pre-flight",
    "Run history",
    "Toggle run history",
    "Start new run",
    "Save experiment",
    "Load baseline",
    "Evaluate expression",
    "Visualize",
    "Variables",
    "Search variables",
    "Sort variables",
    "Lens",
    "Files",
    "Outline",
    "Source Control",
    "Git refresh",
    "Git repositories",
    "Zen",
    "Sidebar",
    "Minimap",
    "Settings",
    "Keyboard shortcuts",
    "Terminal",
    "New terminal",
    "Split terminal",
    "Maximize terminal",
    "Kill terminal",
    "Find in terminal",
    "Clear terminal",
    "Select all terminal text",
    "Copy terminal",
    "Paste terminal",
    "Icon theme",
    "Color theme",
    "Syntax colors",
    "Font family",
    "Font size",
    "Cell corners",
    "Terminal shell",
    "Find",
    "Replace",
    "Harper suggestions",
    "Markdown source",
    "Markdown preview",
    "Markdown preview to side",
    "Add Markdown",
    "Insert above",
    "Insert below",
    "Duplicate",
    "Delete",
    "Move up",
    "Move down",
    "Copy cells",
    "Paste cells",
    "Split",
    "Merge",
    "Markdown",
    "Code",
    "Raw",
    "Fold input",
    "Fold output",
    "Fold section",
    "Clear outputs",
    "Clear all outputs",
    "Undo",
    "Redo",
    "Format",
    "Diagnostics",
    "Complete",
    "Show type",
    "Parameter hints",
    "Documentation",
    "Definition",
    "Toggle comment",
    "Run dependents",
    "Search graph",
    "Export visualization",
    "Export PNG",
    "Export graph",
    "Statistics",
];

impl Axon {
    pub fn prompt(
        &mut self,
        kind: &str,
        options: Vec<String>,
        value: &str,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let field = cx.new(|cx| {
            InputState::new(w, cx)
                .placeholder(match kind {
                    "Settings" => "Search settings",
                    "Quick open" => "Type a file name or path",
                    "Find" => "Find text in this file",
                    "ML inspector" => "Select a NumPy array or scikit-learn estimator",
                    "Evaluate classification" | "Evaluate regression" => "y_test y_pred [X_test]",
                    "Evaluate probabilities" => "y_test positive_probabilities [X_test]",
                    "Audit dataset" => "X y [ids]   or   X y ids X_val y_val val_ids",
                    "Register dataset" => "Original features labels ids",
                    "Guard training cell" => "model loss_fn X y [ids]",
                    "Save experiment" => "Name the current experiment",
                    name if training::FIELDS.iter().any(|f| f.0 == name) => {
                        training::FIELDS.iter().find(|f| f.0 == name).unwrap().2
                    }
                    "Compare tensors" => "actual, reference [, rtol, atol]",
                    "Inspect" => "Variable, gradient or comparison call",
                    "Search in files" => "Search text across the workspace",
                    "Git create branch" => "New branch name",
                    "Git find commit" => "Search loaded commits by subject, author or hash",
                    "New file" => "train.py",
                    "New folder" => "Folder name",
                    "Interpreter path" if cfg!(windows) => r"C:\project\.venv\Scripts\python.exe",
                    "Interpreter path" => "/path/to/.venv/bin/python",
                    "Commands" => "Type a command",
                    "Font family" => "Search installed fonts",
                    "Terminal shell" => "Search shells or enter a path",
                    "Find in terminal" => "Search scrollback",
                    "Syntax colors" => "Filter by token name",
                    _ if !options.is_empty() => "Filter options",
                    _ => "",
                })
                .masked(kind == "Password")
                .default_value(value.to_owned())
        });
        cx.subscribe(&field, |s, field, event: &InputEvent, cx| {
            if matches!(event, InputEvent::Change)
                && let Some(d) = s.dialog.as_mut()
                && d.field == field
            {
                d.scroll.set_offset(point(px(0.), px(0.)));
                d.index = 0;
                if d.search.is_some() {
                    s.refresh_search(cx);
                }
                cx.notify()
            }
        })
        .detach();
        field.update(cx, |e, cx| {
            e.focus(w, cx);
            if !value.is_empty() {
                e.select_all(w, cx)
            }
        });
        self.dialog = Some(Prompt {
            preflight: (kind == "Guard training cell").then(|| ui::preflight::Picker::new(value)),
            search: None,
            comparison: None,
            kind: kind.into(),
            field,
            index: 0,
            options,
            scroll: ScrollHandle::new(),
        });
        cx.notify()
    }
    pub fn choices(&self, cx: &App) -> Vec<String> {
        let Some(d) = &self.dialog else { return vec![] };
        let s = d.field.read(cx).value().to_lowercase();
        d.options
            .iter()
            .filter(|x| x.to_lowercase().contains(&s))
            .take(
                if matches!(
                    d.kind.as_str(),
                    "Font family"
                        | "Harper suggestions"
                        | "Syntax colors"
                        | "Commands"
                        | "Git switch branch"
                        | "Git filter commits"
                        | "Git find commit"
                        | "Recover"
                        | "Terminal shell"
                ) {
                    128
                } else {
                    10
                },
            )
            .cloned()
            .collect()
    }
    pub fn submit(&mut self, pick: Option<String>, w: &mut Window, cx: &mut Context<Self>) {
        if let Some(d) = &self.dialog
            && d.kind == "Interpreter path"
            && pick.is_none()
            && d.field.read(cx).value().trim().is_empty()
        {
            self.browse_python(w, cx);
            return;
        }
        if let Some(d) = &self.dialog
            && d.search.is_some()
        {
            self.open_search_result(d.index, w, cx);
            return;
        }
        let pick = if let Some(d) = &self.dialog
            && let Some(picker) = &d.preflight
        {
            let Some(names) = picker.value(&d.field.read(cx).value()) else {
                return;
            };
            Some(names)
        } else {
            pick
        };
        let opts = self.choices(cx);
        let Some(d) = self.dialog.take() else { return };
        self.focus.focus(w, cx);
        let raw = d.field.read(cx).value().to_string();
        let value = pick
            .or_else(|| {
                if matches!(
                    d.kind.as_str(),
                    "Open" | "Python environment" | "Terminal shell"
                ) && Path::new(&raw).is_absolute()
                    && Path::new(&raw).exists()
                {
                    None
                } else {
                    opts.get(d.index).cloned()
                }
            })
            .unwrap_or(raw);
        let kind = d.kind.as_str();
        if kind != "Harper suggestions" && !(kind == "Commands" && value == "Harper suggestions") {
            self.current().editing = false;
        }
        match kind {
            #[cfg(windows)]
            "Get started" if d.options.contains(&value) => {
                let (intro, code) = match value.as_str() {
                    "Python basics" => (
                        "Change the name and run the next cell.",
                        "name = 'Ada'\nprint(f'Hello, {name}!')",
                    ),
                    "Explore data" => (
                        "Add a score to the list. How does the mean change?",
                        "scores = [72, 84, 90]\nprint('Mean:', sum(scores) / len(scores))",
                    ),
                    "Draw a plot" => (
                        "Requires Matplotlib. Try changing the heights.",
                        "import matplotlib.pyplot as plt\nplt.bar(['A', 'B', 'C'], [3, 7, 5])\nplt.show()",
                    ),
                    _ => return self.action(&value, w, cx),
                };
                let mut book = Book::default();
                book.cells = vec![
                    Cell::new(
                        "markdown",
                        &format!(
                            "# {value}\n\n{intro}\n\nSelect the code cell and press Ctrl+Enter. Use Ctrl+S to save a copy."
                        ),
                    ),
                    Cell::new("code", code),
                ];
                self.add(book, None, None);
                self.dirty(self.active, cx);
                self.focus.focus(w, cx);
            }
            k if k.starts_with("Git ")
                && (k == "Git create branch" || d.options.contains(&value)) =>
            {
                self.git_submit(k, value, w, cx)
            }
            "Plot actions" | "Workspace actions" | "Terminal actions" | "Commands" | "Settings"
            | "Close window" | "Close tab"
                if COMMANDS.contains(&value.as_str()) || d.options.contains(&value) =>
            {
                if value == "Commands" {
                    return;
                }
                self.action(&value, w, cx)
            }
            "Harper suggestions" if d.options.contains(&value) => self.apply_harper(&value, w, cx),
            "Export figure" if !value.is_empty() => self.save_plot(&value, cx),
            "New file" | "New folder" | "New notebook" | "Rename" | "Move to Trash?" => {
                if let Err(e) = self.file_submit(kind, &value, cx) {
                    self.message = format!("{e:#}")
                }
            }
            "Folder path" | "Recent folders" | "Add folder path" if !value.is_empty() => {
                self.set_folder(self.dir.join(value), kind == "Add folder path", cx)
            }
            "Recover" if d.options.contains(&value) => {
                self.compare(Some(home().join(value)), w, cx)
            }
            "Compare with disk" | "Reload from disk" | "Recovery comparison" => {
                if let Some(comparison) = d.comparison
                    && d.options.contains(&value)
                {
                    self.resolve_comparison(comparison, &value, w, cx)
                }
            }
            "Run history" if d.options.contains(&value) => {
                self.open(home().join("run-history").join(value), cx)
            }
            "Open path" | "Recent" if !value.is_empty() => self.open(self.dir.join(value), cx),
            "Save As" | "Export Python" | "Export stripped copy" if !value.is_empty() => {
                let mut p = self.dir.join(value);
                if p.extension().is_none() && !self.tab().is_text() {
                    p.set_extension(if kind == "Export Python" {
                        "py"
                    } else {
                        "ipynb"
                    });
                }
                self.write(
                    self.active,
                    Some(p),
                    kind == "Export Python",
                    kind == "Export stripped copy",
                    cx,
                )
            }
            "Interpreter path" | "New uv environment" | "New Python venv" | "Install packages"
            | "Remove package" | "Switch Python?" => self.env_submit(kind, &value, w, cx),
            "Plot style" if d.options.contains(&value) => {
                self.settings.plot_style = value;
                if self.prefs.is_none() {
                    self.save_settings();
                }
            }
            "Input" | "Password" => {
                self.current().prompt = None;
                self.send(json!({"cmd":"input","text":value}), cx)
            }
            "Objective direction"
            | "Prediction shape"
            | "Optimizer scope"
            | "Training curves"
            | "Audit dataset"
            | "Register dataset"
            | "Guard training cell"
            | "Save experiment"
            | "Load baseline" => {
                if let Err(err) = self.training_submit(kind, value.trim(), cx) {
                    self.current().lens.study.feedback = err.to_string();
                    self.message = err.to_string();
                }
            }
            "ML inspector" => self.send(json!({"cmd":"ml", "name": value.trim()}), cx),
            "Evaluate classification" | "Evaluate regression" | "Evaluate probabilities" => {
                let names = value
                    .split(|c: char| c == ',' || c.is_whitespace())
                    .filter(|s| !s.is_empty())
                    .collect::<Vec<_>>();
                let task = match kind {
                    "Evaluate regression" => "regression",
                    "Evaluate probabilities" => "probability",
                    _ => "classification",
                };
                self.send(json!({"cmd":"ml","task":task,"names":names}), cx)
            }
            "Compare tensors" => {
                let parts = value
                    .split(|c: char| c == ',' || c.is_whitespace())
                    .filter(|s| !s.is_empty())
                    .collect::<Vec<_>>();
                let tolerance =
                    |v: &str| v.parse::<f64>().ok().filter(|n| n.is_finite() && *n >= 0.);
                let limits = match parts.as_slice() {
                    [_, _] => Some((1e-5, 1e-8)),
                    [_, _, r, a] => tolerance(r).zip(tolerance(a)),
                    _ => None,
                };
                if let Some((rtol, atol)) = limits {
                    self.send(json!({"cmd":"compare","left":parts[0],"right":parts[1],"rtol":rtol,"atol":atol}), cx)
                } else {
                    self.message =
                        "Enter two names, optionally followed by nonnegative rtol and atol.".into();
                    self.prompt("Compare tensors", vec![], &value, w, cx);
                }
            }
            "Inspect" | "Evaluate expression" => {
                self.current().lens.grad = false;
                self.send(
                    json!({"cmd":"inspect","name":value,"explicit":kind=="Evaluate expression"}),
                    cx,
                )
            }
            "Search variables" => self.current().lens.filter = value,
            "Search graph" => {
                let lens = &mut self.current().lens;
                if let Some(i) = lens
                    .trace
                    .iter()
                    .position(|v| v["op"].as_str().unwrap_or("").contains(&value))
                {
                    lens.step_to(i);
                    lens.network_page = 2;
                    lens.page = 2
                }
            }
            "Replace" if !value.is_empty() => {
                self.find = value;
                self.prompt("Replace all with", vec![], "", w, cx)
            }
            "Replace all with" => {
                let from = self.find.clone();
                let t = self.current();
                t.checkpoint();
                for c in &mut t.book.cells {
                    c.set(&c.source().replace(&from, &value))
                }
                t.editors.clear();
                t.refresh();
                self.dirty(self.active, cx)
            }
            "Syntax colors" if d.options.contains(&value) => {
                self.edit_token_color(&value, w, cx);
            }
            k if k.starts_with("Color · ") => self.appearance(k, value, w, cx),
            "Find in terminal" | "Paste multiple lines?" => {
                self.terminal_submit(kind, value, w, cx)
            }
            "Icon theme" | "Color theme" | "Font family" | "Font size" | "Cell corners"
            | "Terminal shell" => self.appearance(kind, value, w, cx),
            _ => {}
        }
        cx.notify()
    }
    pub fn key(&mut self, e: &KeyDownEvent, w: &mut Window, cx: &mut Context<Self>) {
        let k = e.keystroke.key.as_str();
        let m = &e.keystroke.modifiers;
        let shortcut = m.control || m.secondary(cx);
        if self.preflight_key(k, w, cx) {
            cx.stop_propagation();
            w.prevent_default();
            return;
        }
        if let Some(d) = &self.dialog {
            match k {
                "p" | "f" if d.search.is_some() && shortcut && !m.alt && !(k == "p" && m.shift) => {
                    let kind = if k == "p" {
                        "Quick open"
                    } else if m.shift {
                        "Search in files"
                    } else {
                        "Find"
                    };
                    self.open_search(kind, w, cx);
                }
                "escape" => {
                    let terminal = matches!(
                        d.kind.as_str(),
                        "Terminal actions" | "Find in terminal" | "Paste multiple lines?"
                    );
                    if matches!(d.kind.as_str(), "Input" | "Password") {
                        self.send(json!({"cmd":"interrupt"}), cx);
                        self.current().prompt = None;
                    }
                    self.project.active_prompt = None;
                    self.pending_paste = None;
                    self.dialog = None;
                    if terminal {
                        self.terminal_focus.focus(w, cx)
                    } else if self.tab().editing
                        && self.prefs.is_none()
                        && !self.envs.open
                        && self.viewer.is_none()
                        && !self.tab().live.open
                    {
                        self.action("Edit", w, cx);
                    } else {
                        self.focus.focus(w, cx);
                    }
                }
                "enter" => self.submit(None, w, cx),
                "up" | "down" => {
                    let len = d
                        .search
                        .as_ref()
                        .map_or_else(|| self.choices(cx).len(), |s| s.results.len())
                        .max(1);
                    let i = d.index;
                    let next = (i + if k == "up" { len - 1 } else { 1 }) % len;
                    if let Some(search) = &d.search {
                        search.scroll.scroll_to_item(next, ScrollStrategy::Nearest);
                    } else {
                        d.scroll.scroll_to_item(next);
                    }
                    self.dialog.as_mut().unwrap().index = next;
                }
                _ => return,
            }
            cx.stop_propagation();
            cx.notify();
            return;
        }
        if self.tab().live.open {
            if k == "escape" {
                self.current().live.open = false;
                cx.notify();
            }
            cx.stop_propagation();
            w.prevent_default();
            return;
        }
        if self.viewer.is_some() {
            if !matches!(k, "s" | "c") || shortcut {
                self.plot_action(k, w, cx)
            }
            cx.stop_propagation();
            w.prevent_default();
            return;
        }
        if self.envs.open {
            if k == "escape" {
                self.envs.open = false;
                self.focus.focus(w, cx);
                cx.stop_propagation();
                cx.notify();
            }
            return;
        }
        if self.prefs.is_some() {
            self.settings_key(e, w, cx);
            return;
        }
        let key = format!(
            "{}{}{}{}",
            if shortcut { "ctrl-" } else { "" },
            if m.shift { "shift-" } else { "" },
            if m.alt { "alt-" } else { "" },
            k
        );
        if self.git_key(&key, w, cx) {
            cx.stop_propagation();
            w.prevent_default();
            cx.notify();
            return;
        }
        if self.git_input_focused(w, cx) {
            return;
        }
        if self.side == 4
            && self.git.reviewing()
            && !self.terminal_focus.is_focused(w)
            && !matches!(
                key.as_str(),
                "ctrl-shift-g" | "ctrl-shift-p" | "ctrl-shift-e" | "ctrl-p" | "ctrl-o" | "ctrl-`"
            )
        {
            return;
        }
        if self.project.menu.take().is_some() {
            cx.notify();
            if k == "escape" {
                cx.stop_propagation();
                return;
            }
        }
        if self.terminal_key(e, &key, w, cx) {
            return;
        }
        if self
            .project
            .chord
            .take()
            .is_some_and(|t| t.elapsed() < Duration::from_secs(4))
        {
            self.message.clear();
            match key.as_str() {
                "v" if self.tab().is_markdown() => self.action("Markdown preview to side", w, cx),
                "ctrl-o" | "o" => self.action("Open folder", w, cx),
                "ctrl-i" | "i" => self.action("Show type", w, cx),
                "ctrl-w" => self.action("Close all tabs", w, cx),
                "z" => self.action("Zen", w, cx),
                "r" => self.action("Reveal active file", w, cx),
                "p" => {
                    if let Some(path) = self.tab().path.clone() {
                        cx.write_to_clipboard(ClipboardItem::new_string(ui::display_path(&path)))
                    }
                }
                "s" => self.action("Save all", w, cx),
                "ctrl-s" => self.action("Keyboard shortcuts", w, cx),
                "escape" => {}
                _ => self.message = ui::shortcut_label("Unknown shortcut after Ctrl K").to_string(),
            }
            cx.stop_propagation();
            w.prevent_default();
            cx.notify();
            return;
        }
        if key == "ctrl-k" {
            self.project.chord = Some(Instant::now());
            self.message = ui::shortcut_label("Ctrl K   ·   Waiting for second key").to_string();
            cx.spawn(async move |weak, cx| {
                cx.background_executor().timer(Duration::from_secs(4)).await;
                let _ = weak.update(cx, |s, cx| {
                    if s.project
                        .chord
                        .is_some_and(|t| t.elapsed() >= Duration::from_secs(4))
                    {
                        s.project.chord = None;
                        if s.message.starts_with(ui::shortcut_label("Ctrl K").as_ref()) {
                            s.message.clear();
                            cx.notify()
                        }
                    }
                });
            })
            .detach();
            cx.stop_propagation();
            w.prevent_default();
            cx.notify();
            return;
        }
        if self.explorer_key(&key, w, cx) {
            cx.stop_propagation();
            w.prevent_default();
            cx.notify();
            return;
        }
        let editing = self.tab().editing || self.tab().is_text();
        let action = match key.as_str() {
            "ctrl-n" => "New",
            "ctrl-o" => "Open",
            "ctrl-s" => "Save",
            "ctrl-shift-s" => "Save As",
            "ctrl-p" => "Quick open",
            "ctrl-shift-p" | "f1" => "Commands",
            "ctrl-shift-e" => "Focus explorer",
            "ctrl-shift-g" => "Source Control",
            "ctrl-tab" | "ctrl-pagedown" => "Next tab",
            "ctrl-shift-tab" | "ctrl-pageup" => "Previous tab",
            "ctrl-shift-t" => "Reopen closed tab",
            "ctrl-alt-o" => "Open folder",
            "ctrl-shift-f" => "Search in files",
            "ctrl-shift-i" => "Format",
            "ctrl-." => "Harper suggestions",
            "ctrl-1" => "Edit",
            "ctrl-b" => "Sidebar",
            "ctrl-i" => "Inspect",
            "ctrl-shift-v" if self.tab().is_markdown() => "Markdown preview",
            "escape"
                if self.tab().is_markdown() && self.tab().markdown_mode != MarkdownMode::Source =>
            {
                "Markdown source"
            }
            "ctrl-shift-v" => "Visualize",
            "ctrl-enter" => "Run",
            "shift-enter" => "Advance",
            "alt-enter" => "Run insert",
            "ctrl-/" => "Toggle comment",
            "ctrl-f" => "Find",
            "ctrl-h" => "Replace",
            "ctrl-w" => "Close tab",
            "ctrl-," => "Settings",
            "ctrl-space" => "Complete",
            "ctrl-shift-space" => "Parameter hints",
            "f12" => "Definition",
            "shift-f1" => "Documentation",

            "escape" => "Command mode",
            "ctrl-z" if !editing => "Undo",
            "ctrl-shift-z" if !editing => "Redo",
            "a" if !editing => "Insert above",
            "b" if !editing => "Insert below",
            "m" if !editing => "Markdown",
            "y" if !editing => "Code",
            "j" if !editing => "Next",
            "k" if !editing => "Previous",
            "shift-j" if !editing => "Select next",
            "shift-k" if !editing => "Select previous",
            "enter" if !editing => "Edit",
            "z" if !editing => "Undo",
            "d" if !editing => {
                if self
                    .last_d
                    .take()
                    .is_some_and(|t| t.elapsed() < Duration::from_millis(650))
                {
                    "Delete"
                } else {
                    self.last_d = Some(Instant::now());
                    return;
                }
            }
            _ => "",
        };
        self.shortcut(&key, action, w, cx);
    }
    pub fn shortcut(&mut self, key: &str, action: &str, w: &mut Window, cx: &mut Context<Self>) {
        let cmd = self
            .settings
            .shortcuts
            .get(key)
            .cloned()
            .unwrap_or_else(|| action.to_string());
        if !cmd.is_empty() {
            cx.stop_propagation();
            w.prevent_default();
            self.action(&cmd, w, cx)
        }
    }
    pub fn editor(
        &mut self,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<Entity<EditorState>> {
        let i = self.tab().current;
        self.ensure_editor(i, w, cx)
    }
    pub fn ensure_editor(
        &mut self,
        i: usize,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<Entity<EditorState>> {
        let t = self.tab();
        let c = t.book.cells.get(i)?;
        let key = c.key.clone();
        let id = t.id;
        if let Some(e) = t.editors.get(&key) {
            return Some(e.clone());
        }
        let code = c.kind() == "code";
        let text = c.source();
        let owner = cx.weak_entity();
        let e = cx.new(|cx| {
            let mut state = EditorState::new(w, cx)
                .language(if code { "python" } else { "plain" })
                .line_number(code || t.is_text())
                .folding(code)
                // Only standalone file tabs need room to scroll past EOF.
                .scroll_beyond_last_line((!t.is_text()).then_some(0))
                .soft_wrap(self.settings.wrap || (!code && !t.is_text()))
                .default_value(text);
            if code {
                let provider = std::rc::Rc::new(language::PythonProvider {
                    owner,
                    tab: id,
                    key: key.clone(),
                });
                state.lsp_mut().completion_provider = Some(provider.clone());
                state.lsp_mut().inlay_hint_provider = Some(provider.clone());
                state.lsp_mut().hover_provider = Some(provider);
            }
            state
        });
        // Never evict an editor which has held a user's cursor, selection or undo history.
        let t = self.current();
        t.cold_editors.push_back(key.clone());
        while t.cold_editors.len() > 48 {
            if let Some(old) = t.cold_editors.pop_front()
                && old != key
                && !t.touched.contains(&old)
            {
                t.editors.remove(&old);
            }
        }
        t.editors.insert(key.clone(), e.clone());
        if code {
            // Cursor movement does not emit a source Change event.
            let mut cursor = e.read(cx).cursor();
            cx.observe(&e, move |s, editor, cx| {
                let next = editor.read(cx).cursor();
                if cursor != next && s.tab().id == id {
                    cursor = next;
                    cx.notify();
                }
            })
            .detach();
        }
        cx.subscribe(&e, move |s, editor, event: &InputEvent, cx| {
            let Some(index) = s.tabs.iter().position(|t| t.id == id) else {
                return;
            };
            let t = &mut s.tabs[index];
            let Some(i) = t.book.cells.iter().position(|c| c.key == key) else {
                return;
            };
            if matches!(event, InputEvent::Focus | InputEvent::Change) {
                t.touched.insert(key.clone());
            }
            match event {
                InputEvent::Focus => {
                    t.current = i;
                    t.anchor = None;
                    t.editing = true
                }
                InputEvent::Change => {
                    // Do not leave the previous edit's suggestions selectable
                    // while the new query is being analyzed.
                    if editor.read(cx).completion_menu_state().open {
                        editor.update(cx, |e, cx| e.dismiss_completion_overlay(cx));
                    }
                    let text = editor.read(cx).value();
                    if t.book.cells[i].source() == text.as_ref() {
                        return;
                    }
                    t.book.cells[i].set(&text);
                    t.refresh_lens_source(Some(i));
                    t.stale.extend(
                        t.book.cells[i..]
                            .iter()
                            .filter(|c| c.data["execution_count"].is_number())
                            .map(|c| c.key.clone()),
                    );
                    if let Some(j) = t.visible.iter().position(|x| *x == i) {
                        t.list.remeasure_items(j..j + 1)
                    }
                    s.dirty(index, cx);
                }
                _ => return,
            }
            cx.notify()
        })
        .detach();
        Some(e)
    }
    pub fn inspect_at(
        &mut self,
        point: Option<Point<Pixels>>,
        call_only: bool,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let tab = self.tab();
        if let Some(cell) = tab.book.cells.get(tab.current)
            && let Some(editor) = tab.editors.get(&cell.key)
        {
            let state = editor.read(cx);
            let offset = point
                .map(|p| state.index_for_mouse_position(p).0)
                .unwrap_or_else(|| state.cursor());
            let selection = if call_only {
                0..0
            } else {
                state.selected_range()
            };
            let src = cell.source();
            let (name, context) = inspect_target(&src, offset, selection);
            if call_only && (name == context || !context.contains(',')) {
                // Only follow known names in a live inspector. Never evaluate a click.
                if let Some(v) = tab.lens.vars.iter().find(|v| v["name"] == name) {
                    if tab.lens.page == 6 && v["ml_kind"].is_string() {
                        self.send(json!({"cmd":"ml","name":name}), cx);
                    } else if tab.lens.page == 0
                        && (v["shape"].is_array() || v["ml_kind"] == "model")
                    {
                        self.send(json!({"cmd":"inspect","name":name}), cx);
                    }
                }
                return;
            }
            if !name.is_empty() {
                self.send(
                    json!({"cmd":"inspect","name":name,"context":context,"call_only":call_only}),
                    cx,
                );
                return;
            }
        }
        if !call_only {
            self.prompt("Inspect", vec![], "", w, cx)
        }
    }
    pub fn run_indices(&mut self, indices: Vec<usize>, mode: &str, cx: &mut Context<Self>) {
        let lens = &self.tab().lens;
        let watch = if self.right
            && lens.page == 0
            && lens.object["error"].is_null()
            && lens.object["comparisons"].is_null()
            && lens.object["name"].is_string()
            && lens.object["name"]
                .as_str()
                .is_some_and(|n| n.chars().all(|c| c.is_alphanumeric() || c == '_'))
        {
            Some(json!({"name":lens.object["name"],"grad":lens.grad}))
        } else {
            None
        };
        let mut tasks = vec![];
        for i in indices {
            if let Some(c) = self.tab().book.cells.get(i)
                && c.kind() == "code"
            {
                tasks.push(json!({"cmd":"run","mode":mode,"intent":lens.study.intent,"code":c.source(),"key":c.key,"refresh":self.side==3 || (self.right && mode=="normal"),"watch":watch,"lens_open":self.right,"limit":self.settings.trace_ops,"budget":self.settings.trace_mb}))
            }
        }
        if tasks.is_empty() {
            if mode == "visualize" {
                self.message = "Select a code cell that runs a PyTorch forward pass.".into();
            }
            return;
        }
        if self.tab().queue.len() + tasks.len() > 8192 {
            self.message = "Queue limit reached (8192 cells)".into();
            return;
        }
        if !matches!(mode, "normal" | "live") {
            if !self.right && self.settings.theme == theme::CARBON {
                self.side = 0;
            }
            self.right = true;
            self.zen = false;
            let lens = &mut self.current().lens;
            if mode == "visualize" {
                lens.show_architecture();
                lens.revision += 1;
            } else {
                lens.page = 3;
                lens.playing = false;
            }
        }
        if matches!(mode, "inspect" | "visualize") {
            self.message = format!(
                "Capture limit • {} operations per cell",
                self.settings.trace_ops.clamp(1, 4096)
            )
        }
        self.current().queue.extend(tasks);
        self.pump(self.active, cx);
    }
    pub fn pump(&mut self, i: usize, cx: &mut Context<Self>) {
        let active = self.active;
        self.active = i;
        let t = self.current();
        if t.inflight.is_none() {
            while let Some(task) = t.queue.pop_front() {
                let key = lines(&task["key"]);
                if !t
                    .book
                    .cells
                    .iter()
                    .any(|c| c.key == key && c.kind() == "code")
                {
                    continue;
                }
                let visualize = task["mode"] == "visualize";
                t.inflight = Some(CellRun {
                    key,
                    source: lines(&task["code"]),
                    visualize,
                });
                if visualize {
                    t.lens.show_architecture();
                }
                t.state = if t.pid == 0 { "Starting" } else { "Preparing" }.into();
                self.send(task, cx);
                break;
            }
        }
        self.active = active;
    }
    pub fn action(&mut self, cmd: &str, w: &mut Window, cx: &mut Context<Self>) {
        #[cfg(not(axon_store))]
        if cmd == "Check for updates" {
            self.check_for_updates(true, w, cx);
            return;
        }
        let t = self.tab();
        let i = t.current;
        let n = t.book.cells.len();
        let range = t.selection();
        let key = t
            .book
            .cells
            .get(i)
            .map(|c| c.key.clone())
            .unwrap_or_default();
        self.message.clear();
        self.project.menu = None;
        if self.tab().is_text()
            && matches!(
                cmd,
                "Insert above"
                    | "Insert below"
                    | "Add Markdown"
                    | "Duplicate"
                    | "Delete"
                    | "Move up"
                    | "Move down"
                    | "Paste cells"
                    | "Copy cells"
                    | "Split"
                    | "Merge"
                    | "Code"
                    | "Markdown"
                    | "Raw"
                    | "Fold input"
                    | "Fold output"
                    | "Fold section"
                    | "Clear outputs"
                    | "Clear all outputs"
                    | "Advance"
                    | "Run insert"
                    | "Run"
                    | "Run selected"
                    | "Run all"
                    | "Run above"
                    | "Run below"
                    | "Restart and run all"
                    | "Run dependents"
                    | "ML inspector"
                    | "Evaluate classification"
                    | "Evaluate probabilities"
                    | "Evaluate regression"
                    | "Live training"
                    | "Guard training cell"
                    | "Remove pre-flight"
                    | "Audit dataset"
                    | "Register dataset"
                    | "Track metrics"
                    | "Inspect run"
                    | "Visualize"
                    | "Export Python"
                    | "Export stripped copy"
            )
        {
            self.message = "This command needs a notebook tab".into();
            cx.notify();
            return;
        }
        if cmd == "Merge"
            && self
                .tab()
                .book
                .cells
                .get(i + 1)
                .is_some_and(|c| c.data.get("attachments").is_some() || !c.outputs().is_empty())
        {
            self.message =
                "Keep attachments and outputs by copying the next cell’s source instead.".into();
            return;
        }
        if cmd == "Code"
            && self.tab().book.cells[range.clone()]
                .iter()
                .any(|c| c.data.get("attachments").is_some())
        {
            self.message="This cell contains attachments. Copy its text into a new code cell to keep the attachments.".into();
            return;
        }
        match cmd {
            "Harper suggestions" => self.harper_suggestions(w, cx),
            "Markdown preview" | "Markdown preview to side" | "Markdown source" => {
                if self.tab().is_markdown() {
                    let mode = match cmd {
                        "Markdown preview" => MarkdownMode::Preview,
                        "Markdown preview to side" => MarkdownMode::Split,
                        _ => MarkdownMode::Source,
                    };
                    let t = self.current();
                    t.markdown_mode = if t.markdown_mode == mode {
                        MarkdownMode::Source
                    } else {
                        mode
                    };
                    t.editing = false;
                    self.focus.focus(w, cx);
                } else {
                    self.message = "Open a Markdown file to preview it".into();
                }
            }
            "Terminal"
            | "New terminal"
            | "Split terminal"
            | "Maximize terminal"
            | "Kill terminal"
            | "Find in terminal"
            | "Clear terminal"
            | "Copy terminal"
            | "Terminal actions"
            | "Select all terminal text"
            | "Paste terminal" => self.terminal_action(cmd, w, cx),
            #[cfg(windows)]
            "Get started" => {
                self.message = if kernel::bridge_python().is_file() {
                    "Choose a lesson or select a Python environment.".into()
                } else {
                    "Run AXON Setup.exe for this Windows account, or Setup AXON.cmd for the ZIP."
                        .into()
                };
                self.prompt(
                    cmd,
                    [
                        "Python basics",
                        "Explore data",
                        "Draw a plot",
                        "Open",
                        "Python environment",
                    ]
                    .into_iter()
                    .map(String::from)
                    .collect(),
                    "",
                    w,
                    cx,
                )
            }
            "New" => {
                self.focus.focus(w, cx);
                self.add(Book::default(), None, None)
            }
            "Workspace actions" => self.prompt(
                cmd,
                [
                    "Open folder",
                    "Add folder to workspace",
                    "Recent folders",
                    "Open path",
                    "New notebook",
                    "New file",
                    "New folder",
                    "Open in terminal",
                    "Reveal active file",
                ]
                .into_iter()
                .map(String::from)
                .collect(),
                "",
                w,
                cx,
            ),
            "Open"
            | "Open folder"
            | "Add folder to workspace"
            | "Remove folder from workspace"
            | "Recent folders"
            | "Open path"
            | "Folder path"
            | "Quick open"
            | "Search in files"
            | "New notebook"
            | "New file"
            | "New folder"
            | "Rename"
            | "Move to Trash"
            | "Copy path"
            | "Copy relative path"
            | "Cut"
            | "Copy"
            | "Paste"
            | "Duplicate item"
            | "Show in file manager"
            | "Open in terminal"
            | "Focus explorer"
            | "Reveal active file"
            | "Collapse folders"
            | "Refresh explorer"
            | "Next tab"
            | "Previous tab"
            | "Reopen closed tab"
            | "Close all tabs"
            | "Save all" => {
                if let Err(e) = self.project_command(cmd, w, cx) {
                    self.message = format!("{e:#}")
                }
            }
            "Compare with disk" | "Reload from disk" => self.compare(None, w, cx),
            "Recover" => {
                let files = recovery::available();
                if files.is_empty() {
                    self.message = "No recovery snapshots found".into();
                } else {
                    self.prompt(cmd, files, "", w, cx)
                }
            }
            "Recent" => self.prompt(
                cmd,
                self.session
                    .recent
                    .iter()
                    .map(|p| p.display().to_string())
                    .collect(),
                "",
                w,
                cx,
            ),
            "Commands" => self.prompt(
                cmd,
                COMMANDS
                    .iter()
                    .chain(self.git_commands())
                    .map(|s| s.to_string())
                    .collect(),
                "",
                w,
                cx,
            ),
            "Save" if self.tab().path.is_some() => {
                self.write(self.active, self.tab().path.clone(), false, false, cx)
            }
            "Save" | "Save As" if self.tab().is_text() => {
                self.prompt("Save As", vec![], &self.tab().title(), w, cx)
            }
            "Save" | "Save As" | "Export Python" | "Export stripped copy" => self.prompt(
                if cmd == "Save" { "Save As" } else { cmd },
                vec![],
                if cmd == "Export Python" {
                    "notebook.py"
                } else {
                    "Untitled.ipynb"
                },
                w,
                cx,
            ),
            "Settings" | "Keyboard shortcuts" => {
                self.show_settings(cmd == "Keyboard shortcuts", w, cx)
            }
            "Syntax colors" => self.prompt(
                cmd,
                theme::tokens(theme::palette())
                    .iter()
                    .map(|(name, _)| name.to_string())
                    .collect(),
                "",
                w,
                cx,
            ),
            "Icon theme" => self.prompt(
                cmd,
                symbols::THEMES.iter().map(|s| s.to_string()).collect(),
                "",
                w,
                cx,
            ),
            "Color theme" => self.prompt(
                cmd,
                theme::THEMES.iter().map(|s| s.to_string()).collect(),
                "",
                w,
                cx,
            ),
            "Font family" => {
                let mut names = cx.text_system().all_font_names();
                names.sort();
                names.retain(|s| s != theme::FONT);
                names.insert(0, theme::FONT.to_owned());
                self.prompt(cmd, names, "", w, cx)
            }
            "Font size" => self.prompt(cmd, vec![], &self.settings.font_size.to_string(), w, cx),
            "Cell corners" => {
                self.prompt(cmd, vec![], &self.settings.cell_radius.to_string(), w, cx)
            }
            "Terminal shell" => {
                #[cfg(windows)]
                let mut shells: Vec<String> = [
                    ("SystemRoot", r"System32\cmd.exe"),
                    (
                        "SystemRoot",
                        r"System32\WindowsPowerShell\v1.0\powershell.exe",
                    ),
                    ("ProgramFiles", r"PowerShell\7\pwsh.exe"),
                ]
                .into_iter()
                .filter_map(|(key, name)| Some(PathBuf::from(std::env::var_os(key)?).join(name)))
                .filter(|path| path.is_file())
                .map(|path| ui::display_path(&path))
                .collect();
                #[cfg(not(windows))]
                let mut shells: Vec<String> = fs::read_to_string("/etc/shells")
                    .unwrap_or_default()
                    .lines()
                    .filter(|s| s.starts_with('/') && Path::new(s).is_file())
                    .map(str::to_owned)
                    .collect();
                shells.insert(0, "Use login shell".into());
                self.prompt(cmd, shells, "", w, cx)
            }
            "Close tab" if self.tab().dirty => self.prompt(
                "Close tab",
                vec!["Save".into(), "Discard tab".into()],
                "",
                w,
                cx,
            ),
            "Close tab" | "Discard tab" => {
                if !self.tab().saving {
                    let t = self.tabs.remove(self.active);
                    if let Some(path) = t.path.clone() {
                        self.project.closed.push(path);
                    }
                    if cmd == "Discard tab" {
                        let _ = fs::remove_file(t.snapshot);
                    }
                    if self.tabs.is_empty() {
                        self.add(Book::default(), None, None)
                    }
                    self.active = self.active.min(self.tabs.len() - 1)
                }
            }
            "Discard unsaved changes and exit" | "End terminal sessions and exit" => {
                self.dock = Default::default();
                self.persist();
                cx.quit()
            }
            "Live training" => self.open_live(w, cx),
            "Plots" => self.open_plot(i, 0, w, cx),
            "Open plotting example" | "Open ML example" => {
                let ml = cmd == "Open ML example";
                let source: &[u8] = if ml {
                    include_bytes!("../examples/classical_ml.ipynb")
                } else {
                    include_bytes!("../examples/plots.ipynb")
                };
                match Book::parse(source) {
                    Ok(b) => {
                        self.add(b, None, None);
                        self.current().dirty = true;
                        if ml {
                            self.right = true;
                            self.zen = false;
                        }
                    }
                    Err(e) => self.message = e.to_string(),
                }
            }
            "Python environment" => self.show_envs(w, cx),
            "Plot style" => self.prompt(
                cmd,
                vec![
                    "Ember".into(),
                    "Match editor".into(),
                    "Library defaults".into(),
                ],
                "",
                w,
                cx,
            ),
            "Sort variables" => {
                let l = &mut self.current().lens;
                l.sort = (l.sort + 1) % 4;
                self.message =
                    ["Execution order", "Name", "Type", "Memory, largest first"][l.sort].into();
            }
            "Files" => {
                self.side = 1;
                self.zen = false;
                self.current().editing = false;
                self.project.focus.focus(w, cx);
                self.refresh_project(false, cx);
            }
            "Source Control" => self.git_action(cmd, w, cx),
            command if command.starts_with("Git ") => self.git_action(cmd, w, cx),
            "Outline" | "Variables" => {
                self.side = if cmd == "Outline" { 2 } else { 3 };
                if cmd == "Variables" && self.tab().tx.is_some() {
                    self.send(json!({"cmd":"variables"}), cx)
                }
            }
            "Sidebar" => {
                let width = f32::from(w.viewport_size().width);
                if self.sidebar_visible(width) {
                    self.side = 0;
                    if self.project.focus.is_focused(w) {
                        self.focus.focus(w, cx);
                    }
                } else {
                    self.zen = false;
                    self.side = 1;
                    if !self.sidebar_visible(width) {
                        self.right = false;
                        self.current().lens.playing = false;
                    }
                    self.refresh_project(false, cx);
                }
            }
            "Minimap" => self.mini = !self.mini,
            "Lens" => {
                self.right = !self.right;
                if self.right && self.settings.theme == theme::CARBON {
                    self.side = 0;
                }
                if !self.right {
                    self.current().lens.playing = false;
                } else if self.tab().pid != 0 && self.tab().state == "Idle" {
                    self.send(json!({"cmd":"variables"}), cx);
                }
            }
            "Zen" => self.zen = !self.zen,
            "Find" => self.open_search(cmd, w, cx),
            "Replace" | "Evaluate expression" | "Search variables" | "Search graph" => {
                self.prompt(cmd, vec![], "", w, cx)
            }
            "Toggle run history" => {
                self.settings.run_history = !self.settings.run_history;
                self.save_settings();
                self.message = if self.settings.run_history {
                    "Saving executed source locally"
                } else {
                    "Local run history paused"
                }
                .into();
            }
            "Training intent"
            | "Guard training cell"
            | "Remove pre-flight"
            | "Register dataset"
            | "Run history"
            | "Objective direction"
            | "Prediction shape"
            | "Optimizer scope"
            | "Training curves"
            | "Audit dataset"
            | "Start new run"
            | "Save experiment"
            | "Load baseline" => self.training_command(cmd, w, cx),
            "Check gradients" => self.send(json!({"cmd":"compare"}), cx),
            "ML inspector" => {
                let options = self
                    .tab()
                    .lens
                    .vars
                    .iter()
                    .filter(|v| v["ml_kind"].is_string())
                    .map(|v| lines(&v["name"]))
                    .collect();
                self.prompt(cmd, options, "", w, cx)
            }
            "Evaluate classification" | "Evaluate regression" | "Evaluate probabilities" => {
                self.prompt(cmd, vec![], "", w, cx)
            }
            "Compare tensors" => self.prompt(cmd, vec![], "", w, cx),
            "Inspect" => self.inspect_at(None, false, w, cx),
            "Interrupt" => {
                self.current().queue.clear();
                if self.tab().tx.is_some() {
                    self.send(json!({"cmd":"interrupt"}), cx)
                }
            }
            "Restart" | "Restart and run all" => {
                let t = self.current();
                if (t.live.attached() || t.inflight.is_some())
                    && let Some(tx) = &t.tx
                {
                    let _ = tx.try_send(json!({"v":1, "cmd":"restart"}));
                }
                t.generation += 1;
                t.tx = None;
                t.event(json!({"event":"reset"}));
                if cmd == "Restart and run all" {
                    self.run_indices((0..n).collect(), "normal", cx)
                } else {
                    self.send(json!({"cmd":"variables"}), cx)
                }
            }
            "Run" | "Run selected" | "Run all" | "Run above" | "Run below" | "Advance"
            | "Run insert" | "Visualize" | "Inspect run" | "Track metrics" => {
                let indices = match cmd {
                    "Run all" => 0..n,
                    "Run above" => 0..i,
                    "Run below" => i..n,
                    _ => range,
                };
                let mode = match cmd {
                    "Visualize" => "visualize",
                    "Inspect run" => "inspect",
                    "Track metrics" => "metrics",
                    _ => "normal",
                };
                let markdown = self
                    .tab()
                    .book
                    .cells
                    .get(i)
                    .is_some_and(|c| c.kind() == "markdown");
                if !(markdown && matches!(cmd, "Run" | "Advance" | "Run insert")) {
                    self.run_indices(indices.collect(), mode, cx);
                }
                if markdown || matches!(cmd, "Advance" | "Run insert") {
                    self.action("Command mode", w, cx);
                    if cmd == "Run insert" || cmd == "Advance" && i + 1 == n {
                        self.action("Insert below", w, cx)
                    } else if cmd == "Advance" {
                        self.action("Next", w, cx)
                    }
                }
            }
            "Command mode" => {
                self.current().editing = false;
                self.focus.focus(w, cx);
                self.current().list.remeasure()
            }
            "Edit" => {
                if self.tab().markdown_mode == MarkdownMode::Preview {
                    self.current().markdown_mode = MarkdownMode::Source;
                }
                self.current().editing = true;
                self.current().folds.input.remove(&key);
                if let Some(e) = self.editor(w, cx) {
                    e.update(cx, |e, cx| e.focus(w, cx));
                    // A rendered Markdown cell has no editor until its next layout.
                    // Restore focus after that layout only if the target is still current.
                    let owner = cx.weak_entity();
                    let tab = self.tab().id;
                    w.on_next_frame(move |w, cx| {
                        let _ = owner.update(cx, |s, cx| {
                            let t = s.tab();
                            if t.id == tab
                                && t.editing
                                && t.book.cells.get(t.current).is_some_and(|c| c.key == key)
                                && s.dialog.is_none()
                                && s.prefs.is_none()
                                && !s.envs.open
                                && s.viewer.is_none()
                                && !s.tab().live.open
                                && !s.terminal_focus.is_focused(w)
                                && !s.project.focus.is_focused(w)
                                && !e.focus_handle(cx).is_focused(w)
                            {
                                e.update(cx, |e, cx| e.focus(w, cx))
                            }
                        });
                    });
                }
                self.current().list.remeasure()
            }
            "Next" | "Previous" | "Select next" | "Select previous" => {
                let t = self.current();
                t.anchor = if cmd.starts_with("Select") {
                    Some(t.anchor.unwrap_or(i))
                } else {
                    None
                };
                let pos = t.visible.iter().position(|x| *x == i).unwrap_or(0);
                let next = if cmd.ends_with("ext") {
                    pos + 1
                } else {
                    pos.saturating_sub(1)
                };
                if let Some(idx) = t.visible.get(next) {
                    t.jump(*idx)
                }
            }
            "Fold input" | "Fold output" | "Fold section" => {
                let t = self.current();
                let set = match cmd {
                    "Fold input" => &mut t.folds.input,
                    "Fold output" => &mut t.folds.output,
                    _ => &mut t.folds.section,
                };
                if !set.remove(&key) {
                    set.insert(key);
                    if cmd == "Fold input" {
                        t.editing = false;
                    }
                }
                t.refresh();
                if cmd == "Fold input" {
                    self.focus.focus(w, cx);
                }
            }
            "Copy cells" => self.clipboard = self.tab().book.cells[range].to_vec(),
            "Undo" | "Redo" => {
                self.current().replay(cmd == "Redo");
                self.dirty(self.active, cx)
            }
            "Statistics" => {
                self.message = format!(
                    "{n} cells   •   {} code   •   {} lines",
                    self.tab()
                        .book
                        .cells
                        .iter()
                        .filter(|c| c.kind() == "code")
                        .count(),
                    self.tab()
                        .book
                        .cells
                        .iter()
                        .map(|c| c.source().lines().count())
                        .sum::<usize>()
                )
            }
            "Parameter hints" => {
                self.signature = Default::default();
                self.action("Edit", w, cx);
            }
            "Complete" | "Show type" => {
                if self
                    .tab()
                    .book
                    .cells
                    .get(i)
                    .is_some_and(|c| c.kind() == "code")
                {
                    if let Some(editor) = self.editor(w, cx) {
                        editor.update(cx, |e, cx| {
                            if cmd == "Show type" {
                                e.show_hover(w, cx);
                            } else {
                                e.show_completions(w, cx);
                            }
                        });
                    }
                } else {
                    self.message = "Select a code cell for Python suggestions".into();
                }
            }
            "Format" | "Diagnostics" | "Documentation" | "Definition" | "Run dependents" => {
                self.language(cmd, cx)
            }
            "Export visualization" | "Export PNG" | "Export graph" => self.export_view(cmd, cx),
            "Add Markdown" | "Insert above" | "Insert below" | "Duplicate" | "Delete"
            | "Move up" | "Move down" | "Paste cells" | "Split" | "Merge" | "Code" | "Markdown"
            | "Raw" | "Clear outputs" | "Clear all outputs" | "Toggle comment" => {
                if n == 0 && !cmd.starts_with("Insert") && cmd != "Add Markdown" {
                    return;
                }
                let clip = self.clipboard.clone();
                let t = self.current();
                t.checkpoint();
                let cells = &mut t.book.cells;
                let mut dest = i;
                match cmd {
                    "Add Markdown" | "Insert above" | "Insert below" => {
                        dest = if cmd == "Insert above" {
                            i
                        } else {
                            (i + 1).min(n)
                        };
                        cells.insert(
                            dest,
                            Cell::new(
                                if cmd == "Add Markdown" {
                                    "markdown"
                                } else {
                                    "code"
                                },
                                "",
                            ),
                        )
                    }
                    "Duplicate" => {
                        dest = range.end;
                        let copies = cells[range].iter().map(Cell::copy).collect::<Vec<_>>();
                        cells.splice(dest..dest, copies);
                    }
                    "Paste cells" => {
                        cells.splice(i + 1..i + 1, clip.iter().map(Cell::copy));
                        dest = i + 1
                    }
                    "Delete" => {
                        dest = range.start;
                        cells.drain(range);
                        if cells.is_empty() {
                            cells.push(Cell::new("code", ""))
                        }
                    }
                    "Move up" if range.start > 0 => {
                        cells[range.start - 1..range.end].rotate_left(1);
                        dest -= 1
                    }
                    "Move down" if range.end < n => {
                        cells[range.start..=range.end].rotate_right(1);
                        dest += 1
                    }
                    "Split" => {
                        let mut s = cells[i].source();
                        let cursor = t
                            .editors
                            .get(&key)
                            .map(|e| e.read(cx).cursor())
                            .unwrap_or(s.len());
                        let tail = s.split_off(s.floor_char_boundary(cursor.min(s.len())));
                        cells[i].set(&s);
                        let c = Cell::new(cells[i].kind(), &tail);
                        cells.insert(i + 1, c);
                        t.editors.remove(&key);
                    }
                    "Merge" if i + 1 < n => {
                        let next = cells.remove(i + 1);
                        let s = format!("{}\n{}", cells[i].source(), next.source());
                        cells[i].set(&s);
                        t.editors.remove(&key);
                    }
                    "Code" | "Markdown" | "Raw" => {
                        for c in &mut cells[range] {
                            c.convert(&cmd.to_lowercase());
                            t.editors.remove(&c.key);
                        }
                    }
                    "Clear outputs" => {
                        for c in &mut cells[range] {
                            c.clear()
                        }
                    }
                    "Clear all outputs" => {
                        for c in cells {
                            c.clear()
                        }
                    }
                    "Toggle comment" => {
                        let s = cells[i].source();
                        let uncomment = s.lines().all(|l| l.starts_with("# "));
                        cells[i].set(
                            &s.split('\n')
                                .map(|l| {
                                    if uncomment {
                                        l.trim_start_matches("# ").to_owned()
                                    } else {
                                        format!("# {l}")
                                    }
                                })
                                .collect::<Vec<_>>()
                                .join("\n"),
                        );
                        t.editors.remove(&key);
                    }
                    _ => {}
                }
                t.refresh();
                t.jump(dest);
                self.focus.focus(w, cx);
                self.dirty(self.active, cx);
                if matches!(cmd, "Add Markdown" | "Insert above" | "Insert below") {
                    self.action("Edit", w, cx)
                }
            }
            _ => {}
        }
        cx.notify()
    }
}

fn inspect_target(source: &str, offset: usize, selection: std::ops::Range<usize>) -> (&str, &str) {
    let offset = source.floor_char_boundary(offset.min(source.len()));
    let start = source[..offset].rfind('\n').map_or(0, |i| i + 1);
    let end = source[offset..]
        .find('\n')
        .map_or(source.len(), |i| offset + i);
    let line = source[start..end].trim();
    let chosen = if !selection.is_empty() && (selection.start..=selection.end).contains(&offset) {
        source.get(selection).unwrap_or("").trim()
    } else {
        let delimiter = |c: char| !c.is_alphanumeric() && c != '_' && c != '.';
        let a = source[..offset]
            .rsplit(delimiter)
            .next()
            .unwrap_or_default()
            .len();
        let b = source[offset..]
            .split(delimiter)
            .next()
            .unwrap_or_default()
            .len();
        &source[offset - a..offset + b]
    };
    let context = if !chosen.is_empty()
        && line
            .strip_prefix(chosen)
            .is_some_and(|rest| rest.trim_start().starts_with('('))
    {
        line
    } else {
        chosen
    };
    (chosen, context)
}

#[cfg(test)]
mod tests {
    use super::inspect_target;
    #[test]
    fn select_identifier_or_call_on_current_line() {
        let s = "β = 0\nverify(pred, ref.grad)\n";
        assert_eq!(
            inspect_target(s, 9, 0..2),
            ("verify", "verify(pred, ref.grad)")
        );
        assert_eq!(
            inspect_target(s, 13, 7..13),
            ("verify", "verify(pred, ref.grad)")
        );
        assert_eq!(inspect_target(s, 22, 0..0), ("ref.grad", "ref.grad"));
        assert_eq!(inspect_target(s, 0, 0..0), ("β", "β"));
    }
}
