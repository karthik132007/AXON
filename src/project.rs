use super::*;
use anyhow::ensure;
pub mod files;
pub mod search;
#[cfg(feature = "ui-smoke")]
pub mod smoke;
pub mod tree;

pub struct Project {
    pub roots: Vec<PathBuf>,
    expanded: HashSet<PathBuf>,
    pub selected: PathBuf,
    rows: Vec<files::Entry>,
    scroll: UniformListScrollHandle,
    epoch: usize,
    pub focus: FocusHandle,
    pub menu: Option<Point<Pixels>>,
    clipboard: Option<(PathBuf, bool)>,
    pub chord: Option<Instant>,
    pub closed: Vec<PathBuf>,
    pub pending: Option<search::Match>,
    pub loading: HashSet<PathBuf>,
    pub active_prompt: Option<PathBuf>,
}
impl Project {
    pub fn new(dir: &Path, session: &Session, restore: bool, cx: &App) -> Self {
        let mut roots = vec![dir.to_owned()];
        if restore {
            for path in &session.roots {
                if path.is_dir() && !roots.contains(path) {
                    roots.push(path.clone())
                }
            }
        }
        let expanded = if restore && !session.roots.is_empty() {
            session.expanded.clone()
        } else {
            roots.iter().cloned().collect()
        };
        Self {
            selected: dir.to_owned(),
            roots,
            expanded,
            rows: vec![],
            scroll: UniformListScrollHandle::new(),
            epoch: 0,
            focus: cx.focus_handle(),
            menu: None,
            clipboard: None,
            chord: None,
            closed: vec![],
            pending: None,
            loading: HashSet::new(),
            active_prompt: None,
        }
    }
    pub fn save(&self, session: &mut Session) {
        session.roots = self.roots.clone();
        session.expanded = self.expanded.clone();
    }
    pub fn parent(&self) -> PathBuf {
        if self.selected.is_dir() {
            self.selected.clone()
        } else {
            self.selected.parent().unwrap_or(&self.roots[0]).to_owned()
        }
    }
    fn scroll_to_selection(&self) {
        if let Some(i) = self.rows.iter().position(|r| r.path == self.selected) {
            self.scroll.scroll_to_item(i, ScrollStrategy::Nearest)
        }
    }
    fn expand_to(&mut self, p: &Path) {
        if let Some(root) = self.roots.iter().find(|root| p.starts_with(root)) {
            for parent in p.ancestors().skip(1).take_while(|a| a.starts_with(root)) {
                self.expanded.insert(parent.to_owned());
            }
            self.selected = p.to_owned();
        }
    }
    fn allowed(&self, p: &Path) -> bool {
        self.roots.iter().any(|root| p.starts_with(root))
            && p.parent()
                .and_then(|parent| parent.canonicalize().ok())
                .is_some_and(|real| Some(real.as_path()) == p.parent())
    }
}
fn mapped(p: &Path, old: &Path, new: &Path) -> PathBuf {
    match p.strip_prefix(old) {
        Ok(rest) if rest.as_os_str().is_empty() => new.to_owned(),
        Ok(rest) => new.join(rest),
        _ => p.to_owned(),
    }
}

impl Axon {
    pub fn refresh_project(&mut self, scroll: bool, cx: &mut Context<Self>) {
        self.project.epoch += 1;
        let epoch = self.project.epoch;
        let roots = self.project.roots.clone();
        let expanded = self.project.expanded.clone();
        let hidden = self.settings.hidden;
        cx.spawn(async move |weak, cx| {
            let rows = cx
                .background_executor()
                .spawn(async move { files::visible(roots, expanded, hidden) })
                .await;
            let _ = weak.update(cx, |s, cx| {
                if s.project.epoch != epoch {
                    return;
                }
                let changed = s.project.rows != rows;
                if changed {
                    s.project.rows = rows;
                }
                if scroll {
                    s.project.scroll_to_selection()
                }
                if changed || scroll {
                    cx.notify()
                }
            });
        })
        .detach()
    }
    pub fn set_folder(&mut self, path: PathBuf, add: bool, cx: &mut Context<Self>) {
        let Ok(path) = path.canonicalize() else {
            self.message = "Folder not found".into();
            return;
        };
        if !path.is_dir() || fs::read_dir(&path).is_err() {
            self.message = "Choose a readable directory".into();
            return;
        }
        if add {
            if self
                .project
                .roots
                .iter()
                .any(|r| path.starts_with(r) || r.starts_with(&path))
            {
                self.message = "Choose a folder outside the existing workspace roots".into();
                return;
            }
            self.project.roots.push(path.clone());
        } else {
            self.project.roots = vec![path.clone()];
            self.dir = path.clone();
            self.project.expanded.clear();
            self.project.clipboard = None;
        }
        self.session.folders.retain(|p| *p != path);
        self.session.folders.insert(0, path.clone());
        self.session.folders.truncate(20);
        self.project.selected = path.clone();
        self.project.expanded.insert(path);
        self.side = 1;
        self.refresh_branch(cx);
        self.zen = false;
        self.message.clear();
        self.refresh_project(true, cx);
        self.persist();
        cx.notify()
    }
    fn choose_path(&mut self, cmd: &str, w: &mut Window, cx: &mut Context<Self>) {
        let folder = cmd != "Open";
        let add = cmd == "Add folder to workspace";
        let request = cx.prompt_for_paths(PathPromptOptions {
            files: !folder,
            directories: folder,
            multiple: !folder,
            prompt: Some(if folder { "Open Folder" } else { "Open File" }.into()),
        });
        cx.spawn_in(w, async move |weak, cx| {
            let result = request.await;
            let _ = weak.update_in(cx, |s, w, cx| match result {
                Ok(Ok(Some(paths))) => {
                    for path in paths {
                        if folder {
                            s.set_folder(path, add, cx)
                        } else {
                            s.open(path, cx)
                        }
                    }
                }
                Ok(Ok(None)) => {}
                Ok(Err(error)) if cfg!(target_os = "macos") => {
                    s.message = format!("Cannot open the macOS file picker • {error}");
                    cx.notify();
                }
                Err(_) if cfg!(target_os = "macos") => {
                    s.message = "The macOS file picker closed without a response".into();
                    cx.notify();
                }
                _ => s.prompt(
                    if add {
                        "Add folder path"
                    } else if folder {
                        "Folder path"
                    } else {
                        "Open path"
                    },
                    vec![],
                    &s.dir.display().to_string(),
                    w,
                    cx,
                ),
            });
        })
        .detach();
    }
    pub fn reveal_tab(&mut self, cx: &mut Context<Self>) {
        if let Some(path) = self.tab().path.clone() {
            self.project.expand_to(&path);
            self.refresh_project(true, cx)
        }
    }
    fn move_entry(&mut self, path: &Path, to: &Path, cx: &mut Context<Self>) -> anyhow::Result<()> {
        self.check_source(path)?;
        ensure!(
            self.project.allowed(to),
            "Destination outside the workspace"
        );
        ensure!(
            !self
                .tabs
                .iter()
                .any(|t| t.path.as_ref().is_some_and(|p| p.starts_with(to))),
            "Destination already open in the editor"
        );
        if path.is_file() {
            ensure!(
                files::notebook(path) == files::notebook(to),
                "Keep the .ipynb extension for notebooks"
            )
        }
        files::relocate(path, to)?;
        let remap = |p: &PathBuf| mapped(p, path, to);
        for tab in &mut self.tabs {
            tab.path = tab.path.as_ref().map(remap)
        }
        self.session.recent = self.session.recent.iter().map(remap).collect();
        self.project.closed = self.project.closed.iter().map(remap).collect();
        self.session.folds = std::mem::take(&mut self.session.folds)
            .into_iter()
            .map(|(k, v)| (remap(&k), v))
            .collect();
        self.project.expanded = self.project.expanded.iter().map(remap).collect();
        self.project.expand_to(to);
        self.project.clipboard = None;
        self.refresh_project(true, cx);
        self.persist();
        Ok(())
    }
    fn check_source(&self, path: &Path) -> anyhow::Result<()> {
        ensure!(
            self.project.allowed(path) && !self.project.roots.iter().any(|r| r.starts_with(path)),
            "Workspace roots are protected"
        );
        ensure!(
            !self
                .tabs
                .iter()
                .any(|t| t.saving && t.path.as_ref().is_some_and(|p| p.starts_with(path)))
                && !self.project.loading.iter().any(|p| p.starts_with(path)),
            "Wait for pending reads or saves to finish"
        );
        Ok(())
    }
    fn paste_entry(
        &mut self,
        path: PathBuf,
        cut: bool,
        parent: PathBuf,
        cx: &mut Context<Self>,
    ) -> anyhow::Result<()> {
        self.check_source(&path)?;
        let mut to = parent.join(path.file_name().unwrap());
        if !cut && to == path {
            let stem = path.file_stem().unwrap_or_default().to_string_lossy();
            let extension = path
                .extension()
                .map(|x| format!(".{}", x.to_string_lossy()))
                .unwrap_or_default();
            to = parent.join(format!("{stem} copy{extension}"));
        }
        ensure!(self.project.allowed(&to), "Invalid target folder");
        if cut {
            return self.move_entry(&path, &to, cx);
        }
        self.message = "Copying…".into();
        cx.spawn(async move |weak, cx| {
            let (result, to) = cx
                .background_executor()
                .spawn(async move { (files::copy(&path, &to), to) })
                .await;
            let _ = weak.update(cx, |s, cx| {
                match result {
                    Ok(()) => {
                        s.message = "Copied".into();
                        s.project.expand_to(&to);
                        s.refresh_project(true, cx)
                    }
                    Err(e) => s.message = format!("{e:#}"),
                }
                cx.notify()
            });
        })
        .detach();
        Ok(())
    }
    pub fn file_submit(
        &mut self,
        kind: &str,
        value: &str,
        cx: &mut Context<Self>,
    ) -> anyhow::Result<()> {
        let path = self
            .project
            .active_prompt
            .take()
            .ok_or_else(|| anyhow::anyhow!("No selection"))?;
        match kind {
            "Move to Trash?" if value == "Move to Trash" => {
                self.check_source(&path)?;
                ensure!(
                    !self.tabs.iter().any(|t| t
                        .path
                        .as_ref()
                        .is_some_and(|p| p.starts_with(&path))
                        && (t.dirty || t.inflight.is_some() || t.tx.is_some())),
                    "Save and close running or edited tabs first"
                );
                files::trash(&path)?;
                let active = self.tab().id;
                self.tabs
                    .retain(|t| !t.path.as_ref().is_some_and(|p| p.starts_with(&path)));
                if self.tabs.is_empty() {
                    self.add(Book::default(), None, None)
                }
                self.active = self.tabs.iter().position(|t| t.id == active).unwrap_or(0);
                self.session.recent.retain(|p| !p.starts_with(&path));
                self.project.selected = path.parent().unwrap().to_owned();
                self.project.expanded.retain(|p| !p.starts_with(&path));
                self.refresh_project(true, cx);
                self.persist();
            }
            "Move to Trash?" => {}
            "Rename" => self.move_entry(
                &path,
                &files::child(
                    path.parent()
                        .ok_or_else(|| anyhow::anyhow!("Invalid path"))?,
                    value,
                )?,
                cx,
            )?,
            _ => {
                let mut dest = files::child(&path, value)?;
                if kind == "New notebook" && !files::notebook(&dest) {
                    dest.set_extension("ipynb");
                }
                ensure!(
                    self.project.allowed(&dest),
                    "Choose a folder inside this workspace"
                );
                files::create(&dest, kind == "New folder")?;
                self.project.expand_to(&dest);
                if kind == "New folder" {
                    self.project.expanded.insert(dest);
                } else {
                    self.open(dest, cx)
                }
                self.refresh_project(true, cx);
            }
        }
        Ok(())
    }
    pub fn project_command(
        &mut self,
        cmd: &str,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> anyhow::Result<()> {
        let path = self.project.selected.clone();
        self.project.menu = None;
        match cmd {
            "Open" | "Open folder" | "Add folder to workspace" => self.choose_path(cmd, w, cx),
            "Open path" | "Folder path" => self.prompt(cmd, vec![], "", w, cx),
            "Recent folders" => self.prompt(
                cmd,
                self.session
                    .folders
                    .iter()
                    .map(|p| p.display().to_string())
                    .collect(),
                "",
                w,
                cx,
            ),
            "Remove folder from workspace" => {
                ensure!(
                    self.project.roots.len() > 1 && self.project.roots.contains(&path),
                    "Select an additional project root"
                );
                self.project.roots.retain(|p| *p != path);
                self.dir = self.project.roots[0].clone();
                self.project.expanded.retain(|p| !p.starts_with(&path));
                self.project.selected = self.dir.clone();
                self.refresh_project(true, cx);
                self.persist()
            }
            "Quick open" | "Search in files" => self.open_search(cmd, w, cx),
            "New file" | "New folder" | "New notebook" | "Rename" => {
                let target = if cmd == "Rename" {
                    self.check_source(&path)?;
                    path
                } else {
                    self.project.parent()
                };
                let default = if cmd == "Rename" {
                    target
                        .file_name()
                        .unwrap_or_default()
                        .to_string_lossy()
                        .into_owned()
                } else if cmd == "New notebook" {
                    "Untitled.ipynb".into()
                } else {
                    String::new()
                };
                self.project.active_prompt = Some(target);
                self.prompt(cmd, vec![], &default, w, cx);
            }
            "Move to Trash" => {
                self.check_source(&path)?;
                self.project.active_prompt = Some(path);
                self.prompt(
                    "Move to Trash?",
                    vec!["Cancel".into(), "Move to Trash".into()],
                    "",
                    w,
                    cx,
                )
            }
            "Cut" | "Copy" => {
                self.check_source(&path)?;
                self.project.clipboard = Some((path, cmd == "Cut"));
                self.message = format!("{cmd} • choose a folder and paste")
            }
            "Paste" => {
                if let Some((src, cut)) = self.project.clipboard.clone() {
                    self.paste_entry(src, cut, self.project.parent(), cx)?
                }
            }
            "Duplicate item" => {
                self.check_source(&path)?;
                self.paste_entry(path.clone(), false, path.parent().unwrap().into(), cx)?
            }
            "Copy path" | "Copy relative path" => {
                let p = if cmd == "Copy relative path" {
                    self.project
                        .roots
                        .iter()
                        .find_map(|r| path.strip_prefix(r).ok())
                        .unwrap_or(&path)
                } else {
                    &path
                };
                cx.write_to_clipboard(ClipboardItem::new_string(ui::display_path(p)));
                self.message = "Path copied".into()
            }
            "Open in terminal" => self.shell_here(self.project.parent(), w, cx),
            "Show in file manager" => cx.reveal_path(&path),
            "Collapse folders" | "Refresh explorer" => {
                if cmd == "Collapse folders" {
                    self.project.expanded = self.project.roots.iter().cloned().collect();
                    self.project.selected = self.dir.clone();
                }
                self.refresh_project(false, cx)
            }
            "Reveal active file" | "Focus explorer" => {
                if cmd == "Focus explorer" && self.project.focus.is_focused(w) {
                    self.action("Edit", w, cx)
                } else {
                    self.side = 1;
                    self.zen = false;
                    if f32::from(w.viewport_size().width)
                        < self.settings.left + self.settings.right + 490.
                    {
                        self.right = false;
                    }
                    self.project.focus.focus(w, cx);
                    self.current().editing = false;
                    self.reveal_tab(cx)
                }
            }
            "Previous tab" | "Next tab" => {
                let n = self.tabs.len();
                self.active = (self.active + if cmd == "Next tab" { 1 } else { n - 1 }) % n;
                self.focus.focus(w, cx);
                self.current().editing = false;
                self.reveal_tab(cx)
            }
            "Reopen closed tab" => {
                if let Some(path) = self.project.closed.pop() {
                    self.open(path, cx)
                }
            }
            "Save all" => {
                for i in 0..self.tabs.len() {
                    if self.tabs[i].dirty
                        && let Some(p) = self.tabs[i].path.clone()
                    {
                        self.write(i, Some(p), false, false, cx)
                    }
                }
            }
            "Close all tabs" => {
                ensure!(
                    !self.tabs.iter().any(|t| t.dirty || t.saving),
                    "Save open tabs before closing all"
                );
                self.project
                    .closed
                    .extend(self.tabs.drain(..).filter_map(|t| t.path));
                self.add(Book::default(), None, None);
                self.focus.focus(w, cx)
            }
            _ => {}
        }
        Ok(())
    }
}
