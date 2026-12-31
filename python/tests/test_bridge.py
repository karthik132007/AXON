import json
import runpy
import shutil
import subprocess
import sys
import threading
from contextlib import contextmanager
from pathlib import Path
from unittest.mock import Mock, call

import psutil
import pytest


@pytest.fixture
def starting_bridge(monkeypatch):
    module = runpy.run_path(str(Path(__file__).parents[1] / "bridge.py"))
    bridge = module["Bridge"]()
    manager = Mock()
    manager.is_alive.return_value = True
    client = manager.client.return_value
    namespace = bridge.start.__globals__
    monkeypatch.setitem(namespace, "KernelManager", Mock(return_value=manager))
    monkeypatch.setitem(namespace, "emit", Mock())
    # Simulate a cold start without sleeping or changing the process-wide clock.
    clock = Mock()
    clock.monotonic.return_value = 0
    monkeypatch.setitem(namespace, "time", clock)

    def slow_kernel(timeout):
        clock.monotonic.return_value += timeout
        if clock.monotonic.return_value < 30:
            raise RuntimeError(f"Kernel didn't respond in {timeout} seconds")

    client.wait_for_ready.side_effect = slow_kernel
    yield bridge, manager, client, clock.monotonic, namespace["emit"]
    bridge.close()


def test_slow_start_keeps_the_same_kernel(starting_bridge):
    bridge, manager, client, clock, emit = starting_bridge
    bridge.start(sys.executable)
    bridge.start(sys.executable)
    assert clock() >= 30
    manager.start_kernel.assert_called_once()
    client.start_channels.assert_called_once()
    client.execute.assert_not_called()
    assert emit.call_args_list == [
        call("starting"),
        call("ready", pid=manager.provisioner.pid),
    ]


def test_startup_deadline(starting_bridge):
    bridge, manager, client, clock, emit = starting_bridge
    client.wait_for_ready.side_effect = RuntimeError(
        "Kernel didn't respond in 2 seconds"
    )
    clock.side_effect = [0, 59.5, 60]
    bridge.read = lambda: None
    bridge.work.put({"cmd": "run", "key": "x", "python": sys.executable})
    emit.side_effect = lambda event, **kw: (
        bridge.dead.set() if event == "crash" else None
    )
    bridge.run()
    client.wait_for_ready.assert_called_once_with(timeout=0.5)
    client.execute.assert_not_called()
    client.stop_channels.assert_called_once()
    manager.shutdown_kernel.assert_called_once_with(now=True)
    assert bridge.km is None and bridge.client is None
    assert "No cell ran" in emit.call_args.kwargs["message"]


@pytest.mark.parametrize("alive", [False, True])
def test_startup_failure_is_not_retried(starting_bridge, alive):
    bridge, manager, client, _, _ = starting_bridge
    manager.is_alive.return_value = alive
    message = "Channel failed" if alive else "Kernel didn't respond in 2 seconds"
    client.wait_for_ready.side_effect = RuntimeError(message)
    with pytest.raises(RuntimeError, match=message):
        bridge.start(sys.executable)
    client.wait_for_ready.assert_called_once()


@pytest.mark.parametrize("cmd", ["restart", "interrupt"])
def test_cancel_during_startup(starting_bridge, cmd):
    bridge, _, client, _, emit = starting_bridge
    client.wait_for_ready.side_effect = lambda timeout: bridge.signals.put({"cmd": cmd})
    with pytest.raises(InterruptedError):
        bridge.start(sys.executable)
    client.execute.assert_not_called()
    emit.assert_called_once_with("starting")


def test_git_revision_isolates_bridge_stdio(monkeypatch):
    bridge = runpy.run_path(str(Path(__file__).parents[1] / "bridge.py"))
    monkeypatch.setattr(shutil, "which", lambda name: "git")

    def run(args, *, stdin, stdout, stderr, timeout, check, creationflags):
        assert stdin == stderr == subprocess.DEVNULL
        assert timeout == 2 and check
        # A pipe can remain open in a Git descendant after a Windows timeout.
        stdout.write(b"ab" * 20 + b"\r\n")

    monkeypatch.setattr(subprocess, "run", run)
    assert bridge["git_revision"]() == "ab" * 20

    def timeout(args, **kwargs):
        raise subprocess.TimeoutExpired(args, kwargs["timeout"])

    monkeypatch.setattr(subprocess, "run", timeout)
    assert bridge["git_revision"]() is None


@contextmanager
def bridge_timeout(process):
    # Windows select() cannot wait on pipes. Leave the reader on this thread
    # so tests can also close stdout partway through a tracked cell.
    # Allow the 60-second kernel readiness deadline to report its own error.
    timer = threading.Timer(75, process.kill)
    timer.start()
    try:
        yield
    finally:
        timer.cancel()
        timer.join()


@pytest.fixture
def kernel(tmp_path):
    p = subprocess.Popen(
        [
            sys.executable,
            "-X",
            "utf8",
            "-u",
            "-I",
            str(Path(__file__).parents[1] / "bridge.py"),
        ],
        cwd=tmp_path,
        stdin=subprocess.PIPE,
        stdout=subprocess.PIPE,
        bufsize=0,
    )

    def send(cmd="run", code="", **kw):
        p.stdin.write(
            (
                json.dumps(
                    dict(
                        cmd=cmd,
                        code=code,
                        key="x",
                        v=1,
                        python=sys.executable,
                        **kw,
                    ),
                    ensure_ascii=False,
                )
                + "\n"
            ).encode()
        )
        p.stdin.flush()

    def until(event="done"):
        out = []
        while True:
            with bridge_timeout(p):
                line = p.stdout.readline()
            assert line, out
            item = json.loads(line)
            out.append(item)
            if item["event"] == event:
                return out
            assert item["event"] not in ("warning", "crash"), out

    try:
        yield send, until
    finally:
        p.stdin.close()
        p.wait(12)
        assert p.returncode == 0


def test_real(kernel):
    send, until = kernel
    send(code="x=41")
    assert until()[-1]["count"] == 1
    send(code="print(x+1)")
    assert until()[1]["output"]["text"].strip() == "42"
    send(code="import matplotlib.pyplot as plt; plt.plot([x,0]); plt.show()")
    assert any("image/png" in a.get("output", {}).get("data", {}) for a in until())
    send(code="print(input('Number?'))")
    until("prompt")
    send("input", text="seven")
    assert "seven" in str(until())
    send(code="import time; time.sleep(90)")
    until("busy")
    import time

    time.sleep(0.25)
    send("interrupt")
    assert "KeyboardInterrupt" in str(until())
    send("restart")
    until("reset")
    send(code="x")
    events = until()
    pid = next(e["pid"] for e in events if e["event"] == "ready")
    assert "NameError" in str(events)
    send(code="import os;os._exit(2)")
    until("crash")
    assert not psutil.pid_exists(pid)
    send(code="2+2")
    assert until()[-1]["status"] == "ok"


def test_unicode_stdio(kernel):
    send, until = kernel
    send(code="π = 'café 漢字'; print(π)")
    texts = [e["output"]["text"] for e in until() if e.get("event") == "output"]
    assert any("café 漢字" in text for text in texts)


def test_selected_environment_reaches_kernel(kernel):
    send, until = kernel
    send(
        code=f"""import os, sys
assert os.path.samefile(sys.prefix, {sys.prefix!r}), sys.prefix
assert os.path.samefile(sys.executable, {sys.executable!r}), sys.executable
assert os.path.samefile(os.environ["VIRTUAL_ENV"], sys.prefix)
assert os.path.samefile(os.environ["PATH"].split(os.pathsep)[0], os.path.dirname(sys.executable))
"""
    )
    events = until()
    assert events[-1]["status"] == "ok", events


def test_lens(kernel):
    send, until = kernel
    src = json.loads(
        (Path(__file__).parents[2] / "examples/makemore.ipynb").read_text()
    )["cells"][1]["source"]
    send(code="".join(src), mode="visualize")
    data = next(e["data"] for e in until() if e["event"] == "lens")
    assert len([e for e in data["trace"] if e["phase"] == "update"]) == 5
    send("inspect", name="W1", grad=True)
    assert until("lens")[-1]["data"]["object"]["shape"] == [30, 100]


def test_no_auto_trace_and_output_messages(kernel):
    send, until = kernel
    send(code="import sys;print('_axon' in globals(), 'torch' in sys.modules)")
    assert "False False" in str(until())
    send(
        code="from IPython.display import display, clear_output\na=display(1,display_id=True)\na.update(2)\nclear_output(wait=True)\nprint(3)"
    )
    events = until()
    assert [e["output"]["output_type"] for e in events if e["event"] == "output"] == [
        "display_data",
        "update_display_data",
        "clear_output",
        "stream",
    ]


def test_plot_metadata_and_style(kernel):
    send, until = kernel
    send(
        code="""import matplotlib.pyplot as plt, seaborn as sns
fig, (left, right) = plt.subplots(1, 2)
sns.lineplot(x=[1,2,3], y=[3,2,1], ax=left)
left.set_xlabel("train step")
right.semilogy([1,2,3],[10,20,30])
print(left.lines[0].get_color())
plt.show()"""
    )
    events = until()
    assert events[-1]["status"] == "ok", str(events)[:1500]
    assert "#ff812f" in str(events)[:500]
    plot = next(
        a["output"]
        for a in events
        if "image/png" in a.get("output", {}).get("data", {})
    )
    meta = plot["metadata"]["image/png"]
    assert meta["width"] > 500 and meta["height"] > 100
    axes = meta["axon_axes"]
    assert len(axes) == 2
    assert axes[0]["labels"][0] == "train step"
    assert axes[1]["log"] == [False, True]
    assert axes[0]["bounds"][2] < axes[1]["bounds"][0]
    send(code="plt.rcParams['lines.linewidth']=3.8")
    until()
    send(code="print(plt.rcParams['lines.linewidth'])")
    assert "3.8" in str(until())
    send(code="print(plt.rcParams['lines.linewidth'])", plot_style=False)
    assert "3.8" not in str(
        [e["output"] for e in until() if e.get("event") == "output"]
    )


def test_gradient_comparison_replaces_loss(kernel):
    send, until = kernel
    send(
        code="""import torch
log_probs = torch.tensor([1., 2., 3.], requires_grad=True)
loss = log_probs.square().sum()
loss.backward()
dlogprobs = 2 * log_probs.detach()
calls = 0
def verify(label, manual, ref):
    global calls
    calls += 1
    return torch.allclose(ref.grad, manual)
"""
    )
    until()
    send("inspect", name="loss")
    assert until("lens")[-1]["data"]["object"]["graph"]
    call = "verify('log_probs', dlogprobs, log_probs)"
    send("inspect", name="verify", context=call)
    assert until("lens")[-1]["data"]["object"]["comparisons"][0]["exact"]
    send(code="assert calls == 0\ndlogprobs[1] += .25\n" + call, mode="visualize")
    events = until()
    data = next(e["data"] for e in events if e["event"] == "lens")
    assert "loss" not in data["metrics"]
    assert data["comparisons"][0]["index"] == [1]
    assert any(e.get("line") == 2 for e in data["trace"]), str(data["trace"])[:200]
    send(code=call, lens_open=True, watch={"name": "loss"})
    until()
    assert until("lens")[-1]["data"]["object"]["comparisons"][0]["mismatches"] == 1
    send("inspect", name="unknown()")
    assert "error" in until("lens")[-1]["data"]["object"]
    send(code="assert calls == 2\nvalidation_score = 0.85", mode="metrics")
    assert next(e["data"] for e in until() if e["event"] == "lens")["metrics"] == {
        "validation_score": 0.85
    }
    send(code="torch.ones(2,3) @ torch.ones(4,2)", mode="visualize")
    events = until()
    assert events[-1]["status"] == "error"
    data = next(e["data"] for e in events if e["event"] == "lens")
    assert data["failure"] and data["trace"][-1]["error"]
    send(code="assert calls == 2")
    assert until()[-1]["status"] == "ok"


def test_real_training_and_syntax_error(kernel):
    send, until = kernel
    send(
        code="""import torch
from torch import nn
torch.manual_seed(22)
encoder = nn.Sequential(nn.Conv2d(3, 4, 3), nn.ReLU(),nn.AdaptiveAvgPool2d(1),nn.Flatten())
head = nn.Linear(4, 2)
batch = torch.randn(8, 3, 12, 12)
opt = torch.optim.AdamW(head.parameters(),lr=0.001)
"""
    )
    assert until()[-1]["status"] == "ok"
    send(
        code="""scores=head(encoder(batch))
objective=nn.functional.cross_entropy(scores, torch.arange(8)%2)
objective.backward()
opt.step()
""",
        mode="visualize",
    )
    events = until()
    data = next(e["data"] for e in events if e["event"] == "lens")
    assert events[-1]["status"] == "ok"
    assert data["metrics"]["objective"] > 0
    gap = next(f for f in data["findings"] if f["kind"] == "optimizer_gap")
    assert "encoder.0.weight" in gap["message"]
    assert data["trace"][gap["step"]]["line"] == 1
    send(code="x = )", lens_open=True)
    failure = until()
    assert failure[-1]["status"] == "error"
    assert (
        next(e["data"] for e in failure if e["event"] == "lens")["object"]["name"]
        == "SyntaxError"
    )
    send(code="assert scores.shape == (8,2)")
    assert until()[-1]["status"] == "ok"


def test_training_kernel(kernel):
    send, until = kernel
    send(
        code="""import torch
pipe = torch.nn.Linear(2, 4)
up = torch.optim.Adam(pipe.parameters(), lr=.04)
batch = torch.arange(12.).reshape(6,2)
ids = torch.arange(6) % 4
"""
    )
    assert until()[-1]["status"] == "ok"
    send(
        code="""for tick in range(3):
    up.zero_grad()
    scores = pipe(batch)
    prediction = scores.softmax(0)
    payoff = -torch.nn.functional.cross_entropy(scores, ids)
    payoff.backward()
    up.step()
    up.zero_grad()""",
        mode="visualize",
        intent={
            "objective": "max payoff",
            "prediction": "prediction -1 * 4",
            "ownership": "up pipe",
        },
    )
    reply = next(e["data"] for e in until() if e["event"] == "lens")
    assert not reply["notice"]
    assert len(reply["steps"]) == 3
    for step in reply["steps"]:
        assert step["groups"][0]["params"]["pipe.weight"]["norm"] > 0
        assert step["targets"][0]["name"] == "payoff"
    assert {i["kind"] for i in reply["findings"]} == {
        "objective_direction",
        "class_axis",
        "normalization_mismatch",
    }
    send("audit", names=["batch", "ids", "batch", "ids"])
    audit = until("lens")[-1]["data"]["audit"]
    assert audit["splits"][1]["overlap"] == 6
    send("audit", names=["batch.zero_()"])
    assert "error" in until("lens")[-1]["data"]["audit"]
    send(code="print(batch.sum().item())")
    assert "66.0" in str(until())


def test_ml_without_torch(kernel):
    send, until = kernel
    send(
        code="""import sys, numpy as np
from sklearn.pipeline import make_pipeline
from sklearn.preprocessing import StandardScaler
from sklearn.linear_model import LogisticRegression
X = np.arange(60).reshape(-1,3)
y = np.arange(20) % 2
model = make_pipeline(StandardScaler(), LogisticRegression()).fit(X,y)
pred = model.predict(X)
""",
        refresh=True,
    )
    assert until()[-1]["status"] == "ok"
    variables = until("lens")[-1]["data"]["variables"]
    assert any(v["name"] == "model" and v["ml_kind"] == "model" for v in variables)
    send("inspect", name="model")
    assert until("lens")[-1]["data"]["object"]["steps"][1]["inputs"] == 3
    send("ml", name="model", path=[1])
    assert until("lens")[-1]["data"]["ml"]["status"] == "Fitted"
    send("ml", name="X")
    assert until("lens")[-1]["data"]["ml"]["preview"][0] == [0, 1, 2]
    send("ml", task="classification", names=["y", "pred", "X"], cell=[0, 1])
    assert until("lens")[-1]["data"]["ml"]["examples"]
    send("ml", name="model.fit(X,y)")
    assert "error" in until("lens")[-1]["data"]["ml"]
    send(code="assert 'torch' not in sys.modules and len(In)==3")
    assert until()[-1]["status"] == "ok"


def test_visualize_network_with_comparison_and_partial_failure(kernel):
    send, until = kernel
    send(
        code="""import torch
projection = torch.nn.Linear(7, 4)
samples = torch.randn(2, 7)"""
    )
    until()
    send(
        code="""embedding = projection(samples)
left = torch.sin(embedding)
right = torch.sigmoid(embedding)
(left * right).mean().backward()
torch.allclose(left, right)""",
        mode="visualize",
        limit=384,
        budget=256,
    )
    data = next(e["data"] for e in until() if e["event"] == "lens")
    assert data["mode"] == "visualize"
    assert data["comparisons"][0]["left"] == "left"
    layer = next(e for e in data["trace"] if e["phase"] == "layer")
    assert layer["output"]["gradient_snapshot"]["shape"] == [2, 4]
    send(
        code="scores = projection(samples)\nraise ValueError('after forward')",
        mode="visualize",
    )
    data = next(e["data"] for e in until() if e["event"] == "lens")
    assert data["mode"] == "visualize" and "after forward" in data["failure"]
    assert any(e["phase"] == "layer" for e in data["trace"])
    send(code="def later(x): return projection(x)", mode="visualize")
    data = next(e["data"] for e in until() if e["event"] == "lens")
    assert data["mode"] == "visualize" and data["trace"] == []


@pytest.mark.parametrize(
    "device", ["cpu", "mps"] if sys.platform == "darwin" else ["cpu"]
)
def test_preflight_and_lens_match_plain_dropout_gradients(kernel, device):
    if device == "mps":
        import torch

        if not torch.backends.mps.is_available():
            pytest.skip("No MPS device on this Mac")
    send, until = kernel
    send(
        code=f"""import copy, torch
device = {device!r}
rng = torch.mps if device == 'mps' else torch
model = torch.nn.Sequential(torch.nn.Dropout(.5), torch.nn.Linear(3, 2)).to(device)
criterion = torch.nn.MSELoss()
X = torch.randn(16, 3, device=device)
y = torch.randn(16, 2, device=device)
reference = copy.deepcopy(model)
state = rng.get_rng_state()
criterion(reference(X), y).backward()
rng.set_rng_state(state)"""
    )
    assert until()[-1]["status"] == "ok"
    send("preflight", names=["model", "criterion", "X", "y"])
    check = until("lens")[-1]["data"]["preflight"]
    assert check["ok"] and check["gradients"] == 2, check
    send(
        code="""assert all(p.grad is None for p in model.parameters())
assert torch.equal(state, rng.get_rng_state()), 'Pre-flight advanced the RNG'
loss = criterion(model(X), y)
loss.backward()""",
        mode="visualize",
    )
    events = until()
    assert events[-1]["status"] == "ok", [e.get("output") for e in events]
    data = next(e["data"] for e in events if e["event"] == "lens")
    assert not data["notice"] and any(e["phase"] == "backward" for e in data["trace"])
    send(
        code="""for p, ref in zip(model.parameters(), reference.parameters()):
    assert p.grad.device.type == device
    torch.testing.assert_close(p.grad, ref.grad)"""
    )
    assert until()[-1]["status"] == "ok"


def test_guard_and_history(kernel, tmp_path):
    send, until = kernel
    path = tmp_path / "runs"

    def run(code, **kw):
        send(code=code, history=str(path), **kw)
        events = until()
        assert events[-1]["status"] == "ok", events
        summary = next(e["record"] for e in events if e["event"] == "history")
        assert not summary.get("error"), summary
        record = json.loads((path / summary["file"]).read_text())
        assert not record["errors"], record["errors"]
        assert record["source"] == code
        return summary["file"], record

    first, setup = run("""import torch
seed = 42
torch.manual_seed(seed)
model = torch.nn.Linear(2,2)
criterion = torch.nn.CrossEntropyLoss()
X = torch.randn(12,2)
y = torch.arange(12)%2
ids=torch.arange(12)
config = {'lr':.03, 'secret':'hidden'}
count=0""")
    assert setup["environment"]["packages"]["torch"]
    assert setup["after"]["seeds"] == {"seed": 42}
    assert setup["after"]["config"]["config"] == {"lr": 0.03}
    assert setup["after"]["torch"]["seed"] == 42
    send("register", names=["X", "y", "ids"])
    assert until("lens")[-1]["data"]["audit"]["registered"] == 12
    guard = ["model", "criterion", "X", "y", "ids"]
    second, record = run(
        "count+=1\nloss=criterion(model(X),y)\nloss.backward()",
        guard=guard,
        mode="visualize",
    )
    assert record["metrics"]["loss"] > 0
    assert record["preflight"]["identity_checked"]
    assert record["previous"] == first
    assert record["before"]["state"]["datasets"] == setup["after"]["datasets"]
    _, changed = run("y=y.roll(1)")
    assert changed["after"]["datasets"]["y"] != setup["after"]["datasets"]["y"]
    send("audit", names=guard[2:])
    assert "target_permutation" in str(until("lens"))
    send(code="count+=1", guard=guard)
    blocked = until("warning")
    assert "changed label" in str(blocked)
    assert not any(item["event"] == "busy" for item in blocked)
    send(code="assert count==1")
    assert until()[-1]["status"] == "ok"
    send(code="raise RuntimeError('oops')", history=str(path))
    records = until()
    failed = next(e["record"] for e in records if e["event"] == "history")
    assert failed["status"] == "error"
    saved = path / failed["file"]
    assert json.loads(saved.read_bytes())["status"] == "error"
    assert all(p.suffix == ".json" for p in path.iterdir())
    if sys.platform != "win32":  # Windows stat does not report POSIX permissions.
        assert saved.stat().st_mode & 0o777 == 0o600


def test_history_failure_does_not_stop_kernel(kernel, tmp_path):
    send, until = kernel
    path = tmp_path / "unwritable"
    path.write_text("existing data")
    send(code="x = 3", history=str(path))
    events = until()
    assert any(e.get("record", {}).get("error") for e in events)
    assert path.read_text() == "existing data"
    send(code="assert x==3")
    events = until()
    assert events[-1]["status"] == "ok"
    assert all(e["event"] != "history" for e in events)


def test_live_training(kernel, tmp_path):
    send, until = kernel
    send(
        mode="live",
        live_dir=str(tmp_path),
        code="""from axon_live import log
import time
log(1., 1.2, epoch=1, total_steps=3)
time.sleep(.45)
log(float('nan'), wait_ms=3)
log(0.5, 0.7)
print('still running')""",
    )
    until("busy")
    while True:
        report = until("live")[-1]["run"]
        if report["points"]:
            break
    assert report["status"] == "Running"
    assert report["points"][0]["train"] == 1
    assert report["epoch"] == 1 and report["total"] == 3
    events = until()
    assert [e["output"]["output_type"] for e in events if e["event"] == "output"] == [
        "stream"
    ]
    report = [e["run"] for e in events if e["event"] == "live"][-1]
    assert report["status"] == "Completed"
    assert report["hardware"]["memory"] > 0
    assert report["wait_ms"] == 3
    assert report["alert"] == "Training loss is NaN at step 2"
    assert report["points"][-1]["val"] == 0.7
    assert json.loads(next(tmp_path.glob("*.json")).read_text()) == report
    send(
        mode="live",
        code="from axon_live import log\nlog(1.,float('inf'))\nraise ValueError('error')",
    )
    report = [e["run"] for e in until() if e["event"] == "live"][-1]
    assert report["status"] == "Failed" and "Inf" in report["alert"]


def test_live_backward(kernel):
    send, until = kernel
    send(
        code="""import torch
def train():
    p = torch.tensor(2., requires_grad=True)
    for i in range(3):
        (p ** 2).backward()
        with torch.no_grad():
            p -= p.grad / 4
        p.grad = None
    return p.item()
plain = train()"""
    )
    assert until()[-1]["status"] == "ok"
    send(mode="live", code="assert train() == plain\nval_loss = 1.25")
    events = until()
    report = [e["run"] for e in events if e["event"] == "live"][-1]
    assert report["status"] == "Completed", str(events)[-1500:]
    assert [p["train"] for p in report["points"]] == [4.0, 1.0, 0.25]
    assert report["points"][-1]["val"] == 1.25
    send(code="assert train() == plain")
    events = until()
    assert events[-1]["status"] == "ok" and all(e["event"] != "output" for e in events)


def test_live_survives_ui_exit(tmp_path):
    with subprocess.Popen(
        [
            sys.executable,
            "-X",
            "utf8",
            "-u",
            "-I",
            str(Path(__file__).parents[1] / "bridge.py"),
        ],
        cwd=tmp_path,
        stdin=subprocess.PIPE,
        stdout=subprocess.PIPE,
        bufsize=0,
    ) as p:
        request = dict(
            cmd="run",
            key="x",
            v=1,
            python=sys.executable,
            mode="live",
            live_dir=str(tmp_path),
            history=str(tmp_path / "history"),
            code="""from axon_live import log
import time
log(2.)
time.sleep(1.)
print("detached")
log(1.)
open("saved", "w").close()""",
        )
        p.stdin.write((json.dumps(request) + "\n").encode())
        while True:
            with bridge_timeout(p):
                e = json.loads(p.stdout.readline())
            assert e["event"] not in ("warning", "crash", "done")
            if e["event"] == "live" and e["run"]["points"]:
                assert e["run"]["status"] == "Running"
                break
        p.stdin.close()
        p.stdout.close()
        assert p.wait(12) == 0
        report = json.loads(next(tmp_path.glob("*.json")).read_text())
        assert report["status"] == "Completed"
        assert report["points"][-1]["train"] == 1.0
        assert (tmp_path / "saved").exists()


def test_live_interrupt_and_crash(kernel):
    send, until = kernel
    send(
        mode="live",
        code="from axon_live import log\nimport time\nlog(1.)\ntime.sleep(50)",
    )
    while not until("live")[-1]["run"]["points"]:
        pass
    send("interrupt")
    assert [e["run"] for e in until() if e["event"] == "live"][-1][
        "status"
    ] == "Interrupted"
    send(mode="live", code="from axon_live import log\nimport os; os._exit(2)")
    assert [e["run"] for e in until("crash") if e["event"] == "live"][-1][
        "status"
    ] == "Crashed"
