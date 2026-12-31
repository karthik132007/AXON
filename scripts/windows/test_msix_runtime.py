"""Exercise the SDK-unpacked Store payload on Windows, outside the source tree."""

import json
import os
import shutil
import subprocess
import sys
import tempfile
import threading
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]


def check_kernel(python, work, env):
    # Run the same bridge sources embedded by kernel.rs. Never execute a lesson.
    command = [python, "-I", "-B", "-X", "utf8", "-u", ROOT / "python/bridge.py"]
    child = subprocess.Popen(
        command,
        cwd=work,
        env=env,
        stdin=subprocess.PIPE,
        stdout=subprocess.PIPE,
        encoding="utf-8",
    )
    timer = threading.Timer(120, child.kill)
    timer.start()
    try:
        code = """
import sys, subprocess, torch, win32api, sklearn, scipy, seaborn, nbformat
from pathlib import Path
x = torch.tensor(3.0, requires_grad=True)
(x*x).backward()
assert x.grad.item() == 6.0
subprocess.run(['cmd.exe', '/d', '/c', 'echo child>child.txt'], check=True)
doc = nbformat.read('lesson.ipynb', as_version=4)
nbformat.write(doc, 'saved.ipynb')
assert nbformat.read('saved.ipynb', as_version=4) == doc
Path('kernel.txt').write_text(sys.executable, encoding='utf-8')
"""
        request = {
            "v": 1,
            "key": "test",
            "cmd": "run",
            "python": str(python),
            "code": code,
        }
        child.stdin.write(json.dumps(request) + "\n")
        child.stdin.flush()
        for line in child.stdout:
            message = json.loads(line)
            if message["event"] in ("warning", "crash", "plot_warning"):
                raise RuntimeError(message)
            if message["event"] == "done":
                if message["status"] != "ok":
                    raise RuntimeError(message)
                break
        else:
            raise RuntimeError("Kernel stopped before execution completed")
        child.stdin.write('{"cmd":"stop","v":1}\n')
        child.stdin.flush()
        if child.wait(timeout=30):
            raise RuntimeError("Bridge failed to shut down")
    finally:
        timer.cancel()
        if child.poll() is None:
            child.kill()
        child.wait()
    if not python.samefile((work / "kernel.txt").read_text(encoding="utf-8")):
        raise RuntimeError("Kernel used an external interpreter")
    if (work / "child.txt").read_text().strip() != "child":
        raise RuntimeError("Shell output missing")


def main(stage):
    python = stage / "python/python.exe"
    uv = stage / "lib/axon/uv.exe"
    with tempfile.TemporaryDirectory(prefix="Axon café ") as folder:
        work = Path(folder)
        env = dict(
            os.environ,
            PYTHONDONTWRITEBYTECODE="1",
            PYTHONNOUSERSITE="1",
            JUPYTER_CONFIG_DIR=str(work / "jupyter"),
            IPYTHONDIR=str(work / "ipython"),
            MPLCONFIGDIR=str(work / "matplotlib"),
            UV_OFFLINE="1",
            PATH=os.pathsep.join(
                [os.environ["SystemRoot"] + r"\System32", os.environ["SystemRoot"]]
            ),
        )
        for name in (
            "VIRTUAL_ENV",
            "CONDA_PREFIX",
            "PYTHONHOME",
            "PYTHONPATH",
            "AXON_PYTHON",
        ):
            env.pop(name, None)
        for tool in (
            uv,
            stage / "python/Scripts/pyrefly.exe",
            stage / "python/Scripts/ruff.exe",
        ):
            subprocess.run(
                [tool, "--version"], cwd=work, env=env, check=True, timeout=30
            )
        shutil.copyfile(
            stage / "share/axon/examples/plots.ipynb", work / "lesson.ipynb"
        )
        probe = [python, "-I", "-B", "-X", "utf8", ROOT / "python/environments.py", uv]
        subprocess.run(
            [uv, "venv", "--no-project", "--no-config", "--python", python, ".venv"],
            cwd=work,
            env=env,
            check=True,
            timeout=60,
        )
        for exe, writable in (
            (python, False),
            (work / ".venv/Scripts/python.exe", True),
        ):
            data = subprocess.check_output(
                probe,
                cwd=work,
                env=env,
                timeout=60,
                input=json.dumps({"action": "check", "python": str(exe)}).encode(),
            )
            result = json.loads(data)
            if result["writable"] != writable or not result["uv"]:
                raise RuntimeError(result)
        check_kernel(python, work, env)
        print("MSIX runtime smoke passed")


if __name__ == "__main__":
    main(Path(sys.argv[1]).resolve())
