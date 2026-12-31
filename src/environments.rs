//! Interpreter discovery is passive. Only explicit user actions run a selected Python.
use super::*;
use std::{io::Write, process::Stdio};
use ui::*;

#[derive(Default)]
pub struct Manager {
    pub open: bool,
    busy: bool,
    root: PathBuf,
    pub(crate) selected: String,
    choices: V,
    info: V,
    uv: bool,
    status: String,
    filter: Option<Entity<InputState>>,
}

#[derive(Debug, PartialEq, Eq)]
enum Switch {
    Blocked(&'static str),
    Confirm,
    Ready,
}

impl Manager {
    #[cfg(not(axon_store))]
    pub fn is_busy(&self) -> bool {
        self.busy
    }
    fn switch_state(&self, tab: &Tab, root: &Path) -> Switch {
        if root != self.root {
            return Switch::Blocked("The active project changed. Reopen Python environments.");
        }
        if !self.info["packages"]["ipykernel"].is_string() {
            return Switch::Blocked("Install ipykernel in this environment to run notebooks.");
        }
        if tab.python == self.selected {
            return Switch::Ready;
        }
        if tab.inflight.is_some()
            || !tab.queue.is_empty()
            || tab.live.attached()
            || tab.prompt.is_some()
        {
            return Switch::Blocked(
                "A cell is running. Wait for it to finish or interrupt it before switching.",
            );
        }
        if tab.tx.is_some() && tab.pid != 0 {
            Switch::Confirm
        } else {
            Switch::Ready
        }
    }
}

fn operation(root: &Path, request: &V) -> anyhow::Result<V> {
    let mut command = kernel::bridge_command()?;
    command.args(["-I", "-c", include_str!("../python/environments.py")]);
    #[cfg(target_os = "macos")]
    if let Some(contents) = crate::macos::contents() {
        let uv = contents.join("Helpers/uv");
        anyhow::ensure!(uv.is_file(), "Missing bundled uv at {}", uv.display());
        command.arg(uv);
    }
    #[cfg(axon_store)]
    command.arg(kernel::store_root().join("lib/axon/uv.exe"));
    let mut child = command
        .current_dir(root)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    child
        .stdin
        .take()
        .unwrap()
        .write_all(request.to_string().as_bytes())?;
    let result = child.wait_with_output()?;
    anyhow::ensure!(
        result.status.success(),
        "{}",
        String::from_utf8_lossy(&result.stderr)
    );
    let data: V = serde_json::from_slice(&result.stdout)?;
    if let Some(error) = data["error"].as_str() {
        anyhow::bail!("{error}")
    }
    Ok(data)
}
pub fn short(exe: &str) -> String {
    let path = Path::new(exe);
    let root = path.parent().and_then(|parent| {
        if !cfg!(windows)
            || parent
                .file_name()
                .is_some_and(|name| name.eq_ignore_ascii_case("Scripts"))
        {
            parent.parent()
        } else {
            Some(parent)
        }
    });
    if let Some(root) = root
        && !matches!(root.to_str(), Some("/usr" | "/usr/local" | "/"))
    {
        return root
            .file_name()
            .unwrap_or_default()
            .to_string_lossy()
            .into_owned();
    }
    path.file_name()
        .unwrap_or_default()
        .to_string_lossy()
        .into_owned()
}
impl Axon {
    pub fn project_root(&self, file: Option<&Path>) -> PathBuf {
        file.and_then(|p| {
            self.project
                .roots
                .iter()
                .find(|r| {
                    // Windows canonicalizes project roots with a verbatim prefix.
                    // Keep the stored key intact when opening an ordinary drive path.
                    #[cfg(windows)]
                    if p.starts_with(dunce::simplified(r)) {
                        return true;
                    }
                    p.starts_with(r)
                })
                .map(PathBuf::as_path)
                .or_else(|| p.parent())
        })
        .unwrap_or(&self.dir)
        .to_owned()
    }
    pub fn show_envs(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        self.focus.focus(w, cx);
        self.envs.open = true;
        if self.envs.busy {
            cx.notify();
            return;
        }
        let filter = cx.new(|cx| InputState::new(w, cx).placeholder("Filter installed packages"));
        cx.subscribe(&filter, |_, _, _: &InputEvent, cx| cx.notify())
            .detach();
        self.envs = Manager {
            open: true,
            selected: self.tab().python.clone(),
            root: self.project_root(self.tab().path.as_deref()),
            filter: Some(filter),
            ..Default::default()
        };
        self.env_job("scan", "", false, cx)
    }
    fn env_job(&mut self, action: &'static str, value: &str, uv: bool, cx: &mut Context<Self>) {
        let env = &mut self.envs;
        if env.busy {
            return;
        }
        let root = env.root.clone();
        let req = json!({"action":action,"value":value,"python":env.selected,"uv":uv});
        env.busy = true;
        if matches!(action, "check" | "scan" | "create") {
            env.info = V::Null
        }
        env.status = match action {
            "scan" => "Discovering interpreters…",
            "check" => "Reading interpreter and package versions…",
            "create" => "Creating environment and installing the kernel and plotting packages…",
            "remove" => "Removing package…",
            _ => "Installing packages…",
        }
        .into();
        cx.notify();
        cx.spawn(async move |weak, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { operation(&root, &req) })
                .await;
            let _ = weak.update(cx, |s, cx| {
                let env = &mut s.envs;
                env.busy = false;
                match result {
                    Ok(mut v) => {
                        env.choices = v["choices"].take();
                        env.uv = v["uv"] == true;
                        if action != "scan" {
                            env.selected = v["python"].as_str().unwrap_or_default().into();
                            if let Some(version) = v["version"].as_str() {
                                s.session
                                    .versions
                                    .insert(env.selected.clone(), version.into());
                            }
                            env.info = v;
                        }
                        env.status = match action {
                            "scan" => "Select a trusted interpreter to inspect its packages.",
                            "create" => "Environment ready. Select Use for project to switch.",
                            "check" => "Inspection complete.",
                            _ => "Packages updated. Restart any running kernels to load changes.",
                        }
                        .into()
                    }
                    Err(e) => env.status = format!("{e:#}"),
                }
                if !env.open {
                    s.message = env.status.clone()
                }
                s.refresh_project(false, cx);
                cx.notify()
            });
        })
        .detach();
    }
    pub(crate) fn browse_python(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let Some(dialog) = self
            .dialog
            .as_ref()
            .filter(|d| d.kind == "Interpreter path")
        else {
            return;
        };
        let field = dialog.field.clone();
        let request = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some("Select Python".into()),
        });
        cx.spawn_in(w, async move |weak, cx| {
            let result = request.await;
            let _ = weak.update_in(cx, |s, w, cx| {
                if !s.envs.open || s.dialog.as_ref().is_none_or(|d| d.field != field) {
                    return;
                }
                // A file picker can return any executable. Let the user review
                // the path before running it, and preserve virtualenv symlinks.
                field.update(cx, |input, cx| {
                    match result {
                        Ok(Ok(Some(paths))) => {
                            if let Some(path) = paths.first() {
                                input.set_value(ui::display_path(path), w, cx);
                            }
                        }
                        Ok(Ok(None)) => {}
                        _ => {
                            input.set_placeholder("Picker unavailable. Paste a Python path.", w, cx)
                        }
                    }
                    input.focus(w, cx);
                });
                cx.notify();
            });
        })
        .detach();
    }
    fn switch_state(&self) -> Switch {
        self.envs
            .switch_state(self.tab(), &self.project_root(self.tab().path.as_deref()))
    }
    fn activate_env(&mut self, confirmed: bool, w: &mut Window, cx: &mut Context<Self>) {
        match self.switch_state() {
            Switch::Blocked(_) => return,
            Switch::Confirm if !confirmed => {
                self.prompt(
                    "Switch Python?",
                    vec!["Cancel".into(), "Stop kernel and switch".into()],
                    "",
                    w,
                    cx,
                );
                self.focus.focus(w, cx);
                return;
            }
            _ => {}
        }
        let exe = self.envs.selected.clone();
        let root = self.envs.root.clone();
        if self.tab().python != exe {
            let t = self.current();
            t.tx = None;
            t.generation += 1;
            t.event(json!({"event":"reset"}));
            t.python = exe.clone();
        }
        // An MSIX upgrade moves the packaged interpreter to a new versioned path.
        if cfg!(axon_store) && Path::new(&exe) == kernel::bridge_python() {
            self.session.interpreters.remove(&root);
        } else {
            self.session.interpreters.insert(root, exe);
        }
        self.persist();
        self.message = "Python selected for this tab and new project tabs".into();
        self.envs.open = false;
        cx.notify()
    }
    pub fn env_submit(&mut self, kind: &str, value: &str, w: &mut Window, cx: &mut Context<Self>) {
        if !self.envs.open || self.envs.busy {
            return;
        }
        match kind {
            "Interpreter path" if !value.is_empty() => {
                // Windows Explorer's Copy as path includes double quotes.
                let path = value.trim();
                self.envs.selected = path
                    .strip_prefix('"')
                    .and_then(|s| s.strip_suffix('"'))
                    .unwrap_or(path)
                    .to_owned();
                self.env_job("check", "", false, cx)
            }
            "New uv environment" | "New Python venv" if !value.is_empty() => {
                self.env_job("create", value, kind == "New uv environment", cx)
            }
            "Install packages" if !value.is_empty() => {
                self.env_job("install", value, self.envs.uv, cx)
            }
            "Remove package"
                if value.starts_with("Remove ")
                    && self.envs.info["packages"].get(&value[7..]).is_some() =>
            {
                self.env_job("remove", &value[7..], self.envs.uv, cx)
            }
            "Switch Python?" if value == "Stop kernel and switch" => self.activate_env(true, w, cx),
            _ => {}
        }
    }
    fn env_click(&mut self, action: &str, w: &mut Window, cx: &mut Context<Self>) {
        if self.envs.busy && action != "Close" {
            return;
        }
        match action {
            "Environment terminal" => {
                let dir = self.envs.root.clone();
                self.envs.open = false;
                self.shell_here(dir, w, cx);
            }
            "Close" => {
                self.envs.open = false;
                self.focus.focus(w, cx)
            }
            "Refresh" => self.env_job("scan", "", false, cx),
            "New uv environment" | "New Python venv" => {
                let name = if self.envs.root.join(".venv").exists() {
                    ".venv-ml"
                } else {
                    ".venv"
                };
                self.prompt(action, vec![], name, w, cx)
            }
            "Interpreter path" | "Install packages" => self.prompt(action, vec![], "", w, cx),
            "Install plot stack" => self.env_job("bundle", "", self.envs.uv, cx),
            "Use for project" => self.activate_env(false, w, cx),
            _ => {}
        }
        cx.notify()
    }
    pub fn env_panel(&self, w: &Window, cx: &Context<Self>) -> AnyElement {
        let p = palette();
        let env = &self.envs;
        let button = |action: &'static str, symbol: &str, text: &'static str, primary: bool| {
            hit(format!("env-{action}"))
                .gap_2()
                .h(px(32.))
                .flex_none()
                .bg(rgb(if primary { p.accent } else { p.raised }))
                .text_color(rgb(if primary { p.bg } else { p.text }))
                .child(icon(symbol, if primary { p.bg } else { p.sub }))
                .child(text)
                .on_click(cx.listener(move |s, _, w, cx| s.env_click(action, w, cx)))
        };
        let mut list = col()
            .id("interpreters")
            .overflow_y_scroll()
            .flex_1()
            .min_h_0()
            .gap_1();
        if let Some(choices) = env.choices.as_object() {
            for (path, kind) in choices {
                let exe = path.clone();
                let selected = exe == env.selected;
                let mut title = short(&exe);
                if matches!(title.as_str(), ".venv" | "venv")
                    && let Some(parent) =
                        Path::new(&exe).ancestors().nth(3).and_then(Path::file_name)
                {
                    title.push_str(&format!("  ·  {}", parent.to_string_lossy()));
                }
                list = list.child(
                    hit(format!("inspect-{exe}"))
                        .flex_none()
                        .h(px(60.))
                        .gap_2()
                        .when(selected, |r| r.bg(rgb(p.selected)))
                        .tooltip({
                            let path = ui::display_path(Path::new(&exe));
                            move |w, cx| component::tooltip::Tooltip::new(path.clone()).build(w, cx)
                        })
                        .child(icon(
                            if self.tab().python == exe {
                                "circle-check"
                            } else {
                                "braces"
                            },
                            if self.tab().python == exe {
                                p.green
                            } else {
                                p.sub
                            },
                        ))
                        .child(
                            col()
                                .flex_1()
                                .gap_1()
                                .child(
                                    row().child(label(title, p.text).truncate().flex_1()).child(
                                        label(
                                            kind.as_str().unwrap_or("Python").to_string(),
                                            p.cyan,
                                        )
                                        .text_size(px(11.)),
                                    ),
                                )
                                .child(
                                    label(ui::display_path(Path::new(&exe)), p.sub)
                                        .truncate()
                                        .text_size(px(11.)),
                                ),
                        )
                        .on_click(cx.listener(move |s, _, _, cx| {
                            if !s.envs.busy {
                                s.envs.selected = exe.clone();
                                s.env_job("check", "", false, cx)
                            }
                        })),
                )
            }
        }
        let sidebar = col()
            .bg(rgb(p.side))
            .w(px(285.))
            .h_full()
            .p_3()
            .gap_2()
            .child(
                row()
                    .child(
                        label("Interpreters", p.text)
                            .font_weight(FontWeight::SEMIBOLD)
                            .flex_1(),
                    )
                    .child(button("Refresh", "refresh-cw", "", false)),
            )
            .child(list)
            .when(self.session.interpreters.contains_key(&env.root), |r| {
                r.child(button(
                    "Environment terminal",
                    "square-terminal",
                    "Project terminal",
                    false,
                ))
            })
            .when(env.uv, |r| {
                r.child(button(
                    "New uv environment",
                    "plus",
                    "Create with uv",
                    false,
                ))
            })
            .child(button("New Python venv", "plus", "Create with venv", false))
            .child(button(
                "Interpreter path",
                "folder-open",
                "Select interpreter…",
                false,
            ));
        let mut detail = col().flex_1().h_full().gap_3().p_4().child(
            label(ui::display_path(Path::new(&env.selected)), p.sub)
                .text_size(px(12.))
                .truncate(),
        );
        let mut ready = false;
        let mut status = env.status.as_str();
        if let Some(packages) = env.info["packages"].as_object() {
            let writable = env.info["writable"] == true;
            if !env.busy {
                match self.switch_state() {
                    Switch::Blocked(reason) => status = reason,
                    _ => ready = true,
                }
            }
            let mut cards = row().gap_2().flex_none();
            for name in [
                "ipykernel",
                "numpy",
                "scikit-learn",
                "matplotlib",
                "seaborn",
            ] {
                let version = packages.get(name).and_then(V::as_str);
                cards = cards.child(
                    col()
                        .flex_1()
                        .gap_1()
                        .bg(rgb(p.raised))
                        .rounded(px(9.))
                        .p_2()
                        .child(label(name, p.sub).text_size(px(12.)))
                        .child(label(
                            version.unwrap_or("Missing").to_string(),
                            if version.is_some() { p.green } else { p.gold },
                        )),
                )
            }
            detail = detail
                .child(
                    row()
                        .child(
                            label(
                                format!("Python {}", env.info["version"].as_str().unwrap_or("?")),
                                p.text,
                            )
                            .text_size(px(20.))
                            .font_weight(FontWeight::SEMIBOLD),
                        )
                        .child(div().flex_1())
                        .child(label(
                            if writable {
                                if env.uv { "uv pip" } else { "pip" }
                            } else {
                                "Read only"
                            },
                            p.sub,
                        )),
                )
                .child(cards)
                .when(writable, |r| {
                    r.child(
                        row()
                            .gap_2()
                            .child(button(
                                "Install plot stack",
                                "download",
                                "Kernel + plots + ML",
                                false,
                            ))
                            .child(button("Install packages", "plus", "Install", false)),
                    )
                });
            let filter = env.filter.as_ref().unwrap();
            let term = filter.read(cx).value().to_lowercase();
            let mut pkgs = col()
                .id(format!("pkgs-{term}"))
                .flex_1()
                .min_h_0()
                .overflow_y_scroll();
            let mut names = packages
                .keys()
                .filter(|n| n.contains(&term))
                .collect::<Vec<_>>();
            names.sort();
            for name in names.into_iter().take(200) {
                let pkg = name.clone();
                pkgs = pkgs.child(
                    row()
                        .flex_none()
                        .h(px(29.))
                        .gap_2()
                        .child(label(name.clone(), p.text).truncate().flex_1())
                        .child(label(
                            packages[name].as_str().unwrap_or("").to_string(),
                            p.sub,
                        ))
                        .when(writable, |r| {
                            r.child(
                                hit(format!("remove-{name}"))
                                    .child(icon("minus", p.sub))
                                    .on_click(cx.listener(move |s, _, w, cx| {
                                        if !s.envs.busy {
                                            s.prompt(
                                                "Remove package",
                                                vec!["Cancel".into(), format!("Remove {pkg}")],
                                                "",
                                                w,
                                                cx,
                                            )
                                        }
                                    })),
                            )
                        }),
                )
            }
            detail = detail
                .child(
                    row()
                        .gap_2()
                        .child(label(format!("{} packages", packages.len()), p.sub))
                        .child(div().flex_1().child(Input::new(filter))),
                )
                .child(pkgs)
        } else {
            detail=detail.child(col().flex_1().justify_center().gap_3()
                .child(icon("boxes",p.accent).size(px(36.)))
                .child(label("Python environment",p.text).text_size(px(21.)).font_weight(FontWeight::SEMIBOLD))
                .child(label("Choose an interpreter to check its Python version, kernel and installed packages. Only inspect interpreters you trust.",p.sub))
                .child(label("Includes ipykernel, NumPy, scikit-learn, Matplotlib, Seaborn and SciPy.",p.sub)))
        }
        let panel = col()
            .w(px(
                (f32::from(w.viewport_size().width) - 36.).clamp(480., 890.)
            ))
            .h(px((f32::from(w.viewport_size().height)
                - titlebar::inset(w)
                - 36.)
                .clamp(340., 620.)))
            .bg(rgb(p.paper))
            .rounded(px(16.))
            .border_1()
            .border_color(rgb(p.border))
            .shadow_lg()
            .overflow_hidden()
            .child(
                row()
                    .h(px(54.))
                    .flex_none()
                    .px_4()
                    .gap_2()
                    .child(icon("braces", p.accent))
                    .child(label("Python environments", p.text).font_weight(FontWeight::SEMIBOLD))
                    .child(
                        label(ui::display_path(&env.root), p.sub)
                            .truncate()
                            .flex_1(),
                    )
                    .child(button("Close", "x", "", false)),
            )
            .child(
                row()
                    .gap_0()
                    .flex_1()
                    .min_h_0()
                    .child(sidebar)
                    .child(detail),
            )
            .child(
                row()
                    .px_4()
                    .gap_3()
                    .h(px(68.))
                    .flex_none()
                    .bg(rgb(p.side))
                    .child(
                        div()
                            .id("env-log")
                            .max_h(px(56.))
                            .overflow_y_scroll()
                            .flex_1()
                            .child(
                                label(status.to_owned(), if env.busy { p.cyan } else { p.sub })
                                    .text_size(px(12.)),
                            ),
                    )
                    .when(ready, |r| {
                        r.child(button("Use for project", "check", "Use for project", true))
                    }),
            );
        titlebar::backdrop(w)
            .bg(rgba(0x0405109c))
            .flex()
            .justify_center()
            .items_center()
            .when(titlebar::windows_ui(), |bg| {
                bg.child(titlebar::dismiss_layer("env-dismiss"))
            })
            .child(panel.when(titlebar::windows_ui(), |p| p.occlude()))
            .into_any_element()
    }
}

#[cfg(feature = "ui-smoke")]
pub fn smoke(view: Entity<Axon>, w: &mut Window, cx: &mut App) {
    w.spawn(cx, async move |cx| exercise(view, cx).await)
        .detach()
}
#[cfg(feature = "ui-smoke")]
async fn exercise(view: Entity<Axon>, cx: &mut AsyncWindowContext) {
    let delay = |ms| Duration::from_millis(ms);
    cx.background_executor().timer(delay(600)).await;
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("training-lab");
    fs::create_dir(&root).unwrap();
    #[cfg(windows)]
    let expected_root = dunce::canonicalize(&root).unwrap();
    #[cfg(not(windows))]
    let expected_root = root.canonicalize().unwrap();
    let sample = root.join("training.ipynb");
    fs::write(&sample, include_bytes!("../examples/plots.ipynb")).unwrap();
    cx.update(|w, cx| {
        view.update(cx, |s, cx| {
            s.set_folder(root.clone(), false, cx);
            s.action("Python environment", w, cx);
        })
    })
    .unwrap();
    for phase in 0..2 {
        for _ in 0..1200 {
            cx.background_executor().timer(delay(200)).await;
            if cx.update(|_, cx| !view.read(cx).envs.busy).unwrap() {
                break;
            }
        }
        cx.update(|w, cx| {
            view.update(cx, |s, cx| {
                assert!(!s.envs.busy);
                if phase == 0 {
                    assert!(s.envs.uv, "{}", s.envs.status);
                    s.env_click("New uv environment", w, cx);
                    s.submit(Some(".venv 3.13".into()), w, cx);
                } else {
                    assert!(
                        s.envs.info["packages"]["seaborn"].is_string(),
                        "{}",
                        s.envs.status
                    );
                    assert!(s.envs.info["packages"]["ipykernel"].is_string());
                    assert!(s.envs.info["packages"]["scikit-learn"].is_string());
                    w.on_next_frame(|_, _| eprintln!("AXON DEMO ENVS"));
                }
            })
        })
        .unwrap()
    }
    cx.background_executor().timer(delay(2500)).await;
    cx.update(|w, cx| {
        view.update(cx, |s, cx| {
            s.env_click("Use for project", w, cx);
            assert_eq!(
                Session::load().interpreters[&root.canonicalize().unwrap()],
                kernel::venv_python(&expected_root.join(".venv"))
                    .display()
                    .to_string()
            );
            s.open(sample.clone(), cx)
        })
    })
    .unwrap();
    cx.background_executor().timer(delay(600)).await;
    cx.update(|w, cx| {
        view.update(cx, |s, cx| {
            assert_eq!(
                s.tab().python,
                kernel::venv_python(&expected_root.join(".venv"))
                    .display()
                    .to_string()
            );
            assert_eq!(s.tab().book.cells.len(), 5);
            s.action("Run all", w, cx)
        })
    })
    .unwrap();
    for _ in 0..220 {
        cx.background_executor().timer(delay(250)).await;
        if cx
            .update(|_, cx| view.read(cx).tab().inflight.is_none())
            .unwrap()
        {
            break;
        }
    }
    cx.update(|w, cx| {
        view.update(cx, |s, cx| {
            let tab = s.tab();
            assert_eq!(tab.state, "Idle", "{}", s.message);
            for i in [2, 4] {
                assert!(
                    tab.book.cells[i]
                        .outputs()
                        .iter()
                        .any(|o| o["metadata"]["image/png"]["axon_axes"].is_array()),
                    "cell {i} • {}",
                    serde_json::to_string(&tab.book.cells[i].outputs())
                        .unwrap()
                        .chars()
                        .take(720)
                        .collect::<String>()
                );
            }
            s.current().jump(2);
            s.current().list.scroll_to_reveal_item(2);
            w.on_next_frame(|_, _| eprintln!("AXON DEMO PLOT"));
            cx.notify()
        })
    })
    .unwrap();
    cx.background_executor().timer(delay(2300)).await;
    cx.update(|w, cx| {
        view.update(cx, |s, cx| {
            s.action("Plots", w, cx);
            s.viewer.as_ref().unwrap().verify_coordinates();
            s.plot_action("Zoom in", w, cx);
            s.plot_action("Fit", w, cx);
            s.plot_action("Export", w, cx);
            s.submit(Some("training.png".into()), w, cx);
            assert!(imagesize::size(root.join("training.png")).unwrap().width > 1000);
            w.on_next_frame(|_, _| eprintln!("AXON DEMO VIEWER"));
        })
    })
    .unwrap();
    cx.background_executor().timer(delay(2300)).await;
    cx.update(|w, cx| {
        view.update(cx, |s, cx| {
            s.plot_action("Next", w, cx);
            s.save_plot("heatmap.png", cx);
            assert_ne!(
                fs::read(root.join("training.png")).unwrap(),
                fs::read(root.join("heatmap.png")).unwrap()
            );
            w.on_next_frame(|_, _| eprintln!("AXON DEMO HEATMAP"));
        })
    })
    .unwrap();
    cx.background_executor().timer(delay(2100)).await;
    cx.update(|w, cx| {
        view.update(cx, |s, cx| {
            s.plot_action("Close", w, cx);
            let (book, _) = read_book(&sample).unwrap();
            assert!(book.cells[4].outputs()[0]["data"]["image/png"].is_string());
            let validation = kernel::python_command(kernel::bridge_python())
                .args([
                    "-I",
                    "-c",
                    "import nbformat,sys;nbformat.validate(nbformat.read(sys.argv[1],4))",
                ])
                .arg(&sample)
                .status()
                .unwrap();
            assert!(validation.success());
            eprintln!("AXON PLOTS PASS");
            cx.quit()
        })
    })
    .unwrap();
}

#[cfg(test)]
mod tests {
    use super::{Book, CellRun, Manager, Path, PathBuf, Switch, Tab, json};

    #[test]
    fn switching_tracks_the_current_run_and_requires_only_ipykernel() {
        let root = PathBuf::from("project");
        let mut manager = Manager {
            root: root.clone(),
            selected: "other".into(),
            info: json!({"packages":{"ipykernel":"7.4.0"}}),
            ..Default::default()
        };
        let mut tab = Tab::new(
            1,
            Book::default(),
            None,
            None,
            "original".into(),
            Default::default(),
        );
        assert_eq!(manager.switch_state(&tab, &root), Switch::Ready);
        tab.tx = Some(async_channel::bounded(1).0);
        tab.pid = 123;
        tab.inflight = Some(CellRun {
            key: tab.book.cells[0].key.clone(),
            source: String::new(),
            visualize: false,
        });
        assert!(matches!(
            manager.switch_state(&tab, &root),
            Switch::Blocked(_)
        ));
        tab.inflight = None;
        assert_eq!(manager.switch_state(&tab, &root), Switch::Confirm);
        assert!(matches!(
            manager.switch_state(&tab, Path::new("other")),
            Switch::Blocked(_)
        ));
        manager.selected = tab.python.clone();
        assert_eq!(manager.switch_state(&tab, &root), Switch::Ready);
        manager.info = json!({"packages":{}});
        assert!(matches!(
            manager.switch_state(&tab, &root),
            Switch::Blocked(_)
        ));
    }
}
