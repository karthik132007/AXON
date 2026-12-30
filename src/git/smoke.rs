use super::*;

async fn wait(view: &Entity<Axon>, cx: &mut AsyncWindowContext) {
    for _ in 0..150 {
        cx.background_executor()
            .timer(Duration::from_millis(70))
            .await;
        if cx
            .update(|_, cx| {
                let g = &view.read(cx).git;
                !g.busy && !g.loading && g.repo.is_some()
            })
            .unwrap()
        {
            return;
        }
    }
    panic!("Git panel timed out")
}

pub fn start(view: Entity<Axon>, w: &mut Window, cx: &mut App) {
    w.spawn(cx, async move |cx| exercise(view, cx).await)
        .detach();
}

async fn exercise(view: Entity<Axon>, cx: &mut AsyncWindowContext) {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("signal-lab");
    fs::create_dir_all(dir.join("src")).unwrap();
    let git = |args: &[&str]| {
        let status = std::process::Command::new("git")
            .current_dir(&dir)
            .args(args)
            .status()
            .unwrap();
        assert!(status.success(), "{args:?}");
    };
    git(&["init", "-q", "-b", "main"]);
    git(&["config", "user.name", "Alex"]);
    git(&["config", "user.email", "alex@example.invalid"]);
    let path = dir.join("src/model.py");
    fs::write(&path,"import torch\nfrom torch import nn\n\n\ndef build_model(inputs, classes):\n    return nn.Linear(inputs, classes)\n").unwrap();
    git(&["add", "."]);
    git(&["commit", "-qm", "Add a linear classifier"]);
    let remote = tmp.path().join("origin.git");
    git(&["init", "--bare", "-q", remote.to_str().unwrap()]);
    git(&["remote", "add", "origin", remote.to_str().unwrap()]);
    git(&["push", "-qu", "origin", "main"]);
    git(&["switch", "-qc", "experiment"]);
    fs::write(
        dir.join("metrics.py"),
        "def accuracy(y, pred):\n    return (y == pred).mean()\n",
    )
    .unwrap();
    git(&["add", "."]);
    git(&["commit", "-qm", "Track validation accuracy"]);
    git(&["switch", "-q", "main"]);
    fs::write(dir.join("README.md"), "# Signal lab\n").unwrap();
    git(&["add", "."]);
    git(&["commit", "-qm", "Document training workflow"]);
    fs::write(&path,"import torch\nfrom torch import nn\n\n\ndef build_model(inputs, classes):\n    return nn.Sequential(\n        nn.Linear(inputs, 128),\n        nn.ReLU(),\n        nn.Linear(128, classes),\n    )\n").unwrap();
    fs::write(
        dir.join("README.md"),
        "# Signal lab\n\nRun the notebook to train the classifier.\n",
    )
    .unwrap();
    git(&["add", "README.md"]);
    fs::write(dir.join("train.py"), "from src.model import build_model\n").unwrap();
    cx.background_executor()
        .timer(Duration::from_millis(450))
        .await;
    cx.update(|w, cx| {
        view.update(cx, |s, cx| s.set_folder(dir.clone(), false, cx));
        w.dispatch_keystroke(Keystroke::parse("ctrl-shift-g").unwrap(), cx);
    })
    .unwrap();
    wait(&view, cx).await;
    cx.update(|w, cx| {
        view.update(cx, |s, cx| {
            assert_eq!(s.side, 4);
            let r = s.git.repo.as_ref().unwrap();
            #[cfg(windows)]
            let expected = dunce::canonicalize(&dir).unwrap();
            #[cfg(not(windows))]
            let expected = dir.canonicalize().unwrap();
            assert_eq!(r.root, expected);
            assert_eq!(
                (r.branches.len(), r.commits.len(), r.staged(), r.unstaged()),
                (3, 3, 1, 2)
            );
            assert_eq!(r.ahead, 1);
            let c = r
                .changes
                .iter()
                .find(|c| c.path.ends_with("model.py"))
                .unwrap()
                .clone();
            s.review(Review::File(c, false), false, w, cx);
        })
    })
    .unwrap();
    cx.background_executor()
        .timer(Duration::from_millis(600))
        .await;
    eprintln!("GIT DIFF");
    cx.background_executor()
        .timer(Duration::from_millis(1700))
        .await;
    cx.update(|w, cx| {
        view.update(cx, |s, cx| {
            let p = s.git.preview.as_ref().unwrap();
            assert!(p.lines.iter().any(|l| l.text.contains("ReLU")));
            let id = s.git.repo.as_ref().unwrap().commits[0].id.clone();
            s.review(Review::Commit(id), false, w, cx);
        })
    })
    .unwrap();
    cx.background_executor()
        .timer(Duration::from_millis(600))
        .await;
    eprintln!("GIT COMMIT");
    cx.background_executor()
        .timer(Duration::from_millis(1100))
        .await;
    cx.update(|w, cx| {
        w.dispatch_keystroke(Keystroke::parse("escape").unwrap(), cx);
        view.update(cx, |s, cx| {
            assert!(!s.git.reviewing());
            s.git_action("Git stage all", w, cx);
        })
    })
    .unwrap();
    wait(&view, cx).await;
    cx.update(|w, cx| {
        let s = view.read(cx);
        assert_eq!(s.git.repo.as_ref().unwrap().staged(), 3);
        let input = s.git.message.clone().unwrap();
        input.update(cx, |f, cx| f.focus(w, cx));
    })
    .unwrap();
    cx.background_executor()
        .timer(Duration::from_millis(180))
        .await;
    cx.update(|w, cx| {
        for k in ["a", "d", "d", "ctrl-enter"] {
            w.dispatch_keystroke(Keystroke::parse(k).unwrap(), cx);
        }
    })
    .unwrap();
    wait(&view, cx).await;
    cx.update(|w, cx| {
        view.update(cx, |s, cx| {
            let r = s.git.repo.as_ref().unwrap();
            assert_eq!(r.commits[0].subject, "add", "{}", s.git.notice);
            assert_eq!(s.tab().book.cells.len(), 1);
            assert!(s.tab().tx.is_none());
            s.git_action("Git create branch", w, cx);
            s.submit(Some("new-model".into()), w, cx);
        })
    })
    .unwrap();
    wait(&view, cx).await;
    cx.update(|_, cx| {
        let s = view.read(cx);
        assert_eq!(
            s.git.repo.as_ref().unwrap().branch,
            "new-model",
            "{}",
            s.git.notice
        );
    })
    .unwrap();
    cx.update(|w, cx| {
        view.update(cx, |s, cx| {
            let (book, data) = read_book(&path).unwrap();
            s.add(book, Some(path.canonicalize().unwrap()), Some(data));
            s.current().dirty = true;
            let branch = s
                .git
                .repo
                .as_ref()
                .unwrap()
                .branches
                .iter()
                .find(|b| b.name == "experiment")
                .unwrap()
                .clone();
            s.change_git(Action::Switch(branch.clone()), w, cx);
            assert!(!s.git.busy);
            assert!(s.git.notice.contains("Save changes"));
            s.current().dirty = false;
            s.change_git(Action::Switch(branch), w, cx);
        })
    })
    .unwrap();
    wait(&view, cx).await;
    cx.update(|_, cx| {
        let s = view.read(cx);
        assert_eq!(
            s.git.repo.as_ref().unwrap().branch,
            "experiment",
            "{}",
            s.git.notice
        );
        assert!(!s.tab().book.cells[0].source().contains("ReLU"));
        assert!(s.tab().tx.is_none());
        eprintln!("AXON GIT PASS");
        cx.quit();
    })
    .unwrap();
}
