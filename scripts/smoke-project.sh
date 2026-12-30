#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
cargo build --locked --features ui-smoke
# Use the workspace filesystem. Some Linux desktops disable Trash on /tmp.
run_dir=$(mktemp -d "$PWD/target/project-test.XXXXXXXX")
if [[ "$(uname -s)" == Darwin ]]; then
    # Finder Trash is not redirected by XDG_DATA_HOME. Opt in to the final
    # confirmation with AXON_TEST_TRASH=1 on a disposable profile.
    export TMPDIR="$run_dir"
elif command -v gio >/dev/null; then
    export XDG_DATA_HOME="$run_dir/data" GIO_USE_VFS=local AXON_TEST_TRASH=1 TMPDIR="$run_dir"
    mkdir -p "$XDG_DATA_HOME"
fi
export AXON_HOME="$run_dir/settings" AXON_PROJECT_TEST=1
target/debug/axon "$run_dir" 2>&1 | tee "$run_dir/project.log"
grep -q 'AXON PROJECT PASS' "$run_dir/project.log"
AXON_SETTINGS_REOPEN=1 target/debug/axon "$run_dir" 2>&1 | tee "$run_dir/reopen.log"
grep -q 'AXON SETTINGS REOPEN PASS' "$run_dir/reopen.log"
