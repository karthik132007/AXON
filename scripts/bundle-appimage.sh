#!/usr/bin/env bash
# Build from the allowlisted portable archive, never a developer's install tree.
set -euo pipefail
cd "$(dirname "$0")/.."
work=$(mktemp -d "$PWD/target/appimage.XXXXXXXX")
trap 'rm -rf "$work"' EXIT
version=20251108
digest=2fca8b443c92510f1483a883f60061ad09b46b978b2631c807cd873a47ec260d
runtime="target/tools/runtime-x86_64-$version"
mkdir -p target/tools
if [[ ! -f "$runtime" ]]; then
    curl -fL --retry 3 "https://github.com/AppImage/type2-runtime/releases/download/$version/runtime-x86_64" -o "$work/runtime"
    printf '%s  %s\n' "$digest" "$work/runtime" | sha256sum -c -
    mv "$work/runtime" "$runtime"
fi
printf '%s  %s\n' "$digest" "$runtime" | sha256sum -c -

app="$work/AppDir"
mkdir "$app"
tar xzf target/dist/axon-linux-x86_64.tar.gz -C "$app" \
    --transform='s|^axon-linux-x86_64/|usr/|' \
    axon-linux-x86_64/{bin/axon,lib/axon/harper-ls,LICENSE} \
    --wildcards 'axon-linux-x86_64/share/*'
ln -s usr/bin/axon "$app/AppRun"
ln -s usr/share/applications/axon.desktop "$app/axon.desktop"
ln -s usr/share/icons/hicolor/scalable/apps/axon.svg "$app/axon.svg"
ln -s axon.svg "$app/.DirIcon"

image=AXON-linux-x64.AppImage
mksquashfs "$app" "$work/root.squashfs" -noappend -all-root -comp zstd -no-progress
cat "$runtime" "$work/root.squashfs" > "$work/$image"
chmod 755 "$work/$image"
(
    cd "$work"
    "./$image" --appimage-extract > /dev/null
    diff -qr --no-dereference AppDir squashfs-root
    test -x squashfs-root/AppRun
    test -s squashfs-root/axon.desktop
    test -s squashfs-root/.DirIcon
)
mv "$work/$image" target/dist/
