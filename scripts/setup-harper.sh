#!/usr/bin/env bash
# Install a verified, private copy of the same stdio server used by zed-extensions/harper.
set -euo pipefail
cd "$(dirname "$0")/.."
version=3.4.0
platform="$(uname -s)-$(uname -m)"
checksum=(sha256sum)
case "$platform" in
    Linux-x86_64)
        target=x86_64-unknown-linux-gnu
        digest=d80ca6f932ee04e9bebf41b9089cad472a64978ed45d7e01283d872346e6ed70 ;;
    Linux-aarch64)
        target=aarch64-unknown-linux-gnu
        digest=35ea7d28a9eb0959c804278275c6d87b4e1c4726a8255a50cfb8a88d5f1e3ed2 ;;
    Darwin-arm64)
        target=aarch64-apple-darwin
        checksum=(shasum -a 256)
        digest=6ea895b1841801ef93a6fa9bef29c91c287decdd1d5c6b3a073698b2d8d255c1 ;;
    Darwin-x86_64)
        target=x86_64-apple-darwin
        checksum=(shasum -a 256)
        digest=68096a477c85ab4e9ce25b00fcc9b52ed4209d81ca1687e631742e4739421dbc ;;
    *) echo "Install harper-ls on PATH for $platform" >&2; exit 1 ;;
esac
mkdir -p target/tools
# Preserve existing Linux caches while keeping the Darwin archives separate.
archive="target/tools/harper-ls-$version-${target%-unknown-linux-gnu}.tar.gz"
verify() {
    printf '%s  %s\n' "$digest" "$1" | "${checksum[@]}" --check --status
}
work=$(mktemp -d target/tools/download.XXXXXXXX)
trap 'rm -rf "$work"' EXIT
if [[ ! -f "$archive" ]] || ! verify "$archive"; then
    curl -fL --retry 2 "https://github.com/Automattic/harper/releases/download/v$version/harper-ls-$target.tar.gz" -o "$work/server.tar.gz"
    verify "$work/server.tar.gz" || { echo "Harper checksum mismatch" >&2; exit 1; }
    mv "$work/server.tar.gz" "$archive"
fi
tar -xzf "$archive" -C "$work" harper-ls
chmod 755 "$work/harper-ls"
mv "$work/harper-ls" target/tools/harper-ls
