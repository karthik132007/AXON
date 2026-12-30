//! Replay reads only recorded JSON. It never sends an execution request.
use super::*;
mod ml;
mod network;
pub use network::Connections;
mod report;
mod training_view;
use std::fmt::Write;
use ui::*;

const SPEEDS: [&str; 5] = ["¼×", "½×", "1×", "2×", "4×"];
const PHASES: [&str; 5] = ["forward", "layer", "backward", "accumulate", "update"];
fn color(phase: &str) -> u32 {
    match phase {
        "forward" => palette().cyan,
        "layer" => palette().blue,
        "backward" | "accumulate" => palette().purple,
        "update" => palette().green,
        _ => palette().sub,
    }
}
fn fmt(v: &V) -> String {
    match v {
        V::Null => "—".into(),
        V::String(s) => s.clone(),
        V::Number(n) if n.is_f64() => {
            let x = n.as_f64().unwrap_or_default();
            if x != 0. && !(0.001..10000.).contains(&x.abs()) {
                format!("{x:.3e}")
            } else {
                format!("{x:.4}")
            }
        }
        _ => v.to_string(),
    }
}
fn segment() -> Div {
    row()
        .gap(px(2.))
        .rounded(px(7.))
        .bg(rgb(palette().bg))
        .p(px(3.))
        .border_1()
        .border_color(rgb(palette().border))
}
fn option(id: String, name: &'static str, selected: bool) -> Stateful<Div> {
    hit(id)
        .flex_1()
        .justify_center()
        .px_0()
        .rounded(px(5.))
        .text_size(px(11.))
        .whitespace_nowrap()
        .child(label(
            name,
            if selected {
                palette().text
            } else {
                palette().sub
            },
        ))
        .when(selected, |r| r.bg(rgb(palette().raised)))
}
fn statistic(k: &str, v: &V) -> Div {
    row()
        .justify_between()
        .py(px(2.))
        .child(label(k.to_owned(), palette().sub))
        .child(label(fmt(v), palette().text))
}
fn heading(s: &str) -> Div {
    label(s.to_string(), palette().sub)
        .text_size(px(11.))
        .mt_2()
        .mb_1()
}
fn heat(x: f64, scale: usize) -> u32 {
    let rgb = match scale {
        1 => [139., 156., 255.],
        2 => [93., 214., 160.],
        _ if x < 0. => [147., 130., 245.],
        _ => [85., 212., 188.],
    };
    rgb.iter().fold(0, |n, c| {
        n * 256 + (26. + (c - 26.) * x.abs().clamp(0., 1.).sqrt()) as u32
    })
}
fn svg(body: &str, height: usize) -> String {
    format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" width="640" height="{}" viewBox="0 0 320 {height}"><rect width="320" height="{height}" fill="#{:06x}"/>{body}</svg>"##,
        height * 2,
        palette().bg
    )
}
fn show_svg(data: String, h: f32) -> AnyElement {
    img(Arc::new(Image::from_bytes(
        ImageFormat::Svg,
        data.into_bytes(),
    )))
    .object_fit(ObjectFit::Contain)
    .w_full()
    .h(px(h))
    .into_any_element()
}
fn architecture(v: &V) -> String {
    let mut body = String::new();
    let mut y = 10;
    for layer in v["layers"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|l| l["weight"]["rank"] == 2)
        .take(10)
    {
        let w = layer.get("tile").unwrap_or(&layer["weight"]);
        let width = w["shape"][1].as_u64().unwrap_or(0) as usize;
        let rows = w["shape"][0].as_u64().unwrap_or(0) as usize;
        if width == 0 || rows == 0 {
            continue;
        }
        let left = width.min(8);
        let right = rows.min(8);
        let mut nodes = String::new();
        for (x, n) in [(56, left), (264, right)] {
            for i in 0..n {
                let cy = y + 10 + i * 16 + (8 - n) * 8;
                let _ = write!(
                    nodes,
                    r##"<circle cx="{x}" cy="{cy}" r="5" fill="#202939" stroke="#8b9cff" stroke-width="1.5"/>"##
                );
            }
        }
        for a in 0..left {
            for b in 0..right {
                let index = b * width + a;
                if w["sampled"] == true {
                    continue;
                }
                if let Some(value) = w["values"][index].as_f64() {
                    let c = heat(
                        value
                            / w["max"]
                                .as_f64()
                                .unwrap_or(1.)
                                .abs()
                                .max(w["min"].as_f64().unwrap_or(0.).abs())
                                .max(1e-12),
                        0,
                    );
                    let _ = write!(
                        body,
                        r##"<path d="M56 {} L264 {}" stroke="#{c:06x}" stroke-opacity=".72"/>"##,
                        y + 10 + a * 16 + (8 - left) * 8,
                        y + 10 + b * 16 + (8 - right) * 8
                    );
                }
            }
        }
        body += &nodes;
        y += 143;
    }
    svg(&body, y)
}
fn chart(v: &V, view: usize, scale: usize) -> String {
    let Some(vals) = v[if view == 2 { "hist" } else { "values" }].as_array() else {
        return svg("", 120);
    };
    let mut s = String::new();
    let max = vals
        .iter()
        .filter_map(V::as_f64)
        .map(f64::abs)
        .fold(1e-15, f64::max);
    let n = vals.len().max(1);
    let width = 320. / n as f64;
    let mut prev = None;
    for (i, val) in vals.iter().enumerate() {
        let Some(value) = val.as_f64() else {
            prev = None;
            continue;
        };
        let x = i as f64 * width;
        let y = if view == 2 {
            119. - value / max * 116.
        } else {
            60. - value / max * 56.
        };
        if view == 1 {
            if let Some((a, b)) = prev {
                let _ = write!(
                    s,
                    r##"<path d="M{a} {b} L{x} {y}" stroke="#56c8d8" fill="none" stroke-width="1.5"/>"##
                );
            }
            prev = Some((x, y));
        } else {
            let base = if view == 2 { 120. } else { 60. };
            let fill = heat(value / max, scale);
            let _ = write!(
                s,
                r##"<rect x="{x}" y="{}" width="{}" height="{}" fill="#{fill:06x}"/>"##,
                y.min(base),
                width * 0.92,
                (base - y).abs().max(0.7)
            );
        }
    }
    svg(&s, 120)
}
fn columns(v: &V) -> usize {
    v["grid"][1]
        .as_u64()
        .or_else(|| v["shape"].as_array()?.last()?.as_u64())
        .unwrap_or(1)
        .clamp(1, 32) as usize
}
fn heatmap(v: &V, scale: usize) -> String {
    let vals = v["values"]
        .as_array()
        .map(Vec::as_slice)
        .unwrap_or_default();
    let n = columns(v);
    let unit = 320. / n as f64;
    let max = vals
        .iter()
        .filter_map(V::as_f64)
        .map(f64::abs)
        .fold(1e-15, f64::max);
    let mut body = String::new();
    for (i, value) in vals.iter().enumerate() {
        let c = value
            .as_f64()
            .map(|x| heat(x / max, scale))
            .unwrap_or(palette().gold);
        let _ = write!(
            body,
            r##"<rect x="{}" y="{}" width="{unit}" height="{unit}" fill="#{c:06x}"/>"##,
            (i % n) as f64 * unit,
            (i / n) as f64 * unit
        );
    }
    svg(
        &body,
        (unit * vals.len().div_ceil(n) as f64).ceil().max(1.) as usize,
    )
}
fn plot(v: &V, view: usize, scale: usize) -> String {
    if v["layers"].is_array() {
        architecture(v)
    } else if view == 0 && v["rank"].as_u64().unwrap_or(0) >= 2 {
        heatmap(v, scale)
    } else {
        chart(v, view, scale)
    }
}
fn formula(op: &str) -> &'static str {
    match op {
        "mm" | "bmm" => "Cᵢⱼ = Σₖ Aᵢₖ Bₖⱼ",
        "addmm" => "Y = βB + α(XW)",
        "tanh" | "tanh_backward" => "y = tanh(x)   ·   ∂y/∂x = 1 − y²",
        "relu" | "threshold_backward" => "y = max(0, x)   ·   ReLU slope = 1[x > 0]",
        "sigmoid" | "sigmoid_backward" => "σ(x) = 1 / (1 + exp(−x))   ·   σ′ = σ(1 − σ)",
        "_softmax" => "pᵢ = exp(xᵢ) / Σⱼ exp(xⱼ)",
        "native_batch_norm" => "γ (x − μ) / √(σ² + ε) + β",
        "_log_softmax" => "log pᵢ = xᵢ − log Σⱼ exp(xⱼ)",
        "nll_loss_forward" => "Negative log likelihood on target classes",
        "index" | "embedding" => "Gather entries at the supplied indices",
        "view" | "reshape" => "Change shape while preserving element order",
        "permute" | "transpose" | "t" => "Reorder axes using tensor strides",
        "sum" | "mean" => "Reduce across the selected dimensions",
        "cat" => "Join inputs along one axis",
        "add" | "mul" => "Elementwise operation with compatible dimensions broadcast",
        _ => "",
    }
}
fn operands(e: &V) -> Vec<(String, &V)> {
    let mut sources = vec![("Output".to_owned(), &e["output"])];
    for (i, v) in e["extra_outputs"]
        .as_array()
        .into_iter()
        .flatten()
        .enumerate()
    {
        sources.push((format!("Output {}", i + 2), v))
    }
    if let Some(inputs) = e["operands"].as_array() {
        for (i, t) in inputs.iter().enumerate() {
            sources.push((format!("Input {}", i + 1), t))
        }
    }
    if let Some(params) = e["parameters"].as_object() {
        for (name, v) in params {
            sources.push((name.clone(), v));
        }
    }
    let grads = sources
        .iter()
        .filter_map(|(name, v)| v.get("gradient_snapshot").map(|g| (format!("∂ {name}"), g)))
        .collect::<Vec<_>>();
    sources.extend(grads);
    for k in [
        "before",
        "gradient",
        "momentum_buffer",
        "exp_avg",
        "exp_avg_sq",
    ] {
        if let Some(v) = e.get(k) {
            sources.push((k.into(), v))
        }
    }
    sources
}
fn png(svg: &str) -> anyhow::Result<Vec<u8>> {
    let tree = resvg::usvg::Tree::from_str(svg, &Default::default())?;
    let size = tree.size().to_int_size();
    let mut pixmap = resvg::tiny_skia::Pixmap::new(size.width(), size.height())
        .ok_or_else(|| anyhow::anyhow!("Invalid dimensions"))?;
    resvg::render(&tree, Default::default(), &mut pixmap.as_mut());
    Ok(pixmap.encode_png()?)
}
fn graph_svg(l: &Lens) -> String {
    let mut body = String::new();
    let start = l.step.saturating_sub(12);
    let end = (l.step + 14).min(l.trace.len());
    for index in start..end {
        let e = &l.trace[index];
        let c = color(&lines(&e["phase"]));
        let y = (index - start) * 36 + 17;
        let op = lines(&e["op"])
            .chars()
            .filter(|c| c.is_alphanumeric() || matches!(c, '_' | '.'))
            .take(22)
            .collect::<String>();
        let _ = write!(
            body,
            r##"<rect x="92" y="{}" width="220" height="26" rx="4" stroke="#{c:06x}" fill="{}"/><text x="99" y="{}" font-size="12" fill="#e6eaf0" font-family="monospace">#{}  {op}</text>"##,
            y - 13,
            if index == l.step {
                "#343c57"
            } else {
                "#171a22"
            },
            y + 4,
            index + 1
        );
        for parent in e["parents"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(V::as_u64)
            .map(|v| v as usize)
            .filter(|p| *p >= start && *p < index)
        {
            let py = (parent - start) * 36 + 17;
            let x = 84 - (index - parent).min(25) * 3;
            let _ = write!(
                body,
                r##"<path d="M92 {py} H{x} V{y} H92 l-5 -4 m5 4 l-5 4" stroke="#{c:06x}" fill="none"/>"##
            );
        }
    }
    svg(&body, (end - start) * 36)
}
impl Lens {
    pub fn open_ml(&mut self) {
        if self.page != 6 {
            self.before_ml = Some(self.page);
            self.page = 6;
        }
        self.playing = false;
    }

    pub fn show_architecture(&mut self) {
        self.playing = false;
        self.network_page = 5;
        self.page = 5;
    }

    pub fn network_tab(&self) -> usize {
        match self.network_page {
            1 | 2 => self.network_page,
            _ => 5,
        }
    }

    pub fn step_to(&mut self, target: usize) {
        self.playing = false;
        self.step = target.min(self.trace.len().saturating_sub(1));
        self.operand = 0;
        self.progress = 0.;
        self.graph_center = None;
        self.frame = self
            .links
            .frames
            .iter()
            .position(|f| f.step == self.step)
            .unwrap_or(0);
    }
}
impl Axon {
    pub fn export_view(&mut self, cmd: &str, cx: &mut Context<Self>) {
        let l = &self.tab().lens;
        let data = if cmd == "Export graph" && !l.trace.is_empty() {
            graph_svg(l)
        } else {
            let v = if l.page == 0 {
                if let Some(i) = l.selected
                    && l.object["comparisons"].is_array()
                {
                    &l.object["comparisons"][i]["difference"]
                } else {
                    &l.object
                }
            } else if let Some(event) = l.trace.get(l.step) {
                operands(event)
                    .get(l.operand)
                    .map(|x| x.1)
                    .unwrap_or(&event["output"])
            } else {
                return;
            };
            if !v["values"].is_array() && !v["layers"].is_array() {
                self.message = "Select a tensor or model".into();
                return;
            }
            plot(v, l.view, l.scale)
        };
        let raster = cmd == "Export PNG";
        let ext = if raster { "png" } else { "svg" };
        let p = self.dir.join(format!(
            "axon-{}.{ext}",
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_millis()
        ));
        cx.spawn(async move |weak, cx| {
            let result = cx
                .background_executor()
                .spawn(async move {
                    let bytes = if raster {
                        png(&data)?
                    } else {
                        data.into_bytes()
                    };
                    axon_notebook::create_new(&p, &bytes)?;
                    Ok::<_, anyhow::Error>(format!("Saved {}", ui::display_path(&p)))
                })
                .await;
            let _ = weak.update(cx, |s, cx| {
                s.message = result.unwrap_or_else(|e| e.to_string());
                cx.notify()
            });
        })
        .detach()
    }
    fn play(&mut self, cx: &mut Context<Self>) {
        let t = self.current();
        let id = t.id;
        let l = &mut t.lens;
        l.playback_id = l.playback_id.wrapping_add(1);
        let token = l.playback_id;
        if l.playing {
            l.playing = false;
            return;
        }
        let (cursor, count) = l.cursor();
        if cursor + 1 >= count {
            l.seek(0);
        }
        l.playing = true;
        cx.spawn(async move |weak, cx| {
            let mut last = Instant::now();
            loop {
                cx.background_executor()
                    .timer(Duration::from_millis(16))
                    .await;
                if weak
                    .update(cx, |s, cx| {
                        let Some(t) = s
                            .tabs
                            .iter_mut()
                            .find(|t| t.id == id && t.lens.playing && t.lens.playback_id == token)
                        else {
                            return false;
                        };
                        let l = &mut t.lens;
                        let elapsed = last.elapsed().as_secs_f32();
                        last = Instant::now();
                        l.progress += elapsed * 1000. / (1800 >> l.speed) as f32;
                        if l.progress >= 1. {
                            let (i, n) = l.cursor();
                            if i + 1 < n {
                                l.seek(i + 1);
                                l.playing = true;
                            } else {
                                l.playing = false;
                                l.progress = 0.;
                            }
                            cx.notify();
                        } else if l.architecture() {
                            cx.notify();
                        }
                        l.playing
                    })
                    .ok()
                    != Some(true)
                {
                    break;
                }
            }
        })
        .detach()
    }
    fn timeline(&self, cx: &Context<Self>) -> Div {
        let l = &self.tab().lens;
        let (position, n) = l.cursor();
        let e = &l.trace[l.step];
        let p = palette();
        let tint = if l.reverse_port().is_some() {
            p.purple
        } else {
            color(&lines(&e["phase"]))
        };
        let mut controls = row().py_1().justify_center().gap_1();
        for (idx, name) in [
            "skip-back",
            "chevron-left",
            if l.playing { "pause" } else { "play" },
            "chevron-right",
            "skip-forward",
        ]
        .iter()
        .enumerate()
        {
            controls = controls.child(
                row()
                    .id(SharedString::from(format!("replay-{idx}")))
                    .cursor_pointer()
                    .hover(move |r| r.bg(rgb(if idx == 2 { p.cyan } else { p.raised })))
                    .size(px(28.))
                    .p_0()
                    .justify_center()
                    .rounded_full()
                    .when(idx == 2, |c| c.bg(rgb(p.purple)))
                    .child(icon(name, if idx == 2 { p.bg } else { p.sub }))
                    .on_click(cx.listener(move |s, _, _, cx| {
                        if idx == 2 {
                            s.play(cx)
                        } else {
                            let l = &mut s.current().lens;
                            l.seek(match idx {
                                0 => 0,
                                1 => position.saturating_sub(1),
                                3 => position + 1,
                                _ => n - 1,
                            });
                        }
                        cx.notify()
                    })),
            );
        }
        controls = controls.child(
            hit("speed")
                .child(SPEEDS[l.speed])
                .text_color(rgb(p.sub))
                .on_click(cx.listener(|s, _, _, cx| {
                    let l = &mut s.current().lens;
                    l.speed = (l.speed + 1) % SPEEDS.len();
                    cx.notify()
                })),
        );
        let steps = n.min(120);
        let cursor = position * (steps - 1) / (n - 1).max(1);
        let mut bar = row().w_full().h(px(17.)).gap_0();
        for j in 0..steps {
            let idx = j * (n - 1) / (steps - 1).max(1);
            bar = bar.child(
                div()
                    .id(("bar", j))
                    .flex_1()
                    .h(px(16.))
                    .flex()
                    .items_center()
                    .cursor_pointer()
                    .child(div().h(px(4.)).w_full().bg(rgb(if j <= cursor {
                        p.purple
                    } else {
                        p.border
                    })))
                    .when(j == cursor, |d| {
                        d.relative().child(
                            div()
                                .absolute()
                                .left(px(-3.))
                                .rounded_full()
                                .size(px(10.))
                                .bg(rgb(p.purple)),
                        )
                    })
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |s, _, _, cx| {
                            s.current().lens.seek(idx);
                            cx.notify()
                        }),
                    )
                    .on_mouse_move(cx.listener(move |s, e: &MouseMoveEvent, _, cx| {
                        if e.pressed_button == Some(MouseButton::Left) {
                            s.current().lens.seek(idx);
                            cx.notify()
                        }
                    })),
            );
        }
        let mut jumps = row().justify_between().flex_wrap();
        if l.architecture() {
            for (reverse, text, color) in
                [(false, "Forward →", p.cyan), (true, "← Backward", p.purple)]
            {
                if let Some(target) = l
                    .links
                    .frames
                    .iter()
                    .position(|f| f.gradient.is_some() == reverse)
                {
                    jumps = jumps.child(
                        hit(format!("pass-{text}"))
                            .text_size(px(11.))
                            .text_color(rgb(color))
                            .child(text)
                            .on_click(cx.listener(move |s, _, _, cx| {
                                s.current().lens.seek(target);
                                cx.notify()
                            })),
                    );
                } else {
                    jumps = jumps.child(label("No gradients recorded", p.sub).text_size(px(10.)))
                }
            }
        } else {
            for phase in PHASES {
                if let Some(index) = l.trace.iter().position(|v| v["phase"] == phase) {
                    let text = match phase {
                        "forward" => "Forward",
                        "backward" => "Backward",
                        "layer" => "Layers",
                        "update" => "Update",
                        _ => "Accum.",
                    };
                    jumps = jumps.child(
                        self.node(index, text.into(), cx)
                            .px_1()
                            .py(px(1.))
                            .text_size(px(10.)),
                    );
                }
            }
        }
        let name = if e["phase"] == "layer" {
            lines(&e["module_type"])
        } else {
            lines(&e["name"])
        };
        let op = lines(&e["op"]);
        col().child(controls).child(
            col()
                .px_2()
                .py_2()
                .gap_1()
                .border_t_1()
                .border_color(rgb(p.border))
                .bg(rgb(p.paper))
                .child(
                    row()
                        .justify_between()
                        .child(
                            label(
                                if name.is_empty() {
                                    op
                                } else {
                                    format!("{op}  ·  {name}")
                                },
                                tint,
                            )
                            .flex_1()
                            .truncate(),
                        )
                        .child(
                            label(fmt(&e["output"]["shape"]), p.sub)
                                .text_size(px(11.))
                                .truncate(),
                        ),
                )
                .child(bar)
                .child(jumps),
        )
    }
    fn node(&self, index: usize, text: String, cx: &Context<Self>) -> Stateful<Div> {
        let l = &self.tab().lens;
        hit(format!("node-{index}-{text}"))
            .text_color(rgb(color(&lines(&l.trace[index]["phase"]))))
            .when(l.step == index, |r| r.bg(rgb(palette().border)))
            .child(text)
            .on_click(cx.listener(move |s, _, _, cx| {
                let l = &mut s.current().lens;
                l.step_to(index);
                l.playing = false;
                cx.notify()
            }))
    }
    fn tensor_view(&self, v: &V, cx: &Context<Self>) -> Div {
        let l = &self.tab().lens;
        let p = palette();
        let mut area = col().gap_1();
        if v.is_null() {
            return area;
        }
        if !v["shape"].is_array() {
            return area;
        }
        area = area.child(
            row()
                .gap_2()
                .flex_wrap()
                .child(
                    label(fmt(&v["shape"]), p.text)
                        .text_size(px(11.))
                        .bg(rgb(p.raised))
                        .rounded_md()
                        .px_2()
                        .py(px(2.)),
                )
                .child(label(
                    lines(&v["dtype"]).trim_start_matches("torch.").to_string(),
                    p.sub,
                ))
                .child(label(lines(&v["device"]), p.sub))
                .when(v["sampled"] == true, |r| {
                    r.child(
                        label(
                            format!("Sample · {}/{}", v["samples"], v["elements"]),
                            p.sub,
                        )
                        .text_size(px(10.)),
                    )
                })
                .when(v["projection"].is_string(), |r| {
                    r.child(label(lines(&v["projection"]), p.gold))
                }),
        );
        if v["notice"].is_string() {
            area = area.child(label(lines(&v["notice"]), p.gold))
        }
        if v["counts_sampled"] == true {
            area = area.child(label("Non-finite counts cover the sample only.", p.gold));
        }
        if v["first_invalid"].is_array() {
            area = area.child(label(
                format!("First non-finite value at {}", fmt(&v["first_invalid"])),
                p.red,
            ));
        }
        if v["elements"].as_u64().is_some_and(|n| n > 1) {
            for pair in [
                [("Mean", "mean"), ("Std", "std")],
                [("Min", "min"), ("Max", "max")],
            ] {
                if l.page != 0 && pair[0].1 == "min" {
                    continue;
                }
                let mut props = row().gap_3().text_size(px(11.));
                for (name, key) in pair {
                    props = props.child(statistic(name, &v[key]).flex_1().min_w_0());
                }
                area = area.child(props);
            }
        }
        if v["values"].is_array() {
            let rank = v["rank"].as_u64().unwrap_or(0);
            if rank == 0 {
                area = area.child(label(fmt(&v["values"][0]), palette().cyan).text_size(px(23.)))
            } else {
                let mut views = segment();
                for (i, text) in [
                    if rank >= 2 { "Heatmap" } else { "Bars" },
                    "Line",
                    "Histogram",
                    "Grid",
                ]
                .iter()
                .enumerate()
                {
                    views = views.child(option(format!("view-{i}"), text, i == l.view).on_click(
                        cx.listener(move |s, _, _, cx| {
                            s.current().lens.view = i;
                            cx.notify()
                        }),
                    ));
                }
                area = area.child(views);
                if (rank >= 2 && l.view == 0) || l.view == 3 {
                    let vals = v["values"].as_array().unwrap();
                    let n = columns(v);
                    let mut grid = col().gap(px(1.));
                    let unit = if l.view == 3 {
                        62.
                    } else {
                        ((self.settings.right - 48.) / n as f32 - 1.).clamp(5., 42.)
                    } * l.zoom;
                    let max = vals
                        .iter()
                        .filter_map(V::as_f64)
                        .map(f64::abs)
                        .fold(1e-15, f64::max);
                    for (r, chunk) in vals.chunks(n).enumerate() {
                        let mut line = row().gap(px(1.)).flex_none();
                        for (j, x) in chunk.iter().enumerate() {
                            let value = fmt(x);
                            let tip = if v["grid"].is_array() {
                                let axes = v["axes"].as_array().unwrap();
                                let mut pos = vec![0; axes.len()];
                                for (i, a) in axes.iter().enumerate() {
                                    pos[a.as_u64().unwrap() as usize] =
                                        v["indices"][i].as_u64().unwrap_or(0) as usize;
                                }
                                pos[axes[axes.len() - 2].as_u64().unwrap() as usize] += r;
                                pos[axes[axes.len() - 1].as_u64().unwrap() as usize] += j;
                                format!("{pos:?}   {value}")
                            } else {
                                format!("Preview [{}]   {value}", r * n + j)
                            };
                            line = line.child(
                                div()
                                    .id(("val", r * n + j))
                                    .flex_none()
                                    .when(l.zoom == 1. && l.view != 3, |d| d.flex_1())
                                    .when(l.zoom != 1. || l.view == 3, |d| d.w(px(unit)))
                                    .rounded(px(1.5))
                                    .h(px(if l.view == 3 {
                                        unit.min(26.)
                                    } else {
                                        unit.min(15.).min(
                                            (170. / vals.len().div_ceil(n).max(1) as f32).max(4.)
                                                * l.zoom,
                                        )
                                    }))
                                    .bg(rgb(x
                                        .as_f64()
                                        .map(|x| heat(x / max, l.scale))
                                        .unwrap_or(palette().gold)))
                                    .hover(|d| d.border_1().border_color(rgb(palette().text)))
                                    .tooltip(move |w, cx| {
                                        component::tooltip::Tooltip::new(tip.clone()).build(w, cx)
                                    })
                                    .when(l.view == 3, |d| d.text_size(px(10.)).child(value)),
                            )
                        }
                        grid = grid.child(line)
                    }
                    area = area.child(
                        div()
                            .id("grid")
                            .min_h(px(26.))
                            .max_h(px(if l.view == 3 { 315. } else { 225. }))
                            .w_full()
                            .overflow_scroll()
                            .child(grid),
                    );
                    if l.view == 0 {
                        let mut strip = row().flex_1().gap_0().rounded_full().overflow_hidden();
                        for j in 0..49 {
                            strip = strip.child(
                                div()
                                    .flex_1()
                                    .h(px(4.))
                                    .bg(rgb(heat(j as f64 / 24. - 1., l.scale))),
                            );
                        }
                        area = area.child(
                            row()
                                .gap_2()
                                .text_size(px(10.))
                                .child(label(fmt(&json!(-max)), p.sub))
                                .child(strip)
                                .child(label(fmt(&json!(max)), p.sub)),
                        );
                    }
                } else {
                    area = area.child(show_svg(chart(v, l.view, l.scale), 125.))
                }
                if l.view == 0
                    && let Some(hist) = v["hist"].as_array()
                {
                    let peak = hist.iter().filter_map(V::as_f64).fold(1., f64::max);
                    let mut bars = row()
                        .gap(px(2.))
                        .items_end()
                        .h(px(63.))
                        .border_b_1()
                        .border_color(rgb(p.border));
                    for (idx, bin) in hist.iter().enumerate() {
                        let count = bin.as_f64().unwrap_or_default();
                        let tip = format!("Bin {} · {} values", idx + 1, fmt(bin));
                        bars = bars.child(
                            div()
                                .id(("bin", idx))
                                .flex_1()
                                .h(px((60. * count / peak) as f32))
                                .rounded_t(px(2.))
                                .bg(rgba((p.purple << 8) | 185))
                                .hover(|d| d.bg(rgb(p.purple)))
                                .tooltip(move |w, cx| {
                                    component::tooltip::Tooltip::new(tip.clone()).build(w, cx)
                                }),
                        );
                    }
                    area = area
                        .child(
                            row()
                                .justify_between()
                                .text_size(px(11.))
                                .child("Distribution")
                                .child(label(format!("{} bins", hist.len()), p.sub)),
                        )
                        .child(bars)
                        .child(
                            row()
                                .justify_between()
                                .text_size(px(10.))
                                .child(label(fmt(&v["min"]), p.sub))
                                .child(label(fmt(&v["max"]), p.sub)),
                        );
                }
            }
        }
        area = area.child(
            hit("details")
                .px_0()
                .child(icon(
                    if l.details {
                        "chevron-down"
                    } else {
                        "chevron-right"
                    },
                    p.sub,
                ))
                .child(label("Details & export", p.sub).text_size(px(11.)))
                .on_click(cx.listener(|s, _, _, cx| {
                    let l = &mut s.current().lens;
                    l.details = !l.details;
                    cx.notify()
                })),
        );
        if !l.details {
            return area;
        }
        if v["values"].is_array() {
            let mut opts = row();
            for (i, k) in ["−", "+", "Palette"].iter().enumerate() {
                opts = opts.child(hit(format!("plot{i}")).child(*k).on_click(cx.listener(
                    move |s, _, _, cx| {
                        let l = &mut s.current().lens;
                        match i {
                            0 => l.zoom = (l.zoom / 1.3).max(0.45),
                            1 => l.zoom = (l.zoom * 1.3).min(4.),
                            _ => l.scale = (l.scale + 1) % 3,
                        }
                        cx.notify()
                    },
                )))
            }
            area = area.child(
                opts.flex_wrap()
                    .child(button("Export PNG", "", "PNG", palette().sub, cx))
                    .child(button(
                        "Export visualization",
                        "download",
                        "SVG",
                        palette().sub,
                        cx,
                    )),
            )
        }
        for k in [
            "rank",
            "elements",
            "bytes",
            "storage_bytes",
            "offset",
            "strides",
            "strides_bytes",
            "contiguous",
            "leaf",
            "requires_grad",
            "grad_fn",
            "grad",
            "projection",
            "min",
            "max",
            "mean",
            "std",
            "median",
            "l1",
            "l2",
            "zero_pct",
            "nan",
            "pos_inf",
            "neg_inf",
            "first_invalid",
        ] {
            if v.get(k).is_some() {
                area = area.child(statistic(k, &v[k]))
            }
        }
        area
    }
    fn inspect_panel(&self, cx: &Context<Self>) -> Div {
        let l = &self.tab().lens;
        let o = &l.object;
        let p = palette();
        let mut area = col().gap_2().child(
            row()
                .flex_wrap()
                .justify_between()
                .child(
                    hit("choose-tensor")
                        .px_1()
                        .child(icon("boxes", p.cyan))
                        .child(label("Choose tensor", p.cyan))
                        .child(icon("chevron-down", p.sub))
                        .on_click(cx.listener(|s, _, w, cx| {
                            let options = s
                                .tab()
                                .lens
                                .vars
                                .iter()
                                .filter(|v| v["shape"].is_array())
                                .map(|v| lines(&v["name"]))
                                .collect();
                            s.prompt("Inspect", options, "", w, cx)
                        })),
                )
                .child(button("Compare tensors", "", "Compare", p.sub, cx).px_1())
                .child(button("Check gradients", "scan", "Check grads", p.sub, cx).px_1()),
        );
        if let Some(error) = o["error"].as_str() {
            return area
                .child(label(fmt(&o["name"]), palette().text))
                .child(label(error.to_owned(), palette().red))
                .child(button(
                    "Variables",
                    "boxes",
                    "Variables",
                    palette().cyan,
                    cx,
                ));
        }
        if let Some(checks) = o["comparisons"].as_array() {
            if o["preview"].is_string() {
                area = area.child(label(fmt(&o["preview"]), palette().sub))
            }
            return area.child(self.comparisons(checks, cx));
        }
        if o.is_null() {
            return area
                .child(label(
                    ui::shortcut_label(
                        "Select a name in the editor and press Ctrl+I, or choose a live variable.",
                    ),
                    palette().sub,
                ))
                .child(button(
                    "Variables",
                    "boxes",
                    "Variables",
                    palette().cyan,
                    cx,
                ));
        }
        area = area.child(
            row()
                .child(
                    label(lines(&o["name"]), palette().cyan)
                        .text_size(px(16.))
                        .truncate(),
                )
                .child(label(lines(&o["type"]), palette().sub))
                .child(div().flex_1())
                .child(
                    hit("pin")
                        .child(icon("pin", palette().blue))
                        .on_click(cx.listener(|s, _, _, cx| {
                            let l = &mut s.current().lens;
                            l.pins.insert(0, l.object.clone());
                            l.pins.truncate(6);
                            cx.notify()
                        })),
                ),
        );
        if o["ml_kind"] == "array" {
            area = area.child(ml::request_button(
                "array-profile",
                "Explore columns in ML ↗",
                json!({"cmd":"ml","name":o["name"]}),
                cx,
            ));
        }
        if let Some(layers) = o["layers"].as_array() {
            for k in ["total", "trainable", "frozen", "bytes", "gradient_bytes"] {
                area = area.child(statistic(k, &o[k]))
            }
            if layers.iter().any(|v| v["weight"]["rank"] == 2) {
                area = area
                    .child(heading("DENSE WEIGHTS   ·   UP TO 8 × 8"))
                    .child(show_svg(architecture(o), 230.))
                    .child(label(
                        "Cyan positive · rose negative. Only captured entries have edges.",
                        palette().sub,
                    ))
                    .child(
                        row()
                            .child(button(
                                "Export visualization",
                                "download",
                                "SVG",
                                palette().sub,
                                cx,
                            ))
                            .child(button("Export PNG", "", "PNG", palette().sub, cx)),
                    );
            }
            for (i, layer) in layers.iter().enumerate() {
                area = area.child(
                    hit(format!("layer-{i}"))
                        .child(label(
                            format!("{}  {}", fmt(&layer["name"]), fmt(&layer["type"])),
                            palette().blue,
                        ))
                        .child(fmt(&layer["params"]))
                        .on_click(cx.listener(move |s, _, _, cx| {
                            let l = &mut s.current().lens;
                            l.selected = if l.selected == Some(i) { None } else { Some(i) };
                            cx.notify()
                        })),
                );
                if l.selected == Some(i) {
                    for key in ["training", "device", "inputs", "shared", "bias"] {
                        if layer.get(key).is_some() {
                            area = area.child(statistic(key, &layer[key]))
                        }
                    }
                    if layer["missing_grad"] == true {
                        area =
                            area.child(label("No weight gradient currently stored", palette().gold))
                    }
                    for key in [
                        "output",
                        "weight",
                        "gradient",
                        "running_mean",
                        "running_var",
                    ] {
                        if let Some(x) = layer.get(key) {
                            area = area
                                .child(heading(key))
                                .child(statistic("shape", &x["shape"]))
                                .child(show_svg(chart(x, 2, 0), 80.))
                                .child(statistic("mean", &x["mean"]))
                                .child(statistic("std", &x["std"]))
                                .child(statistic("L2", &x["l2"]))
                        }
                    }
                }
            }
        } else {
            if o.get("preview").is_some() {
                area = area.child(label(fmt(&o["preview"]), palette().text))
            }
            if o["grad"] == true || l.grad {
                let mut switch = segment();
                for (grad, name) in [(false, "Values"), (true, "Gradients")] {
                    switch = switch.child(
                        option(format!("grad-{grad}"), name, l.grad == grad).on_click(cx.listener(
                            move |s, _, _, cx| {
                                let o = &s.tab().lens.object;
                                let mut req = json!({"cmd":"inspect","name":o["name"],"grad":grad});
                                if o["axes"].is_array() {
                                    req["axes"] = o["axes"].clone();
                                    req["indices"] = o["indices"].clone()
                                }
                                s.send(req, cx)
                            },
                        )),
                    )
                }
                area = area.child(switch)
            }
            if o["axes"].is_array() {
                let text = format!(
                    "Slice   {}   ·   origin {}",
                    fmt(&o["grid"]),
                    fmt(&o["indices"])
                );
                area = area.child(
                    hit("slices")
                        .px_0()
                        .child(icon(
                            if l.slices {
                                "chevron-down"
                            } else {
                                "chevron-right"
                            },
                            p.sub,
                        ))
                        .child(label(text, p.sub).text_size(px(11.)).truncate())
                        .on_click(cx.listener(|s, _, _, cx| {
                            let l = &mut s.current().lens;
                            l.slices = !l.slices;
                            cx.notify()
                        })),
                );
            }
            if l.slices
                && let Some(axes) = o["axes"].as_array()
            {
                for (pos, axis) in axes.iter().enumerate() {
                    let dim = axis.as_u64().unwrap() as usize;
                    let value = o["indices"][pos].as_u64().unwrap_or(0);
                    let mut r = row()
                        .child(label(format!("Axis {dim}   [{value}]"), palette().sub))
                        .child(div().flex_1());
                    for (j, button) in ["−", "+", "Swap ↕"].iter().enumerate() {
                        r = r.child(hit(format!("axis-{pos}-{j}")).child(*button).on_click(
                            cx.listener(move |s, _, _, cx| {
                                let lens = &s.tab().lens;
                                let v = &lens.object;
                                let mut req = json!({
                                    "cmd":"inspect", "name":v["name"], "grad":lens.grad,
                                    "indices":v["indices"], "axes":v["axes"]
                                });
                                let Some(axes) = req["axes"].as_array_mut() else {
                                    return;
                                };
                                let n = axes.len();
                                if pos >= n {
                                    return;
                                }
                                if j == 2 {
                                    let other = (pos + 1) % n;
                                    axes.swap(pos, other);
                                    if let Some(indices) = req["indices"].as_array_mut()
                                        && indices.len() == n
                                    {
                                        indices.swap(pos, other)
                                    }
                                } else {
                                    let step = if pos + 2 >= n { 32 } else { 1 };
                                    req["indices"][pos] = json!(if j == 0 {
                                        value.saturating_sub(step)
                                    } else {
                                        value.saturating_add(step)
                                    });
                                }
                                s.send(req, cx)
                            }),
                        ))
                    }
                    area = area.child(r)
                }
            }
            area = area.child(self.tensor_view(o, cx));
            if let Some(graph) = o["graph"].as_array()
                && let Some(current) = graph.get(l.graph_node)
            {
                area = area.child(heading("AUTOGRAD   ·   UP TO 256 NODES"));
                let edge = |i: usize, arrow: &str| {
                    let v = &graph[i];
                    hit(format!("edge-{arrow}-{i}"))
                        .child(label(
                            format!(
                                "{arrow} #{}   {}   {}",
                                i + 1,
                                fmt(&v["op"]),
                                v["name"].as_str().unwrap_or_default()
                            ),
                            palette().purple,
                        ))
                        .on_click(cx.listener(move |s, _, _, cx| {
                            s.current().lens.graph_node = i;
                            cx.notify()
                        }))
                };
                let mut visited = HashSet::new();
                for p in current["parents"]
                    .as_array()
                    .into_iter()
                    .flatten()
                    .filter_map(V::as_u64)
                {
                    if visited.insert(p) {
                        area = area.child(edge(p as usize, "↓"))
                    }
                }
                area = area.child(
                    label(
                        format!("#{}   {}", l.graph_node + 1, fmt(&current["op"])),
                        palette().text,
                    )
                    .p_2()
                    .bg(rgb(palette().border)),
                );
                for k in ["shape", "name", "grad"] {
                    if current.get(k).is_some() {
                        area = area.child(statistic(k, &current[k]))
                    }
                }
                for (i, v) in graph.iter().enumerate() {
                    if v["parents"]
                        .as_array()
                        .is_some_and(|a| a.contains(&json!(l.graph_node)))
                    {
                        area = area.child(edge(i, "↳"))
                    }
                }
            }
        }
        if !l.pins.is_empty() {
            area = area.child(heading("PINNED SNAPSHOTS"));
            for p in &l.pins {
                area = area.child(label(
                    format!(
                        "{}   {}   μ {}   σ {}",
                        fmt(&p["name"]),
                        fmt(&p["shape"]),
                        fmt(&p["mean"]),
                        fmt(&p["std"])
                    ),
                    palette().cyan,
                ))
            }
        }
        area
    }
    pub fn lens_width(&self, viewport: f32) -> f32 {
        if self.tab().lens.wide && viewport < 835. {
            return (viewport * 0.88).min(640.);
        }
        let base = self.settings.right;
        let desired = if self.tab().lens.wide {
            (viewport * 0.5).max(base + 80.).clamp(460., 840.)
        } else {
            base
        };
        desired.min((viewport - 375.).max(270.))
    }

    pub fn panel(&self, width: f32, cx: &Context<Self>) -> AnyElement {
        let l = &self.tab().lens;
        let p = palette();
        let diagnostics = matches!(l.page, 3 | 4);
        let active_color = if p.name == theme::CARBON {
            p.text
        } else {
            p.purple
        };
        let sklearn = l.page == 6;
        let mut tabs = row()
            .px_3()
            .gap_3()
            .when(width < 335., |r| r.gap_1().px_2().text_size(px(11.)))
            .border_b_1()
            .border_color(rgb(p.border))
            .flex_none();
        for (i, name, current) in [
            (
                l.network_tab(),
                "Network",
                !matches!(l.page, 0 | 6) && !diagnostics,
            ),
            (0, "Tensor", l.page == 0),
            (3, "Diagnostics", diagnostics),
        ] {
            let findings = l.findings.as_array().map_or(0, Vec::len);
            tabs = tabs.child(
                hit(format!("lens-{i}"))
                    .rounded_none()
                    .px_1()
                    .py_2()
                    .border_b_2()
                    .border_color(rgb(if current { active_color } else { p.side }))
                    .text_color(rgb(if current { active_color } else { p.sub }))
                    .child(name)
                    .when(i == 0 && l.object["comparisons"].is_array(), |r| {
                        r.child(icon("scan", p.cyan).size(px(12.)))
                    })
                    .when(i == 3 && findings > 0, |r| {
                        r.child(label(findings.to_string(), p.gold).text_size(px(10.)))
                    })
                    .on_click(cx.listener(move |s, _, _, cx| {
                        let t = s.current();
                        t.lens.page = i;
                        t.lens.playing = false;
                        if matches!(i, 0 | 6) && t.pid != 0 && t.state == "Idle" {
                            s.send(json!({"cmd":"variables"}), cx);
                        }
                        cx.notify()
                    })),
            );
        }
        let area = match l.page {
            0 => self.inspect_panel(cx),
            6 => self.ml_panel(cx),
            3 | 4 => {
                let mut links = row().flex_wrap().gap_0().justify_between();
                for (idx, name) in ["Overview", "Intent", "Gradients", "Runs", "Data"]
                    .iter()
                    .enumerate()
                {
                    let selected = if idx == 0 {
                        l.page == 3
                    } else {
                        l.page == 4 && l.study.section + 1 == idx
                    };
                    links = links.child(
                        hit(format!("diagnostic-{idx}"))
                            .px_1()
                            .text_size(px(11.))
                            .child(label(*name, if selected { p.text } else { p.sub }))
                            .when(selected, |r| r.bg(rgb(p.raised)))
                            .on_click(cx.listener(move |s, _, _, cx| {
                                let l = &mut s.current().lens;
                                l.page = if idx == 0 { 3 } else { 4 };
                                l.study.section = idx.saturating_sub(1);
                                l.study.feedback.clear();
                                l.revision += 1;
                                cx.notify()
                            })),
                    );
                }
                col().gap_3().child(links).child(if l.page == 3 {
                    self.overview(cx)
                } else {
                    self.training_panel(cx)
                })
            }
            _ => self.network((width - 28.).max(1.), cx),
        };
        let wide = l.wide;
        island()
            .w(px(width))
            .flex_none()
            .h_full()
            .text_size(px(12.))
            .child(
                row()
                    .h(px(39.))
                    .gap_2()
                    .pl_3()
                    .pr_1()
                    .border_b_1()
                    .border_color(rgb(p.border))
                    .flex_none()
                    .when(sklearn != self.tab().prefers_sklearn(), |r| {
                        r.child(
                            hit("lens-back")
                                .px_1()
                                .child(icon("chevron-left", p.sub))
                                .tooltip(|w, cx| {
                                    component::tooltip::Tooltip::new("Return to default Lens view")
                                        .build(w, cx)
                                })
                                .on_click(cx.listener(|s, _, _, cx| {
                                    let tab = s.current();
                                    if tab.prefers_sklearn() {
                                        tab.lens.open_ml();
                                    } else {
                                        let l = &mut tab.lens;
                                        l.page =
                                            l.before_ml.take().unwrap_or_else(|| l.network_tab());
                                    }
                                    cx.notify()
                                })),
                        )
                    })
                    .child(icon(if sklearn { "boxes" } else { "workflow" }, p.blue))
                    .child(
                        label("Lens", p.text)
                            .font_weight(FontWeight::SEMIBOLD)
                            .text_size(px(13.)),
                    )
                    .when(width >= 335. || !diagnostics, |r| {
                        r.child(
                            label(
                                if sklearn {
                                    "scikit-learn"
                                } else {
                                    "Neural network"
                                },
                                p.sub,
                            )
                            .text_size(px(11.)),
                        )
                    })
                    .child(div().flex_1())
                    .when(diagnostics, |r| {
                        r.child(
                            button("Track metrics", "chart-line", "Track", p.cyan, cx)
                                .px_1()
                                .text_size(px(11.)),
                        )
                    })
                    .child(
                        hit("widen-lens")
                            .px_1()
                            .child(icon(if wide { "minimize-2" } else { "maximize-2" }, p.sub))
                            .tooltip(move |w, cx| {
                                component::tooltip::Tooltip::new(if wide {
                                    "Restore width"
                                } else {
                                    "Expand Lens"
                                })
                                .build(w, cx)
                            })
                            .on_click(cx.listener(move |s, _, _, cx| {
                                s.current().lens.wide = !wide;
                                cx.notify()
                            })),
                    )
                    .child(button("Lens", "x", "", p.sub, cx).px_1()),
            )
            .child(if sklearn {
                self.ml_tabs(width, cx)
            } else {
                tabs
            })
            .child(
                div()
                    .id(SharedString::from(format!(
                        "lens-body-{}-{}-{}",
                        self.tab().id,
                        l.page,
                        l.revision
                    )))
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .child(area.p_3().pb_6()),
            )
            .into_any_element()
    }
}
fn dot_product(e: &V) -> Option<String> {
    let a = &e["operands"][0];
    let b = &e["operands"][1];
    if a["sampled"] == true || b["sampled"] == true {
        return None;
    }
    let n = a["shape"][1].as_u64()? as usize;
    let m = b["shape"][1].as_u64()? as usize;
    if n == 0 || n > 8 {
        return None;
    }
    let pairs = (0..n)
        .map(|i| {
            Some(format!(
                "{:.2}×{:.2}",
                a["values"][i].as_f64()?,
                b["values"][i * m].as_f64()?
            ))
        })
        .collect::<Option<Vec<_>>>()?;
    Some(format!(
        "C₀₀ ≈ {} ≈ {}",
        pairs.join(" + "),
        fmt(&e["output"]["values"][0])
    ))
}
#[cfg(test)]
mod tests {
    use super::{Lens, graph_svg, heatmap, json, png};
    #[test]
    fn replay_and_export() {
        let mut lens = Lens {
            trace: vec![
                json!({"op":"mm","phase":"forward"}),
                json!({"op":"<tanh>","parents":[0],"phase":"forward"}),
            ],
            ..Default::default()
        };
        let before = lens.trace.clone();
        lens.step_to(4);
        assert_eq!(lens.step, 1);
        lens.step_to(0);
        assert_eq!(lens.trace, before);
        let svg = graph_svg(&lens);
        assert!(!svg.contains("<tanh>"));
        assert!(svg.contains("<path"));
        let image = png(&heatmap(&json!({"shape":[2,2],"values":[1,-1,0,0.5]}), 0)).unwrap();
        assert!(image.starts_with(b"\x89PNG"))
    }
}
