//! Exercise the workspace against temporary files and an isolated AXON_HOME.
use super::*;
fn key(binding: &'static str, w: &mut Window, cx: &mut App) {
    w.dispatch_keystroke(crate::smoke::keystroke(binding), cx);
}
pub fn start(view: Entity<Axon>, w: &mut Window, cx: &mut App) {
    w.spawn(cx, async move |cx| exercise(view, cx).await)
        .detach();
}

// Workspace searches are debounced and finish on a background worker.
async fn wait_for_results(view: &Entity<Axon>, cx: &mut AsyncWindowContext, query: &str) {
    for _ in 0..100 {
        cx.background_executor()
            .timer(Duration::from_millis(50))
            .await;
        if cx
            .update(|_, cx| {
                view.read(cx).dialog.as_ref().is_some_and(|d| {
                    d.field.read(cx).value().as_ref() == query
                        && d.search
                            .as_ref()
                            .is_some_and(|search| !search.results.is_empty())
                })
            })
            .unwrap()
        {
            return;
        }
    }
    panic!("Timed out waiting for search results for {query:?}");
}

async fn exercise(view: Entity<Axon>, cx: &mut AsyncWindowContext) {
    if std::env::var_os("AXON_SETTINGS_REOPEN").is_some() {
        cx.background_executor()
            .timer(Duration::from_millis(400))
            .await;
        cx.update(|_, cx| {
            let cfg = &view.read(cx).settings;
            assert_eq!(cfg.theme, "Nord");
            assert_eq!(cfg.icon_theme, "AXON");
            assert_eq!(cfg.font_size, 16.);
            assert_eq!(cfg.line_height, 1.6);
            assert_eq!(theme::palette().accent, 0xb2ef44);
            assert_eq!(theme::palette().name, "Nord");
            assert_eq!(component::Theme::global(cx).mono_font_size, px(16.));
            eprintln!("AXON SETTINGS REOPEN PASS");
            cx.quit();
        })
        .unwrap();
        return;
    }
    if std::env::var_os("AXON_WRITING_TEST").is_some() {
        return writing(view, cx).await;
    }
    if let Some(path) = std::env::var_os("AXON_CHOOSER_DIR") {
        let path = PathBuf::from(path);
        let expected_dir = path.canonicalize().unwrap();
        #[cfg(any(windows, target_os = "macos"))]
        let (changed, _subscription) = cx
            .update(|_, cx| {
                let (sender, receiver) = async_channel::bounded(1);
                let subscription = cx.observe(&view, move |_, _| {
                    if sender.is_empty() {
                        sender.try_send(()).unwrap();
                    }
                });
                (receiver, subscription)
            })
            .unwrap();
        let wait = Duration::from_millis(800);
        cx.background_executor().timer(wait).await;
        for binding in ["ctrl-k", "ctrl-o"] {
            cx.update(|w, cx| key(binding, w, cx)).unwrap();
            cx.background_executor().timer(wait).await;
        }
        #[cfg(any(windows, target_os = "macos"))]
        while cx
            .update(|_, cx| view.read(cx).dir != expected_dir)
            .unwrap()
        {
            changed.recv().await.unwrap();
        }
        cx.update(|w, cx| {
            assert_eq!(view.read(cx).dir, expected_dir);
            key("ctrl-o", w, cx);
        })
        .unwrap();
        #[cfg(any(windows, target_os = "macos"))]
        while cx
            .update(|_, cx| view.read(cx).tab().path.is_none())
            .unwrap()
        {
            changed.recv().await.unwrap();
        }
        cx.background_executor().timer(wait).await;
        cx.update(|_, cx| {
            assert_eq!(
                view.read(cx).tab().path,
                Some(expected_dir.join("README.md"))
            );
            eprintln!("AXON CHOOSER PASS");
            cx.quit();
        })
        .unwrap();
        return;
    }
    let tmp = tempfile::tempdir().unwrap();
    let base = tmp.path().canonicalize().unwrap();
    let root = base.join("neural-lab");
    let studies = root.join("notebooks");
    let models = root.join("models");
    fs::create_dir_all(&studies).unwrap();
    fs::create_dir(&models).unwrap();
    fs::create_dir(root.join("data")).unwrap();
    fs::write(
        studies.join("bigram.ipynb"),
        include_bytes!("../../examples/bigram.ipynb"),
    )
    .unwrap();
    fs::write(
        studies.join("attention.ipynb"),
        include_bytes!("../../examples/transformer.ipynb"),
    )
    .unwrap();
    fs::write(root.join("README.md"), "# Neural lab").unwrap();
    fs::write(root.join("config.toml"), "seed = 42").unwrap();
    let file = models.join("model.py");
    fs::write(&file,"import torch\n\nclass Classifier(torch.nn.Module):\n    def forward(self, x):\n        return torch.softmax(x, dim=-1)\n").unwrap();
    let wait = |ms| Duration::from_millis(ms);
    cx.background_executor().timer(wait(650)).await;
    if cx.update(|w, _| titlebar::enabled(w)).unwrap() {
        cx.update(|w, cx| view.update(cx, |s, cx| s.action("Zen", w, cx)))
            .unwrap();
        cx.background_executor().timer(wait(250)).await;
        cx.update(|w, cx| {
            assert!(view.read(cx).zen);
            let exit = point(px(titlebar::toolbar_width(w) - 42.), px(21.));
            edit_smoke::click_at(exit, 1, w, cx);
            assert!(
                !view.read(cx).zen,
                "Exit Zen must clear the caption buttons"
            );
        })
        .unwrap();
        cx.background_executor().timer(wait(250)).await;
    }
    for visible in [false, true] {
        cx.update(|w, cx| {
            crate::edit_smoke::click_at(point(px(23.), px(21.)), 1, w, cx);
            let s = view.read(cx);
            assert_eq!(s.sidebar_visible(w.viewport_size().width.into()), visible);
            assert!(s.dialog.is_none());
        })
        .unwrap();
        cx.background_executor().timer(wait(180)).await;
    }
    cx.update(|w, cx| {
        view.update(cx, |s, cx| {
            s.action("Folder path", w, cx);
            s.submit(Some(root.display().to_string()), w, cx);
            assert_eq!(s.dir, root);
            s.project.expanded.insert(studies.clone());
            s.open(studies.join("bigram.ipynb"), cx);
        })
    })
    .unwrap();
    cx.background_executor().timer(wait(650)).await;
    cx.update(|w, cx| {
        assert_eq!(view.read(cx).tab().title(), "bigram.ipynb");
        key("ctrl-shift-e", w, cx);
        assert!(view.read(cx).project.focus.is_focused(w));
        key("home", w, cx);
        key("down", w, cx);
        key("down", w, cx);
        assert_eq!(view.read(cx).project.selected, models);
        key("right", w, cx);
    })
    .unwrap();
    cx.background_executor().timer(wait(400)).await;
    cx.update(|w, cx| {
        key("down", w, cx);
        key("enter", w, cx);
        assert_eq!(view.read(cx).project.selected, file);
    })
    .unwrap();
    cx.background_executor().timer(wait(550)).await;
    cx.update(|w, cx| {
        assert_eq!(view.read(cx).tab().title(), "model.py");
        w.on_next_frame(|_, _| eprintln!("PROJECT TEXT"));
    })
    .unwrap();
    for binding in ["ctrl-end", "enter", "x", "ctrl-s"] {
        cx.update(|w, cx| key(binding, w, cx)).unwrap();
        cx.background_executor().timer(wait(200)).await;
    }
    cx.background_executor().timer(wait(600)).await;
    cx.update(|w, cx| {
        let saved = fs::read_to_string(&file).unwrap();
        assert!(
            saved.contains("import torch") && saved.trim_end().ends_with('x'),
            "{saved} editor {:?}",
            view.read(cx).tab().book.cells[0].source()
        );
        key("ctrl-shift-e", w, cx);
        key("f2", w, cx);
        view.update(cx, |s, cx| {
            assert_eq!(s.dialog.as_ref().unwrap().kind, "Rename");
            s.submit(Some("network.py".into()), w, cx);
            assert_eq!(s.tab().title(), "network.py");
            assert!(!file.exists());
            s.project.selected = root.clone();
            s.action("New folder", w, cx);
            s.submit(Some("experiments".into()), w, cx);
            assert!(root.join("experiments").is_dir());
            s.action("New notebook", w, cx);
            s.submit(Some("loss".into()), w, cx);
            assert!(read_book(&root.join("experiments/loss.ipynb")).is_ok());
        });
    })
    .unwrap();
    cx.background_executor().timer(wait(450)).await;
    for binding in ["ctrl-p", "b", "g", "r", "m"] {
        cx.update(|w, cx| {
            key(binding, w, cx);
            assert_eq!(
                view.read(cx).dialog.as_ref().map(|d| d.kind.as_str()),
                Some("Quick open"),
                "after {binding}"
            );
        })
        .unwrap();
        cx.background_executor().timer(wait(120)).await;
    }
    wait_for_results(&view, cx, "bgrm").await;
    cx.update(|w, cx| {
        assert_eq!(
            view.read(cx)
                .dialog
                .as_ref()
                .unwrap()
                .search
                .as_ref()
                .unwrap()
                .results[0]
                .path,
            studies.join("bigram.ipynb")
        );
        key("enter", w, cx);
        assert_eq!(view.read(cx).tab().title(), "bigram.ipynb");
        key("ctrl-shift-f", w, cx);
        for k in ["s", "o", "f", "t", "m", "a", "x"] {
            key(k, w, cx);
        }
    })
    .unwrap();
    wait_for_results(&view, cx, "softmax").await;
    cx.update(|w, cx| {
        view.update(cx, |s, cx| {
            let d = s.dialog.as_ref().unwrap();
            assert_eq!(d.field.read(cx).value().as_ref(), "softmax");
            let i = d
                .search
                .as_ref()
                .unwrap()
                .results
                .iter()
                .position(|m| m.path.ends_with("network.py"))
                .unwrap();
            s.open_search_result(i, w, cx);
        });
    })
    .unwrap();
    cx.background_executor().timer(wait(450)).await;
    cx.update(|w, cx| {
        let t = view.read(cx).tab();
        assert_eq!(t.title(), "network.py");
        assert_eq!(
            t.editors[&t.book.cells[0].key]
                .read(cx)
                .selected_text()
                .to_string(),
            "softmax"
        );
        key("ctrl-f", w, cx);
        let d = view.read(cx).dialog.as_ref().unwrap();
        assert_eq!(d.kind, "Find");
        assert_eq!(d.field.read(cx).value().as_ref(), "softmax");
        for k in ["t", "o", "r", "c", "h"] {
            key(k, w, cx);
        }
    })
    .unwrap();
    wait_for_results(&view, cx, "torch").await;
    cx.update(|w, cx| {
        let d = view.read(cx).dialog.as_ref().unwrap();
        assert_eq!(d.search.as_ref().unwrap().results.len(), 3);
        key("ctrl-shift-f", w, cx);
        let d = view.read(cx).dialog.as_ref().unwrap();
        assert_eq!(d.kind, "Search in files");
        assert_eq!(d.field.read(cx).value().as_ref(), "torch");
        key("ctrl-f", w, cx);
    })
    .unwrap();
    wait_for_results(&view, cx, "torch").await;
    cx.update(|w, cx| {
        let d = view.read(cx).dialog.as_ref().unwrap();
        assert_eq!(d.search.as_ref().unwrap().results.len(), 3);
        key("down", w, cx);
        key("enter", w, cx);
        let t = view.read(cx).tab();
        let editor = t.editors[&t.book.cells[0].key].read(cx);
        assert_eq!(editor.selected_text().to_string(), "torch");
        assert_eq!(
            editor.selected_range().start,
            editor.value().match_indices("torch").nth(1).unwrap().0
        );
        // A startup scratch tab may still be present. Check each transition.
        let count = view.read(cx).tabs.len();
        for _ in 0..count {
            let next = (view.read(cx).active + 1) % count;
            key("ctrl-tab", w, cx);
            assert_eq!(view.read(cx).active, next);
            if view.read(cx).tab().title() == "bigram.ipynb" {
                break;
            }
        }
        assert_eq!(view.read(cx).tab().title(), "bigram.ipynb");
        w.on_next_frame(|_, _| eprintln!("PROJECT TREE"));
    })
    .unwrap();
    cx.background_executor().timer(wait(2300)).await;
    cx.update(|w, cx| {
        key("ctrl-,", w, cx);
        assert!(view.read(cx).prefs.is_some());
        w.on_next_frame(|_, _| eprintln!("PROJECT SETTINGS"));
    })
    .unwrap();
    // A slow first settings frame can outlast a fixed delay on software rendering.
    for _ in 0..100 {
        if cx
            .update(|_, cx| {
                view.read(cx)
                    .prefs
                    .as_ref()
                    .unwrap()
                    .scroll
                    .bounds_for_item(1)
                    .is_some()
            })
            .unwrap()
        {
            break;
        }
        cx.background_executor().timer(wait(100)).await;
    }
    cx.update(|w, cx| {
        if titlebar::enabled(w) {
            let side = view.read(cx).side;
            edit_smoke::click_at(point(px(23.), px(21.)), 1, w, cx);
            assert_eq!(view.read(cx).side, side, "Settings blocks toolbar actions");
        }
    })
    .unwrap();
    exercise_settings(&view, cx).await;
    for _ in 0..5 {
        cx.update(|w, cx| key("down", w, cx)).unwrap();
        cx.background_executor().timer(wait(190)).await;
    }
    cx.update(|w, cx| {
        let initial = view.read(cx).settings.font_size;
        view.update(cx, |s, cx| s.adjust("Font size", 1, w, cx));
        key("escape", w, cx);
        assert_eq!(view.read(cx).settings.font_size, initial + 1.);
        assert_eq!(Settings::load().font_size, initial + 1.);
        key("ctrl-k", w, cx);
        key("ctrl-s", w, cx);
        assert!(view.read(cx).prefs.is_some());
        view.update(cx, |s, cx| {
            s.adjust("Font size", 1, w, cx);
            s.finish_settings("Apply", w, cx);
            assert_eq!(Settings::load().font_size, initial + 2.);
            s.adjust("Font size", 1, w, cx);
            s.finish_settings("Cancel", w, cx);
            assert_eq!(s.settings.font_size, initial + 2.);
            s.persist();
            assert_eq!(Session::load().roots, vec![root.clone()]);
            s.project.menu = Some(point(px(145.), px(230.)));
            cx.notify();
        });
    })
    .unwrap();
    cx.background_executor().timer(wait(750)).await;
    cx.update(|w, cx| {
        key("escape", w, cx);
        assert!(view.read(cx).project.menu.is_none());
        view.update(cx, |s, cx| {
            let extra = base.join("shared");
            fs::create_dir(&extra).unwrap();
            s.set_folder(extra.clone(), true, cx);
            assert_eq!(s.project.roots.len(), 2);
            s.project.selected = root.join("config.toml");
            s.action("Copy", w, cx);
            s.project.selected = extra;
            s.action("Paste", w, cx);
        });
    })
    .unwrap();
    cx.background_executor().timer(wait(500)).await;
    cx.update(|w, cx| {
        view.update(cx, |s, cx| {
            let extra = base.join("shared");
            assert_eq!(
                fs::read_to_string(extra.join("config.toml")).unwrap(),
                "seed = 42"
            );
            s.project.selected = extra.join("config.toml");
            s.action("Cut", w, cx);
            s.project.selected = models.clone();
            s.action("Paste", w, cx);
            assert!(models.join("config.toml").exists());
            assert!(!extra.join("config.toml").exists());
            let copy = models.join("config.toml");
            s.project.selected = copy.clone();
            s.action("Move to Trash", w, cx);
            s.submit(None, w, cx);
            assert!(copy.exists(), "confirmation must default to Cancel");
            if std::env::var_os("AXON_TEST_TRASH").is_some() {
                s.action("Move to Trash", w, cx);
                s.submit(Some("Move to Trash".into()), w, cx);
                assert!(!copy.exists(), "{}", s.message);
                assert!(root.join("config.toml").exists());
                eprintln!("AXON TRASH PASS");
            }
            s.project.selected = extra;
            s.action("Remove folder from workspace", w, cx);
            assert_eq!(s.project.roots, vec![root]);
        });
        eprintln!("AXON PROJECT PASS");
        cx.quit();
    })
    .unwrap();
}

async fn writing(view: Entity<Axon>, cx: &mut AsyncWindowContext) {
    let wait = Duration::from_millis(300);
    cx.background_executor().timer(wait).await;
    cx.update(|w, cx| {
        assert_eq!(view.read(cx).settings.icon_theme, "Symbols");
        assert!(view.read(cx).tab().is_markdown());
        key("ctrl-k", w, cx);
        key("v", w, cx);
        assert_eq!(view.read(cx).tab().markdown_mode, MarkdownMode::Split);
    })
    .unwrap();
    for _ in 0..40 {
        cx.background_executor()
            .timer(Duration::from_millis(120))
            .await;
        if cx
            .update(|_, cx| view.read(cx).harper_status().as_deref() == Some("Harper  1"))
            .unwrap()
        {
            break;
        }
    }
    cx.update(|w, cx| {
        let s = view.read(cx);
        let t = s.tab();
        let e = t.editors[&t.book.cells[0].key].read(cx);
        let v = t.document_preview.as_ref().unwrap().state.read(cx);
        eprintln!(
            "Writing preview {:?}, source {:?}, status {:?}",
            v.bounds(),
            e.input_bounds(),
            s.harper_status()
        );
        assert!(v.bounds().size.width > px(100.) && v.bounds().size.height > px(100.));
        assert!(v.bounds().left() >= e.input_bounds().right() - px(2.));
        assert!(v.rendered_text().as_str().contains("Notes"));
        assert!(!v.rendered_text().as_str().contains("# Notes"));
        let issue = e.diagnostics().unwrap().iter().next().unwrap();
        assert_eq!(e.text().slice(issue.range.clone()).to_string(), "sentnce");
        assert!(!t.dirty && t.tx.is_none());
        key("ctrl-.", w, cx);
        assert_eq!(
            view.read(cx).dialog.as_ref().unwrap().kind,
            "Harper suggestions"
        );
        assert!(view.read(cx).choices(cx)[0].contains("→  sentence "));
        key("enter", w, cx);
    })
    .unwrap();
    cx.background_executor().timer(wait).await;
    cx.update(|w, cx| {
        let t = view.read(cx).tab();
        assert!(t.book.cells[0].source().contains("a sentence."));
        assert!(
            t.document_preview
                .as_ref()
                .unwrap()
                .state
                .read(cx)
                .rendered_text()
                .as_str()
                .contains("a sentence.")
        );
        assert!(t.dirty);
        key("ctrl-z", w, cx);
    })
    .unwrap();
    cx.background_executor().timer(wait).await;
    cx.update(|w, cx| {
        assert!(
            view.read(cx).tab().book.cells[0]
                .source()
                .contains("a sentnce.")
        );
        key("ctrl-shift-v", w, cx);
        assert_eq!(view.read(cx).tab().markdown_mode, MarkdownMode::Preview);
    })
    .unwrap();
    cx.background_executor().timer(wait).await;
    cx.update(|w, cx| {
        let t = view.read(cx).tab();
        assert!(
            !t.editors[&t.book.cells[0].key]
                .focus_handle(cx)
                .is_focused(w)
        );
        key("x", w, cx);
        key("ctrl-shift-v", w, cx);
        assert_eq!(view.read(cx).tab().markdown_mode, MarkdownMode::Source);
    })
    .unwrap();
    cx.background_executor().timer(wait).await;
    cx.update(|w, cx| {
        let t = view.read(cx).tab();
        assert!(!t.book.cells[0].source().contains('x'));
        assert!(t.tx.is_none());
        assert!(
            t.editors[&t.book.cells[0].key]
                .focus_handle(cx)
                .is_focused(w)
        );
        view.update(cx, |s, cx| {
            let mut book = Book::default();
            book.cells = vec![Cell::new("markdown", "This is a sentnce.")];
            s.add(book, None, None);
            cx.notify();
        });
    })
    .unwrap();
    cx.background_executor().timer(wait).await;
    cx.update(|w, cx| view.update(cx, |s, cx| s.action("Edit", w, cx)))
        .unwrap();
    cx.background_executor()
        .timer(Duration::from_millis(1050))
        .await;
    cx.update(|w, cx| {
        assert_eq!(view.read(cx).harper_status().as_deref(), Some("Harper  1"));
        key("ctrl-.", w, cx);
        key("enter", w, cx);
    })
    .unwrap();
    cx.background_executor().timer(wait).await;
    cx.update(|w, cx| {
        let t = view.read(cx).tab();
        assert_eq!(t.book.cells[0].source(), "This is a sentence.");
        assert!(t.tx.is_none());
        view.update(cx, |s, cx| {
            s.show_settings(false, w, cx);
            s.appearance("Icon theme", "AXON".into(), w, cx);
            s.adjust("Harper", 1, w, cx);
            s.finish_settings("OK", w, cx);
            assert!(!Settings::load().harper);
            assert_eq!(Settings::load().icon_theme, "AXON");
        });
    })
    .unwrap();
    cx.background_executor().timer(wait).await;
    cx.update(|_, cx| {
        let t = view.read(cx).tab();
        assert!(view.read(cx).harper_status().is_none());
        assert!(
            t.editors[&t.book.cells[0].key]
                .read(cx)
                .diagnostics()
                .unwrap()
                .is_empty()
        );
        eprintln!("AXON WRITING PASS");
        cx.quit();
    })
    .unwrap();
}

// Hit the actual controls so a miswired title-bar button fails this check.
async fn exercise_settings(view: &Entity<Axon>, cx: &mut AsyncWindowContext) {
    for (target, index) in [
        ("Nord", 1),
        ("Lime", 2),
        ("Line height", 3),
        ("Icon theme", 5),
        ("AXON", 1),
        ("Close", 0),
        ("Reopen", 0),
        ("Icon theme", 5),
        ("Symbols", 0),
        ("Reset", 0),
        ("Cancel", 2),
        ("Reopen", 0),
    ] {
        if matches!(target, "Line height" | "Icon theme") {
            // Shorter windows can clip the bottom rows behind the footer.
            cx.update(|w, cx| {
                let prefs = view.read(cx).prefs.as_ref().unwrap();
                prefs.scroll.scroll_to_top_of_item(3);
                w.refresh();
            })
            .unwrap();
            cx.background_executor()
                .timer(Duration::from_millis(200))
                .await;
        }
        cx.update(|w, cx| {
            if target == "Reopen" {
                key("ctrl-,", w, cx);
                return;
            }
            let s = view.read(cx);
            let scroll = &s.prefs.as_ref().expect("Settings open").scroll;
            let pane = scroll.bounds();
            let position = match target {
                "Close" => point(pane.right() - px(43.), pane.top() - px(78.)),
                "Cancel" => point(pane.right() - px(232.), pane.bottom() + px(32.)),
                "Reset" => point(pane.left() + px(55.), pane.bottom() + px(32.)),
                "Nord" => {
                    let gallery = scroll.bounds_for_item(index).unwrap();
                    point(gallery.right() - px(50.), gallery.center().y)
                }
                "Lime" => {
                    let accents = scroll.bounds_for_item(index).unwrap();
                    point(accents.left() + px(155.), accents.center().y)
                }
                "Line height" | "Icon theme" => {
                    assert!(s.dialog.is_none());
                    let rows = &s.prefs.as_ref().unwrap().appearance_rows;
                    let row = rows.bounds_for_item(index).unwrap();
                    let click = point(row.right() - px(16.), row.center().y);
                    assert!(
                        pane.contains(&click),
                        "{target} at {click:?} outside {pane:?}"
                    );
                    click
                }
                _ => {
                    let d = s.dialog.as_ref().expect("picker should open");
                    assert_eq!(s.choices(cx)[index], target);
                    d.scroll.bounds_for_item(index).unwrap().center()
                }
            };
            edit_smoke::click_at(position, 1, w, cx);
        })
        .unwrap();
        cx.background_executor()
            .timer(Duration::from_millis(200))
            .await;
        cx.update(|_, cx| {
            let s = view.read(cx);
            match target {
                "Nord" => assert_eq!(theme::palette().name, "Nord"),
                "Lime" => assert_eq!(theme::palette().accent, 0xb2ef44),
                "Line height" => assert_eq!(s.settings.line_height, 1.6),
                "Reset" => {
                    assert_eq!(s.settings.primary, THEME_ACCENT);
                    assert_eq!(s.settings.line_height, 1.5);
                    assert_eq!(theme::palette().name, theme::DEFAULT_THEME);
                }
                "AXON" | "Symbols" => assert_eq!(s.settings.icon_theme, target),
                "Close" | "Cancel" => {
                    assert!(s.prefs.is_none(), "{}", s.message);
                    assert_eq!(s.settings.theme, "Nord");
                    assert_eq!(s.settings.icon_theme, "AXON");
                    assert_eq!(Settings::load().theme, "Nord");
                    assert_eq!(theme::palette().accent, 0xb2ef44);
                    assert_eq!(s.settings.line_height, 1.6);
                    assert_eq!(Settings::load().icon_theme, "AXON");
                    let t = component::Theme::global(cx);
                    assert_eq!(t.tokens.background.color, t.colors.background);
                    assert_eq!(t.tokens.popover.color, t.colors.popover);
                }
                "Reopen" => assert!(s.prefs.is_some()),
                _ => assert_eq!(s.dialog.as_ref().map(|d| d.kind.as_str()), Some(target)),
            }
        })
        .unwrap();
    }
}
