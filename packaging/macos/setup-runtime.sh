#!/bin/bash
# Explicit, per-user setup. Never install packages on notebook open.
set -euo pipefail
cd "$(dirname "$0")"
uv="$PWD/../Helpers/uv"
venv="${HOME:?}/Library/Application Support/AXON/runtime-313"
python="$venv/bin/python"
if [[ ! -e "$venv" && ! -L "$venv" ]]; then
    "$uv" venv --no-config --no-project --managed-python --python 3.13 "$venv"
fi
if [[ -L "$venv" || ! -f "$venv/pyvenv.cfg" || ! -x "$python" ]]; then
    echo "Expected an AXON virtual environment at $venv" >&2
    exit 1
fi
"$python" -I -c '
import pathlib, sys
assert sys.version_info[:2] == (3, 13) and sys.prefix != sys.base_prefix
assert pathlib.Path(sys.prefix).samefile(sys.argv[1])
' "$venv"
"$uv" pip install --no-config --python "$python" -r pyproject.toml --extra lens
"$uv" pip install --no-config --python "$python" --no-deps --group pyproject.toml:pyrefly
"$python" -I -c 'import ipykernel, jupyter_client, matplotlib, sklearn, torch'
"$venv/bin/pyrefly" --version
echo "AXON is ready. Open AXON.app to start."
