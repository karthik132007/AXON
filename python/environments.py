"""One user-requested interpreter operation, in AXON's private bridge process."""

import json
import os
import re
import shutil
import subprocess
import sys
from pathlib import Path

from jupyter_client.kernelspec import KernelSpecManager

# Desktop bundles can supply uv without a developer PATH.
UV = sys.argv[1] if len(sys.argv) > 1 else shutil.which("uv")
BIN = "Scripts" if os.name == "nt" else "bin"
PYTHON = "python.exe" if os.name == "nt" else "python"
BUNDLE = [
    "ipykernel>=6.29",
    "matplotlib>=3.9",
    "seaborn>=0.13.2",
    "scipy>=1.11",
    "numpy>=1.26",
    "scikit-learn>=1.4",
]
PROBE = """
import json, sys
from importlib.metadata import distributions
packages = {d.name.lower(): d.version for d in distributions() if d.name}
print(json.dumps(dict(version=sys.version.split()[0], prefix=sys.prefix,
    virtual=sys.base_prefix != sys.prefix, packages=packages)))
"""


def run(args, timeout=300):
    env = {k: v for k, v in os.environ.items() if not k.startswith(("PIP_", "UV_"))}
    for key in ("UV_CACHE_DIR", "UV_OFFLINE", "UV_PYTHON_INSTALL_DIR", "PIP_CACHE_DIR"):
        if key in os.environ:
            env[key] = os.environ[key]
    result = subprocess.run(
        args,
        capture_output=True,
        text=True,
        timeout=timeout,
        env=env,
        stdin=subprocess.DEVNULL,
        creationflags=subprocess.CREATE_NO_WINDOW if os.name == "nt" else 0,
    )
    if result.returncode:
        raise ValueError(
            (result.stderr or result.stdout or "Command failed").strip()[-1600:]
        )
    return result.stdout


def venv_python(root):
    return root / BIN / PYTHON


def discover(root, selected):
    # Never launch an interpreter found while browsing a project.
    paths = [
        selected,
        venv_python(root / ".venv"),
        venv_python(root / "venv"),
        sys.executable,
    ]
    for name in ("VIRTUAL_ENV", "CONDA_PREFIX"):
        if os.environ.get(name):
            prefix = Path(os.environ[name])
            paths.append(venv_python(prefix))
            if os.name == "nt":
                paths.append(prefix / PYTHON)
    for folder in (
        root,
        Path.home() / ".virtualenvs",
        Path.home() / "miniconda3/envs",
        Path.home() / "anaconda3/envs",
        Path.home() / ".conda/envs",
    ):
        if folder.is_dir():
            paths.extend(venv_python(cfg.parent) for cfg in folder.glob("*/pyvenv.cfg"))
            if folder != root:
                paths.extend(folder.glob(f"*/{BIN}/{PYTHON}"))
                if os.name == "nt":
                    paths.extend(folder.glob(f"*/{PYTHON}"))
    for spec in KernelSpecManager().get_all_specs().values():
        argv = spec["spec"].get("argv")
        if argv and spec["spec"].get("language") == "python" and os.path.isabs(argv[0]):
            paths.append(argv[0])
    if os.name != "nt":
        paths.append("/usr/bin/python3")
    if UV:
        try:
            installed = json.loads(
                run(
                    [
                        UV,
                        "python",
                        "list",
                        "--only-installed",
                        "--output-format",
                        "json",
                        "--no-config",
                    ],
                    10,
                )
            )
            paths.extend(
                row["path"]
                for row in installed
                if row.get("path") and not row.get("symlink")
            )
        except (ValueError, OSError, subprocess.TimeoutExpired):
            pass
    choices = {}
    for candidate in paths:
        exe = Path(candidate)
        if not exe.is_absolute() or not exe.is_file() or not os.access(exe, os.X_OK):
            continue
        base = exe.parent.parent
        if os.name == "nt" and exe.parent.name.lower() != "scripts":
            base = exe.parent
        cfg = base / "pyvenv.cfg"
        kind = "Python"
        if cfg.is_file():
            kind = "venv"
            try:
                with cfg.open(errors="replace") as f:
                    if "uv = " in f.read(4096):
                        kind = "uv"
            except OSError:
                pass
        elif (base / "conda-meta").is_dir():
            kind = "Conda"
        choices[str(exe)] = kind
    return {"choices": choices, "uv": bool(UV)}


def probe(exe):
    if not exe.is_absolute() or not exe.is_file():
        raise ValueError("Choose an absolute path to a Python executable")
    info = json.loads(run([exe, "-I", "-c", PROBE], 20))
    prefix = Path(info["prefix"]).resolve()
    info["writable"] = bool(
        info["virtual"]
        and (prefix / "pyvenv.cfg").is_file()
        and prefix == exe.parent.parent.resolve()
        and prefix != Path(sys.prefix).resolve()
    )
    return info


def requirements(text, remove):
    packages = text.split()
    pattern = r"[A-Za-z0-9][a-zA-Z0-9_.-]*"
    if not remove:
        pattern += r"(?:==[0-9][A-Za-z0-9_.+!-]*)?"
    if not packages or any(not re.fullmatch(pattern, pkg) for pkg in packages):
        raise ValueError(
            "Use package names separated by spaces. Install also accepts name==version."
        )
    return packages


def perform(request):
    root = Path.cwd()
    exe = Path(request["python"])
    action = request["action"]
    value = request.get("value", "").strip()
    if action == "scan":
        return discover(root, exe)
    if action == "create":
        parts = value.split()
        if (
            not parts
            or len(parts) > 2
            or not re.fullmatch(r"[.]?[A-Za-z0-9][A-Za-z0-9._-]*", parts[0])
        ):
            raise ValueError(
                "Choose a new directory name and optionally a Python version for uv"
            )
        use_uv = request.get("uv")
        if len(parts) == 2 and (
            not use_uv or not re.fullmatch(r"3\.\d{1,2}(?:\.\d+)?", parts[1])
        ):
            raise ValueError("Only uv supports an optional version such as 3.13")
        path = root / parts[0]
        if use_uv and not UV:
            raise ValueError("uv is unavailable. Try Python venv.")
        # WindowsApps paths change on every Store update. Never bake one into
        # a project's pyvenv.cfg. Only explicit creation may fetch a base Python.
        packaged = os.name == "nt" and len(sys.argv) > 1 and exe == Path(sys.executable)
        path.mkdir(mode=0o700, exist_ok=False)
        if use_uv or packaged:
            base = parts[1] if len(parts) > 1 else exe
            options = []
            if packaged:
                options.append("--managed-python")
                if len(parts) == 1:
                    base = f"3.{sys.version_info.minor}"
                if not use_uv:
                    options.append("--seed")
            run(
                [
                    UV,
                    "venv",
                    "--no-config",
                    "--no-project",
                    *options,
                    "--python",
                    base,
                    path,
                ]
            )
        else:
            run([exe, "-I", "-m", "venv", path])
        exe = venv_python(path)
    info = probe(exe)
    if action in ("create", "install", "remove", "bundle"):
        if not info["writable"]:
            raise ValueError(
                "Changes require a virtual environment separate from AXON's own runtime"
            )
        remove = action == "remove"
        packages = (
            BUNDLE if action in ("bundle", "create") else requirements(value, remove)
        )
        if UV and request.get("uv", True):
            args = [
                UV,
                "pip",
                "uninstall" if remove else "install",
                "--no-config",
                "--python",
                exe,
            ]
        else:
            args = [exe, "-I", "-m", "pip", "--isolated", "--require-virtualenv"]
            args += ["uninstall", "-y"] if remove else ["install"]
        run([*args, *packages])
        info = probe(exe)
    return dict(info, python=str(exe), **discover(root, exe))


if __name__ == "__main__":
    try:
        print(json.dumps(perform(json.load(sys.stdin))))
    except (ValueError, OSError, subprocess.TimeoutExpired) as error:
        print(json.dumps({"error": str(error)}))
