//! A real PTY and Alacritty VT state machine per shell. Only the UI owns Sessions.
use super::*;
use alacritty_terminal::{
    Term,
    event::{Event, EventListener, WindowSize},
    event_loop::{EventLoop, EventLoopSender, Msg},
    grid::{Dimensions, Scroll},
    index::{Column, Direction, Line, Point as GridPoint, Side},
    selection::{Selection, SelectionType},
    sync::FairMutex,
    term::{Config, TermMode, search::RegexSearch, test::TermSize},
    tty,
};
use std::{
    borrow::Cow,
    cell::Cell as LocalCell,
    rc::Rc,
    sync::{
        Mutex, OnceLock,
        atomic::{AtomicBool, Ordering},
    },
};
mod keys;
mod view;

#[derive(Clone)]
struct Proxy {
    redraw: async_channel::Sender<()>,
    sender: Arc<OnceLock<EventLoopSender>>,
    exited: Arc<AtomicBool>,
    title: Arc<Mutex<String>>,
    size: Arc<Mutex<WindowSize>>,
    colors: Arc<Mutex<theme::Palette>>,
}
impl EventListener for Proxy {
    fn send_event(&self, event: Event) {
        let write = |data: String| {
            if let Some(tx) = self.sender.get() {
                let _ = tx.send(Msg::Input(Cow::Owned(data.into_bytes())));
            }
        };
        match event {
            Event::PtyWrite(s) => return write(s),
            Event::TextAreaSizeRequest(f) => return write(f(*self.size.lock().unwrap())),
            Event::ColorRequest(index, f) => {
                let c = view::indexed(index, *self.colors.lock().unwrap());
                return write(f(alacritty_terminal::vte::ansi::Rgb {
                    r: (c >> 16) as u8,
                    g: (c >> 8) as u8,
                    b: c as u8,
                }));
            }
            Event::Exit | Event::ChildExit(_) => self.exited.store(true, Ordering::Release),
            Event::Title(s) => {
                *self.title.lock().unwrap() =
                    s.chars().filter(|c| !c.is_control()).take(64).collect()
            }
            Event::ResetTitle => self.title.lock().unwrap().clear(),
            Event::Wakeup | Event::Bell => {}
            // Never grant terminal escape sequences access to the system clipboard.
            _ => return,
        }
        let _ = self.redraw.try_send(());
    }
}

#[derive(Clone, Copy, Default)]
struct Geometry {
    origin: Point<Pixels>,
    width: f32,
    height: f32,
}
struct Session {
    id: usize,
    group: usize,
    shell: String,
    weight: f32,
    term: Arc<FairMutex<Term<Proxy>>>,
    proxy: Proxy,
    geometry: Rc<LocalCell<Geometry>>,
    wheel: LocalCell<f32>,
}
impl Drop for Session {
    fn drop(&mut self) {
        if let Some(sender) = self.proxy.sender.get() {
            let _ = sender.send(Msg::Shutdown);
        }
    }
}
impl Session {
    fn start(
        id: usize,
        group: usize,
        cfg: &Settings,
        dir: &Path,
        interpreter: Option<&String>,
    ) -> anyhow::Result<(Self, async_channel::Receiver<()>)> {
        let (redraw, rx) = async_channel::bounded(1);
        let size = WindowSize {
            num_lines: 14,
            num_cols: 100,
            cell_width: 8,
            cell_height: 20,
        };
        let proxy = Proxy {
            redraw,
            sender: Default::default(),
            exited: Default::default(),
            title: Default::default(),
            size: Arc::new(Mutex::new(size)),
            colors: Arc::new(Mutex::new(theme::palette())),
        };
        let shell = if cfg.shell.is_empty() {
            #[cfg(windows)]
            {
                std::env::var("COMSPEC").unwrap_or_else(|_| "cmd.exe".into())
            }
            #[cfg(not(windows))]
            {
                std::env::var("SHELL").unwrap_or_else(|_| "/bin/sh".into())
            }
        } else {
            cfg.shell.clone()
        };
        // cmd.exe treats verbatim drive paths as UNC and changes to the Windows directory.
        #[cfg(windows)]
        let dir = dunce::simplified(dir);
        let mut opts = tty::Options {
            shell: Some(tty::Shell::new(shell.clone(), vec![])),
            working_directory: Some(dir.to_owned()),
            env: HashMap::from([
                ("TERM".into(), "xterm-256color".into()),
                ("COLORTERM".into(), "truecolor".into()),
                ("TERM_PROGRAM".into(), "AXON".into()),
            ]),
            drain_on_exit: true,
            #[cfg(windows)]
            escape_args: true,
        };
        if let Some(bin) = interpreter.and_then(|exe| Path::new(exe).parent())
            && let Some(prefix) = bin.parent()
            && prefix.join("pyvenv.cfg").is_file()
        {
            opts.env
                .insert("VIRTUAL_ENV".into(), prefix.display().to_string());
            let separator = if cfg!(windows) { ';' } else { ':' };
            opts.env.insert(
                "PATH".into(),
                format!(
                    "{}{separator}{}",
                    bin.display(),
                    std::env::var("PATH").unwrap_or_default()
                ),
            );
        }
        #[cfg(axon_store)]
        {
            // Preserve the selected venv ahead of the Store tools. ConPTY
            // inherits these paths only in this terminal and its children.
            let root = kernel::store_root();
            let path = opts.env.entry("PATH".into()).or_insert_with(|| {
                let python = root.join("python");
                format!(
                    "{};{};{}",
                    python.display(),
                    python.join("Scripts").display(),
                    std::env::var("PATH").unwrap_or_default()
                )
            });
            path.push_str(&format!(";{}", root.join("lib/axon").display()));
        }
        let pty = tty::new(&opts, size, 0)?;
        let term = Arc::new(FairMutex::new(Term::new(
            Config {
                osc52: alacritty_terminal::term::Osc52::Disabled,
                scrolling_history: cfg.scrollback.min(100_000),
                ..Default::default()
            },
            &TermSize::new(100, 14),
            proxy.clone(),
        )));
        let io = EventLoop::new(term.clone(), proxy.clone(), pty, true, false)?;
        let _ = proxy.sender.set(io.channel());
        io.spawn();
        let shell = Path::new(&shell)
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
        Ok((
            Self {
                id,
                group,
                shell,
                weight: 1.,
                term,
                proxy,
                geometry: Default::default(),
                wheel: Default::default(),
            },
            rx,
        ))
    }
    fn exited(&self) -> bool {
        self.proxy.exited.load(Ordering::Acquire)
    }
    fn write(&self, data: Vec<u8>) {
        if let Some(tx) = self.proxy.sender.get() {
            let _ = tx.send(Msg::Input(Cow::Owned(data)));
        }
    }
    fn input(&self, data: Vec<u8>) {
        let mut t = self.term.lock();
        t.selection = None;
        if t.grid().display_offset() > 0 {
            t.scroll_display(Scroll::Bottom)
        }
        drop(t);
        self.write(data)
    }
    fn find(&self, query: &str) -> bool {
        if query.is_empty() {
            return false;
        }
        let Ok(mut regex) = RegexSearch::new(&regex::escape(query)) else {
            return false;
        };
        let mut t = self.term.lock();
        let start = t
            .renderable_content()
            .selection
            .map(|s| {
                s.start
                    .sub(&*t, alacritty_terminal::index::Boundary::None, 1)
            })
            .unwrap_or_else(|| GridPoint::new(t.bottommost_line(), t.last_column()));
        let Some(found) = t.search_next(&mut regex, start, Direction::Left, Side::Right, None)
        else {
            return false;
        };
        t.scroll_to_point(*found.start());
        let mut sel = Selection::new(SelectionType::Simple, *found.start(), Side::Left);
        sel.update(*found.end(), Side::Right);
        t.selection = Some(sel);
        true
    }
}
#[derive(Default)]
pub struct Dock {
    sessions: Vec<Session>,
    active: usize,
    next: usize,
    pub visible: bool,
    pub expanded: bool,
    query: String,
    zoom: f32,
    splitter: Option<(usize, usize, f32, f32, f32, f32)>,
}
impl Dock {
    pub fn resize_panes(&mut self, e: &MouseMoveEvent) -> bool {
        let Some((a, b, origin, unit, start, combined)) = self.splitter else {
            return false;
        };
        if e.pressed_button != Some(MouseButton::Left) {
            self.splitter = None;
            return false;
        }
        let min = (108. / unit).min(combined * 0.45);
        let next = (start + (f32::from(e.position.x) - origin) / unit).clamp(min, combined - min);
        for pane in &mut self.sessions {
            if pane.id == a {
                pane.weight = next
            }
            if pane.id == b {
                pane.weight = combined - next
            }
        }
        true
    }
    pub fn end_resize(&mut self) {
        self.splitter = None;
    }
    pub fn has_shells(&self) -> bool {
        self.sessions.iter().any(|s| !s.exited())
    }

    fn current(&self) -> Option<&Session> {
        self.sessions.iter().find(|s| s.id == self.active)
    }
    fn group(&self) -> usize {
        self.current().map_or(0, |s| s.group)
    }
    fn close(&mut self) {
        let g = self.group();
        self.sessions.retain(|s| s.id != self.active);
        if let Some(other) = self
            .sessions
            .iter()
            .find(|s| s.group == g)
            .or(self.sessions.last())
        {
            self.active = other.id
        } else {
            self.visible = false;
            self.expanded = false;
        }
    }
}

impl Axon {
    pub fn shell_here(&mut self, dir: PathBuf, w: &mut Window, cx: &mut Context<Self>) {
        self.start_in(false, dir, cx);
        if self.dock.visible {
            self.terminal_focus.focus(w, cx);
            self.current().editing = false;
        }
    }
    fn new_shell(&mut self, split: bool, cx: &mut Context<Self>) {
        self.start_in(split, self.dir.clone(), cx)
    }
    fn start_in(&mut self, split: bool, dir: PathBuf, cx: &mut Context<Self>) {
        self.dock.next += 1;
        let id = self.dock.next;
        let group = if split && self.dock.current().is_some() {
            self.dock.group()
        } else {
            id
        };
        match Session::start(
            id,
            group,
            &self.settings,
            &dir,
            self.session
                .interpreters
                .get(&self.project_root(Some(&dir))),
        ) {
            Err(e) => self.message = format!("Cannot open shell • {e}"),
            Ok((s, rx)) => {
                self.dock.sessions.push(s);
                self.dock.active = id;
                self.dock.visible = true;
                cx.spawn(async move |weak, cx| {
                    while rx.recv().await.is_ok() {
                        cx.background_executor()
                            .timer(Duration::from_millis(12))
                            .await;
                        if !weak
                            .update(cx, |s, cx| {
                                let Some(session) =
                                    s.dock.sessions.iter().find(|session| session.id == id)
                                else {
                                    return false;
                                };
                                if s.dock.visible && s.dock.group() == session.group {
                                    cx.notify()
                                }
                                !session.exited()
                            })
                            .unwrap_or(false)
                        {
                            break;
                        }
                    }
                })
                .detach();
            }
        }
    }
    pub fn terminal_action(&mut self, cmd: &str, w: &mut Window, cx: &mut Context<Self>) {
        match cmd {
            "Terminal" => {
                if self.dock.visible {
                    self.dock.visible = false
                } else if self.dock.sessions.is_empty() {
                    self.new_shell(false, cx)
                } else {
                    self.dock.visible = true
                }
            }
            "New terminal" | "Split terminal" => self.new_shell(cmd == "Split terminal", cx),
            "Maximize terminal" => {
                if self.dock.sessions.is_empty() {
                    self.new_shell(false, cx)
                }
                if !self.dock.sessions.is_empty() {
                    self.dock.visible = true;
                    self.dock.expanded = !self.dock.expanded
                }
            }
            "Select all terminal text" => {
                if let Some(s) = self.dock.current() {
                    let mut t = s.term.lock();
                    let mut sel = Selection::new(
                        SelectionType::Simple,
                        GridPoint::new(t.topmost_line(), Column(0)),
                        Side::Left,
                    );
                    sel.update(
                        GridPoint::new(t.bottommost_line(), t.last_column()),
                        Side::Right,
                    );
                    t.selection = Some(sel);
                }
            }
            "Terminal actions" => {
                self.prompt(
                    cmd,
                    [
                        "Copy terminal",
                        "Paste terminal",
                        "Select all terminal text",
                        "Find in terminal",
                        "Split terminal",
                        "Clear terminal",
                        "Kill terminal",
                    ]
                    .into_iter()
                    .map(String::from)
                    .collect(),
                    "",
                    w,
                    cx,
                );
                return;
            }
            "Kill terminal" => self.dock.close(),
            "Find in terminal" => {
                if self.dock.current().is_some() {
                    self.prompt(cmd, vec![], &self.dock.query.clone(), w, cx);
                }
                return;
            }
            "Clear terminal" => {
                if let Some(s) = self.dock.current() {
                    s.term.lock().grid_mut().clear_history();
                    s.input(vec![12])
                }
            }
            "Copy terminal" => {
                if let Some(text) = self
                    .dock
                    .current()
                    .and_then(|s| s.term.lock().selection_to_string())
                {
                    cx.write_to_clipboard(ClipboardItem::new_string(text))
                }
            }
            "Paste terminal" => {
                if let Some(s) = self.dock.current()
                    && let Some(text) = cx.read_from_clipboard().and_then(|clip| clip.text())
                {
                    let bracketed = s.term.lock().mode().contains(TermMode::BRACKETED_PASTE);
                    if !bracketed && text.contains(['\r', '\n']) {
                        self.pending_paste = Some((s.id, text));
                        self.prompt(
                            "Paste multiple lines?",
                            vec!["Cancel".into(), "Paste into shell".into()],
                            "",
                            w,
                            cx,
                        );
                        return;
                    }
                    s.input(keys::paste(&text, bracketed))
                }
            }
            _ => {}
        }
        if self.dock.visible {
            self.terminal_focus.focus(w, cx);
            self.current().editing = false;
        } else {
            self.focus.focus(w, cx);
        }
        cx.notify()
    }
    pub fn terminal_submit(
        &mut self,
        kind: &str,
        value: String,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if kind == "Find in terminal" {
            self.dock.query = value;
            if !self
                .dock
                .current()
                .is_some_and(|s| s.find(&self.dock.query))
            {
                self.message = "No terminal matches".into();
            }
        } else if let Some((id, text)) = self.pending_paste.take()
            && value == "Paste into shell"
            && let Some(s) = self.dock.current().filter(|s| s.id == id)
        {
            s.input(keys::paste(&text, false))
        }
        self.terminal_focus.focus(w, cx);
    }
    pub fn terminal_key(
        &mut self,
        e: &KeyDownEvent,
        key: &str,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let focused = self.dock.visible && self.terminal_focus.is_focused(w);
        let cmd = match key {
            "ctrl-`" | "ctrl-j" => "Terminal",
            "ctrl-shift-`" | "ctrl-shift-~" => "New terminal",
            _ if !focused => return false,
            #[cfg(target_os = "macos")]
            "ctrl-c" if e.keystroke.modifiers.platform => "Copy terminal",
            #[cfg(target_os = "macos")]
            "ctrl-v" if e.keystroke.modifiers.platform => "Paste terminal",
            "ctrl-shift-c" => "Copy terminal",
            "ctrl-shift-v" | "shift-insert" => "Paste terminal",
            "ctrl-shift-f" => "Find in terminal",
            "ctrl-shift-p" | "f1" => "Commands",
            "ctrl-shift-e" => "Focus explorer",
            "ctrl-," => "Settings",
            "ctrl-1" => "Edit",
            "ctrl-shift-5" | "ctrl-shift-%" => "Split terminal",
            "ctrl-shift-w" => "Kill terminal",
            "ctrl-shift-k" => "Clear terminal",
            "ctrl-shift-a" => "Select all terminal text",
            _ => "",
        };
        if !cmd.is_empty() {
            self.action(cmd, w, cx)
        } else if matches!(key, "ctrl-pageup" | "ctrl-pagedown") {
            let all = &self.dock.sessions;
            if let Some(i) = all.iter().position(|s| s.id == self.dock.active) {
                let d = if key == "ctrl-pageup" {
                    all.len() - 1
                } else {
                    1
                };
                self.dock.active = all[(i + d) % all.len()].id;
            }
        } else if let Some(s) = self.dock.current() {
            match key {
                "ctrl-=" | "ctrl-+" | "ctrl-shift-+" => {
                    self.dock.zoom = (self.dock.zoom + 1.).min(12.)
                }
                "ctrl--" => self.dock.zoom = (self.dock.zoom - 1.).max(-8.),
                "ctrl-0" => self.dock.zoom = 0.,
                "shift-pageup" => s.term.lock().scroll_display(Scroll::PageUp),
                "shift-pagedown" => s.term.lock().scroll_display(Scroll::PageDown),
                "shift-home" => s.term.lock().scroll_display(Scroll::Top),
                "shift-end" => s.term.lock().scroll_display(Scroll::Bottom),
                "f3" => {
                    s.find(&self.dock.query);
                }
                "enter" if s.exited() => {
                    self.dock.close();
                    self.new_shell(false, cx);
                }
                _ => {
                    let mode = *s.term.lock().mode();
                    if let Some(bytes) = keys::encode(&e.keystroke, mode) {
                        s.input(bytes)
                    }
                }
            }
        }
        cx.stop_propagation();
        w.prevent_default();
        cx.notify();
        true
    }
}

#[cfg(any(test, feature = "ui-smoke"))]
impl Session {
    fn screen(&self) -> String {
        let t = self.term.lock();
        t.bounds_to_string(
            GridPoint::new(Line(0), Column(0)),
            GridPoint::new(t.bottommost_line(), t.last_column()),
        )
    }
}

#[cfg(feature = "ui-smoke")]
pub fn smoke(view: Entity<Axon>, w: &mut Window, cx: &mut App) {
    w.spawn(cx, async move |cx| {
        let delay = |ms| Duration::from_millis(ms);
        cx.background_executor().timer(delay(800)).await;
        cx.update(|w, cx| {
            w.dispatch_keystroke(Keystroke::parse("ctrl-`").unwrap(), cx);
        })
        .unwrap();
        cx.background_executor().timer(delay(1200)).await;
        cx.update(|w, cx| {
            assert!(view.read(cx).dock.visible);
            #[cfg(windows)]
            let keys = ["c", "d", "enter"];
            #[cfg(not(windows))]
            let keys = ["p", "w", "d", "enter"];
            for key in keys {
                w.dispatch_keystroke(Keystroke::parse(key).unwrap(), cx);
            }
        })
        .unwrap();
        cx.background_executor().timer(delay(950)).await;
        cx.update(|w, cx| {
            let s = view.read(cx);
            let first = s.dock.current().unwrap();
            #[cfg(windows)]
            let cwd = dunce::simplified(&s.dir);
            #[cfg(not(windows))]
            let cwd = &s.dir;
            assert!(
                first.screen().contains(cwd.to_str().unwrap()),
                "pwd failed: {:?}",
                first.screen()
            );
            assert!(!s.tab().dirty);
            first.input(b"python --version\r".to_vec());
            w.dispatch_keystroke(Keystroke::parse("ctrl-shift-5").unwrap(), cx);
        })
        .unwrap();
        cx.background_executor().timer(delay(1000)).await;
        cx.update(|w, cx| {
            view.update(cx, |s, cx| {
                assert_eq!(s.dock.sessions.len(), 2);
                assert_eq!(s.dock.sessions[0].group, s.dock.sessions[1].group);
                let first = &s.dock.sessions[0];
                let columns = first.term.lock().columns();
                assert!(columns > 10 && columns < 90, "split is {columns} columns");
                let other = s.dock.current().unwrap();
                #[cfg(windows)]
                other.input(b"dir /b\r".to_vec());
                #[cfg(not(windows))]
                other.input(b"ls -1\r".to_vec());
                assert_eq!(s.settings.theme, theme::DEFAULT_THEME);
                s.action("Color theme", w, cx);
                s.submit(Some("Ayu Dark".into()), w, cx);
                assert_eq!(s.settings.theme, "Ayu Dark");
                assert_eq!(theme::palette().accent, 0xe6b450);
                assert_eq!(view::indexed(3, theme::palette()), 0xfdb04c);
                s.action("Color theme", w, cx);
                assert!(s.choices(cx).iter().any(|name| name == "Ayu Dark"));
                s.submit(Some("One Dark Pro".into()), w, cx);
                assert_eq!(Settings::load().theme, "One Dark Pro");
                s.terminal_focus.focus(w, cx);
                eprintln!("AXON TERMINAL SPLIT");
            })
        })
        .unwrap();
        cx.background_executor().timer(delay(2700)).await;
        cx.update(|w, cx| {
            view.update(cx, |s, cx| {
                assert!(s.dock.current().unwrap().screen().contains("mlp.ipynb"));
                assert!(s.dock.sessions[0].find("Python"));
                s.action("Maximize terminal", w, cx);
                assert!(s.dock.expanded);
            })
        })
        .unwrap();
        cx.background_executor().timer(delay(400)).await;
        cx.update(|w, cx| {
            view.update(cx, |s, cx| {
                s.action("Maximize terminal", w, cx);
                s.action("Kill terminal", w, cx);
                s.action("Terminal", w, cx);
                assert!(!s.dock.visible);
                s.action("Terminal", w, cx);
                assert_eq!(s.dock.sessions.len(), 1);
                s.action("Kill terminal", w, cx);
                assert!(s.dock.sessions.is_empty());
                s.action("Syntax colors", w, cx);
                s.submit(Some("keyword".into()), w, cx);
                s.submit(Some("#e696f2".into()), w, cx);
                assert_eq!(Settings::load().syntax["keyword"], "#e696f2");
                s.action("Font family", w, cx);
                assert_eq!(s.choices(cx).first().map(String::as_str), Some(theme::FONT));
                s.submit(Some(theme::FONT.to_owned()), w, cx);
                s.action("Font size", w, cx);
                s.submit(Some("15".into()), w, cx);
                assert_eq!(Settings::load().font_size, 15.);
                s.action("Settings", w, cx);
                w.on_next_frame(|_, _| eprintln!("AXON TERMINAL SETTINGS"));
                w.refresh();
                cx.notify();
            })
        })
        .unwrap();
        cx.background_executor().timer(delay(3000)).await;
        cx.update(|w, cx| {
            assert!(view.read(cx).prefs.is_some());
            w.dispatch_keystroke(Keystroke::parse("escape").unwrap(), cx);
            assert!(view.read(cx).prefs.is_none());
            eprintln!("AXON TERMINAL PASS");
            cx.quit()
        })
        .unwrap();
    })
    .detach()
}

#[cfg(test)]
mod tests {
    use super::{Duration, Msg, Session, Settings, TermMode, WindowSize};
    #[cfg(unix)]
    #[test]
    fn project_terminal_inherits_the_selected_virtual_environment() {
        let root = tempfile::tempdir().unwrap();
        let env = root.path().join(".venv");
        std::fs::create_dir_all(env.join("bin")).unwrap();
        std::fs::write(env.join("pyvenv.cfg"), "").unwrap();
        std::os::unix::fs::symlink("/bin/sh", env.join("bin/python")).unwrap();
        let exe = env.join("bin/python").display().to_string();
        let cfg = Settings {
            shell: "/bin/sh".into(),
            ..Default::default()
        };
        let (session, _rx) = Session::start(1, 1, &cfg, root.path(), Some(&exe)).unwrap();
        session.input(b"echo $VIRTUAL_ENV; command -v python; exit\r".to_vec());
        for _ in 0..100 {
            if session.screen().contains(&exe) {
                break;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        let screen = session.screen();
        assert!(
            screen.contains(&exe)
                && screen
                    .lines()
                    .any(|line| line.trim() == env.to_string_lossy()),
            "{screen}"
        );
    }

    #[cfg(unix)]
    #[test]
    fn real_pty_scrollback_search_resize_and_exit() {
        let tmp = tempfile::tempdir().unwrap();
        let cfg = Settings {
            shell: "/bin/sh".into(),
            ..Default::default()
        };
        let (session, _rx) = Session::start(1, 1, &cfg, tmp.path(), None).unwrap();
        let wait = |predicate: &dyn Fn() -> bool| {
            for _ in 0..250 {
                if predicate() {
                    return;
                }
                std::thread::sleep(Duration::from_millis(20))
            }
            panic!("terminal timed out {:?}", session.screen())
        };
        session.input(b"test -t 0 && printf 'ax%s\\n' on-pty; pwd; stty size\r".to_vec());
        wait(&|| session.screen().contains("axon-pty") && session.screen().contains("14 100"));
        assert!(session.screen().contains(tmp.path().to_str().unwrap()));
        session
            .proxy
            .sender
            .get()
            .unwrap()
            .send(Msg::Resize(WindowSize {
                num_cols: 83,
                num_lines: 21,
                cell_width: 9,
                cell_height: 20,
            }))
            .unwrap();
        session.input(b"seq 1 30; stty size\r".to_vec());
        wait(&|| session.screen().contains("21 83"));
        assert!(session.find("axon-pty"));
        assert_eq!(
            session.term.lock().selection_to_string().as_deref(),
            Some("axon-pty")
        );
        assert!(session.term.lock().grid().display_offset() > 0);
        session.input(b"printf '\\033[?1049h\\033[31mRED\\033[0m'\r".to_vec());
        wait(&|| session.term.lock().mode().contains(TermMode::ALT_SCREEN));
        session.input(b"printf '\\033[?1049l'; exit\r".to_vec());
        wait(&|| session.exited());
    }

    // Cold PowerShell startup can exceed ten seconds on hosted Windows runners.
    #[cfg(windows)]
    const WINDOWS_PTY_TIMEOUT: Duration = Duration::from_secs(30);

    #[cfg(windows)]
    #[test]
    fn real_pty_scrollback_search_resize_and_exit() {
        let tmp = tempfile::tempdir().unwrap();
        let cfg = Settings {
            shell: "powershell.exe".into(),
            ..Default::default()
        };
        let (session, _rx) = Session::start(1, 1, &cfg, tmp.path(), None).unwrap();
        let wait = |predicate: &dyn Fn() -> bool| {
            let start = std::time::Instant::now();
            while start.elapsed() < WINDOWS_PTY_TIMEOUT {
                if predicate() {
                    return;
                }
                std::thread::sleep(Duration::from_millis(20));
            }
            panic!("terminal timed out {:?}", session.screen());
        };
        session.input(
            b"Write-Output ('ax'+'on-pty:cwd'); (Get-Location).Path; Write-Output ($Host.UI.RawUI.WindowSize.Height.ToString() + ' ' + $Host.UI.RawUI.WindowSize.Width.ToString())\r".to_vec(),
        );
        // The prompt can contain the search text. A colon cannot occur in a directory name.
        const MARKER: &str = "axon-pty:cwd";
        wait(&|| {
            let screen = session.screen();
            screen.contains(MARKER) && screen.lines().any(|line| line == "14 100")
        });
        // PowerShell expands short paths and ConPTY can wrap the printed directory.
        let screen = session.screen();
        let (_, output) = screen.split_once(MARKER).unwrap();
        let (cwd, _) = output.split_once("\n14 100").unwrap();
        assert_eq!(
            std::fs::canonicalize(cwd.replace('\n', "")).unwrap(),
            tmp.path().canonicalize().unwrap(),
            "unexpected working directory: {screen:?}"
        );
        session
            .proxy
            .sender
            .get()
            .unwrap()
            .send(Msg::Resize(WindowSize {
                num_cols: 83,
                num_lines: 21,
                cell_width: 9,
                cell_height: 20,
            }))
            .unwrap();
        session.input(
            b"1..30 | ForEach-Object { $_ }; Write-Output ($Host.UI.RawUI.WindowSize.Height.ToString() + ' ' + $Host.UI.RawUI.WindowSize.Width.ToString())\r".to_vec(),
        );
        wait(&|| session.screen().contains("21 83"));
        assert!(session.find(MARKER));
        assert_eq!(
            session.term.lock().selection_to_string().as_deref(),
            Some(MARKER)
        );
        assert!(session.term.lock().grid().display_offset() > 0);
        session.input(
            b"$e=[char]27; Write-Host -NoNewline ($e+'[?1049h'+$e+'[31mRED'+$e+'[0m')\r".to_vec(),
        );
        wait(&|| session.term.lock().mode().contains(TermMode::ALT_SCREEN));
        session.input(b"$e=[char]27; Write-Host -NoNewline ($e+'[?1049l'); exit\r".to_vec());
        wait(&|| session.exited());
    }

    #[cfg(windows)]
    #[test]
    fn project_terminal_inherits_the_selected_virtual_environment() {
        let root = tempfile::tempdir().unwrap();
        let env = root.path().join(".venv");
        std::fs::create_dir_all(env.join("Scripts")).unwrap();
        std::fs::write(env.join("pyvenv.cfg"), "").unwrap();
        let scripts = env.join("Scripts");
        let exe = scripts.join("python.exe");
        std::fs::write(&exe, "").unwrap();
        let exe = exe.to_string_lossy().into_owned();
        let cfg = Settings {
            shell: "powershell.exe".into(),
            ..Default::default()
        };
        let (session, _rx) = Session::start(1, 1, &cfg, root.path(), Some(&exe)).unwrap();
        session.input(
            b"Write-Output $env:VIRTUAL_ENV; Write-Output ($env:PATH.Split(';')[0]); exit\r"
                .to_vec(),
        );
        let env_text = env.to_string_lossy().into_owned();
        let scripts_text = scripts.to_string_lossy().into_owned();
        let mut screen = String::new();
        let start = std::time::Instant::now();
        while start.elapsed() < WINDOWS_PTY_TIMEOUT {
            screen = session.screen();
            let lines = screen.lines().map(str::trim).collect::<Vec<_>>();
            if lines.contains(&env_text.as_str()) && lines.contains(&scripts_text.as_str()) {
                return;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        panic!("terminal did not inherit the virtual environment:\n{screen}");
    }

    #[cfg(windows)]
    #[test]
    fn default_shell_opens_working_terminal() {
        let tmp = tempfile::tempdir().unwrap();
        let cfg = Settings::default();
        let (session, _rx) = Session::start(1, 1, &cfg, tmp.path(), None).unwrap();
        let wait = |predicate: &dyn Fn() -> bool| {
            let start = std::time::Instant::now();
            while start.elapsed() < WINDOWS_PTY_TIMEOUT {
                if predicate() {
                    return;
                }
                std::thread::sleep(Duration::from_millis(20));
            }
            panic!("terminal timed out {:?}", session.screen());
        };
        session.input(b"echo ax^on-pty\r".to_vec());
        wait(&|| session.screen().contains("axon-pty"));
        session.input(b"exit\r".to_vec());
        wait(&|| session.exited());
    }
}
