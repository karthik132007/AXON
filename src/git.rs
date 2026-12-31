//! Native source control. Only an explicit action can change a repository or
//! contact a remote. Refreshes and previews are scoped to one workspace root.
use super::*;
mod repo;
#[cfg(feature = "ui-smoke")]
pub mod smoke;
mod view;
use repo::{Action, Review, Snapshot};

struct Preview {
    item: Review,
    lines: Vec<view::Line>,
    scroll: UniformListScrollHandle,
    sources: bool,
}

#[derive(Default)]
pub struct Git {
    directory: PathBuf,
    badge: Option<(PathBuf, String)>,
    repo: Option<Arc<Snapshot>>,
    error: String,
    notice: String,
    busy: bool,
    loading: bool,
    checked: bool,
    epoch: usize,
    request: usize,
    preview: Option<Preview>,
    message: Option<Entity<InputState>>,
    folded: HashSet<&'static str>,
    scope: Option<String>,
    limit: usize,
    file_page: [usize; 2],
    confirmation: Option<Action>,
}

impl Git {
    #[cfg(not(axon_store))]
    pub fn is_busy(&self) -> bool {
        self.busy
    }
    fn close(&mut self) {
        self.request += 1;
        self.preview = None;
    }
    pub fn reviewing(&self) -> bool {
        self.preview.is_some()
    }
    fn branch_choices(&self) -> Vec<String> {
        self.repo
            .iter()
            .flat_map(|r| &r.branches)
            .map(|b| format!("{}   {}", if b.remote { "Remote" } else { "Local" }, b.name))
            .collect()
    }
}

fn git_path(path: &Path) -> &Path {
    #[cfg(windows)]
    let path = dunce::simplified(path);
    path
}

impl Axon {
    fn git_folder(&self) -> PathBuf {
        self.tab()
            .path
            .as_ref()
            .and_then(|file| {
                self.project
                    .roots
                    .iter()
                    .find(|root| git_path(file).starts_with(git_path(root)))
            })
            .unwrap_or(&self.dir)
            .clone()
    }
    pub fn refresh_branch(&mut self, cx: &mut Context<Self>) {
        let dir = self.git_folder();
        cx.spawn(async move |weak, cx| {
            let badge = cx
                .background_executor()
                .spawn(async move { repo::branch_label(&dir).map(|name| (dir, name)) })
                .await;
            let _ = weak.update(cx, |s, cx| {
                if s.git.badge != badge {
                    s.git.badge = badge;
                    cx.notify();
                }
            });
        })
        .detach();
    }
    pub fn git_commands(&self) -> &'static [&'static str] {
        if self.side == 4 && self.git.repo.is_some() {
            &[
                "Git switch branch",
                "Git create branch",
                "Git filter commits",
                "Git find commit",
                "Git stage all",
                "Git unstage all",
                "Git commit",
                "Git fetch",
                "Git pull",
                "Git push",
            ]
        } else {
            &[]
        }
    }

    fn select_git(&mut self, dir: PathBuf, w: &mut Window, cx: &mut Context<Self>) {
        if self.git.busy {
            return;
        }
        if self.git.directory != dir {
            let field = cx.new(|cx| InputState::new(w, cx).placeholder("Commit message"));
            self.git = Git {
                directory: dir,
                message: Some(field),
                epoch: self.git.epoch + 1,
                request: self.git.request + 1,
                limit: 60,
                ..Default::default()
            };
        }
        self.refresh_git(cx);
    }
    pub fn refresh_git(&mut self, cx: &mut Context<Self>) {
        if self.git.loading || self.git.busy || self.git.directory.as_os_str().is_empty() {
            return;
        }
        let g = &mut self.git;
        g.loading = true;
        g.epoch += 1;
        let (epoch, dir, scope, limit) = (g.epoch, g.directory.clone(), g.scope.clone(), g.limit);
        cx.spawn(async move |weak, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { repo::inspect(&dir, scope.as_deref(), limit) })
                .await;
            let _ = weak.update(cx, |s, cx| {
                let g = &mut s.git;
                if epoch != g.epoch {
                    return;
                }
                g.loading = false;
                g.checked = true;
                match result {
                    Ok(snapshot) => {
                        let repo = snapshot.map(Arc::new);
                        if repo.is_some() && g.repo == repo && g.error.is_empty() {
                            return;
                        }
                        if let Some(scope) = &g.scope
                            && !repo
                                .as_ref()
                                .is_some_and(|r| r.branches.iter().any(|b| b.reference() == *scope))
                        {
                            g.scope = None;
                        }
                        if g.repo.as_ref().map(|r| &r.root) != repo.as_ref().map(|r| &r.root) {
                            g.close();
                        }
                        if let Some(p) = &g.preview
                            && let Review::File(c, _) = &p.item
                            && !repo.as_ref().is_some_and(|r| r.changes.contains(c))
                        {
                            g.close();
                        }
                        if let Some(r) = &repo {
                            g.badge = Some((g.directory.clone(), r.title().to_owned()));
                        }
                        g.repo = repo;
                        g.error.clear();
                    }
                    Err(e) => {
                        g.error = e.to_string();
                        g.repo = None;
                        g.close();
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }
    fn review(&mut self, item: Review, sources: bool, w: &mut Window, cx: &mut Context<Self>) {
        let Some(repo) = &self.git.repo else { return };
        let root = repo.root.clone();
        self.git.close();
        let request = self.git.request;
        self.git.preview = Some(Preview {
            item: item.clone(),
            lines: view::lines("Loading changes…"),
            scroll: UniformListScrollHandle::new(),
            sources,
        });
        self.current().editing = false;
        self.focus.focus(w, cx);
        cx.notify();
        cx.spawn(async move |weak, cx| {
            let lines = cx
                .background_executor()
                .spawn(async move {
                    let diff = if sources {
                        item.notebook_patch(&root)
                    } else {
                        item.patch(&root)
                    };
                    view::lines(&diff.unwrap_or_else(|e| format!("Cannot show diff · {e}")))
                })
                .await;
            let _ = weak.update(cx, |s, cx| {
                if request == s.git.request
                    && let Some(p) = &mut s.git.preview
                {
                    p.lines = lines;
                    cx.notify();
                }
            });
        })
        .detach();
    }
    fn change_git(&mut self, action: Action, w: &mut Window, cx: &mut Context<Self>) {
        if self.git.busy {
            return;
        }
        let snapshot = self.git.repo.clone();
        let root = match &snapshot {
            Some(repo) => repo.root.clone(),
            None if matches!(action, Action::Init) => self.git.directory.clone(),
            None => return,
        };
        let mut open = vec![];
        if action.changes_files() {
            for t in &self.tabs {
                if let Some(path) = &t.path
                    && git_path(path).starts_with(git_path(&root))
                {
                    if t.dirty || t.saving || t.inflight.is_some() || !t.queue.is_empty() {
                        self.git.notice =
                            "Save changes and finish running cells before switching or pulling."
                                .into();
                        cx.notify();
                        return;
                    }
                    open.push((t.id, t.rev, path.clone(), t.original.clone()));
                }
            }
        }
        self.git.busy = true;
        self.git.epoch += 1;
        self.git.loading = false;
        self.git.notice = format!("{}…", action.description());
        cx.notify();
        cx.spawn_in(w, async move |weak, cx| {
            let (action, result, reload) = cx
                .background_executor()
                .spawn(async move {
                    let result = action.apply(&root, snapshot.as_deref());
                    let mut reload = vec![];
                    if result.is_ok() {
                        for (id, rev, path, original) in open {
                            let data = path
                                .symlink_metadata()
                                .ok()
                                .filter(|m| m.is_file())
                                .and_then(|_| read_book(&path).ok());
                            if data
                                .as_ref()
                                .is_some_and(|(_, bytes)| original.as_deref() == Some(bytes))
                            {
                                continue;
                            }
                            reload.push((id, rev, path, data));
                        }
                    }
                    (action, result, reload)
                })
                .await;
            let _ = weak.update_in(cx, |s, w, cx| {
                s.git.busy = false;
                match result {
                    Ok(()) => {
                        s.git.close();
                        s.git.notice = format!("{} complete", action.description());
                        if let Action::Commit(sent) = &action
                            && let Some(field) = &s.git.message
                            && field.read(cx).value().as_ref() == sent
                        {
                            field.update(cx, |f, cx| f.set_value("", w, cx));
                        }
                        if matches!(action, Action::Switch(_) | Action::Create(_)) {
                            s.git.scope = None;
                        }
                        for (id, rev, path, data) in reload {
                            let Some(t) = s
                                .tabs
                                .iter_mut()
                                .find(|t| t.id == id && t.path.as_ref() == Some(&path))
                            else {
                                continue;
                            };
                            if let Some((book, bytes)) = data
                                && t.rev == rev
                                && !t.dirty
                                && !t.saving
                                && t.tx.is_none()
                            {
                                let current = t.current.min(book.cells.len().saturating_sub(1));
                                *t = Tab::new(
                                    s.next_id,
                                    book,
                                    Some(path),
                                    Some(bytes),
                                    t.python.clone(),
                                    t.folds.clone(),
                                );
                                s.next_id += 1;
                                if !t.book.cells.is_empty() {
                                    t.jump(current);
                                }
                            } else {
                                s.git.notice = format!(
                                    "{} changed on disk. Review the open tab before saving.",
                                    ui::display_path(&path)
                                );
                            }
                        }
                        if action.changes_files() {
                            s.refresh_project(false, cx);
                        }
                    }
                    Err(e) => s.git.notice = format!("{} failed · {e}", action.description()),
                }
                s.refresh_git(cx);
                cx.notify();
            });
        })
        .detach();
    }

    fn confirm_git(
        &mut self,
        action: Action,
        label: String,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.git.confirmation = Some(action);
        self.prompt("Git confirmation", vec!["Cancel".into(), label], "", w, cx);
    }
    pub fn git_action(&mut self, cmd: &str, w: &mut Window, cx: &mut Context<Self>) {
        let opening = self.side != 4;
        self.side = 4;
        self.right = false;
        self.zen = false;
        if opening || self.git.directory.as_os_str().is_empty() {
            self.git.close();
            let dir = self.git_folder();
            self.select_git(dir, w, cx);
        }
        if self.git.busy && cmd != "Git close diff" {
            return;
        }
        match cmd {
            "Source Control" | "Git refresh" => {
                self.git.notice.clear();
                if let Some(p) = &self.git.preview {
                    self.review(p.item.clone(), p.sources, w, cx);
                }
                self.refresh_git(cx);
            }
            "Git repositories" => {
                let mut dirs = self.project.roots.clone();
                if let Some(path) = self.tab().path.as_ref().and_then(|p| p.parent())
                    && !dirs.iter().any(|d| d == path)
                {
                    dirs.push(path.to_owned());
                }
                self.prompt(
                    cmd,
                    dirs.iter().map(|p| p.display().to_string()).collect(),
                    "",
                    w,
                    cx,
                );
            }
            "Git initialize" => self.confirm_git(
                Action::Init,
                format!("Initialize {}", ui::display_path(&self.git.directory)),
                w,
                cx,
            ),
            "Git switch branch" => self.prompt(cmd, self.git.branch_choices(), "", w, cx),
            "Git create branch" => self.prompt(cmd, vec![], "", w, cx),
            "Git filter commits" => {
                let mut choices = vec!["All branches".into()];
                choices.extend(self.git.branch_choices());
                self.prompt(cmd, choices, "", w, cx)
            }
            "Git find commit" => {
                let options = self
                    .git
                    .repo
                    .iter()
                    .flat_map(|r| &r.commits)
                    .map(|c| format!("{}   {}   ·   {}", &c.id[..8], c.subject, c.author))
                    .collect();
                self.prompt(cmd, options, "", w, cx);
            }
            "Git stage all" | "Git unstage all" => {
                if let Some(r) = &self.git.repo {
                    let (action, count) = if cmd == "Git stage all" {
                        (Action::Stage(None), r.unstaged())
                    } else {
                        (Action::Unstage(None), r.staged())
                    };
                    if count > view::PAGE || git_path(&r.root) != git_path(&self.git.directory) {
                        let label = format!(
                            "{} for all {count} files in {}",
                            action.description(),
                            ui::display_path(&r.root)
                        );
                        self.confirm_git(action, label, w, cx);
                    } else {
                        self.change_git(action, w, cx);
                    }
                }
            }
            "Git commit" => {
                if let Some(field) = &self.git.message {
                    let message = field.read(cx).value().to_string();
                    if message.trim().is_empty() {
                        field.update(cx, |f, cx| f.focus(w, cx));
                        self.git.notice =
                            ui::shortcut_label("Enter a message and press Ctrl+Enter").to_string();
                    } else {
                        self.change_git(Action::Commit(message), w, cx);
                    }
                }
            }
            "Git fetch" => self.change_git(Action::Fetch, w, cx),
            "Git pull" => {
                if let Some(r) = &self.git.repo {
                    self.confirm_git(
                        Action::Pull,
                        format!("Fast-forward {} from {}", r.branch, r.upstream),
                        w,
                        cx,
                    );
                }
            }
            "Git push" => {
                if let Some(r) = &self.git.repo {
                    if let Some((remote, target)) = r.tracking() {
                        self.confirm_push(remote.clone(), target.clone(), w, cx);
                    } else if r.remotes.len() == 1 {
                        self.confirm_push(
                            r.remotes[0].clone(),
                            format!("refs/heads/{}", r.branch),
                            w,
                            cx,
                        );
                    } else if r.remotes.is_empty() {
                        self.git.notice = "Add a Git remote in the terminal first.".into();
                    } else {
                        self.prompt("Git publish branch", r.remotes.clone(), "", w, cx);
                    }
                }
            }
            "Git close diff" => {
                self.git.close();
                self.focus.focus(w, cx);
            }
            _ => {}
        }
        cx.notify();
    }
    fn confirm_push(
        &mut self,
        remote: String,
        target: String,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(r) = &self.git.repo else { return };
        let label = format!(
            "Push {} to {remote}/{}",
            r.branch,
            target.trim_start_matches("refs/heads/")
        );
        self.confirm_git(Action::Push(remote, target), label, w, cx);
    }
    pub fn git_submit(
        &mut self,
        kind: &str,
        value: String,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match kind {
            "Git confirmation" => {
                if let Some(action) = self.git.confirmation.take()
                    && value != "Cancel"
                {
                    self.change_git(action, w, cx);
                }
            }
            "Git repositories" => self.select_git(PathBuf::from(value), w, cx),
            "Git create branch" => self.change_git(Action::Create(value), w, cx),
            "Git publish branch" => {
                if let Some(r) = &self.git.repo {
                    self.confirm_push(value, format!("refs/heads/{}", r.branch), w, cx);
                }
            }
            "Git find commit" => {
                if let Some(c) = self
                    .git
                    .repo
                    .iter()
                    .flat_map(|r| &r.commits)
                    .find(|c| value.starts_with(&c.id[..8]))
                {
                    self.review(Review::Commit(c.id.clone()), false, w, cx);
                }
            }
            "Git filter commits" | "Git switch branch" => {
                let branch = self
                    .git
                    .branch_choices()
                    .iter()
                    .position(|s| s == &value)
                    .and_then(|i| self.git.repo.as_ref()?.branches.get(i))
                    .cloned();
                if kind == "Git filter commits" {
                    self.git.scope = branch.map(|b| b.reference());
                    self.git.limit = 60;
                    self.git.loading = false;
                    self.refresh_git(cx);
                } else if let Some(b) = branch {
                    self.change_git(Action::Switch(b), w, cx);
                }
            }
            _ => {}
        }
    }

    pub fn git_key(&mut self, key: &str, w: &mut Window, cx: &mut Context<Self>) -> bool {
        if self.side != 4 {
            return false;
        }
        if self.git_input_focused(w, cx) {
            match key {
                "ctrl-enter" => self.git_action("Git commit", w, cx),
                "escape" => self.focus.focus(w, cx),
                _ => return false,
            }
        } else if !self.terminal_focus.is_focused(w)
            && self.git.reviewing()
            && matches!(key, "escape" | "ctrl-w")
        {
            self.git_action("Git close diff", w, cx);
        } else {
            return false;
        }
        true
    }
    pub fn git_input_focused(&self, w: &Window, cx: &App) -> bool {
        self.side == 4
            && self
                .git
                .message
                .as_ref()
                .is_some_and(|f| f.focus_handle(cx).is_focused(w))
    }
}
