//! Explicit development test on a fresh in-memory tab. Never run a supplied notebook.
use super::*;

// AppKit suspends its display link for fully covered windows. Timed smoke
// tests still need GPUI to lay out the next frame before dispatching input.
#[cfg(target_os = "macos")]
pub fn draw_while_occluded(w: &mut Window, cx: &mut App) {
    w.spawn(cx, async move |cx| {
        let mut logged = false;
        loop {
            cx.background_executor()
                .timer(Duration::from_millis(33))
                .await;
            let frame = cx.update(|w, cx| {
                if !w.is_visible() {
                    if !logged {
                        eprintln!("AXON smoke window occluded, drawing without presentation");
                        logged = true;
                    }
                    w.draw(cx).clear(cx);
                }
            });
            if frame.is_err() {
                break;
            }
        }
    })
    .detach();
}

/// Drive the same shortcuts as a user of the platform's text editor.
pub fn keystroke(key: &'static str) -> Keystroke {
    let mut stroke = Keystroke::parse(key).unwrap();
    if cfg!(target_os = "macos")
        && stroke.modifiers.control
        && !matches!(stroke.key.as_str(), "tab" | "space")
    {
        stroke.modifiers.control = false;
        stroke.modifiers.platform = true;
        match key {
            "ctrl-home" => stroke.key = "up".into(),
            "ctrl-end" => stroke.key = "down".into(),
            _ => {}
        }
    }
    stroke
}

pub fn start(view: Entity<Axon>, w: &mut Window, cx: &mut App) {
    w.set_window_title(&format!("AXON Smoke {}", std::process::id()));
    w.spawn(cx, async move |cx| {
        let tmp = tempfile::tempdir().unwrap();
        let path = tmp.path().join("classifier.ipynb");
        cx.background_executor()
            .timer(Duration::from_millis(900))
            .await;
        cx.update(|w, cx| {
            view.update(cx, |s, cx| {
                s.action("New", w, cx);
                s.current().path = Some(path.clone());
                s.focus.focus(w, cx)
            })
        })
        .unwrap();
        for key in ["ctrl-shift-p", "escape", "enter", "4", "2", "ctrl-enter"] {
            cx.background_executor()
                .timer(Duration::from_millis(200))
                .await;
            cx.update(|w, cx| {
                w.dispatch_keystroke(keystroke(key), cx);
                if key == "ctrl-shift-p" {
                    assert!(view.read(cx).dialog.is_some(), "Palette did not open")
                }
                if key == "escape" {
                    assert!(view.read(cx).dialog.is_none())
                }
            })
            .unwrap();
        }
        let mut kernel = None;
        for stage in 0..14 {
            let mut passed = false;
            for _ in 0..160 {
                cx.background_executor()
                    .timer(Duration::from_millis(200))
                    .await;
                passed = cx
                    .update(|_, cx| {
                        let t = view.read(cx).tab();
                        match stage {
                            0 => t.book.cells[0]
                                .outputs()
                                .first()
                                .is_some_and(|o| lines(&o["data"]["text/plain"]) == "42"),
                            1 => !t.lens.trace.is_empty() && t.state == "Idle",
                            2 => t.lens.object["shape"] == json!([30, 100]),
                            3 => {
                                t.book
                                    .cells
                                    .last()
                                    .unwrap()
                                    .outputs()
                                    .iter()
                                    .any(|o| o["data"]["image/png"].is_string())
                                    && t.state == "Idle"
                            }
                            4 => t.lens.object["name"]=="loss",
                            5 => t.lens.object["comparisons"].is_array(),
                            6 => !t.dirty && !t.saving && path.is_file(),
                            7 | 8 => t.inflight.is_none() && t.state=="Idle",
                            9..=11 => true,
                            12 => t.lens.study.audit["splits"].is_array(),
                            _ => t.editors.get(&t.book.cells[t.current].key).is_some_and(|e|e.read(cx).diagnostics().is_some_and(|d|!d.is_empty())),
                        }
                    })
                    .unwrap();
                if passed {
                    break;
                }
            }
            cx.update(|w, cx| {
                view.update(cx, |s, cx| {
                    let t = s.current();
                    assert!(
                        passed,
                        "stage {stage} failed, first source {:?}, {}, state {}",
                        t.book.cells[0].source(),
                        t.title(),
                        t.state
                    );
                    eprintln!("AXON SMOKE stage {stage} passed, kernel {}", t.pid);
                    match stage {
                        0 => {
                            t.book.cells.push(Cell::new("code",r#"import torch

# Project a batch into a hidden representation
W1 = torch.randn(30, 100, requires_grad=True)
inputs = torch.randn(12, 30)
hidden = (inputs @ W1).tanh()
scores = hidden @ torch.randn(100, 5)

# Backpropagate a classification loss
labels = torch.arange(12) % 5
loss = torch.nn.functional.cross_entropy(scores, labels)
loss.backward()

with torch.no_grad():
    W1.add_(W1.grad, alpha=-0.05)"#));
                            t.refresh();
                            t.jump(1);
                            s.action("Visualize", w, cx);
                        }
                        1 => {
                            assert_eq!(
                                t.lens
                                    .trace
                                    .iter()
                                    .filter(|e| e["phase"] == "update")
                                    .count(),
                                1
                            );
                            t.lens.step =
                                t.lens.trace.iter().position(|e| e["op"] == "mm").unwrap();
                            assert_eq!(t.lens.page,5);
                            assert!(t.lens.measures["loss"].is_number());
                            assert!(t.lens.trace[t.lens.step]["line"].is_number());
                            let original = t.lens.step;
                            let value = t.lens.trace[original].clone();
                            t.lens.step_to(original + 1);
                            assert_eq!(t.lens.step, original + 1);
                            t.lens.step_to(original);
                            assert_eq!(t.lens.trace[t.lens.step], value);
                            assert!(t.queue.is_empty());
                        }
                        2 => {
                            t.book.cells.push(Cell::new(
                                "code",
                                "import matplotlib.pyplot as plt\nplt.plot([0,1])\nplt.show()\ndef compare_manual(label, manual, t):\n    raise AssertionError(t.grad)\ndW1 = W1.grad.clone()\ndW1[11, 20] += 0.25",
                            ));
                            t.refresh();
                            t.jump(2);
                            s.action("Run", w, cx)
                        }
                        3 => {
                            t.book.cells.push(Cell::new("code",r#"compare_manual("W1", dW1, W1)"#));
                            t.refresh();
                            t.jump(3);
                            s.dirty(s.active,cx);
                            s.send(json!({"cmd":"inspect","name":"loss"}),cx)
                        }
                        4 => assert!(t.lens.object["graph"].is_array()),
                        5 => {
                            let c=&t.lens.object["comparisons"][0];
                            assert_eq!(c["mismatches"],1);
                            assert_eq!(c["index"],json!([11,20]));
                            assert!(t.lens.object["graph"].is_null());
                            assert!(t.book.cells[3].outputs().is_empty());
                            s.action("Save",w,cx)
                        }
                        6 => {
                            let (b, _) = read_book(&path).unwrap();
                            assert_eq!(b.cells.len(), 4);
                            assert_eq!(b.cells[0].source(), "42");
                            assert!(
                                b.cells[2]
                                    .outputs()
                                    .iter()
                                    .any(|o| o["data"]["image/png"].is_string())
                            );
                            let status = kernel::python_command(kernel::bridge_python())
                                .args([
                                    "-I",
                                    "-c",
                                    concat!(
                                        "import sys,nbformat as n; b=n.read(sys.argv[1],4); ",
                                        "n.validate(b); print('nbformat verified')"
                                    ),
                                ])
                                .arg(&path)
                                .status()
                                .unwrap();
                            assert!(status.success());
                            if let Some(python) = std::env::var_os("AXON_JUPYTER_TEST_PYTHON") {
                                let status = kernel::python_command(python)
                                    .args(["-I", "-c", include_str!("../scripts/reopen.py")])
                                    .arg(&path)
                                    .status()
                                    .unwrap();
                                assert!(
                                    status.success(),
                                    "Jupyter Server could not reopen notebook"
                                );
                            }
                            t.book.cells.push(Cell::new("code",r#"basis = torch.nn.Sequential(torch.nn.Linear(3, 8), torch.nn.Tanh(), torch.nn.Linear(8,2))
solver = torch.optim.SGD(basis.parameters(), lr=.025)
features = torch.randn(16,3)
truth = torch.arange(16) % 2
ids = torch.arange(16)
criterion = torch.nn.CrossEntropyLoss()

stem = torch.nn.Linear(3, 12)
left = torch.nn.Linear(12, 12)
right = torch.nn.Linear(12, 12)
head = torch.nn.Linear(12, 2)"#));
                            t.refresh();
                            t.jump(4);
                            s.action("Run",w,cx)
                        }
                        7 => {
                            t.book.cells.push(Cell::new("code", r#"for _ in range(4):
    solver.zero_grad()
    utility = -torch.nn.functional.cross_entropy(basis(features), truth)
    utility.backward()
    solver.step()"#));
                            t.refresh();
                            t.jump(t.book.cells.len()-1);
                            t.lens.wide = false;
                            s.training_submit("Register dataset","features truth ids",cx).unwrap();
                            s.action("Guard training cell",w,cx);
                            s.submit(None,w,cx);
                            assert!(s.dialog.is_some(), "Keep incomplete setup open");
                        }
                        8 => {
                            let study=&t.lens.study;
                            assert_eq!(study.registered,16);
                            assert_eq!(study.checks[&t.book.cells[t.current].key]["ok"],true);
                            let file=study.active.captures.last().unwrap().record.as_ref().unwrap();
                            assert!(home().join("run-history").join(file).is_file());
                            assert_eq!(t.lens.study.active.steps().len(),4);
                            assert_eq!(t.lens.study.active.targets()["utility"].len(),4);
                            assert_eq!(t.lens.findings[0]["kind"],"objective_direction");
                            assert!(t.lens.parameters.iter().all(|p|p["name"]!="W1"));
                            t.lens.page=3;
                            t.lens.study.section=1;
                            t.lens.study.focus="solver / basis.0.weight".into();
                        }
                        9 => s.action("Training intent",w,cx),
                        10 => {
                            s.action("Save experiment",w,cx);
                            s.submit(Some("smoke".into()),w,cx);
                            assert!(s.tab().lens.study.feedback.contains("Saved"));
                        }
                        11 => {
                            assert!(s.training_submit("Save experiment","smoke",cx).is_err());
                            s.action("Start new run",w,cx);
                            assert!(s.tab().lens.study.active.captures.is_empty());
                            s.training_submit("Load baseline","smoke",cx).unwrap();
                            let (name,run)=s.tab().lens.study.baseline.as_ref().unwrap();
                            assert_eq!(name,"smoke");
                            assert_eq!(run.steps().len(),4);
                            s.training_submit("Audit dataset","features truth features truth",cx).unwrap()
                        }
                        12 => {
                            assert_eq!(t.lens.study.audit["splits"][1]["overlap"],16);
                            t.book.cells.push(Cell::new("code","import torch\na = torch.randn(8, 3)\nb = a @ torch.randn(7, 2)"));
                            t.refresh();
                            t.jump(t.book.cells.len()-1);
                            s.action("Edit",w,cx)
                        }
                        _ => {
                            assert_eq!(t.shape_errors[&t.book.cells[t.current].key][0].range.start.line,2);
                            #[cfg(windows)]
                            {
                                use std::os::windows::io::{FromRawHandle, OwnedHandle};
                                use windows_sys::Win32::System::Threading::{OpenProcess, PROCESS_SYNCHRONIZE};
                                // Hold the exact kernel object across shutdown, even if Windows reuses its PID.
                                let handle = unsafe { OpenProcess(PROCESS_SYNCHRONIZE, 0, t.pid.try_into().unwrap()) };
                                assert!(!handle.is_null(), "OpenProcess: {}", std::io::Error::last_os_error());
                                // SAFETY: OpenProcess returned a new handle owned by this test.
                                kernel = Some(unsafe { OwnedHandle::from_raw_handle(handle) });
                            }
                            #[cfg(unix)]
                            {
                                let pid = rustix::process::Pid::from_raw(t.pid.try_into().unwrap()).unwrap();
                                rustix::process::test_kill_process(pid).unwrap();
                                #[cfg(target_os = "macos")]
                                assert!(crate::macos::resident_kib(t.pid).is_some_and(|n| n > 0));
                                kernel = Some(pid);
                            }
                            t.tx = None;
                        }
                    }
                    cx.notify()
                })
            })
            .unwrap();
            if stage == 7 {
                pick_preflight_variables(&view,cx).await;
                cx.background_executor().timer(Duration::from_millis(900)).await;
                cx.update(|w,cx| {
                    w.dispatch_keystroke(Keystroke::parse("enter").unwrap(),cx);
                    assert!(view.read(cx).dialog.is_none());
                }).unwrap();
                for _ in 0..100 {
                    cx.background_executor().timer(Duration::from_millis(100)).await;
                    if cx.update(|_,cx| {
                        let t = view.read(cx).tab();
                        t.lens.study.checks.get(&t.book.cells[t.current].key)
                            .is_some_and(|r| r["ok"] == true)
                    }).unwrap() { break }
                }
                cx.background_executor().timer(Duration::from_millis(900)).await;
                cx.update(|w,cx| view.update(cx, |s,cx| {
                    let t = s.tab();
                    let report = &t.lens.study.checks[&t.book.cells[t.current].key];
                    assert_eq!(report["identity_checked"], true, "{report}");
                    assert_eq!(ui::preflight::status(Some(report)).icon, "shield-check");
                    s.training_submit("Objective direction","max utility",cx).unwrap();
                    s.action("Visualize",w,cx);
                })).unwrap();
            }
            if stage==6 {
                for _ in 0..160 {
                    cx.background_executor().timer(Duration::from_millis(200)).await;
                    if cx.update(|_,cx|view.read(cx).tab().inflight.is_none()).unwrap(){break}
                }
                cx.update(|w,cx|view.update(cx, |s,cx|{
                    let t=s.current();
                    t.book.cells.push(Cell::new("code", r#"# Residual classifier with parallel projections
h = stem(features)
a = left(h).tanh()
b = right(h).sigmoid()
combined = a * b + h
scores = head(combined)
objective = scores.square().mean()
objective.backward()
torch.allclose(a, b)"#));
                    t.refresh();
                    t.jump(t.book.cells.len()-1);
                    // Start from Tensor with Tensor flow as the last network subview.
                    t.lens.page=0;
                    t.lens.network_page=1;
                    t.lens.wide=true;
                    s.action("Visualize",w,cx);
                    assert_eq!(s.tab().lens.page,5);
                })).unwrap();
                for _ in 0..160 {
                    cx.background_executor().timer(Duration::from_millis(200)).await;
                    if cx.update(|_,cx|view.read(cx).tab().inflight.is_none()).unwrap(){break}
                }
                cx.background_executor().timer(Duration::from_millis(500)).await;
                cx.update(|w,cx|{
                    let width=f32::from(w.viewport_size().width);
                    let panel=view.read(cx).lens_width(width);
                    let lens=&view.read(cx).tab().lens;
                    assert_eq!(lens.page,5);
                    assert_eq!(lens.network_tab(),5);
                    assert_eq!(lens.object["comparisons"][0]["left"],"a");
                    let (x,y)=lens.graph_point("right",panel);
                    crate::edit_smoke::click_at(point(px(width-8.-panel+x+14.),px(236.+y)),1,w,cx)
                }).unwrap();
                cx.background_executor().timer(Duration::from_millis(350)).await;
                cx.update(|_,cx|{
                    let t=view.read(cx).tab();
                    let selected=&t.lens.trace[t.lens.step];
                    assert_eq!(selected["op"],"right");
                    assert_eq!(selected["parameters"]["weight"]["gradient_snapshot"]["shape"],json!([12,12]));
                    eprintln!("AXON SMOKE stage branch passed");
                }).unwrap();
                cx.background_executor().timer(Duration::from_millis(900)).await;
                for (x,y) in [(109.,610.),(39.,217.),(17.,217.)]{
                    cx.update(|w,cx|{
                        let width=f32::from(w.viewport_size().width);
                        let panel=view.read(cx).lens_width(width);
                        let left=width-8.-panel;
                        let origin=if y>500.{left}else{left+panel/2.};
                        crate::edit_smoke::click_at(point(px(origin+x),px(y)),1,w,cx);
                    }).unwrap();
                    cx.background_executor().timer(Duration::from_millis(250)).await;
                    cx.update(|_,cx|{
                        let l=&view.read(cx).tab().lens;
                        assert_eq!(l.operand,4);
                        assert_eq!(l.graph_zoom>0.,x==39.);
                    }).unwrap()
                }
                cx.update(|w,cx|{
                    let width=f32::from(w.viewport_size().width);
                    let panel=view.read(cx).lens_width(width);
                    crate::edit_smoke::click_at(point(px(width-8.-panel/2.-18.),px(460.)),1,w,cx);
                    assert!(view.read(cx).tab().lens.playing,"Play button missed at width {width} with panel {panel}");
                }).unwrap();
                let mut reverse=false;
                let mut animating=false;
                let mut on_branch=false;
                for _ in 0..300 {
                    cx.background_executor().timer(Duration::from_millis(100)).await;
                    let (playing,grad,progress)=cx.update(|_,cx|{
                        let t=view.read(cx).tab();
                        assert!(t.inflight.is_none() && t.queue.is_empty());
                        if reverse && !on_branch && t.lens.trace[t.lens.step]["op"]=="mul"{
                            eprintln!("AXON SMOKE stage gradient passed");on_branch=true;
                        }
                        (t.lens.playing,t.lens.reverse_port().is_some(),t.lens.progress)
                    }).unwrap();
                    if !playing{break}
                    if progress>0. && progress<1. {
                        if grad && animating && !reverse {eprintln!("AXON SMOKE stage reverse passed");reverse=true;}
                        if !grad {animating=true}
                    }
                }
                cx.update(|_,cx|{
                    let l=&view.read(cx).tab().lens;
                    assert!(reverse && animating,"Forward {animating}, reverse {reverse}, playback {}, frame {}, step {}, progress {}",l.playing,l.frame,l.step,l.progress);
                }).unwrap();
                cx.update(|_,cx|view.update(cx,|s,_|s.current().lens.wide=false)).unwrap();
            }
            if stage == 1 {
                cx.background_executor().timer(Duration::from_millis(1500)).await;
                // Select a different stage, then switch between the two replay views.
                for (x,y,expected) in [(0.5,270.,5),(0.5,182.,2),(0.82,182.,1)] {
                    cx.update(|w,cx|{
                        let width=f32::from(w.viewport_size().width);
                        let panel=view.read(cx).lens_width(width);
                        let (x,y)=if expected==5{
                            let (x,y)=view.read(cx).tab().lens.graph_point("tanh",panel);
                            (x+14.,236.+y)
                        }else{(x*panel,y)};
                        let point=point(px(width-8.-panel+x),px(y));
                        crate::edit_smoke::click_at(point,1,w,cx);
                    }).unwrap();
                    cx.background_executor().timer(Duration::from_millis(600)).await;
                    cx.update(|_,cx|{
                        let t=view.read(cx).tab();
                        assert_eq!(t.lens.page,expected);
                        if expected==5 { assert_eq!(t.lens.trace[t.lens.step]["op"],"tanh"); }
                        assert!(t.inflight.is_none());
                        eprintln!("REPLAY VIEW {expected}");
                    }).unwrap();
                    cx.background_executor().timer(Duration::from_millis(650)).await;
                }
                cx.update(|_, cx| {
                    view.update(cx, |s, cx| {
                        s.send(json!({"cmd":"inspect","name":"W1","grad":true}), cx)
                    })
                })
                .unwrap()
            }
            if stage==4{
                cx.background_executor().timer(Duration::from_millis(650)).await;
                cx.update(|w,cx|{
                    let bounds=view.read(cx).tab().list.bounds_for_item(3).unwrap();
                    crate::edit_smoke::click_at(point(bounds.left()+px(103.),bounds.top()+px(69.)),1,w,cx);
                }).unwrap()
            }
            if matches!(stage, 2 | 3 | 5 | 8 | 9 | 10 | 12) {
                cx.background_executor().timer(Duration::from_secs(2)).await
            }
        }
        cx.background_executor().timer(Duration::from_secs(2)).await;
        #[cfg(windows)]
        {
            use std::os::windows::io::AsRawHandle;
            use windows_sys::Win32::{Foundation::WAIT_OBJECT_0, System::Threading::WaitForSingleObject};
            let kernel = kernel.unwrap();
            // SAFETY: kernel holds the process handle for the entire nonblocking check.
            assert_eq!(unsafe { WaitForSingleObject(kernel.as_raw_handle(), 0) }, WAIT_OBJECT_0, "kernel still alive");
        }
        #[cfg(unix)]
        assert_eq!(
            rustix::process::test_kill_process(kernel.unwrap()),
            Err(rustix::io::Errno::SRCH),
            "kernel still alive"
        );
        let _ = cx.update(|_, cx| {
            eprintln!("AXON UI PASS");
            cx.quit()
        });
    })
    .detach()
}

async fn pick_preflight_variables(view: &Entity<Axon>, cx: &mut AsyncWindowContext) {
    use crate::{edit_smoke::click_at, ui::preflight::candidates};
    let names = ["basis", "criterion", "features", "truth", "ids"];
    for _ in 0..100 {
        cx.background_executor()
            .timer(Duration::from_millis(100))
            .await;
        if cx
            .update(|_, cx| {
                let vars = &view.read(cx).tab().lens.vars;
                names
                    .iter()
                    .enumerate()
                    .all(|(i, name)| candidates(vars, i, "").iter().any(|v| v["name"] == *name))
            })
            .unwrap()
        {
            break;
        }
    }
    for (slot, name) in names.iter().enumerate() {
        cx.background_executor()
            .timer(Duration::from_millis(150))
            .await;
        let index = cx
            .update(|w, cx| {
                // A delayed macOS display callback can leave the previous
                // slot's menu in the shared scroll handle. Lay out the current
                // frame before reading either set of hit targets.
                #[cfg(target_os = "macos")]
                w.draw(cx).clear(cx);
                let s = view.read(cx);
                let picker = s.dialog.as_ref().unwrap().preflight.as_ref().unwrap();
                let center = picker.rows.bounds_for_item(slot).unwrap().center();
                let index = candidates(&s.tab().lens.vars, slot, "")
                    .iter()
                    .position(|v| v["name"] == *name)
                    .expect("Missing kernel variable");
                click_at(center, 1, w, cx);
                index
            })
            .unwrap();
        cx.background_executor()
            .timer(Duration::from_millis(160))
            .await;
        if slot == 2 {
            eprintln!("AXON SMOKE Pre-flight inputs");
            cx.background_executor()
                .timer(Duration::from_millis(750))
                .await;
        }
        if slot == 3 {
            cx.update(|w, cx| {
                for key in ["t", "r", "u"] {
                    w.dispatch_keystroke(Keystroke::parse(key).unwrap(), cx);
                }
            })
            .unwrap();
            cx.background_executor()
                .timer(Duration::from_millis(200))
                .await;
        }
        cx.update(|w, cx| {
            #[cfg(target_os = "macos")]
            w.draw(cx).clear(cx);
            if slot == 3 {
                let d = view.read(cx).dialog.as_ref().unwrap();
                assert_eq!(d.field.read(cx).value().as_ref(), "tru");
                assert!(d.scroll.bounds_for_item(1).is_none());
                w.dispatch_keystroke(Keystroke::parse("enter").unwrap(), cx);
            } else if index < 4 {
                let menu = &view.read(cx).dialog.as_ref().unwrap().scroll;
                let center = menu
                    .bounds_for_item(index)
                    .expect("Missing menu option")
                    .center();
                click_at(center, 1, w, cx);
            } else {
                for _ in 0..index {
                    w.dispatch_keystroke(Keystroke::parse("down").unwrap(), cx);
                }
                w.dispatch_keystroke(Keystroke::parse("enter").unwrap(), cx);
            }
        })
        .unwrap();
    }
    cx.update(|_, cx| {
        let picker = view
            .read(cx)
            .dialog
            .as_ref()
            .unwrap()
            .preflight
            .as_ref()
            .unwrap();
        assert_eq!(picker.value(""), Some(names.join(" ")));
        eprintln!("AXON SMOKE Pre-flight selected");
    })
    .unwrap();
}
