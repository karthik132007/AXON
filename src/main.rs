#![cfg_attr(
    all(windows, not(feature = "ui-smoke"), not(test)),
    windows_subsystem = "windows"
)]

mod commands;
#[cfg(feature = "ui-smoke")]
mod edit_smoke;
mod environments;
mod git;
mod harper;
mod kernel;
mod language;
mod lens_source;
mod live;
#[cfg(target_os = "macos")]
mod macos;
mod math;
#[cfg(feature = "ui-smoke")]
mod ml_smoke;
mod panel;
mod plots;
mod preferences;
mod project;
mod recovery;
mod rich;
#[cfg(feature = "ui-smoke")]
mod scroll_smoke;
#[cfg(feature = "ui-smoke")]
mod smoke;
mod state;
mod symbols;
mod terminal;
mod theme;
mod titlebar;
mod training;
mod ui;
#[cfg(not(axon_store))]
mod updates;
use axon_notebook::{Book, Cell, atomic, lines};
use gpui_kit::{
    component::input::{Editor, EditorState, Input, InputEvent, InputState},
    prelude::FluentBuilder,
    *,
};
use serde_json::{Value as V, json};
use state::*;
use std::{
    collections::{HashMap, HashSet},
    fs,
    path::{Path, PathBuf},
    sync::Arc,
    time::{Duration, Instant},
};

struct Prompt {
    preflight: Option<ui::preflight::Picker>,
    search: Option<project::search::Search>,
    comparison: Option<recovery::Comparison>,
    kind: String,
    field: Entity<InputState>,
    index: usize,
    options: Vec<String>,
    scroll: ScrollHandle,
}
struct Axon {
    git: git::Git,
    math: math::Math,
    markdown_cache: std::collections::VecDeque<rich::Preview>,
    viewer: Option<plots::Viewer>,
    rasters: plots::RasterCache,
    tabs: Vec<Tab>,
    active: usize,
    rendered_tab: usize,
    motion: ui::ScrollMotion,
    next_id: usize,
    dir: PathBuf,
    project: project::Project,
    session: Session,
    settings: Settings,
    prefs: Option<preferences::Preferences>,
    dock: terminal::Dock,
    terminal_focus: FocusHandle,
    pending_paste: Option<(usize, String)>,
    focus: FocusHandle,
    dialog: Option<Prompt>,
    message: String,
    side: usize,
    right: bool,
    mini: bool,
    zen: bool,
    clipboard: Vec<Cell>,
    last_d: Option<Instant>,
    drag: Option<(usize, f32, f32)>,
    find: String,
    envs: environments::Manager,
    rss: String,
    pyrefly: language::Pyrefly,
    signature: language::SignatureHelp,
    shape_target: Option<(Entity<EditorState>, u64, String)>,
    harper: harper::Harper,
    issues: Vec<V>,
    #[cfg(not(axon_store))]
    updates: updates::Updater,
}
fn default_python(s: &Settings) -> String {
    if !s.python.is_empty() {
        return s.python.clone();
    }
    std::env::var_os("VIRTUAL_ENV")
        .map(|p| kernel::venv_python(Path::new(&p)))
        .unwrap_or_else(kernel::bridge_python)
        .display()
        .to_string()
}
impl Axon {
    fn tab(&self) -> &Tab {
        &self.tabs[self.active]
    }
    fn current(&mut self) -> &mut Tab {
        &mut self.tabs[self.active]
    }
    fn should_close(&mut self, w: &mut Window, cx: &mut Context<Self>) -> bool {
        if self.prefs.is_some() {
            self.dialog = None;
            self.finish_settings("OK", w, cx);
            if self.prefs.is_some() {
                return false;
            }
        }
        if let Some(i) = self.tabs.iter().position(|t| t.dirty || t.saving) {
            self.active = i;
            self.prompt(
                "Close window",
                vec!["Save", "Discard unsaved changes and exit"]
                    .into_iter()
                    .map(String::from)
                    .collect(),
                "",
                w,
                cx,
            );
            false
        } else if self.dock.has_shells() {
            self.prompt(
                "Close window",
                vec!["Cancel".into(), "End terminal sessions and exit".into()],
                "",
                w,
                cx,
            );
            false
        } else {
            self.persist();
            true
        }
    }
    fn new(
        dir: PathBuf,
        paths: Vec<PathBuf>,
        settings: Settings,
        session: Session,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let focus = cx.focus_handle();
        focus.focus(w, cx);
        let mut this = Self {
            git: git::Git::default(),
            math: math::Math::open(),
            markdown_cache: Default::default(),
            viewer: None,
            rasters: Default::default(),
            tabs: vec![],
            active: 0,
            rendered_tab: 0,
            motion: Default::default(),
            next_id: 1,
            project: project::Project::new(&dir, &session, true, cx),
            dir,
            session,
            mini: settings.show_minimap,
            settings,
            prefs: None,
            dock: Default::default(),
            terminal_focus: cx.focus_handle(),
            pending_paste: None,
            focus,
            dialog: None,
            message: String::new(),
            side: 1,
            right: false,

            zen: false,
            clipboard: vec![],
            last_d: None,
            drag: None,
            find: String::new(),
            envs: Default::default(),
            rss: String::new(),
            pyrefly: Default::default(),
            signature: Default::default(),
            shape_target: None,
            harper: Default::default(),
            issues: vec![],
            #[cfg(not(axon_store))]
            updates: Default::default(),
        };
        for path in paths {
            #[cfg(any(windows, target_os = "macos"))]
            let path = match project::files::document_path(path, &this.project.roots) {
                Ok(path) => path,
                Err(e) => {
                    this.message = format!("Cannot resolve document path • {e}");
                    continue;
                }
            };
            match read_book(&path) {
                Ok((b, bytes)) => this.add(b, Some(path), Some(bytes)),
                Err(e) => this.message = format!("{} • {e}", ui::display_path(&path)),
            }
        }
        if this.tabs.is_empty() {
            this.add(Book::default(), None, None)
        }
        if let Some(path) = this.tab().path.clone() {
            this.project.selected = path;
        }
        this.start_pyrefly(cx);
        this.refresh_project(true, cx);
        this.refresh_branch(cx);
        let weak = cx.weak_entity();
        w.on_window_should_close(cx, move |w, cx| {
            weak.update(cx, |s, cx| s.should_close(w, cx))
                .unwrap_or(true)
        });
        cx.spawn(async move |weak, cx| {
            loop {
                cx.background_executor().timer(Duration::from_secs(3)).await;
                let Ok((pid, paths)) = weak.update(cx, |s, _| {
                    (
                        s.tab().pid,
                        s.tabs
                            .iter()
                            .filter_map(|t| {
                                Some((t.id, t.path.clone()?, t.original.clone()?, t.last_check))
                            })
                            .collect::<Vec<_>>(),
                    )
                }) else {
                    break;
                };
                let (rss, conflicts) = cx
                    .background_executor()
                    .spawn(async move {
                        #[cfg(target_os = "macos")]
                        let rss = macos::resident_kib(pid);
                        #[cfg(not(target_os = "macos"))]
                        let rss = fs::read_to_string(format!("/proc/{pid}/status"))
                            .ok()
                            .and_then(|s| {
                                s.lines()
                                    .find(|l| l.starts_with("VmRSS:"))?
                                    .split_whitespace()
                                    .nth(1)?
                                    .parse::<u64>()
                                    .ok()
                            });
                        let rss = rss.map(|n| format!("{} MB", n / 1024)).unwrap_or_default();
                        let conflicts = paths
                            .into_iter()
                            .filter(|(_, p, b, stamp)| {
                                fs::metadata(p).ok().and_then(|m| m.modified().ok()) != *stamp
                                    && fs::read(p).ok().is_none_or(|v| v != **b)
                            })
                            .map(|(id, _, _, _)| id)
                            .collect::<Vec<_>>();
                        (rss, conflicts)
                    })
                    .await;
                let _ = weak.update(cx, |s, cx| {
                    if conflicts.contains(&s.tab().id) && !s.tab().saving {
                        s.message =
                            "External changes • Compare with disk, Reload from disk or Save As"
                                .into();
                        cx.notify()
                    }
                    if s.side == 1 {
                        s.refresh_project(false, cx)
                    }
                    if s.side == 4 && s.dialog.is_none() {
                        s.refresh_git(cx);
                    } else if s.side != 4 {
                        s.refresh_branch(cx);
                    }
                    if s.rss != rss {
                        s.rss = rss;
                        cx.notify()
                    }
                });
            }
        })
        .detach();
        this
    }
    fn add(&mut self, b: Book, path: Option<PathBuf>, bytes: Option<Vec<u8>>) {
        let folds = path
            .as_ref()
            .and_then(|p| self.session.folds.get(p))
            .cloned()
            .unwrap_or_default();
        if let Some(p) = &path {
            self.session.recent.retain(|x| x != p);
            self.session.recent.insert(0, p.clone());
            self.session.recent.truncate(25);
        }
        let root = self.project_root(path.as_deref());
        let python = self
            .session
            .interpreters
            .get(&root)
            .cloned()
            .unwrap_or_else(|| default_python(&self.settings));
        self.tabs
            .push(Tab::new(self.next_id, b, path, bytes, python, folds));
        self.next_id += 1;
        self.active = self.tabs.len() - 1
    }
    fn persist(&mut self) {
        self.project.save(&mut self.session);
        self.session.open = self.tabs.iter().filter_map(|t| t.path.clone()).collect();
        for t in &self.tabs {
            if let Some(p) = &t.path {
                self.session.folds.insert(p.clone(), t.folds.clone());
            }
        }
        if let Ok(bytes) = serde_json::to_vec(&self.session) {
            let _ = atomic(&home().join("session.json"), &bytes, None);
        }
    }
    fn open(&mut self, p: PathBuf, cx: &mut Context<Self>) {
        #[cfg(any(windows, target_os = "macos"))]
        let p = match project::files::document_path(p, &self.project.roots) {
            Ok(path) => path,
            Err(e) => {
                self.message = format!("Cannot resolve document path • {e}");
                cx.notify();
                return;
            }
        };
        if let Some(i) = self.tabs.iter().position(|t| t.path.as_ref() == Some(&p)) {
            self.active = i;
            self.reveal_tab(cx);
            cx.notify();
            return;
        }
        if p.is_dir() {
            self.set_folder(p, false, cx);
            return;
        }
        if !self.project.loading.insert(p.clone()) {
            return;
        }
        cx.spawn(async move |weak, cx| {
            let r = cx
                .background_executor()
                .spawn(async move { (read_book(&p), p) })
                .await;
            let _ = weak.update(cx, |s, cx| {
                s.project.loading.remove(&r.1);
                match r {
                    (Ok((b, bytes)), path) => {
                        if s.tabs.len() == 1
                            && s.tab().path.is_none()
                            && s.tab().rev == 0
                            && s.tab().tx.is_none()
                            && s.tab().book.cells.len() == 1
                            && s.tab().book.cells[0].source().is_empty()
                        {
                            s.tabs.clear();
                        }
                        s.add(b, Some(path), Some(bytes));
                        s.reveal_tab(cx);
                        s.message.clear()
                    }
                    (Err(e), _) => s.message = e.to_string(),
                }
                cx.notify()
            });
        })
        .detach()
    }
    fn dirty(&mut self, index: usize, cx: &mut Context<Self>) {
        let t = &mut self.tabs[index];
        t.rev += 1;
        t.shape_errors.clear();
        t.dirty = true;
        let (id, rev) = (t.id, t.rev);
        let delay = self.settings.autosave_ms;
        cx.spawn(async move |weak, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(if delay == 0 {
                    1500
                } else {
                    delay.max(200)
                }))
                .await;
            let _ = weak.update(cx, |s, cx| {
                if let Some(i) = s
                    .tabs
                    .iter()
                    .position(|t| t.id == id && t.rev == rev && t.dirty && !t.saving)
                {
                    let target = if delay > 0 {
                        s.tabs[i].path.clone()
                    } else {
                        None
                    };
                    s.write(i, target, false, false, cx);
                }
            });
        })
        .detach()
    }
    fn write(
        &mut self,
        i: usize,
        target: Option<PathBuf>,
        export: bool,
        strip: bool,
        cx: &mut Context<Self>,
    ) {
        let t = &mut self.tabs[i];
        if t.saving {
            return;
        }
        let snapshot = t.snapshot.clone();
        let path = target.clone().unwrap_or_else(|| snapshot.clone());
        let (id, rev, book) = (t.id, t.rev, t.book.clone());
        let text = t.is_text();
        let original = t.original.clone();
        if target.is_some() && !export && !strip && text == project::files::notebook(&path) {
            self.message = "Choose an extension matching this file type".into();
            return;
        }
        let expected = if t.path.as_ref() == Some(&path) {
            t.original.clone()
        } else {
            None
        };
        if expected.is_some() && !t.dirty && !export && !strip {
            self.message = "Already saved".into();
            return;
        }
        if target.is_some() && (expected.is_none() || export || strip) && path.exists() {
            self.message = "File already exists • Choose another name".into();
            return;
        }
        t.saving = true;
        let named = target.is_some();
        let expected_new = expected.is_none();
        cx.spawn(async move |weak, cx| {
            let result = cx
                .background_executor()
                .spawn(async move {
                    let bytes = if text && !export && !strip {
                        project::files::text_bytes(&book, original.as_deref().map(Vec::as_slice))
                    } else if export {
                        book.script().into_bytes()
                    } else {
                        book.encode(strip)?
                    };
                    if named && !export && !strip {
                        atomic(&snapshot, &bytes, None)?;
                    }
                    if named && expected.is_none() {
                        axon_notebook::create_new(&path, &bytes)?;
                    } else {
                        atomic(&path, &bytes, expected.as_ref().map(|v| v.as_slice()))?;
                    }
                    if named && !export && !strip {
                        let _ = fs::remove_file(&snapshot);
                    }
                    Ok::<_, anyhow::Error>(bytes)
                })
                .await;
            let _ = weak.update(cx, |s, cx| {
                if let Some(i) = s.tabs.iter().position(|t| t.id == id) {
                    let t = &mut s.tabs[i];
                    t.saving = false;
                    match result {
                        Ok(bytes) => {
                            if let Some(p) = target {
                                s.message = format!("Saved {}", ui::display_path(&p));
                                if !export && !strip {
                                    t.last_check =
                                        fs::metadata(&p).ok().and_then(|m| m.modified().ok());
                                    if t.path.as_ref() != Some(&p) {
                                        t.snapshot = recovery::snapshot(Some(&p));
                                    }
                                    t.path = Some(p);
                                    t.original = Some(Arc::new(bytes));
                                    t.dirty = t.rev != rev;
                                }
                            }
                        }
                        Err(e) => s.message = format!("Save failed • {e}"),
                    }
                    if t.rev != rev {
                        s.dirty(i, cx)
                    }
                    if named && expected_new {
                        s.refresh_project(false, cx)
                    }
                    cx.notify();
                }
            });
        })
        .detach();
    }
    fn send(&mut self, mut m: V, cx: &mut Context<Self>) {
        let t = self.current();
        if t.tx.is_none() {
            let dir = t
                .path
                .as_deref()
                .and_then(Path::parent)
                .map(Path::to_path_buf);
            let id = t.id;
            let generation = t.generation;
            let (tx, inbox) = kernel::launch(dir.unwrap_or_else(|| self.dir.clone()));
            self.current().tx = Some(tx);
            cx.spawn(async move |weak, cx| {
                while let Ok(msg) = inbox.recv().await {
                    if !weak
                        .update(cx, |s, cx| {
                            let Some(i) = s
                                .tabs
                                .iter()
                                .position(|t| t.id == id && t.generation == generation)
                            else {
                                return false;
                            };
                            if let Some(e) = msg["message"].as_str() {
                                s.message = e.into()
                            }
                            if msg["event"] == "lens"
                                && msg["automatic"] == true
                                && msg["data"]["preflight"]["ok"] != true
                                && let Some(cell) = s.tabs[i]
                                    .book
                                    .cells
                                    .iter()
                                    .position(|c| msg["key"] == c.key)
                            {
                                s.tabs[i].jump(cell);
                                if i == s.active {
                                    s.right = true;
                                    s.zen = false;
                                }
                            }
                            if msg["event"] == "lens"
                                && (msg["data"]["trace"].is_array()
                                    || msg["data"]["object"].is_object()
                                    || msg["data"]["ml"].is_object())
                                && i == s.active
                            {
                                s.right = true
                            }
                            let done = msg["event"] == "done";
                            if matches!(
                                msg["event"].as_str(),
                                Some("warning" | "cancelled" | "crash")
                            ) {
                                s.tabs[i].queue.clear();
                                s.tabs[i].inflight = None;
                            }
                            if s.tabs[i].event(msg) {
                                s.dirty(i, cx)
                            }
                            if done {
                                s.tabs[i].inflight = None;
                                s.pump(i, cx)
                            }
                            cx.notify();
                            true
                        })
                        .unwrap_or(false)
                    {
                        break;
                    }
                }
                let _ = weak.update(cx, |s, cx| {
                    if let Some(t) = s
                        .tabs
                        .iter_mut()
                        .find(|t| t.id == id && t.generation == generation)
                    {
                        t.tx = None;
                        // EOF without a final event must not leave pump() stuck
                        // behind a cell that can never finish. Never replay it.
                        if t.inflight.is_some() {
                            s.message = "Kernel disconnected during execution. Check the cell before running it again.".into();
                        }
                        t.event(json!({"event":"crash"}));
                        cx.notify()
                    }
                });
            })
            .detach();
        }
        let t = self.tab();
        m["v"] = json!(1);
        m["python"] = json!(t.python);
        if m["cmd"] == "run" {
            if m["mode"] == "live" {
                m["cell"] = json!(t.current + 1);
                if self.settings.run_history {
                    m["live_dir"] = json!(live::folder(t));
                }
            }
            if self.settings.run_history {
                m["history"] = json!(home().join("run-history"));
                m["notebook"] = json!(t.path);
            }
            if let Some(names) = m["key"].as_str().and_then(|k| t.lens.study.guards.get(k)) {
                m["guard"] = json!(names);
            }
        }
        m["plot_style"] = match self.settings.plot_style.as_str() {
            "Library defaults" => json!(false),
            "Match editor" => {
                let p = theme::palette();
                let hex = |v: u32| format!("#{v:06x}");
                json!({"canvas":hex(p.side),"text":hex(p.text),"grid":hex(p.comment),"series":[hex(p.blue),hex(p.purple),hex(p.green),hex(p.gold),hex(p.red),hex(p.cyan)]})
            }
            _ => json!("ember"),
        };
        if m.get("key").is_none() {
            m["key"] = json!(
                t.book
                    .cells
                    .get(t.current)
                    .map(|c| c.key.as_str())
                    .unwrap_or("")
            )
        }
        if let Err(e) = t.tx.as_ref().unwrap().try_send(m) {
            let t = self.current();
            if t.inflight.is_some() && t.running.is_empty() {
                t.state = if t.pid == 0 { "Offline" } else { "Idle" }.into();
            }
            t.inflight = None;
            t.queue.clear();
            self.message = format!("Kernel queue • {e}")
        }
    }
}
fn read_book(path: &Path) -> anyhow::Result<(Book, Vec<u8>)> {
    project::files::read_document(path)
}
fn scroll_test(
    view: Entity<Axon>,
    w: &mut Window,
    mut ticks: Vec<Instant>,
    total: usize,
    wheel: bool,
) {
    w.on_next_frame(move |w, cx| {
        let frame = ticks.len();
        ticks.push(Instant::now());
        if frame == total {
            eprintln!(
                "{total} scroll callbacks in {:.3}s, end item {}, resident editors {}",
                (ticks[frame] - ticks[0]).as_secs_f64(),
                view.read(cx).tab().list.logical_scroll_top().item_ix,
                view.read(cx).tab().editors.len()
            );
            let mut intervals: Vec<_> = ticks.windows(2).map(|t| t[1] - t[0]).collect();
            let worst = intervals.iter().enumerate().max_by_key(|(_, t)| *t).unwrap().0;
            intervals.sort_unstable();
            eprintln!(
                "Scroll intervals p50 {:?}, p95 {:?}, refresh {:?}, active {}, power {:?}, GPU {:?}, scale {}",
                intervals[frame.div_ceil(2) - 1],
                intervals[(frame * 95).div_ceil(100) - 1],
                w.refresh_interval(cx),
                w.is_window_active(),
                cx.power_mode(),
                w.gpu_specs().map(|s| s.device_name),
                w.scale_factor(),
            );
            let late = intervals.iter()
                .filter(|t| **t > Duration::from_secs_f64(1.0 / 60.0))
                .count();
            eprintln!("Scroll intervals p99 {:?}, worst {:?} at interval {worst}, over 16.67 ms {late}/{total}", intervals[(frame * 99).div_ceil(100)-1], intervals[frame-1]);
            cx.quit();
            return;
        }
        if wheel {
            use gpui_kit::InputEvent as _;
            let position = view.read(cx).tab().list.viewport_bounds().center();
            if frame == 0 {
                w.dispatch_event(MouseMoveEvent { position, ..Default::default() }.to_platform_input(), cx);
            }
            w.dispatch_event(ScrollEvent {
                position,
                delta: ScrollDelta::Pixels(point(px(0.), px(-60.))),
                ..Default::default()
            }.to_platform_input(), cx);
        } else {
            view.update(cx, |s, cx| {
                s.tab().list.scroll_by(px(60.));
                cx.notify()
            });
        }
        scroll_test(view, w, ticks, total, wheel);
    });
}
fn main() {
    #[cfg(not(axon_store))]
    if updates::handle_worker() {
        return;
    }
    let now = Instant::now();
    tracing_subscriber::fmt()
        .with_max_level(tracing::Level::ERROR)
        .init();
    let arg = std::env::args_os()
        .nth(1)
        .map(PathBuf::from)
        .map(|p| std::path::absolute(&p).unwrap_or(p));
    let mut session = Session::load();
    if arg.is_some() {
        session.roots.clear();
        session.expanded.clear();
    }
    let dir = arg
        .as_ref()
        .map(|p| {
            if p.is_dir() {
                p.clone()
            } else {
                p.parent().unwrap_or(p).into()
            }
        })
        .or_else(|| session.roots.iter().find(|p| p.is_dir()).cloned())
        .unwrap_or_else(|| {
            // Start menu activation may inherit WindowsApps or System32.
            #[cfg(axon_store)]
            if let Some(home) = std::env::home_dir() {
                return home;
            }
            #[cfg(target_os = "macos")]
            if macos::contents().is_some()
                && let Some(home) = std::env::home_dir()
            {
                return home;
            }
            std::env::current_dir().unwrap()
        });
    let dir = dir.canonicalize().unwrap_or(dir);
    let mut settings = Settings::load();

    let paths = match arg {
        Some(p) if !p.is_dir() => vec![p],
        Some(_) => vec![],
        None => session.open.clone(),
    };
    application()
        .with_assets(gpui_kit::assets::AllAssets)
        .run(move |cx| {
            gpui_kit::init(cx);
            #[cfg(target_os = "macos")]
            macos::install_menu(cx);
            component::Theme::change(component::ThemeMode::Dark, None, cx);
            theme::install(cx);
            if settings.font_family != theme::FONT
                && !cx
                    .text_system()
                    .all_font_names()
                    .contains(&settings.font_family)
            {
                settings.font_family = theme::FONT.into();
            }
            theme::apply(&settings, cx);
            let bounds = Bounds::centered(None, size(px(1280.), px(800.)), cx);
            let opts = WindowOptions {
                app_id: Some("axon".into()),
                // Wheel scrolling can target a visible window without keyboard
                // focus. Keep the default power-saving and thermal limits.
                inactive_frame_interval: None,
                #[cfg(target_os = "linux")]
                icon: ui::window_icon(),
                window_bounds: Some(WindowBounds::Windowed(bounds)),
                titlebar: Some(TitlebarOptions {
                    title: Some("AXON".into()),
                    appears_transparent: cfg!(windows),
                    ..Default::default()
                }),
                ..Default::default()
            };
            cx.on_window_closed(|cx, _| {
                if cx.windows().is_empty() {
                    cx.quit()
                }
            })
            .detach();
            gpui_kit::open_window(opts, cx, move |w, cx| {
                if let Ok(seconds) = std::env::var("AXON_SMOKE_SECONDS") {
                    #[cfg(all(target_os = "macos", feature = "ui-smoke"))]
                    smoke::draw_while_occluded(w, cx);
                    w.on_next_frame(move |_, _| {
                        eprintln!("First frame callback {:?}", now.elapsed())
                    });
                    let secs = seconds.parse().unwrap_or(4);
                    cx.spawn(async move |cx| {
                        cx.background_executor()
                            .timer(Duration::from_secs(secs))
                            .await;
                        cx.update(|cx| cx.quit());
                    })
                    .detach()
                }
                cx.activate(true);
                let view = cx.new(|cx| Axon::new(dir, paths, settings, session, w, cx));
                #[cfg(not(axon_store))]
                view.update(cx, |s, cx| s.start_update_checks(w, cx));
                if std::env::var_os("AXON_PROFILE_SCROLL").is_some() {
                    let total = std::env::var("AXON_SCROLL_FRAMES")
                        .ok()
                        .and_then(|v| v.parse::<usize>().ok())
                        .unwrap_or(120)
                        .clamp(1, 1800);
                    let window_view = view.clone();
                    let ticks = Vec::with_capacity(total + 1);
                    if std::env::var("AXON_PROFILE_SCROLL").as_deref() == Ok("wheel") {
                        // Input needs a laid-out viewport. Report the cold direct-scroll
                        // benchmark separately so first-frame work stays visible.
                        w.spawn(cx, async move |cx| {
                            cx.background_executor().timer(Duration::from_secs(1)).await;
                            let _ =
                                cx.update(|w, _| scroll_test(window_view, w, ticks, total, true));
                        })
                        .detach();
                    } else {
                        scroll_test(window_view, w, ticks, total, false);
                    }
                }
                #[cfg(feature = "ui-smoke")]
                if std::env::var_os("AXON_LIVE_TEST").is_some() {
                    live::smoke(view.clone(), w, cx);
                }
                #[cfg(feature = "ui-smoke")]
                if std::env::var_os("AXON_PLOTS_TEST").is_some() {
                    environments::smoke(view.clone(), w, cx);
                }
                #[cfg(feature = "ui-smoke")]
                if std::env::var_os("AXON_SCROLL_TEST").is_some() {
                    scroll_smoke::start(view.clone(), w, cx)
                }
                #[cfg(feature = "ui-smoke")]
                if std::env::var_os("AXON_EDIT_TEST").is_some() {
                    edit_smoke::start(view.clone(), w, cx)
                }
                #[cfg(feature = "ui-smoke")]
                if std::env::var_os("AXON_GIT_TEST").is_some() {
                    git::smoke::start(view.clone(), w, cx);
                }
                #[cfg(feature = "ui-smoke")]
                if std::env::var_os("AXON_PROJECT_TEST").is_some() {
                    project::smoke::start(view.clone(), w, cx);
                }
                #[cfg(feature = "ui-smoke")]
                if std::env::var_os("AXON_ML_TEST").is_some() {
                    ml_smoke::start(view.clone(), w, cx);
                }
                #[cfg(feature = "ui-smoke")]
                if std::env::var_os("AXON_RUN_TEST").is_some() {
                    smoke::start(view.clone(), w, cx);
                }
                #[cfg(feature = "ui-smoke")]
                if std::env::var_os("AXON_TERMINAL_TEST").is_some() {
                    terminal::smoke(view.clone(), w, cx)
                }
                view
            })
            .detach_and_log_err(cx);
        });
}
