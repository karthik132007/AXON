#!/usr/bin/env bash
# Build and exercise the actual payloads without installing into /usr.
set -euo pipefail
cd "$(dirname "$0")/.."
mkdir -p target/dist
work=$(mktemp -d "$PWD/target/release-check.XXXXXXXX")
if [[ "${1:-}" == --packages-only ]]; then trap 'rm -rf "$work"' EXIT; fi
echo "Isolated installations: $work"
git archive HEAD examples | tar xf - -C "$work"
export AXON_EXAMPLES_DIR="$work/examples"
# The compiler embeds two lessons. Never build with local changes to either.
for name in plots classical_ml; do
    cmp "examples/$name.ipynb" "$AXON_EXAMPLES_DIR/$name.ipynb"
done
./scripts/bundle.sh
./scripts/bundle-appimage.sh
export PKGDEST="$work/packages" BUILDDIR="$work/build"
mkdir -p "$PKGDEST" "$BUILDDIR" "$work/arch"
(cd packaging/arch && AXON_PREBUILT=1 makepkg)
archive="$PWD/target/dist/axon-linux-x86_64.tar.gz"
packages=("$PKGDEST"/axon-*.pkg.tar.zst)
[[ ${#packages[@]} == 1 ]]
tar xf "$archive" -C "$work"
tar xf "${packages[0]}" -C "$work/arch"
portable="$work/axon-linux-x86_64"
arch="$work/arch/usr"
unset AXON_PYTHON PYTHONPATH VIRTUAL_ENV
export AXON_HOME="$work/profile" JUPYTER_CONFIG_DIR="$work/jupyter" IPYTHONDIR="$work/ipython"
for prefix in "$portable" "$arch"; do
    diff -qr "$AXON_EXAMPLES_DIR" "$prefix/share/axon/examples"
    test "$(find "$prefix/share/axon/examples" -name '*.ipynb' | wc -l)" = 8
    test -x "$prefix/bin/axon"
    ldd "$prefix/bin/axon" > "$prefix/libraries.log"
    if grep 'not found' "$prefix/libraries.log"; then exit 1; fi
    test -x "$prefix/lib/axon/harper-ls"
    if [[ "${GITHUB_ACTIONS:-}" != true ]]; then "$prefix/lib/axon/harper-ls" --version; fi
    test -s "$prefix/share/licenses/axon/Harper-APACHE.txt"
done
"$arch/lib/axon/pyrefly/bin/pyrefly" --version
cp "${packages[0]}" "$(dirname "$archive")/"
(
    cd "$(dirname "$archive")"
    sha256sum AXON-linux-x64.AppImage "$(basename "$archive")" "$(basename "${packages[0]}")" > SHA256SUMS
    sha256sum -c SHA256SUMS
)
if [[ "${1:-}" == --packages-only ]]; then exit 0; fi
"$portable/setup-runtime.sh"
venv="$portable/share/axon/venv"
"$venv/bin/pyrefly" --version
cd "$work"
for python in "$venv/bin/python" /usr/bin/python; do
    "$python" -I - <<'PY'
import sys
from jupyter_client import KernelManager
from ipykernel.kernelspec import make_ipkernel_cmd

manager = KernelManager(transport="ipc", ip="axon-kernel")
manager.kernel_spec.argv = make_ipkernel_cmd(executable=sys.executable)
manager.start_kernel()
try:
    client = manager.blocking_client()
    client.start_channels()
    client.wait_for_ready(timeout=45)
    code = f"import numpy as np, sys; assert sys.executable == {sys.executable!r}; assert np.arange(4).sum() == 6"
    if sys.prefix != sys.base_prefix:
        code += "; import sklearn, torch; x=torch.tensor(3.,requires_grad=True); (x*x).backward(); assert x.grad.item()==6"
    reply = client.execute_interactive(code, timeout=60)
    assert reply["content"]["status"] == "ok", reply
    print("Kernel passed", sys.executable)
finally:
    manager.shutdown_kernel(now=True)
PY
done
for prefix in "$portable" "$arch"; do
    profile=$(mktemp -d "$work/profile.XXXXXXXX")
    cp "$prefix/share/axon/examples/classical_ml.ipynb" "$profile/lesson.ipynb"
    HOME="$profile" AXON_HOME="$profile/settings" AXON_SMOKE_SECONDS=5 \
        timeout 25 "$prefix/bin/axon" "$profile/lesson.ipynb" 2>&1 | tee "$profile/launch.log"
    grep -q 'First frame callback' "$profile/launch.log"
    cmp "$prefix/share/axon/examples/classical_ml.ipynb" "$profile/lesson.ipynb"
done
