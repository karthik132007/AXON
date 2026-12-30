#!/usr/bin/env bash
# Check the actual disk image, with no access to the checkout's Python or tools.
set -euo pipefail
cd "$(dirname "$0")/.."
image="$PWD/target/dist/AXON-macos-arm64.dmg"
(cd target/dist && shasum -a 256 -c AXON-macos-arm64.dmg.sha256)
# Keep kernel socket names short and use an absolute physical path for AppKit.
work=$(mktemp -d /private/tmp/axon-macos.XXXXXXXX)
mount="$work/mounted"
app="$work/Applications/AXON.app"
home="$work/Test User"
mkdir -p "$mount" "$home" "$work/Applications" "$work/tmp"
mounted=false
cleanup() {
    if $mounted; then hdiutil detach "$mount" -quiet || return; fi
    rm -rf "$work"
}
trap cleanup EXIT
git archive HEAD examples | tar xf - -C "$work"
hdiutil attach -readonly -nobrowse -mountpoint "$mount" "$image"
mounted=true
ditto "$mount/AXON.app" "$app"
contents="$app/Contents"
codesign --verify --deep --strict "$app"
plutil -lint "$contents/Info.plist"
lipo -verify_arch arm64 "$contents/MacOS/AXON"
diff -qr "$work/examples" "$contents/Resources/examples"
test -s "$contents/Resources/AXON.icns"

if [[ "${1:-}" != --no-metal ]]; then
    # Keep the test driver out of the signed release. Give it the app's actual
    # helper paths and the same per-user interpreter for an end-to-end run.
    cargo build --locked --features ui-smoke
    driver="$work/Test.app/Contents"
    mkdir -p "$driver/MacOS" "$work/project"
    cp target/debug/axon "$driver/MacOS/AXON"
    ln -s "$contents/Helpers" "$driver/Helpers"
fi
cd "$work"
clean=(env -i HOME="$home" USER="$USER" SHELL=/bin/zsh TMPDIR="$work/tmp/" PATH=/usr/bin:/bin:/usr/sbin:/sbin)
if [[ "${GITHUB_ACTIONS:-}" != true ]]; then
    "${clean[@]}" "$contents/Helpers/harper-ls" --version
fi
"${clean[@]}" "$contents/Helpers/uv" --version
"${clean[@]}" "$mount/Setup AXON.command"
hdiutil detach "$mount"
mounted=false
# The installed copy must be self-contained after ejecting the disk.
"${clean[@]}" "$contents/Resources/setup-runtime.sh"
python="$home/Library/Application Support/AXON/runtime-313/bin/python"
"${clean[@]}" "$python" -I - <<'PY'
import sys
from ipykernel.kernelspec import make_ipkernel_cmd
from jupyter_client import KernelManager

manager = KernelManager(transport="ipc", ip="axon-test")
manager.kernel_spec.argv = make_ipkernel_cmd(executable=sys.executable)
manager.start_kernel()
try:
    client = manager.blocking_client()
    client.start_channels()
    client.wait_for_ready(timeout=45)
    result = client.execute_interactive(f"""
import sys, torch
assert sys.executable == {sys.executable!r}
x = torch.tensor(3., requires_grad=True)
(x*x).backward()
assert x.grad.item() == 6
print("Installed kernel passed", sys.version, torch.__version__)
""", timeout=60)
    assert result["content"]["status"] == "ok", result
finally:
    manager.shutdown_kernel(now=True)
PY

if [[ "${1:-}" == --no-metal ]]; then
    echo "No Metal device. Native launch still needs a Mac with a GPU." >&2
    exit 0
fi
"${clean[@]}" "$python" -I - <<'PY'
from pathlib import Path
import nbformat

book = nbformat.read("examples/classical_ml.ipynb", as_version=4)
marker = str(Path.cwd() / "unexpected-execution")
book.cells.insert(0, nbformat.v4.new_code_cell(f"open({marker!r}, 'x').close()"))
nbformat.write(book, "lesson.ipynb")
PY
cp lesson.ipynb original.ipynb
"${clean[@]}" AXON_SMOKE_SECONDS=6 "$contents/MacOS/AXON" "$work/lesson.ipynb" 2>&1 | tee launch.log
grep -q 'First frame callback' launch.log
test ! -e unexpected-execution
cmp original.ipynb lesson.ipynb
for test in RUN PLOTS; do
    "${clean[@]}" AXON_HOME="$work/profile-$test" AXON_SMOKE_SECONDS=180 "AXON_${test}_TEST=1" \
        "$driver/MacOS/AXON" "$work/project" 2>&1 | tee "$test.log"
done
grep -q 'AXON UI PASS' RUN.log
grep -q 'AXON PLOTS PASS' PLOTS.log
