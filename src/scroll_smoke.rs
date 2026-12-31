//! Exercise real scroll input against a tall code cell. Never execute its source.
use super::*;
use gpui_kit::InputEvent as _;

fn wheel(view: &Entity<Axon>, w: &mut Window, cx: &mut App, delta: ScrollDelta) {
    let position = view.read(cx).tab().list.viewport_bounds().center();
    w.dispatch_event(
        MouseMoveEvent {
            position,
            ..Default::default()
        }
        .to_platform_input(),
        cx,
    );
    w.dispatch_event(
        ScrollEvent {
            position,
            delta,
            ..Default::default()
        }
        .to_platform_input(),
        cx,
    );
}

pub fn start(view: Entity<Axon>, w: &mut Window, cx: &mut App) {
    w.spawn(cx, async move |cx| {
        let wait = |ms| Duration::from_millis(ms);
        cx.background_executor().timer(wait(600)).await;
        cx.update(|w, cx| {
            w.resize(size(px(1660.), px(830.)));
            view.update(cx, |s, cx| {
                // A maximized window can stay the same size on a small desktop.
                // Use the sidebar to guarantee two distinct wrapping widths.
                ui::ScrollMotion::check_highlighting(&s.settings, w, cx);
                s.side = 0;
                s.mini = false;
                if s.tab().path.is_none() {
                    let mut book = Book::default();
                    book.cells = vec![
                        Cell::new("code", &"x = 1\n".repeat(41)),
                        Cell::new("code", "y = x"),
                        Cell::new("code", "z = y"),
                    ];
                    s.add(book, None, None);
                }
                let i = s
                    .tab()
                    .book
                    .cells
                    .iter()
                    .position(|c| c.kind() == "code" && c.source().split('\n').count() == 42)
                    .unwrap();
                s.current().jump(i);
                s.focus.focus(w, cx);
                cx.notify()
            });
        })
        .unwrap();
        cx.background_executor().timer(wait(800)).await;
        cx.update(|w, cx| {
            let t = view.read(cx).tab();
            let editor = t.editors[&t.book.cells[t.current].key].read(cx);
            eprintln!(
                "SCROLL start viewport {:?} input {:?} rows {} content {}",
                t.list.viewport_bounds(),
                editor.input_bounds(),
                editor.display_map().display_row_count(),
                editor.content_height_f64()
            );
            let width = t.list.viewport_bounds().size.width;
            assert!(width >= w.viewport_size().width - px(70.));
            assert!(editor.input_bounds().size.width >= width - px(70.));
            assert_eq!(editor.input_bounds().size.height, px(42. * 21.));
            assert_eq!(editor.content_height_f64(), 42. * 21.);
            wheel(&view, w, cx, ScrollDelta::Pixels(point(px(0.), px(-245.))));
        })
        .unwrap();
        cx.background_executor().timer(wait(400)).await;
        cx.update(|w, cx| {
            let t = view.read(cx).tab();
            let editor = t.editors[&t.book.cells[t.current].key].read(cx);
            eprintln!(
                "SCROLL pixel {:?} inner {:?}",
                t.list.logical_scroll_top(),
                editor.scroll_offset()
            );
            assert_eq!(t.list.logical_scroll_top().offset_in_item, px(245.));
            assert_eq!(editor.scroll_offset().y, px(0.));
            wheel(&view, w, cx, ScrollDelta::Lines(point(0., -8.)));
        })
        .unwrap();
        cx.background_executor().timer(wait(320)).await;
        cx.update(|w, cx| {
            let s = view.read(cx);
            let t = s.tab();
            assert!(s.pyrefly.requested(), "Pyrefly should start on open");
            assert!(s.harper_status().is_none());
            assert!(s.shape_target.is_some());
            let editor = t.editors[&t.book.cells[t.current].key].read(cx);
            eprintln!(
                "SCROLL WIDE {:?} inner {:?}",
                t.list.logical_scroll_top(),
                editor.scroll_offset()
            );
            assert_eq!(t.list.logical_scroll_top().offset_in_item, px(405.));
            assert_eq!(editor.scroll_offset().y, px(0.));
            // On shorter displays the 42-line cell still fills the viewport.
            // Bring the next row into view before expecting a live editor.
            if t.path.is_none() {
                let first = t.list.bounds_for_item(0).unwrap();
                let extra = first.bottom() + px(90.) - t.list.viewport_bounds().bottom();
                if extra > px(0.) {
                    wheel(&view, w, cx, ScrollDelta::Pixels(point(px(0.), -extra)));
                }
            }
        })
        .unwrap();
        for _ in 0..100 {
            cx.background_executor().timer(wait(50)).await;
            if cx
                .update(|_, cx| {
                    let s = view.read(cx);
                    let t = s.tab();
                    t.path.is_some()
                        || (s.motion.settle.is_none()
                            && t.editors.contains_key(&t.book.cells[1].key))
                })
                .unwrap()
            {
                break;
            }
        }
        cx.update(|_, cx| {
            let s = view.read(cx);
            let t = s.tab();
            if t.path.is_none() {
                assert!(s.motion.previews > 0, "wheel skipped preview rendering");
                assert!(
                    s.motion.settle.is_none(),
                    "editors did not return after scrolling"
                );
                assert!(t.editors.contains_key(&t.book.cells[1].key));
            }
        })
        .unwrap();
        cx.background_executor().timer(wait(500)).await;
        cx.update(|w, cx| view.update(cx, |s, cx| s.action("Edit", w, cx)))
            .unwrap();
        cx.background_executor().timer(wait(350)).await;
        for key in ["ctrl-end", "ctrl-home"] {
            cx.update(|w, cx| w.dispatch_keystroke(smoke::keystroke(key), cx))
                .unwrap();
            cx.background_executor().timer(wait(350)).await;
            cx.update(|_, cx| {
                let t = view.read(cx).tab();
                let editor = t.editors[&t.book.cells[t.current].key].read(cx);
                let caret = editor.prepaint_caret_geometry().unwrap().cursor_bounds();
                let viewport = t.list.viewport_bounds();
                eprintln!(
                    "SCROLL {key} caret {caret:?}, list {:?}",
                    t.list.logical_scroll_top()
                );
                assert!(caret.top() >= viewport.top() && caret.bottom() <= viewport.bottom());
                assert!(t.tx.is_none());
            })
            .unwrap();
        }
        // Moving the viewport away from a focused caret must not snap back.
        let before = cx
            .update(|w, cx| {
                let start = view.read(cx).tab().list.logical_scroll_top();
                wheel(&view, w, cx, ScrollDelta::Pixels(point(px(0.), px(-165.))));
                start
            })
            .unwrap();
        cx.background_executor().timer(wait(360)).await;
        cx.update(|w, cx| {
            let position = view.read(cx).tab().list.logical_scroll_top();
            assert_eq!(position.item_ix, before.item_ix);
            assert!((position.offset_in_item - before.offset_in_item - px(165.)).abs() < px(0.1));
            wheel(&view, w, cx, ScrollDelta::Lines(point(0., 5.)));
        })
        .unwrap();
        cx.background_executor().timer(wait(350)).await;
        cx.update(|w, cx| {
            let position = view.read(cx).tab().list.logical_scroll_top();
            assert!((position.offset_in_item - before.offset_in_item - px(65.)).abs() < px(0.1));
            view.update(cx, |s, cx| {
                s.action("Command mode", w, cx);
                let mut book = Book::default();
                book.cells = vec![
                    Cell::new("code", &"# a long wrapped sentence ".repeat(20)),
                    Cell::new("code", "pass"),
                ];
                s.settings.wrap = true;
                s.add(book, None, None);
                cx.notify()
            });
        })
        .unwrap();
        // Wait for the first wrapped layout rather than assuming a fixed
        // delay is enough for the new editor to be measured.
        for _ in 0..100 {
            if cx
                .update(|_, cx| {
                    let t = view.read(cx).tab();
                    t.editors
                        .get(&t.book.cells[0].key)
                        .is_some_and(|e| e.read(cx).display_map().display_row_count() > 1)
                })
                .unwrap()
            {
                break;
            }
            cx.background_executor().timer(wait(50)).await;
        }
        let wide = cx
            .update(|w, cx| {
                let t = view.read(cx).tab();
                let rows = t.editors[&t.book.cells[0].key]
                    .read(cx)
                    .display_map()
                    .display_row_count();
                view.update(cx, |s, cx| {
                    s.side = 1;
                    cx.notify();
                });
                w.resize(size(px(950.), px(720.)));
                rows
            })
            .unwrap();
        cx.background_executor().timer(wait(650)).await;
        cx.update(|_, cx| {
            let t = view.read(cx).tab();
            let editor = t.editors[&t.book.cells[0].key].read(cx);
            let rows = editor.display_map().display_row_count();
            eprintln!(
                "SCROLL narrow rows {wide} -> {rows}, input {:?}",
                editor.input_bounds()
            );
            assert!(rows > wide && wide > 1);
            assert_eq!(editor.input_bounds().size.height, px(21. * rows as f32));
            assert!(
                editor.input_bounds().size.width >= t.list.viewport_bounds().size.width - px(70.)
            );
            eprintln!("AXON SCROLL PASS");
            cx.quit()
        })
        .unwrap()
    })
    .detach()
}
