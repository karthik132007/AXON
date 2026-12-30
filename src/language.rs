use super::*;
use component::input::{CompletionProvider, HoverProvider, Rope, RopeExt};
use lsp_types::{CompletionContext, CompletionResponse, CompletionTriggerKind};
use std::io::{BufRead, BufReader, Write};
use std::process::Stdio;
use std::sync::mpsc;

fn analyze(input: V) -> anyhow::Result<V> {
    let mut child = kernel::bridge_command()?
        .args(["-I", "-c", include_str!("../python/language.py")])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()?;
    child
        .stdin
        .take()
        .unwrap()
        .write_all(input.to_string().as_bytes())?;
    Ok(serde_json::from_slice(&child.wait_with_output()?.stdout)?)
}
impl Axon {
    pub fn language(&mut self, cmd: &str, cx: &mut Context<Self>) {
        let t = self.tab();
        let i = t.current;
        let Some(c) = t.book.cells.get(i) else { return };
        if c.kind() != "code" {
            self.message = "Select a code cell for Python tools".into();
            return;
        }
        let (id, rev) = (t.id, t.rev);
        let pos = t
            .editors
            .get(&c.key)
            .map(|e| e.read(cx).cursor_position())
            .unwrap_or_default();
        let cells = t
            .book
            .cells
            .iter()
            .map(|c| {
                if c.kind() == "code" {
                    c.source()
                } else {
                    String::new()
                }
            })
            .collect::<Vec<_>>();
        let input =
            json!({"cells":cells,"index":i,"action":cmd,"line":pos.line,"col":pos.character});
        cx.spawn(async move |weak, cx| {
            let result = cx
                .background_executor()
                .spawn(async move { analyze(input) })
                .await;
            let _ = weak.update(cx, |s, cx| {
                if s.tab().id != id || s.tab().rev != rev || s.tab().current != i {
                    return;
                }
                match result {
                    Err(e) => s.message = e.to_string(),
                    Ok(v) => {
                        if let Some(text) = v["text"].as_str() {
                            let t = s.current();
                            t.checkpoint();
                            let c = &mut t.book.cells[i];
                            c.set(text);
                            t.editors.remove(&c.key);
                            t.refresh();
                            s.dirty(s.active, cx)
                        } else if let Some(a) = v["indices"].as_array() {
                            s.run_indices(
                                a.iter()
                                    .filter_map(|x| x.as_u64().map(|v| v as usize))
                                    .collect(),
                                "normal",
                                cx,
                            )
                        } else if let Some(i) = v["index"].as_u64() {
                            s.current().jump(i as usize)
                        } else if let Some(issues) = v["issues"].as_array() {
                            s.issues = issues.clone();
                            s.side = 5;
                            s.message = format!("{} Ruff diagnostics", issues.len())
                        } else if let Some(text) = v["info"].as_str() {
                            s.issues = vec![json!({"label":text,"index":i})];
                            s.side = 5
                        }
                    }
                }
                cx.notify()
            });
        })
        .detach()
    }
}

// One persistent, serialized Pyrefly worker per window. Keep the parser warm across
// cells and skip requests canceled while an earlier import was being indexed.
type Items = Vec<lsp_types::CompletionItem>;
#[derive(serde::Deserialize)]
#[serde(untagged)]
enum Answer {
    Ready {
        #[serde(rename = "ready")]
        _ready: bool,
    },
    Suggestions {
        items: Items,
    },
    Type {
        hover: String,
    },
    Shapes {
        hints: Vec<lsp_types::InlayHint>,
        diagnostics: Vec<lsp_types::Diagnostic>,
    },
    Error {
        info: String,
    },
    Signature {
        signature: Option<Signature>,
    },
}
type Request = (Snapshot, async_channel::Sender<anyhow::Result<Answer>>);

struct Snapshot {
    cells: Vec<Cell>,
    directory: PathBuf,
    root: PathBuf,
    python: String,
    pos: lsp_types::Position,
    action: &'static str,
}

impl Snapshot {
    fn capture(s: &Axon, index: usize, pos: lsp_types::Position, action: &'static str) -> Self {
        let t = s.tab();
        Self {
            cells: if action == "Warm" {
                Vec::new()
            } else {
                t.book.cells[..=index].to_vec()
            },
            action,
            directory: t
                .path
                .as_deref()
                .and_then(Path::parent)
                .unwrap_or(&s.dir)
                .to_owned(),
            root: s.dir.clone(),
            python: t.python.clone(),
            pos,
        }
    }

    // Copy only shared cell handles on the UI thread. Extract the source and
    // serialize it on the worker, without ever sending saved outputs to Pyrefly.
    fn input(self) -> V {
        let cells: Vec<_> = self
            .cells
            .iter()
            .filter(|c| c.kind() == "code")
            .map(Cell::source)
            .collect();
        json!({
            "action": self.action, "cells": cells,
            "line": self.pos.line, "col": self.pos.character,
            "root": self.root, "directory": self.directory, "python": self.python
        })
    }
}

#[derive(Default)]
pub struct Pyrefly(std::sync::OnceLock<mpsc::Sender<Request>>);

impl Pyrefly {
    #[cfg(feature = "ui-smoke")]
    pub fn requested(&self) -> bool {
        self.0.get().is_some()
    }

    fn request(&self, input: Snapshot) -> async_channel::Receiver<anyhow::Result<Answer>> {
        let queue = self.0.get_or_init(|| {
            let (tx, rx) = mpsc::channel::<Request>();
            std::thread::spawn(move || {
                let mut process = None;
                for (input, reply) in rx {
                    if reply.is_closed() {
                        continue;
                    }
                    let result = query(&mut process, input.input());
                    if result.is_err() {
                        stop(&mut process);
                    }
                    let _ = reply.try_send(result);
                }
                stop(&mut process);
            });
            tx
        });
        let (reply, rx) = async_channel::bounded(1);
        let _ = queue.send((input, reply));
        rx
    }
}

fn stop(process: &mut Option<std::process::Child>) {
    if let Some(mut child) = process.take() {
        drop(child.stdin.take());
        let _ = child.wait();
    }
}

fn query(process: &mut Option<std::process::Child>, input: V) -> anyhow::Result<Answer> {
    if process.is_none() {
        *process = Some(
            kernel::bridge_command()?
                .args([
                    "-I",
                    "-u",
                    "-c",
                    include_str!("../python/pyrefly_server.py"),
                ])
                .arg(
                    std::env::current_exe()?
                        .parent()
                        .unwrap()
                        .join("../lib/axon/pyrefly"),
                )
                .env_remove("VIRTUAL_ENV")
                .env_remove("CONDA_PREFIX")
                .env_remove("PYTHONPATH")
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .spawn()?,
        );
    }
    let child = process.as_mut().unwrap();
    writeln!(child.stdin.as_mut().unwrap(), "{input}")?;
    let mut line = String::new();
    BufReader::new(child.stdout.as_mut().unwrap()).read_line(&mut line)?;
    anyhow::ensure!(
        !line.is_empty(),
        "Pyrefly worker stopped. Check the AXON Python environment."
    );
    Ok(serde_json::from_str(&line)?)
}

fn auto_trigger(text: &Rope, offset: usize) -> bool {
    let mut prev = text.chars_at(offset).reversed();
    match prev.next() {
        Some('.') => true,
        Some(' ') => {
            let word: Vec<_> = prev
                .take_while(|c| c.is_alphanumeric() || *c == '_')
                .take(7)
                .collect();
            matches!(
                word.into_iter().rev().collect::<String>().as_str(),
                "import" | "from"
            )
        }
        Some(c) if c.is_alphanumeric() || c == '_' => prev.next().is_some_and(|p| {
            p == '.' || p == '_' || p.is_alphabetic() || (p.is_numeric() && !c.is_numeric())
        }),
        _ => false,
    }
}

pub struct PythonProvider {
    pub owner: WeakEntity<Axon>,
    pub tab: usize,
    pub key: String,
}
impl CompletionProvider for PythonProvider {
    fn is_completion_trigger(&self, _: usize, text: &str, _: &mut App) -> bool {
        text.chars().count() == 1
            && text.starts_with(|c: char| c.is_alphanumeric() || matches!(c, '_' | '.' | ' '))
    }

    fn completions(
        &self,
        text: &Rope,
        offset: usize,
        trigger: CompletionContext,
        _: &mut Window,
        cx: &mut App,
    ) -> Task<anyhow::Result<CompletionResponse>> {
        let manual = trigger.trigger_kind == CompletionTriggerKind::INVOKED;
        if !manual && !auto_trigger(text, offset) {
            return Task::ready(Ok(CompletionResponse::Array(vec![])));
        }
        let pos = text.offset_to_position(offset);
        let owner = self.owner.clone();
        let (tab, key) = (self.tab, self.key.clone());
        cx.spawn(async move |cx| {
            if !manual {
                cx.background_executor()
                    .timer(Duration::from_millis(110))
                    .await;
            }
            // Read after the editor's Change event has synced the cell, outside
            // the input handler (which can itself be called from an Axon update).
            let request = owner.read_with(cx, |s, _| {
                let t = s.tab();
                let c = t.book.cells.get(t.current)?;
                if t.id != tab || c.key != key || c.kind() != "code" {
                    return None;
                }
                Some(
                    s.pyrefly
                        .request(Snapshot::capture(s, t.current, pos, "Complete")),
                )
            })?;
            let Some(request) = request else {
                return Ok(CompletionResponse::Array(vec![]));
            };
            let error = match request.recv().await? {
                Ok(Answer::Suggestions { items }) if !manual || !items.is_empty() => {
                    return Ok(CompletionResponse::Array(items));
                }
                Ok(Answer::Error { info }) => format!("Pyrefly: {info}"),
                Ok(_) => "No Python suggestions here".to_owned(),
                Err(e) => format!("Python suggestions: {e}"),
            };
            owner.update(cx, |s, cx| {
                if s.tab().id == tab {
                    s.message = error;
                    cx.notify();
                }
            })?;
            Ok(CompletionResponse::Array(vec![]))
        })
    }
}

impl component::input::InlayHintProvider for PythonProvider {
    fn inlay_hints(
        &self,
        text: &Rope,
        _: std::ops::Range<usize>,
        _: &mut Window,
        cx: &mut App,
    ) -> Task<anyhow::Result<Vec<lsp_types::InlayHint>>> {
        let owner = self.owner.clone();
        let (tab, key, text) = (self.tab, self.key.clone(), text.clone());
        cx.spawn(async move |cx| {
            let request = owner.read_with(cx, |s, _| {
                let t = s.tab();
                if t.id != tab || text.len() > 512 * 1024 {
                    return None;
                }
                let i = t.current;
                let cell = t.book.cells.get(i)?;
                if cell.key != key || cell.kind() != "code" || cell.source() != text {
                    return None;
                }
                Some((
                    t.rev,
                    t.python.clone(),
                    s.pyrefly
                        .request(Snapshot::capture(s, i, Default::default(), "Shapes")),
                ))
            })?;
            let Some((rev, python, request)) = request else {
                return Ok(vec![]);
            };
            let answer = request.recv().await?;
            owner.update(cx, |s, cx| {
                let t = s.tab();
                if t.id != tab || t.rev != rev || t.python != python {
                    return vec![];
                }
                let Some(editor) = t.editors.get(&key).cloned() else {
                    return vec![];
                };
                let (hints, diagnostics) = match answer {
                    Ok(Answer::Shapes { hints, diagnostics }) => (hints, diagnostics),
                    _ => (vec![], vec![]),
                };
                s.current().shape_errors.insert(key, diagnostics);
                s.refresh_diagnostics(&editor, cx);
                hints
            })
        })
    }
}

impl Axon {
    pub fn start_pyrefly(&self, cx: &mut Context<Self>) {
        let snapshot = Snapshot::capture(self, 0, Default::default(), "Warm");
        let reply = self.pyrefly.request(snapshot);
        cx.spawn(async move |weak, cx| {
            let error = match reply.recv().await {
                Ok(Ok(Answer::Ready { .. })) => return,
                Ok(Ok(Answer::Error { info })) => info,
                Ok(Err(error)) => error.to_string(),
                _ => "Language server failed to start".to_owned(),
            };
            let _ = weak.update(cx, |s, cx| {
                s.message = format!("Pyrefly: {error}");
                cx.notify();
            });
        })
        .detach();
    }

    // A preceding cell or the interpreter can change without an edit here.
    pub fn refresh_shapes(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        use component::input::{EditorMode, InputModeKind};
        let t = self.tab();
        let target = t
            .book
            .cells
            .get(t.current)
            .filter(|c| c.kind() == "code")
            .and_then(|c| t.editors.get(&c.key).cloned())
            .map(|e| (e, t.rev, t.python.clone()));
        if self.shape_target == target {
            return;
        }
        self.shape_target = target.clone();
        if let Some((editor, _, _)) = target {
            editor.update(cx, |e, cx| EditorMode::refresh_language_features(e, w, cx));
        }
    }
}

impl HoverProvider for PythonProvider {
    fn hover(
        &self,
        text: &Rope,
        offset: usize,
        _: &mut Window,
        cx: &mut App,
    ) -> Task<anyhow::Result<Option<lsp_types::Hover>>> {
        use lsp_types::{Hover, HoverContents, MarkupContent, MarkupKind};
        let pos = text.offset_to_position(offset);
        let owner = self.owner.clone();
        let (tab, key) = (self.tab, self.key.clone());
        cx.spawn(async move |cx| {
            let request = owner.read_with(cx, |s, _| {
                let t = s.tab();
                if t.id != tab || s.dialog.is_some() || s.prefs.is_some() {
                    return None;
                }
                // The pointer may be over a different cell than the caret.
                let i = t
                    .book
                    .cells
                    .iter()
                    .position(|c| c.key == key && c.kind() == "code")?;
                Some(s.pyrefly.request(Snapshot::capture(s, i, pos, "Hover")))
            })?;
            let Some(request) = request else {
                return Ok(None);
            };
            let hover = match request.recv().await? {
                Ok(Answer::Type { hover }) if !hover.is_empty() => hover,
                Ok(Answer::Error { info }) => {
                    owner.update(cx, |s, cx| {
                        s.message = format!("Pyrefly: {info}");
                        cx.notify();
                    })?;
                    return Ok(None);
                }
                _ => return Ok(None),
            };
            Ok(Some(Hover {
                contents: HoverContents::Markup(MarkupContent {
                    kind: MarkupKind::Markdown,
                    value: format!("```python\n{}\n```", hover.replace('`', "'")),
                }),
                range: None,
            }))
        })
    }
}

impl Axon {
    pub fn completion_open(&self, w: &Window, cx: &App) -> bool {
        let t = self.tab();
        t.book
            .cells
            .get(t.current)
            .and_then(|c| t.editors.get(&c.key))
            .is_some_and(|editor| {
                editor.focus_handle(cx).is_focused(w)
                    && editor.read(cx).completion_menu_state().open
            })
    }
}

#[derive(serde::Deserialize)]
pub(crate) struct Signature {
    pub label: String,
    pub start: usize,
    pub end: usize,
}

#[derive(Default)]
pub(crate) struct SignatureHelp {
    target: Option<(EntityId, u64, usize, String)>,
    task: Option<Task<()>>,
    pub visible: Option<Signature>,
}

impl SignatureHelp {
    pub fn dismiss(&mut self) -> bool {
        if self.visible.take().is_none() {
            return false;
        }
        self.task = None;
        true
    }
}

impl Axon {
    pub fn parameter_hints(&mut self, w: &Window, cx: &mut Context<Self>) -> Option<AnyElement> {
        let t = self.tab();
        let editor = t
            .book
            .cells
            .get(t.current)
            .filter(|cell| cell.kind() == "code")
            .and_then(|cell| t.editors.get(&cell.key))
            .filter(|e| {
                e.focus_handle(cx).is_focused(w)
                    && self.dialog.is_none()
                    && self.prefs.is_none()
                    && !self.envs.open
                    && !t.live.open
                    && self.viewer.is_none()
                    && e.read(cx).selected_range().is_empty()
                    && e.read(cx).text().len() <= 512 * 1024
            })
            .cloned();
        let Some(editor) = editor else {
            self.signature = Default::default();
            return None;
        };
        let state = editor.read(cx);
        let offset = state.cursor();
        let target = (editor.entity_id(), t.rev, offset, t.python.clone());
        if self.signature.target.as_ref() != Some(&target) {
            let index = t.current;
            let pos = state.cursor_position();
            let text = state.text().clone();
            // Keep the current hint stable while typing an argument. Drop it
            // immediately at call boundaries, jumps and editor switches.
            let continuing = self.signature.visible.is_some()
                && self.signature.target.as_ref().is_some_and(|old| {
                    old.0 == target.0
                        && old.3 == target.3
                        && old.2 + 1 == offset
                        && !matches!(text.byte(offset - 1), b'(' | b')' | b'\n')
                });
            self.signature = SignatureHelp {
                visible: if continuing {
                    self.signature.visible.take()
                } else {
                    None
                },
                target: Some(target.clone()),
                ..Default::default()
            };
            if offset > 0 {
                self.signature.task = Some(cx.spawn(async move |weak, cx| {
                    cx.background_executor()
                        .timer(Duration::from_millis(65))
                        .await;
                    if !continuing && !text.slice(..offset).chars().any(|c| c == '(') {
                        return;
                    }
                    let Ok(Some(reply)) = weak.read_with(cx, |s, _| {
                        let t = s.tab();
                        (s.signature.target.as_ref() == Some(&target)
                            && t.current == index
                            && t.rev == target.1
                            && t.book
                                .cells
                                .get(index)
                                .and_then(|c| t.editors.get(&c.key))
                                .is_some_and(|e| e.entity_id() == target.0))
                        .then(|| {
                            s.pyrefly
                                .request(Snapshot::capture(s, index, pos, "Signature"))
                        })
                    }) else {
                        return;
                    };
                    let next = match reply.recv().await {
                        Ok(Ok(Answer::Signature { signature })) => signature,
                        _ => None,
                    };
                    let _ = weak.update(cx, |s, cx| {
                        if s.signature.target.as_ref() == Some(&target)
                            && (next.is_some() || s.signature.visible.is_some())
                        {
                            s.signature.visible = next;
                            cx.notify();
                        }
                    });
                }));
            }
        }
        let hint = self.signature.visible.as_ref()?;
        let caret = state.prepaint_caret_geometry()?.cursor_bounds();
        let t = self.tab();
        if !t.is_text() && !t.list.viewport_bounds().contains(&caret.center()) {
            return None;
        }
        let p = theme::palette();
        let mut label = StyledText::new(hint.label.clone());
        if hint.start < hint.end && hint.label.get(hint.start..hint.end).is_some() {
            label = label.with_highlights([(
                hint.start..hint.end,
                HighlightStyle {
                    color: Some(rgb(p.cyan).into()),
                    background_color: Some(rgb(p.selected).into()),
                    font_weight: Some(FontWeight::BOLD),
                    ..Default::default()
                },
            )]);
        }
        let popup = div();
        #[cfg(feature = "ui-smoke")]
        let popup = popup.on_children_prepainted(|bounds, _, _| {
            if let Some(bounds) = bounds.first() {
                assert!(bounds.size.width > px(0.) && bounds.size.height > px(0.));
                eprintln!("PARAMETER POPUP {bounds:?}");
            }
        });
        let popup = popup
            .id("python-parameters")
            .rounded_md()
            .shadow_md()
            .bg(rgb(p.raised))
            .border_1()
            .border_color(rgb(p.border))
            .px_3()
            .py_2()
            .text_color(rgb(p.text))
            .text_size(px(13.))
            .font_family(self.settings.font_family.clone())
            .line_height(relative(1.45))
            .max_w(px(640.).min(w.viewport_size().width - px(24.)))
            .max_h(px(180.))
            .overflow_y_scroll()
            .child(label);
        Some(
            deferred(
                anchored()
                    .position(point(caret.left(), caret.top() - px(7.)))
                    .anchor(Anchor::BottomLeft)
                    .snap_to_window_with_margin(px(8.))
                    .child(popup),
            )
            .with_priority(1)
            .into_any_element(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::{Rope, auto_trigger};

    #[test]
    fn completion_triggers_follow_python_prefixes() {
        for text in [
            "np.",
            "torch.r",
            "pri",
            "import ",
            "from ",
            "from foo import ",
            "βδ",
        ] {
            assert!(auto_trigger(&Rope::from(text), text.len()), "{text}");
        }
        for text in ["a", "x = ", "foo ", "10", "to_import ", "1 + x"] {
            assert!(!auto_trigger(&Rope::from(text), text.len()), "{text}");
        }
    }
}
