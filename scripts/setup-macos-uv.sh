#!/usr/bin/env bash
set -euo pipefail
cd "$(dirname "$0")/.."
[[ "$(uname -s)-$(uname -m)" == Darwin-arm64 ]] || { echo "Apple Silicon required" >&2; exit 1; }
mkdir -p target/tools
work=$(mktemp -d target/tools/uv.XXXXXXXX)
trap 'rm -rf "$work"' EXIT
# Finder has no dependency on Homebrew, a developer PATH or system Python.
wheel=uv-0.12.21-py3-none-macosx_11_0_arm64.whl
sha=eb4f75e8ed770e1f142e03a134b9507e7f4710c4b2cec385d4bf8c5810a91094
verify() {
    printf '%s  %s\n' "$sha" "$1" | shasum -a 256 --check --status
}
if [[ ! -f "target/tools/$wheel" ]] || ! verify "target/tools/$wheel"; then
    curl -fL --retry 2 "https://files.pythonhosted.org/packages/66/72/389b430ec12bd15547d4d3641622479cbf7a5c94af0ffb14fee2ed58f891/$wheel" -o "$work/$wheel"
    verify "$work/$wheel" || { echo "uv checksum mismatch" >&2; exit 1; }
    mv "$work/$wheel" target/tools/
fi
unzip -p "target/tools/$wheel" 'uv-*.data/scripts/uv' > "$work/uv"
chmod 755 "$work/uv"
for license in APACHE MIT; do
    unzip -p "target/tools/$wheel" "uv-*.dist-info/licenses/LICENSE-$license" > "$work/uv-$license.txt"
done
mv "$work/uv" "$work"/uv-*.txt target/tools/
target/tools/uv --version
