#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
cargo build --locked --features ui-smoke
work=$(mktemp -d)
export AXON_HOME="$work/settings" AXON_PROJECT_TEST=1 AXON_CHOOSER_DIR="$work/chooser"
mkdir "$AXON_CHOOSER_DIR"
printf 'Chooser test\n' > "$AXON_CHOOSER_DIR/README.md"
if [[ "$(uname -s)" == Darwin ]]; then
    echo "Use Command-Shift-G in each native panel. Choose this folder, then this file:"
    echo "$AXON_CHOOSER_DIR"
    echo "$AXON_CHOOSER_DIR/README.md"
    AXON_SMOKE_SECONDS="${AXON_SMOKE_SECONDS:-180}" target/debug/axon "$work" 2>&1 | tee "$work/chooser.log"
    grep -q "AXON CHOOSER PASS" "$work/chooser.log"
    exit
fi
dbus-run-session -- bash -eu -c '
    /usr/bin/python scripts/test-chooser.py &
    server=$!
    trap "kill $server" EXIT
    for i in {1..100}; do
        if [[ -e "$AXON_CHOOSER_DIR/ready" ]]; then break; fi
        sleep .05
    done
    test -e "$AXON_CHOOSER_DIR/ready"
    target/debug/axon "$1"
' axon-test "$work" 2>&1 | tee "$work/chooser.log"
grep -q "AXON CHOOSER PASS" "$work/chooser.log"
