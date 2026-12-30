use super::*;
use ui::*;

impl Search {
    pub(crate) fn picker(&self, d: &Prompt, w: &Window, cx: &Context<Axon>) -> impl IntoElement {
        let p = palette();
        let width = (f32::from(w.viewport_size().width) - 32.).min(690.);
        let height = f32::from(w.viewport_size().height) - titlebar::inset(w);
        let top = (height * 0.09).min(80.);
        let files = d.kind == "Quick open";
        let mut tabs = row().gap_1();
        for (cmd, title, shortcut) in [
            ("Quick open", "Files", "Ctrl P"),
            ("Find", "In file", "Ctrl F"),
            ("Search in files", "Workspace", "Ctrl Shift F"),
        ] {
            let active = d.kind == cmd;
            tabs = tabs.child(
                hit(format!("scope-{cmd}"))
                    .gap_2()
                    .child(
                        label(title, if active { p.text } else { p.sub })
                            .font_weight(FontWeight::MEDIUM),
                    )
                    .when(width >= 520., |r| {
                        r.child(label(shortcut_label(shortcut), p.sub).text_size(px(10.)))
                    })
                    .when(active, |b| b.bg(rgb(p.selected)))
                    .on_click(cx.listener(move |s, _, w, cx| s.open_search(cmd, w, cx))),
            );
        }
        tabs =
            tabs.child(div().flex_1())
                .child(
                    hit("close-search")
                        .child(icon("x", p.sub))
                        .on_click(|_, w, cx| {
                            w.dispatch_keystroke(Keystroke::parse("escape").unwrap(), cx);
                        }),
                );
        let mut field = row()
            .gap_1()
            .child(div().flex_1().min_w_0().child(Input::new(&d.field)));
        if !files {
            for (id, title, tip, enabled) in [
                (0, "Aa", "Match case", self.filters.case),
                (1, "ab", "Match whole word", self.filters.word),
                (2, ".*", "Use regular expression", self.filters.regex),
            ] {
                field = field.child(
                    hit(format!("filter-{id}"))
                        .tooltip(move |w, cx| component::tooltip::Tooltip::new(tip).build(w, cx))
                        .w(px(31.))
                        .h(px(29.))
                        .justify_center()
                        .flex_none()
                        .child(
                            label(title, if enabled { p.blue } else { p.sub })
                                .font_weight(FontWeight::SEMIBOLD)
                                .when(id == 1, |t| t.underline()),
                        )
                        .when(enabled, |b| b.bg(rgba((p.blue << 8) | 38)))
                        .on_click(cx.listener(move |s, _, w, cx| {
                            let Some(d) = &mut s.dialog else { return };
                            let Some(search) = &mut d.search else { return };
                            let f = &mut search.filters;
                            match id {
                                0 => f.case = !f.case,
                                1 => f.word = !f.word,
                                _ => f.regex = !f.regex,
                            }
                            d.field.update(cx, |e, cx| e.focus(w, cx));
                            s.refresh_search(cx);
                        })),
                );
            }
        }
        let mut picker = col()
            .w(px(width))
            .p_3()
            .gap_2()
            .bg(rgb(p.paper))
            .border_1()
            .border_color(rgb(p.border))
            .rounded(px(14.))
            .shadow_lg()
            .child(tabs)
            .child(field);
        let count = self.results.len();
        if count == 0 {
            let message = if let Some(error) = &self.error {
                error.as_str()
            } else if self.busy {
                "Searching…"
            } else if d.field.read(cx).value().is_empty() && !files {
                if d.kind == "Find" {
                    "Type to find text in the current document"
                } else {
                    "Type to search file contents and notebook cells"
                }
            } else if self.limited {
                "No matches within the workspace scan limit"
            } else {
                "No matches"
            };
            picker = picker.child(
                label(
                    message.to_owned(),
                    if self.error.is_some() { p.red } else { p.sub },
                )
                .px_2()
                .py_3()
                .truncate(),
            );
        } else {
            let row_height = if files { 34. } else { 48. };
            let list_height =
                (row_height * count as f32).min((height - top - 165.).clamp(row_height, 440.));
            picker = picker.child(
                uniform_list(
                    "search-results",
                    count,
                    cx.processor(move |s, range: Range<usize>, _, cx| {
                        let Some(d) = &s.dialog else { return vec![] };
                        let Some(search) = &d.search else {
                            return vec![];
                        };
                        range
                            .filter_map(|i| {
                                let hit = search.results.get(i)?;
                                Some(hit.row(i, d.index == i, row_height, &s.settings, cx))
                            })
                            .collect::<Vec<_>>()
                    }),
                )
                .track_scroll(&self.scroll)
                .w_full()
                .h(px(list_height))
                .flex_none(),
            );
            let unit = match (files, count) {
                (true, 1) => "file",
                (true, _) => "files",
                (false, 1) => "match",
                _ => "matches",
            };
            let mut summary = format!("{} of {count} {unit}", d.index + 1);
            if self.limited {
                summary.push_str("  ·  Results limited");
            }
            picker = picker.child(
                row()
                    .pt_2()
                    .px_1()
                    .border_t_1()
                    .border_color(rgb(p.border))
                    .text_size(px(11.))
                    .child(label(summary, p.sub).flex_1().truncate())
                    .when(width > 430., |r| {
                        r.child(label(
                            "↑ ↓  Navigate      Enter  Open      Esc  Close",
                            p.sub,
                        ))
                    }),
            );
        }
        titlebar::backdrop(w)
            .bg(rgba(0x05070c66))
            .flex()
            .justify_center()
            .items_start()
            .pt(px(top))
            .when(titlebar::windows_ui(), |bg| {
                bg.child(titlebar::dismiss_layer("search-dismiss"))
            })
            .child(picker.when(titlebar::windows_ui(), |p| p.occlude()))
    }
}

impl Match {
    fn row(
        &self,
        index: usize,
        selected: bool,
        height: f32,
        settings: &Settings,
        cx: &Context<Axon>,
    ) -> Stateful<Div> {
        let p = palette();
        let text = StyledText::new(self.preview.clone()).with_highlights(
            self.highlights.iter().map(|r| {
                (
                    r.clone(),
                    HighlightStyle {
                        color: Some(rgb(p.gold).into()),
                        background_color: Some(rgba((p.gold << 8) | 34).into()),
                        font_weight: Some(FontWeight::SEMIBOLD),
                        ..Default::default()
                    },
                )
            }),
        );
        let item = hit(format!("match-{index}"))
            .w_full()
            .h(px(height))
            .gap_2()
            .overflow_hidden()
            .when(selected, |b| b.bg(rgb(p.selected)))
            .child(symbols::icon(&settings.icon_theme, &self.path, None))
            .on_click(cx.listener(move |s, _, w, cx| s.open_search_result(index, w, cx)));
        if let Some(loc) = &self.location {
            item.child(
                col()
                    .flex_1()
                    .child(
                        div()
                            .font_family(settings.font_family.clone())
                            .truncate()
                            .child(text),
                    )
                    .child(
                        label(self.label.clone(), p.sub)
                            .text_size(px(11.))
                            .truncate(),
                    ),
            )
            .child(
                label(loc.position.clone(), p.sub)
                    .flex_none()
                    .text_size(px(11.)),
            )
        } else {
            let directory = self
                .label
                .strip_suffix(&self.preview)
                .unwrap_or("")
                .trim_end_matches('/');
            item.child(div().max_w(relative(0.65)).truncate().child(text))
                .child(label(directory.to_owned(), p.sub).flex_1().truncate())
        }
    }
}
