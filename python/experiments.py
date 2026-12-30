"""Per-kernel data reference, dry runs and JSON-only experiment metadata."""

import copy
import hashlib
import importlib.metadata
import math
import random
import re
import sys
from typing import Any

if __name__ == "_experiments":
    numeric = globals()["_numeric"]
else:
    from training import numeric

# Store digests only. One trusted source can be split into many named batches.
_reference: dict[int, tuple[bytes, bytes]] = {}
_tracked: set[str] = set()


def digest(x):
    import numpy as np

    h = hashlib.sha256()
    h.update(str((x.dtype.str, x.shape)).encode())
    if x.flags.c_contiguous and x.size:
        h.update(memoryview(x).cast("B"))
    else:
        for part in np.nditer(
            x,
            flags=["external_loop", "buffered", "zerosize_ok"],
            order="C",
            buffersize=65536,
        ):
            h.update(np.asarray(part).tobytes())
    return h.digest()


def samples(ns, names):
    x, y, ids = [numeric(ns[name]) for name in names]
    if ids.ndim != 1 or ids.dtype.kind not in "iu":
        raise ValueError("Supply one integer ID per sample.")
    if (
        not x.ndim
        or not y.ndim
        or not len(ids)
        or len(x) != len(ids)
        or len(y) != len(ids)
    ):
        raise ValueError(
            "Features, labels and IDs need equal, nonempty first dimensions."
        )
    for i, key in enumerate(ids):
        yield int(key), (digest(x[i : i + 1]), digest(y[i : i + 1]))


def register(ns, names):
    if len(names) != 3:
        raise ValueError("Enter features, labels and stable integer IDs.")
    reference = {}
    for key, pair in samples(ns, names):
        if key in reference:
            raise ValueError(
                f"Duplicate sample ID {key}. The reference was not changed."
            )
        reference[key] = pair
    _reference.clear()
    _reference.update(reference)
    _tracked.clear()
    _tracked.update(names)
    return dict(registered=len(reference), names=names)


def verify(ns, names):
    if not _reference:
        raise ValueError(
            "Register the original dataset with stable IDs before checking a split."
        )
    issues = []
    seen = set()
    for j in range(0, len(names), 3):
        problems: dict[str, list[int]] = {}
        current = set()
        for key, pair in samples(ns, names[j : j + 3]):
            original = _reference.get(key)
            if original is None:
                problems.setdefault("unknown ID", []).append(key)
            else:
                if original[0] != pair[0]:
                    problems.setdefault("changed features", []).append(key)
                if original[1] != pair[1]:
                    problems.setdefault("changed label", []).append(key)
            if key in current:
                problems.setdefault("duplicate ID", []).append(key)
            if key in seen:
                problems.setdefault("ID in both splits", []).append(key)
            current.add(key)
        seen.update(current)
        for problem, keys in problems.items():
            issues.append(
                dict(
                    kind="target_permutation"
                    if problem == "changed label"
                    else "identity",
                    message=f"{names[j]} · {problem} for {len(keys)} rows. First ID {keys[0]}.",
                )
            )
    return issues


def audit(ns, names, scan):
    aligned = len(names) in (3, 6)
    report = scan(ns, [n for i, n in enumerate(names) if not aligned or i % 3 != 2])
    if aligned:
        report["issues"].extend(verify(ns, names))
        report["identity_checked"] = True
    _tracked.update(names)
    return report


def preflight(ns, names):
    """Run one explicitly requested batch on copies. Never step an optimizer."""
    import numpy as np
    import torch

    if len(names) not in (4, 5):
        raise ValueError(
            "Enter model, loss function, inputs, labels and optionally IDs."
        )
    model, criterion, x, y = [ns[n] for n in names[:4]]
    if not isinstance(model, torch.nn.Module) or not callable(criterion):
        raise ValueError("Use a PyTorch module and a callable loss function.")
    if (
        not all(type(v) is torch.Tensor and v.ndim for v in (x, y))
        or not len(x)
        or len(x) != len(y)
    ):
        raise ValueError(
            "Use nonempty input and label tensors with matching row counts."
        )
    if len(names) == 5:
        issues = verify(ns, names[2:])
        if issues:
            raise ValueError(issues[0]["message"])
    size = min(len(x), 32)

    def finite(t, stage):
        if not isinstance(t, torch.Tensor):
            raise ValueError(f"{stage} must be a tensor.")
        if not torch.isfinite(t).all().item():
            raise ValueError(f"{stage} contains NaN or infinity.")

    rng = random.getstate()
    numpy_rng = np.random.get_state()
    if x.device.type == "mps":
        fork = torch.random.fork_rng(devices=[0], device_type="mps")
    else:
        devices = (
            range(torch.cuda.device_count()) if torch.cuda.is_initialized() else []
        )
        fork = torch.random.fork_rng(devices=devices)
    try:
        with fork, torch.enable_grad():
            network, loss_fn = copy.deepcopy((model, criterion))
            originals = {id(t) for t in (*model.parameters(), *model.buffers())}
            if network is model or any(
                id(t) in originals for t in (*network.parameters(), *network.buffers())
            ):
                raise ValueError("Cannot copy this model safely.")
            network.zero_grad(set_to_none=True)
            inputs, targets = [v[:size].detach().clone() for v in (x, y)]
            finite(inputs, "Input")
            finite(targets, "Target")
            output = network(inputs)
            finite(output, "Model output")
            loss = loss_fn(output, targets)
            finite(loss, "Loss")
            if loss.ndim or not loss.requires_grad:
                raise ValueError("The loss must be a differentiable scalar.")
            loss.backward()
            gradients = 0
            missing = []
            for name, p in network.named_parameters():
                if not p.requires_grad:
                    continue
                if p.grad is None:
                    missing.append(name)
                    continue
                finite(
                    p.grad.coalesce().values() if p.grad.is_sparse else p.grad,
                    f"Gradient for {name}",
                )
                gradients += 1
            if not gradients:
                raise ValueError("No gradients reached trainable model parameters.")
            _tracked.update(names[2:])
            return dict(
                ok=True,
                rows=size,
                shape=list(output.shape),
                loss=float(loss.detach()),
                gradients=gradients,
                missing=missing[:12],
                identity_checked=len(names) == 5,
            )
    finally:
        random.setstate(rng)
        np.random.set_state(numpy_rng)


def environment():
    return dict(
        python=sys.version,
        executable=sys.executable,
        packages={
            d.name: d.version for d in importlib.metadata.distributions() if d.name
        },
    )


def simple(value, depth=0):
    if value is None or type(value) in (bool, int, str):
        return value[:1024] if isinstance(value, str) else value
    if type(value) is float and math.isfinite(value):
        return value
    if depth < 3 and type(value) is dict:
        return {
            k: simple(v, depth + 1)
            for k, v in list(value.items())[:100]
            if type(k) is str and not sensitive(k)
        }
    if depth < 3 and type(value) in (list, tuple):
        return [simple(v, depth + 1) for v in value[:64]]
    return "<omitted>"


def sensitive(key):
    return re.search(
        "password|secret|credential|token|api.?key|private.?key", key, re.IGNORECASE
    )


def snapshot(ns, extra):
    """Record training inputs at execution boundaries, never arbitrary repr or pickle."""
    torch = sys.modules.get("torch")
    np = sys.modules.get("numpy")
    state: dict[str, Any] = {
        "config": {},
        "datasets": {},
        "seeds": {},
        "optimizers": {},
        "errors": [],
    }

    def rng_hash(data):
        return hashlib.sha256(data).hexdigest()

    state["python_rng"] = rng_hash(str(random.getstate()).encode())
    if np is not None:
        alg, keys, *tail = np.random.get_state()
        state["numpy_rng"] = rng_hash(keys.tobytes() + str((alg, tail)).encode())
    if torch is not None:
        state["torch"] = dict(
            version=str(torch.__version__),
            cuda=torch.version.cuda,
            seed=torch.initial_seed(),
            rng=rng_hash(bytes(torch.get_rng_state().tolist())),
            deterministic=torch.are_deterministic_algorithms_enabled(),
        )
        if torch.cuda.is_initialized():
            state["torch"]["cuda_rng"] = [
                rng_hash(bytes(r.tolist())) for r in torch.cuda.get_rng_state_all()
            ]
    data_names = _tracked | set(extra)
    for key in sorted(data_names):
        if key not in ns:
            state["errors"].append(f"{key} · tracked data unavailable")
    for name, value in tuple(ns.items()):
        if type(name) is not str or name.startswith("_") or sensitive(name):
            continue
        key = name.lower()
        if key in ("seed", "random_seed", "random_state", "torch_seed", "numpy_seed"):
            state["seeds"][name] = simple(value)
        if key in (
            "lr",
            "learning_rate",
            "epochs",
            "batch_size",
            "weight_decay",
            "dropout",
            "config",
            "cfg",
            "hparams",
            "hyperparameters",
            "momentum",
            "num_epochs",
        ):
            state["config"][name] = simple(value)
        if (
            torch
            and isinstance(value, torch.optim.Optimizer)
            and hasattr(value, "param_groups")
        ):
            state["optimizers"][name] = dict(
                type=type(value).__name__,
                groups=[
                    simple({k: v for k, v in g.items() if k != "params"})
                    for g in value.param_groups
                ],
            )
        if name not in data_names and not re.fullmatch(
            r"(?:(?:train|test|val|valid)_)?(?:x|y|features|labels|targets|ids|inputs|data)(?:_(?:train|test|val|valid|batch))?",
            key,
        ):
            continue
        if name not in data_names and not (
            (np and type(value) is np.ndarray)
            or (torch and type(value) is torch.Tensor)
        ):
            continue
        try:
            arr = numeric(value)
            state["datasets"][name] = dict(
                shape=list(arr.shape), dtype=str(arr.dtype), sha256=digest(arr).hex()
            )
        except Exception as exc:
            state["errors"].append(f"{name} · {exc}")
    return state
