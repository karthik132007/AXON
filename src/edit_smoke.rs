//! Drive pointer and keyboard input against isolated notebook copies. Never run cells.
use super::*;
use gpui_kit::InputEvent as _;
fn click(view: &Entity<Axon>, w: &mut Window, cx: &mut App, cell: usize, count: usize) {
    let bounds = view.read(cx).tab().list.bounds_for_item(cell).unwrap();
    let position = point(bounds.center().x, bounds.top() + px(69.));
    click_at(position, count, w, cx);
}
pub(crate) fn click_at(position: Point<Pixels>, count: usize, w: &mut Window, cx: &mut App) {
    w.dispatch_event(
        MouseMoveEvent {
            position,
            ..Default::default()
        }
        .to_platform_input(),
        cx,
    );
    w.dispatch_event(
        MouseDownEvent {
            position,
            button: MouseButton::Left,
            click_count: count,
            ..Default::default()
        }
        .to_platform_input(),
        cx,
    );
    w.dispatch_event(
        MouseUpEvent {
            position,
            button: MouseButton::Left,
            click_count: count,
            ..Default::default()
        }
        .to_platform_input(),
        cx,
    );
}
async fn key(k: &'static str, cx: &mut AsyncWindowContext) {
    cx.update(|w, cx| {
        w.dispatch_keystroke(smoke::keystroke(k), cx);
    })
    .unwrap();
    cx.background_executor()
        .timer(Duration::from_millis(155))
        .await;
}
async fn wait_for_save(view: &Entity<Axon>, cx: &mut AsyncWindowContext) {
    let deadline = Instant::now() + Duration::from_secs(5);
    while cx.update(|_, cx| view.read(cx).tab().saving).unwrap() {
        assert!(Instant::now() < deadline, "Notebook save timed out");
        cx.background_executor()
            .timer(Duration::from_millis(20))
            .await;
    }
}
async fn wait_parameter(view: &Entity<Axon>, name: &str, cx: &mut AsyncWindowContext) {
    for _ in 0..80 {
        cx.background_executor()
            .timer(Duration::from_millis(50))
            .await;
        if cx
            .update(|_, cx| {
                let s = view.read(cx);
                s.signature
                    .visible
                    .as_ref()
                    .is_some_and(|hint| hint.label[hint.start..hint.end].starts_with(name))
            })
            .unwrap()
        {
            return;
        }
    }
    panic!("No active parameter {name}");
}

async fn wait_menu(view: &Entity<Axon>, label: &str, cx: &mut AsyncWindowContext) {
    for _ in 0..100 {
        cx.background_executor()
            .timer(Duration::from_millis(50))
            .await;
        if cx
            .update(|w, cx| {
                let s = view.read(cx);
                let t = s.tab();
                let e = t.editors[&t.book.cells[t.current].key].read(cx);
                s.completion_open(w, cx)
                    && e.completion_menu_state()
                        .items
                        .first()
                        .is_some_and(|m| m.label == label)
            })
            .unwrap()
        {
            cx.background_executor()
                .timer(Duration::from_millis(95))
                .await;
            return;
        }
    }
    cx.update(|_, cx| {
        let s = view.read(cx);
        let t = s.tab();
        panic!(
            "Missing {label} completion for {:?}: {}",
            t.book.cells[t.current].source(),
            s.message
        );
    })
    .unwrap();
}
async fn wait_shape(view: &Entity<Axon>, index: usize, shape: &str, cx: &mut AsyncWindowContext) {
    for _ in 0..100 {
        cx.background_executor()
            .timer(Duration::from_millis(50))
            .await;
        if cx
            .update(|_, cx| {
                let t = view.read(cx).tab();
                t.editors[&t.book.cells[index].key]
                    .read(cx)
                    .hover_popover()
                    .is_some()
            })
            .unwrap()
        {
            break;
        }
    }
    cx.update(|_, cx| {
        let s = view.read(cx);
        let t = s.tab();
        let editor = t.editors[&t.book.cells[index].key].read(cx);
        let hover = editor
            .hover_popover()
            .map(|p| format!("{:?}", p.hover.contents))
            .unwrap_or_default();
        assert!(
            hover.contains(shape),
            "Pyrefly hover: {hover:?} {}",
            s.message
        );
        assert!(t.tx.is_none());
    })
    .unwrap();
}

pub fn start(view: Entity<Axon>, w: &mut Window, cx: &mut App) {
    w.spawn(cx, async move |cx| exercise(view, cx).await)
        .detach();
}
async fn exercise(view: Entity<Axon>, cx: &mut AsyncWindowContext) {
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("editing.ipynb");
    if std::env::var_os("AXON_RECOVERY_TEST").is_some() {
        conflicts(&view, cx, tmp.path()).await;
        cx.update(|_, cx| cx.quit()).unwrap();
        return;
    }
    let delay = |ms| Duration::from_millis(ms);
    let mut b = Book::default();
    b.cells = vec![
        Cell::new("code", "x = 14"),
        Cell::new("markdown", "# Training notes\n\n**Loss** and gradient"),
        Cell::new(
            "code",
            "import torch\nfeatures = torch.randn(32, 128)\nvalues = []",
        ),
    ];
    fs::write(&path, b.encode(false).unwrap()).unwrap();
    cx.background_executor().timer(delay(550)).await;
    cx.update(|_, cx| view.update(cx, |s, cx| s.open(path.clone(), cx)))
        .unwrap();
    cx.background_executor().timer(delay(500)).await;
    cx.update(|w, cx| {
        click(&view, w, cx, 0, 1);
    })
    .unwrap();
    cx.background_executor().timer(delay(230)).await;
    key("2", cx).await;
    cx.update(|w, cx| {
        let t = view.read(cx).tab();
        assert!(
            t.editing
                && t.editors[&t.book.cells[0].key]
                    .focus_handle(cx)
                    .is_focused(w)
        );
        assert_eq!(t.book.cells[0].source(), "x = 142");
        w.on_next_frame(|_, _| eprintln!("EDIT CODE"));
    })
    .unwrap();
    #[cfg(target_os = "macos")]
    {
        key("cmd-q", cx).await;
        cx.update(|_, cx| {
            let s = view.read(cx);
            assert_eq!(
                s.dialog.as_ref().map(|d| d.kind.as_str()),
                Some("Close window")
            );
            assert!(s.tab().dirty);
        })
        .unwrap();
        key("escape", cx).await;
    }
    cx.background_executor().timer(delay(1200)).await;
    for count in 1..=2 {
        cx.update(|w, cx| click(&view, w, cx, 1, count)).unwrap();
        cx.background_executor().timer(delay(120)).await;
    }
    cx.background_executor().timer(delay(240)).await;
    key("ctrl-end", cx).await;
    key("s", cx).await;
    let expected = "# Training notes\n\n**Loss** and gradients";
    cx.update(|w, cx| {
        let t = view.read(cx).tab();
        assert!(
            t.editing
                && t.current == 1
                && t.editors[&t.book.cells[1].key]
                    .focus_handle(cx)
                    .is_focused(w)
        );
        assert_eq!(t.book.cells[1].source(), expected);
    })
    .unwrap();
    key("ctrl-enter", cx).await;
    // The earlier code edit may still be autosaving. Save the Markdown
    // revision only after that write, then verify its bytes on disk.
    wait_for_save(&view, cx).await;
    key("ctrl-s", cx).await;
    wait_for_save(&view, cx).await;
    cx.update(|w, cx| {
        let t = view.read(cx).tab();
        assert!(!t.dirty, "Markdown changes were not saved");
        assert!(!t.editing && t.tx.is_none() && view.read(cx).focus.is_focused(w));
        assert_eq!(t.current, 1);
    })
    .unwrap();
    let (saved, _) = read_book(&path).unwrap();
    assert_eq!(saved.cells[0].source(), "x = 142");
    assert_eq!(saved.cells[1].source(), expected);
    assert_eq!(
        saved.cells[2].source(),
        "import torch\nfeatures = torch.randn(32, 128)\nvalues = []"
    );
    // Both footer buttons must work even when another row has focus.
    for (kind, dx) in [("markdown", 39.), ("code", -56.)] {
        // Undo can leave the viewport anchored on a different cell. Bring the
        // footer into view without changing the selection or keyboard focus.
        cx.update(|_, cx| {
            view.update(cx, |s, cx| {
                let t = s.tab();
                assert_eq!(t.book.cells.len(), 3);
                t.list.scroll_to(ListOffset {
                    item_ix: 2,
                    offset_in_item: px(0.),
                });
                cx.notify();
            })
        })
        .unwrap();
        cx.background_executor().timer(delay(350)).await;
        cx.update(|w, cx| {
            let bounds = view
                .read(cx)
                .tab()
                .list
                .bounds_for_item(2)
                .expect("third cell footer was not laid out");
            click_at(
                point(bounds.center().x + px(dx), bounds.bottom() - px(33.)),
                1,
                w,
                cx,
            );
        })
        .unwrap();
        cx.background_executor().timer(delay(260)).await;
        cx.update(|w, cx| {
            let t = view.read(cx).tab();
            assert_eq!(t.book.cells.len(), 4);
            assert_eq!(t.current, 3);
            assert_eq!(t.book.cells[3].kind(), kind);
            assert!(
                t.editing
                    && t.editors[&t.book.cells[3].key]
                        .focus_handle(cx)
                        .is_focused(w)
            );
        })
        .unwrap();
        if kind == "markdown" {
            key("x", cx).await;
            key("escape", cx).await;
            key("ctrl-z", cx).await;
        }
    }
    eprintln!("EDIT FOOTER");
    for k in ["v", "a", "l", "u"] {
        key(k, cx).await;
    }
    wait_menu(&view, "values", cx).await;
    key("tab", cx).await;
    cx.update(|_, cx| assert_eq!(view.read(cx).tab().book.cells[3].source(), "values"))
        .unwrap();
    key(".", cx).await;
    wait_menu(&view, "append", cx).await;
    eprintln!("EDIT SUGGESTIONS");
    cx.background_executor().timer(delay(900)).await;
    key("escape", cx).await;
    cx.update(|w, cx| {
        let s = view.read(cx);
        assert!(s.tab().editing && !s.completion_open(w, cx));
    })
    .unwrap();
    key("ctrl-space", cx).await;
    wait_menu(&view, "append", cx).await;
    key("down", cx).await;
    key("enter", cx).await;
    cx.update(|_, cx| {
        let t = view.read(cx).tab();
        assert_eq!(t.book.cells[3].source(), "values.clear");
        assert!(t.tx.is_none());
    })
    .unwrap();
    cx.update(|w, cx| {
        view.update(cx, |s, cx| {
            s.editor(w, cx).unwrap().update(cx, |e, cx| {
                e.replace_all(
                    "def scale(x: int, factor: int = 2): return x * factor\nscale()",
                    w,
                    cx,
                );
            });
        })
    })
    .unwrap();
    key("ctrl-end", cx).await;
    key("left", cx).await;
    wait_parameter(&view, "x:", cx).await;
    key("1", cx).await;
    key(",", cx).await;
    wait_parameter(&view, "factor:", cx).await;
    key("escape", cx).await;
    cx.update(|_, cx| {
        let s = view.read(cx);
        assert!(s.tab().editing && s.signature.visible.is_none());
    })
    .unwrap();
    key("ctrl-shift-space", cx).await;
    wait_parameter(&view, "factor:", cx).await;
    key("left", cx).await;
    key("left", cx).await;
    wait_parameter(&view, "x:", cx).await;
    key("ctrl-end", cx).await;
    cx.update(|_, cx| assert!(view.read(cx).signature.visible.is_none()))
        .unwrap();
    eprintln!("EDIT PARAMETERS");
    cx.update(|w, cx| {
        view.update(cx, |s, cx| {
            let editor = s.editor(w, cx).unwrap();
            editor.update(cx, |e, cx| {
                e.replace_all("logits = features @ torch.randn(128, 10)", w, cx);
            });
        })
    })
    .unwrap();
    key("ctrl-home", cx).await;
    key("right", cx).await;
    key("ctrl-k", cx).await;
    key("ctrl-i", cx).await;
    wait_shape(&view, 3, "Tensor[[32, 10]]", cx).await;
    eprintln!("EDIT SHAPE");
    cx.background_executor().timer(delay(950)).await;
    // Hover the input in the previous cell without changing focus.
    cx.update(|w, cx| {
        let bounds = view.read(cx).tab().list.bounds_for_item(2).unwrap();
        w.dispatch_event(
            MouseMoveEvent {
                position: point(bounds.left() + px(97.), bounds.top() + px(86.)),
                ..Default::default()
            }
            .to_platform_input(),
            cx,
        );
    })
    .unwrap();
    wait_shape(&view, 2, "Tensor[[32, 128]]", cx).await;
    cx.update(|_, cx| assert_eq!(view.read(cx).tab().current, 3))
        .unwrap();
    eprintln!("EDIT POINTER TYPE");
    key("escape", cx).await;
    key("ctrl-z", cx).await;
    cx.update(|w, cx| {
        view.update(cx, |s, cx| {
            s.current().jump(1);
            s.action("Command mode", w, cx);
        })
    })
    .unwrap();
    eprintln!("EDIT PREVIEW");
    cx.background_executor().timer(delay(1100)).await;
    key("enter", cx).await;
    key("shift-enter", cx).await;
    cx.update(|_, cx| {
        let t = view.read(cx).tab();
        assert!(!t.editing && t.current == 2 && t.tx.is_none());
        assert_eq!(t.book.cells[1].source(), expected);
    })
    .unwrap();
    key("b", cx).await;
    key("j", cx).await;
    cx.update(|_, cx| {
        let t = view.read(cx).tab();
        assert!(t.editing);
        assert_eq!(t.book.cells[3].source(), "j");
    })
    .unwrap();
    key("enter", cx).await;
    key("ctrl-shift-p", cx).await;
    key("escape", cx).await;
    key("k", cx).await;
    key("escape", cx).await;
    cx.update(|_, cx| {
        let t = view.read(cx).tab();
        assert!(!t.editing);
        assert_eq!(t.book.cells[3].source(), "j\nk");
    })
    .unwrap();
    if let Some(dir) = std::env::var_os("AXON_NOTEBOOK_FIXTURES") {
        let mut checked = 0;
        for file in fs::read_dir(&dir).unwrap() {
            let file = file.unwrap().path();
            if file.extension().is_some_and(|ext| ext == "ipynb") {
                let (book, bytes) = read_book(&file).unwrap();
                let before: V = serde_json::from_slice(&bytes).unwrap();
                let after: V = serde_json::from_slice(&book.encode(false).unwrap()).unwrap();
                assert!(before == after, "Round trip changed {}", file.display());
                checked += 1;
            }
        }
        eprintln!("EDIT round-tripped {checked} notebooks");
        for (name, index, tag) in [
            ("bengio_mlp", 0, "BENGIO"),
            ("linear_reg", 4, "LINEAR"),
            ("backprop", 4, "GRAD"),
            ("mlp_batchnorm_cleaned_observations", 14, "TABLE"),
        ] {
            let p = PathBuf::from(&dir).join(format!("{name}.ipynb"));
            if !p.exists() {
                continue;
            }
            let copy = tmp.path().join(p.file_name().unwrap());
            fs::copy(p, &copy).unwrap();
            let (b, bytes) = read_book(&copy).unwrap();
            let original = b.cells[index].source();
            cx.update(|w, cx| {
                view.update(cx, |s, cx| {
                    s.add(b, Some(copy), Some(bytes));
                    s.current().jump(index);
                    s.focus.focus(w, cx);
                    cx.notify();
                })
            })
            .unwrap();
            cx.background_executor().timer(delay(2100)).await;
            cx.update(|_, cx| {
                let t = view.read(cx).tab();
                let row = t.list.bounds_for_item(index).unwrap();
                assert!(
                    row.intersects(&t.list.viewport_bounds()),
                    "Missing row {tag}"
                );
                assert!(t.tx.is_none());
            })
            .unwrap();
            eprintln!("EDIT {tag}");
            cx.background_executor().timer(delay(1450)).await;
            key("enter", cx).await;
            key("ctrl-end", cx).await;
            key("x", cx).await;
            cx.update(|_, cx| {
                let t = view.read(cx).tab();
                assert!(
                    t.editing && t.book.cells[index].source() == format!("{original}x"),
                    "Typing failed in {tag}"
                );
            })
            .unwrap();
            key("ctrl-z", cx).await;
            key("escape", cx).await;
            cx.update(|_, cx| {
                let t = view.read(cx).tab();
                assert!(
                    !t.editing && t.book.cells[index].source() == original,
                    "Undo failed in {tag}"
                );
                assert!(t.tx.is_none());
            })
            .unwrap();
        }
    }
    cx.update(|w, cx| view.update(cx, |s, cx| s.action("Settings", w, cx)))
        .unwrap();
    cx.background_executor().timer(delay(520)).await;
    eprintln!("EDIT SETTINGS");
    if titlebar::windows_ui() {
        cx.update(|w, cx| view.update(cx, |s, cx| s.action("Color theme", w, cx)))
            .unwrap();
        cx.background_executor().timer(delay(400)).await;
        cx.update(|w, cx| {
            let center = w.viewport_size().width / 2.;
            click_at(point(center, px(80. + titlebar::inset(w))), 1, w, cx);
            assert!(view.read(cx).dialog.is_some());
            click_at(point(px(6.), px(100.)), 1, w, cx);
            assert!(view.read(cx).dialog.is_none());
            assert!(view.read(cx).prefs.is_some());
        })
        .unwrap();
        cx.background_executor().timer(delay(400)).await;
        cx.update(|w, cx| {
            click_at(point(px(6.), px(100.)), 1, w, cx);
            assert!(view.read(cx).prefs.is_none());
            view.update(cx, |s, cx| s.action("Settings", w, cx));
        })
        .unwrap();
    }
    cx.background_executor().timer(delay(1400)).await;
    cx.update(|w, cx| {
        view.update(cx, |s, cx| {
            assert_eq!(theme::palette().name, theme::DEFAULT_THEME);
            s.action("Color theme", w, cx);
            s.submit(Some("Nord".into()), w, cx);
            assert!(s.prefs.is_some());
            assert_eq!(theme::palette().name, "Nord");
        })
    })
    .unwrap();
    cx.background_executor().timer(delay(400)).await;
    eprintln!("EDIT NORD");
    cx.background_executor().timer(delay(1150)).await;
    key("ctrl-f", cx).await;
    for k in ["s", "h", "e", "l", "l"] {
        key(k, cx).await;
    }
    cx.update(|_, cx| assert_eq!(view.read(cx).prefs.as_ref().unwrap().page, 3))
        .unwrap();
    key("escape", cx).await;
    cx.update(|_, cx| assert!(view.read(cx).prefs.is_some()))
        .unwrap();
    key("escape", cx).await;
    cx.update(|_, cx| {
        assert!(view.read(cx).prefs.is_none());
        assert_eq!(theme::palette().name, "Nord");
        assert_eq!(Settings::load().theme, "Nord");
        eprintln!("AXON EDIT PASS");
        cx.quit()
    })
    .unwrap()
}

// Exercise the same Save, Reload and Recover actions a user invokes, with a
// conflicting external writer and no user notebooks or kernels involved.
async fn conflicts(view: &Entity<Axon>, cx: &mut AsyncWindowContext, root: &Path) {
    let pause = Duration::from_millis(300);
    for name in ["training.ipynb", "notes.txt"] {
        let path = root.join(name);
        let content = |source: &str| {
            if project::files::notebook(&path) {
                let mut b = Book::default();
                b.cells[0].key = "stable".into();
                b.cells[0].set(source);
                b.encode(false).unwrap()
            } else {
                format!("{source}\r\n").into_bytes()
            }
        };
        fs::write(&path, content("original")).unwrap();
        let (book, bytes) = read_book(&path).unwrap();
        let snapshot = cx
            .update(|w, cx| {
                view.update(cx, |s, cx| {
                    s.settings.autosave_ms = 0;
                    s.add(book, Some(path.clone()), Some(bytes));
                    s.current().book.cells[0].set("local\n");
                    s.dirty(s.active, cx);
                    fs::write(&path, content("external")).unwrap();
                    s.action("Save", w, cx);
                    s.tab().snapshot.clone()
                })
            })
            .unwrap();
        cx.background_executor().timer(pause).await;
        assert_eq!(read_book(&snapshot).unwrap().0.cells[0].source(), "local\n");
        assert_eq!(fs::read(&path).unwrap(), content("external"));
        cx.update(|w, cx| {
            view.update(cx, |s, cx| {
                assert!(s.tab().dirty && !s.tab().saving);
                s.action("Compare with disk", w, cx)
            })
        })
        .unwrap();
        cx.background_executor().timer(pause).await;
        cx.update(|w, cx| {
            view.update(cx, |s, cx| {
                let lines = &s
                    .dialog
                    .as_ref()
                    .unwrap()
                    .comparison
                    .as_ref()
                    .unwrap()
                    .lines;
                assert!(
                    lines.iter().any(|l| l == "+local") && lines.iter().any(|l| l == "-external")
                );
                fs::write(&path, content("newer")).unwrap();
                s.submit(Some("Keep snapshot and reload".into()), w, cx);
                assert!(s.tab().saving);
            })
        })
        .unwrap();
        // Check the reload result before the periodic disk scan updates the status.
        let deadline = Instant::now() + pause;
        while cx.update(|_, cx| view.read(cx).tab().saving).unwrap() && Instant::now() < deadline {
            cx.background_executor()
                .timer(Duration::from_millis(10))
                .await;
        }
        cx.update(|w, cx| {
            view.update(cx, |s, cx| {
                assert!(
                    s.tab().dirty && !s.tab().saving && s.message.contains("cancelled"),
                    "{}",
                    s.message
                );
                assert_eq!(s.tab().book.cells[0].source(), "local\n");
                s.action("Reload from disk", w, cx)
            })
        })
        .unwrap();
        cx.background_executor().timer(pause).await;
        cx.update(|w, cx| {
            view.update(cx, |s, cx| {
                s.submit(Some("Keep snapshot and reload".into()), w, cx)
            })
        })
        .unwrap();
        cx.background_executor().timer(pause).await;
        cx.update(|w, cx| {
            view.update(cx, |s, cx| {
                assert!(!s.tab().dirty && s.tab().tx.is_none());
                assert_eq!(s.tab().book.cells[0].source().trim(), "newer");
                s.action("Recover", w, cx);
                s.submit(
                    Some(snapshot.file_name().unwrap().to_str().unwrap().into()),
                    w,
                    cx,
                )
            })
        })
        .unwrap();
        cx.background_executor().timer(pause).await;
        let copy = root.join(format!("copy-{name}"));
        cx.update(|w, cx| {
            view.update(cx, |s, cx| {
                s.submit(Some("Open recovery copy".into()), w, cx);
                assert_eq!(s.tab().book.cells[0].source(), "local\n");
                assert!(s.tab().dirty && s.tab().path.is_none() && s.tab().tx.is_none());
                s.action("Save As", w, cx);
                s.submit(Some(copy.display().to_string()), w, cx)
            })
        })
        .unwrap();
        cx.background_executor().timer(pause).await;
        assert_eq!(fs::read(&copy).unwrap(), fs::read(&snapshot).unwrap());
        assert_eq!(fs::read(&path).unwrap(), content("newer"));
    }
    eprintln!("AXON RECOVERY PASS");
}
