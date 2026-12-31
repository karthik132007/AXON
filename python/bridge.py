"""Local v1 JSON-lines bridge. The main thread exclusively owns all ZMQ sockets."""

import errno
import hashlib
import json
import os
import re
import runpy
import shutil
import subprocess
import sys
import tempfile
import threading
import time
import traceback
import uuid
from pathlib import Path
from queue import Empty, Full, Queue

from jupyter_client import KernelManager

OUTPUTS = {
    "stream",
    "display_data",
    "execute_result",
    "error",
    "update_display_data",
    "clear_output",
}
MIME = "application/vnd.axon+json"
KERNEL_READY_TIMEOUT = 60


class KernelStartupTimeout(TimeoutError):
    """The kernel process stayed alive but never completed the handshake."""


def emit(event, **fields):
    try:
        print(json.dumps(dict(v=1, event=event, **fields), allow_nan=False), flush=True)
    except OSError as exc:
        # Windows can report EINVAL when the reader closes a stdout pipe.
        if not isinstance(exc, BrokenPipeError) and not (
            os.name == "nt" and exc.errno == errno.EINVAL
        ):
            raise
        # A tracked cell can finish and persist its summary after the UI exits.
        sys.stdout = open(os.devnull, "w")


def venv_base_python(python):
    # Launch the venv's base interpreter directly so Jupyter signals and
    # tracks the kernel process instead of the Windows venv redirector.
    if os.name != "nt" or Path(python).parent.name.lower() != "scripts":
        return None
    exe = Path(python)
    cfg = exe.parent.parent / "pyvenv.cfg"
    if not cfg.is_file():
        return None
    values = {}
    for line in cfg.read_text(errors="replace").splitlines():
        key, sep, value = line.partition("=")
        if sep:
            values[key.strip().lower()] = value.strip()
    candidates = []
    if values.get("executable"):
        candidates.append(Path(values["executable"]))
    if values.get("home"):
        candidates.append(Path(values["home"]) / "python.exe")
    for candidate in candidates:
        if candidate.is_file() and candidate.resolve() != exe.resolve():
            return candidate
    return None


def git_revision():
    """Best-effort history metadata. Never share the bridge's command stream."""
    try:
        executable = shutil.which("git.exe" if os.name == "nt" else "git")
        if not executable:
            return None
        # Git for Windows can launch another process. If it inherits a pipe,
        # subprocess.run can block draining it even after the launcher times out.
        # Wait only on the process, never on pipe EOF from descendants.
        with tempfile.TemporaryFile() as output:
            subprocess.run(
                [executable, "rev-parse", "--verify", "HEAD"],
                stdin=subprocess.DEVNULL,
                stdout=output,
                stderr=subprocess.DEVNULL,
                creationflags=subprocess.CREATE_NO_WINDOW if os.name == "nt" else 0,
                timeout=2,
                check=True,
            )
            output.seek(0)
            revision = output.read(128).strip()
            if re.fullmatch(rb"[0-9a-f]{40}|[0-9a-f]{64}", revision):
                return revision.decode("ascii")
    except (OSError, subprocess.SubprocessError):
        pass
    return None


class Bridge:
    def __init__(self):
        self.work = Queue(64)
        self.signals = Queue(16)
        self.dead = threading.Event()
        self.live = None
        self.waiting_input = False
        self.km = None
        self.client = None
        self.directory = None
        self.plot_style = None
        self.loaded = False
        self.cancel = False
        self.previous = None

    def read(self):
        try:
            for line in sys.stdin:
                try:
                    msg = json.loads(line)
                    if (
                        not isinstance(msg, dict)
                        or msg.get("v") != 1
                        or msg.get("cmd")
                        not in (
                            "run",
                            "inspect",
                            "compare",
                            "audit",
                            "register",
                            "preflight",
                            "ml",
                            "variables",
                            "interrupt",
                            "restart",
                            "input",
                            "stop",
                        )
                    ):
                        raise ValueError("Invalid v1 request")
                    if msg["cmd"] == "stop":
                        break
                    dest = (
                        self.signals
                        if msg["cmd"] in ("interrupt", "input", "restart")
                        else self.work
                    )
                    dest.put_nowait(msg)
                except (ValueError, Full) as exc:
                    emit("warning", message=str(exc) or "Queue full")
        finally:
            self.dead.set()

    def start(self, python):
        if self.km:
            return
        emit("starting")
        self.directory = tempfile.TemporaryDirectory(prefix="axon-")
        base = self.directory.name
        if os.name == "nt":
            transport, ip, connection_file = (
                "tcp",
                "127.0.0.1",
                os.path.join(base, "connection.json"),
            )
        else:
            transport, ip, connection_file = (
                "ipc",
                base + "/socket",
                base + "/connection.json",
            )
        self.km = KernelManager(
            transport=transport,
            ip=ip,
            connection_file=connection_file,
            cache_ports=False,
        )
        spec = self.km.kernel_spec
        if spec is None:
            raise RuntimeError(
                "No Python kernelspec available in the AXON bridge environment."
            )
        env = dict(
            os.environ,
            MPLBACKEND="module://matplotlib_inline.backend_inline",
            PYTHONSAFEPATH="1",
        )
        command = [python]
        interpreter = venv_base_python(python)
        if interpreter is not None:
            command = [str(interpreter)]
            env["__PYVENV_LAUNCHER__"] = str(python)
        if os.name == "nt":
            # interrupt_main queues SIGINT but does not wake Windows time.sleep.
            # Keep Jupyter's event delivery and change only the kernel-side callback.
            command.extend(
                [
                    "-c",
                    "import functools, runpy, signal; "
                    "from ipykernel import parentpoller; "
                    "parentpoller.interrupt_main = functools.partial(signal.raise_signal, signal.SIGINT); "
                    "runpy.run_module('ipykernel_launcher', run_name='__main__', alter_sys=True)",
                ]
            )
        else:
            command.extend(["-m", "ipykernel_launcher"])
        spec.argv = [*command, "-f", "{connection_file}"]
        prefix = Path(python).parent.parent
        if (prefix / "pyvenv.cfg").is_file():
            env["VIRTUAL_ENV"] = str(prefix)
            bin_dir = prefix / ("Scripts" if os.name == "nt" else "bin")
            env["PATH"] = str(bin_dir) + os.pathsep + env.get("PATH", "")
        else:
            env.pop("VIRTUAL_ENV", None)
        self.km.start_kernel(
            stdout=subprocess.DEVNULL,
            stdin=subprocess.DEVNULL,
            env=env,
            **(
                {"creationflags": subprocess.CREATE_NO_WINDOW}
                if os.name == "nt"
                else {}
            ),
        )
        self.client = self.km.client()
        self.client.start_channels()
        self.wait_for_kernel()
        emit("ready", pid=getattr(self.km.provisioner, "pid", None))

    def wait_for_kernel(self):
        # Keep one kernel and one set of channels throughout a slow cold start.
        # Short waits let the bridge handle interrupt, restart and UI disconnect.
        assert self.client is not None and self.km is not None
        deadline = time.monotonic() + KERNEL_READY_TIMEOUT
        while True:
            self.signal(starting=True)
            remaining = deadline - time.monotonic()
            if remaining <= 0:
                raise KernelStartupTimeout(
                    f"Python kernel did not respond within {KERNEL_READY_TIMEOUT} seconds. "
                    "No cell ran. Check the selected environment and try again."
                )
            try:
                self.client.wait_for_ready(timeout=min(2, remaining))
            except RuntimeError as exc:
                # jupyter-client 8 uses RuntimeError for both a poll timeout
                # and a dead kernel. Only retry the readiness timeout.
                if (
                    not str(exc).startswith("Kernel didn't respond")
                    or not self.km.is_alive()
                ):
                    raise
            else:
                self.signal(starting=True)
                return

    def close(self):
        km, client, directory = self.km, self.client, self.directory
        self.km = self.client = self.directory = None
        self.plot_style = None
        self.loaded = False
        self.previous = None
        try:
            if client is not None:
                client.stop_channels()
        finally:
            try:
                if km is not None and km.has_kernel:
                    km.shutdown_kernel(now=True)
            finally:
                if directory is not None:
                    directory.cleanup()

    def signal(self, *, starting=False):
        if self.dead.is_set() and (self.live is None or self.waiting_input):
            raise SystemExit
        while not self.signals.empty():
            m = self.signals.get_nowait()
            if m["cmd"] == "input":
                if self.client is not None:
                    self.waiting_input = False
                    self.client.input(m["text"])
            else:
                while not self.work.empty():
                    self.work.get_nowait()
                self.cancel = True
                self.waiting_input = False
                if starting or m["cmd"] == "restart":
                    raise InterruptedError
                if self.km:
                    self.km.interrupt_kernel()
                emit("cancelled")

    def execute(self, code, key=None):
        c, km = self.client, self.km
        if c is None or km is None:
            raise RuntimeError("Kernel is not connected. Run again to restart.")
        internal = key is None
        self.waiting_input = False
        mid = c.execute(
            code,
            silent=internal,
            store_history=not internal,
            allow_stdin=not internal,
            stop_on_error=False,
        )
        reply = None
        idle = False
        result = None
        remaining = 32 * 1024 * 1024
        messages = 0
        truncated = False
        check = time.monotonic()
        while not idle or reply is None:
            self.signal()
            if self.live is not None:
                self.live.tick()
            if time.monotonic() - check > 0.4:
                check = time.monotonic()
                if not km.is_alive():
                    raise RuntimeError(
                        "Kernel exited. Run again to start a fresh kernel."
                    )
            if reply is None and c.shell_channel.msg_ready():
                msg = c.get_shell_msg()
                if msg["parent_header"].get("msg_id") == mid:
                    reply = msg["content"]
            if c.stdin_channel.msg_ready():
                msg = c.get_stdin_msg()
                if msg["parent_header"].get("msg_id") == mid:
                    self.waiting_input = True
                    emit("prompt", key=key, **msg["content"])
            try:
                msg = c.get_iopub_msg(timeout=0.03)
            except Empty:
                continue
            if msg["parent_header"].get("msg_id") != mid:
                continue
            kind, data = msg["msg_type"], msg["content"]
            if kind == "status" and data["execution_state"] == "idle":
                idle = True
            elif (
                self.live is not None
                and kind == "display_data"
                and "application/vnd.axon.live+json" in data["data"]
            ):
                self.live.ingest(data["data"]["application/vnd.axon.live+json"])
            elif internal:
                if kind == "display_data":
                    result = data["data"].get(MIME)
            elif kind in OUTPUTS and not truncated:
                messages += 1
                remaining -= len(json.dumps(data))
                if remaining < 0 or messages > 4096:
                    truncated = True
                    emit(
                        "output",
                        key=key,
                        output={
                            "output_type": "stream",
                            "name": "stderr",
                            "text": "\nAXON stopped capturing output at the 32 MiB or 4,096 message limit. Save larger results from Python.\n",
                        },
                    )
                else:
                    emit("output", key=key, output=dict(data, output_type=kind))
        if internal and reply["status"] != "ok":
            if reply.get("ename") == "ModuleNotFoundError" and "torch" in reply.get(
                "evalue", ""
            ):
                raise ValueError(
                    "Neural Lens recording needs PyTorch. Choose a Python environment with torch installed or use Run."
                )
            raise ValueError(reply.get("ename", "") + ": " + reply.get("evalue", ""))
        return result if internal else reply

    def track(self, m):
        # Load both files before detaching. The Rust worker owns the temporary directory.
        run = runpy.run_path(str(Path(__file__).with_name("live.py")))["Run"]
        source = Path(__file__).with_name("live_kernel.py").read_text()
        manual = bool(
            re.search(
                r"(?m)(?:^|;)\s*(?:from\s+axon_live\s+import|import\s+axon_live\b)",
                m["code"],
            )
        )
        self.live = run(m, emit)
        status = "Crashed"
        try:
            self.execute(
                "get_ipython()._axon_live=__import__('types').ModuleType('axon_live')\n"
                f"exec({source!r},vars(get_ipython()._axon_live))\n"
                f"get_ipython()._axon_live.start(get_ipython(),{manual!r})"
            )
            if self.cancel:
                status = "Interrupted"
                return {"status": "abort"}
            reply = self.execute(m["code"], m["key"])
            if self.cancel or reply.get("ename") == "KeyboardInterrupt":
                status = "Interrupted"
            elif reply["status"] == "ok":
                status = "Completed"
            else:
                status = "Failed"
            return reply
        except ValueError:
            status = "Setup failed"
            raise
        except (InterruptedError, SystemExit):
            status = "Interrupted"
            raise
        finally:
            try:
                if (
                    status not in ("Crashed", "Setup failed")
                    and self.km
                    and self.km.is_alive()
                    and not (self.waiting_input and self.dead.is_set())
                ):
                    self.execute(
                        "get_ipython()._axon_live.stop(); del get_ipython()._axon_live"
                    )
            finally:
                self.live.tick(status)
                self.live = None

    def lens(self, m):
        if not self.loaded:
            src = Path(__file__).with_name("lens.py").read_text()
            experiments = Path(__file__).with_name("experiments.py").read_text()
            ml = Path(__file__).with_name("ml.py").read_text()
            training = Path(__file__).with_name("training.py").read_text()
            self.execute(
                "get_ipython()._axon={'__name__':'_axon','_training':__import__('types').ModuleType('_training')}\n"
                "get_ipython()._axon['_ml']=__import__('types').ModuleType('_ml')\n"
                f"exec({ml!r},vars(get_ipython()._axon['_ml']))\n"
                f"exec({training!r},vars(get_ipython()._axon['_training']))\n"
                "get_ipython()._axon['_experiments']=__import__('types').ModuleType('_experiments')\n"
                "get_ipython()._axon['_experiments']._numeric=get_ipython()._axon['_training'].numeric\n"
                f"exec({experiments!r},vars(get_ipython()._axon['_experiments']))\n"
                f"exec({src!r},get_ipython()._axon)"
            )
            self.loaded = True
        return self.execute(
            f"get_ipython()._axon['request'](get_ipython().user_ns,{m!r})"
        )

    def plots(self, palette):
        if self.plot_style == palette:
            return
        if self.plot_style is None:
            source = Path(__file__).with_name("plots.py").read_text()
            self.execute(
                "import importlib.util as _au\n_axon_plots={}\n"
                "if _au.find_spec('matplotlib'):\n"
                " get_ipython().run_line_magic('matplotlib','inline')\n"
                f" exec({source!r},_axon_plots)\n"
                "del _au"
            )
        self.execute(
            f"if _axon_plots: _axon_plots['configure'](get_ipython(),{palette!r})"
        )
        self.plot_style = palette

    def check_batch(self, names):
        try:
            data = self.lens(dict(cmd="preflight", names=names))
            if not data or not isinstance(data.get("preflight"), dict):
                raise ValueError("No result from the kernel.")
            return data["preflight"]
        except ValueError as exc:
            return {"error": str(exc)}

    def snapshot(self, m, before):
        try:
            return self.lens(
                dict(
                    cmd="snapshot",
                    before=before,
                    environment=not before,
                    datasets=(m.get("guard") or [])[2:],
                )
            ) or {"error": "No metadata returned"}
        except ValueError as exc:
            return {"error": str(exc)}

    def start_record(self, m):
        return dict(
            version=1,
            previous=self.previous,
            started_ns=time.time_ns(),
            commit=git_revision(),
            notebook=m.get("notebook"),
            cell=m["key"],
            mode=m.get("mode", "normal"),
            source=m["code"],
            sha256=hashlib.sha256(m["code"].encode()).hexdigest(),
            intent=m.get("intent"),
            guard=m.get("guard"),
            before=self.snapshot(m, True),
        )

    def finish_record(self, m, record, status, duration):
        # Only the bridge chooses paths. Never derive filenames from notebook content.
        folder = Path(m["history"])
        stamp = time.strftime(
            "%Y-%m-%d_%H-%M-%S", time.gmtime(record["started_ns"] // 10**9)
        )
        mode = (
            record["mode"]
            if record["mode"] in ("normal", "metrics", "inspect", "visualize", "live")
            else "run"
        )
        outcome = "ok" if status == "ok" else "failed"
        name = f"{stamp}_{record['started_ns'] % 10**9:09}Z_{mode}_{outcome}_{uuid.uuid4().hex}.json"
        after = self.snapshot(m, False)
        record.update(
            status=status,
            seconds=duration,
            after=after.get("state"),
            metrics=after.get("metrics", {}),
            environment=after.get("environment"),
        )
        errors = [v["error"] for v in (record["before"], after) if "error" in v]
        for state in (record["before"].get("state"), record["after"]):
            if state:
                errors.extend(state.get("errors", []))
        record["errors"] = errors
        summary = dict(
            file=name,
            mode=record["mode"],
            commit=record["commit"],
            status=status,
            errors=errors,
            datasets=len((record["after"] or {}).get("datasets", {})),
        )
        try:
            folder.mkdir(parents=True, exist_ok=True, mode=0o700)
            f = tempfile.NamedTemporaryFile(dir=folder, mode="w", delete=False)
            try:
                with f:
                    json.dump(record, f, allow_nan=False, indent=2)
                    f.flush()
                    os.fsync(f.fileno())
                # Windows requires the writer to close before rename or cleanup.
                os.replace(f.name, folder / name)
            finally:
                Path(f.name).unlink(missing_ok=True)
            self.previous = name
        except (OSError, TypeError, ValueError) as exc:
            self.previous = None
            summary = {"error": str(exc)}
        message = {}
        if "error" in summary:
            message["message"] = "Could not save run history · " + str(summary["error"])
        elif errors:
            message["message"] = "Incomplete run metadata · " + errors[0]
        emit("history", key=m["key"], record=summary, **message)

    def handle(self, m):
        key = m["key"]
        self.cancel = False
        self.start(m["python"])
        if m["cmd"] == "preflight":
            emit("lens", key=key, data={"preflight": self.check_batch(m["names"])})
            return
        if m["cmd"] != "run":
            try:
                data = self.lens(m)
                if data is None and m.get("call_only"):
                    return
                if data is None:
                    raise ValueError("No data returned by the kernel.")
            except ValueError as exc:
                if m["cmd"] == "variables":
                    raise
                data = {
                    "object": {"name": m.get("name", "Comparison"), "error": str(exc)}
                }
            if m["cmd"] in ("register", "audit") and "object" in data:
                data = {"audit": data["object"]}
            if m["cmd"] == "ml" and "object" in data:
                data = {"ml": data["object"]}
            emit("lens", key=key, data=data)
            return
        result = None
        if m.get("guard"):
            result = self.check_batch(m["guard"])
            emit("lens", key=key, data={"preflight": result, "automatic": True})
            if result.get("ok") is not True or self.cancel:
                emit(
                    "warning",
                    message="Pre-flight stopped the queue · "
                    + result.get("error", "Check failed"),
                )
                return
        palette = m.get("plot_style", "ember")
        try:
            self.plots(palette)
        except ValueError as exc:
            emit("plot_warning", message="Plot setup failed • " + str(exc))
        mode = m.get("mode", "normal")
        if not m.get("history"):
            self.previous = None
        record = self.start_record(m) if m.get("history") else None
        if self.cancel:
            return
        tracing = mode in ("visualize", "inspect", "metrics")
        if tracing:
            try:
                self.lens(
                    dict(
                        cmd="begin",
                        mode=mode,
                        intent=m.get("intent"),
                        limit=m.get("limit", 2048),
                        budget=m.get("budget", 512),
                    )
                )
            except ValueError as exc:
                # No cell ran. Clear stale replay and surface the setup error
                # in Lens before the normal warning stops the queue.
                emit(
                    "lens",
                    key=key,
                    data={"mode": mode, "trace": [], "failure": str(exc)},
                )
                raise
        if self.cancel:
            if tracing:
                self.lens(dict(cmd="end", code="", ok=False))
            return
        emit("busy", key=key, mode=mode)
        reply = {}
        start = time.perf_counter()
        try:
            reply = self.track(m) if mode == "live" else self.execute(m["code"], key)
        finally:
            duration = time.perf_counter() - start
            if (
                tracing
                and self.km is not None
                and self.km.is_alive()
                and not self.dead.is_set()
            ):
                try:
                    data = self.lens(
                        {
                            "cmd": "end",
                            "code": m["code"],
                            "ok": reply.get("status") == "ok",
                        }
                    )
                    if not data:
                        raise ValueError("The kernel did not return recording data.")
                    if reply.get("status") != "ok":
                        data["failure"] = (
                            reply.get("ename", "Interrupted")
                            + " "
                            + reply.get("evalue", "")
                        )
                    emit("lens", key=key, data=data)
                except ValueError as exc:
                    emit(
                        "lens",
                        key=key,
                        data={"mode": mode, "trace": [], "failure": str(exc)},
                    )
        if record is not None:
            if result is not None:
                record["preflight"] = result
            self.finish_record(m, record, reply["status"], duration)
        if mode == "normal" and m.get("lens_open") and reply["status"] != "ok":
            emit(
                "lens",
                key=key,
                data={
                    "object": {
                        "name": reply.get("ename", "Execution stopped"),
                        "error": reply.get("evalue", "Check the cell output."),
                    }
                },
            )
        emit(
            "done",
            key=key,
            count=reply.get("execution_count"),
            status=reply["status"],
            seconds=duration,
        )
        if (
            not self.cancel
            and m.get("lens_open")
            and mode == "normal"
            and reply["status"] == "ok"
        ):
            try:
                data = self.lens(
                    {"cmd": "watch", "code": m["code"], "watch": m.get("watch")}
                )
            except ValueError as exc:
                data = {"object": {"name": "Watch", "error": str(exc)}}
            if data:
                emit("lens", key=key, data=data)
        if not self.cancel and m.get("refresh"):
            emit("lens", key=key, data=self.lens({"cmd": "variables"}))

    def run(self):
        threading.Thread(target=self.read, daemon=True).start()
        try:
            while not self.dead.is_set():
                try:
                    self.signal()
                    try:
                        m = self.work.get(timeout=0.1)
                    except Empty:
                        if self.km and not self.km.is_alive():
                            raise RuntimeError("Kernel exited. Run again to restart.")
                        continue
                    self.handle(m)
                except InterruptedError:
                    self.close()
                    emit("reset")
                except KernelStartupTimeout as exc:
                    self.close()
                    emit("crash", message=str(exc))
                except ValueError as exc:
                    emit("warning", message=str(exc))
                except Exception as exc:
                    traceback.print_exc()
                    self.close()
                    emit(
                        "crash",
                        message=str(exc)
                        + " Check that the selected Python has ipykernel.",
                    )
        finally:
            self.close()


if __name__ == "__main__":
    Bridge().run()
