#!/usr/bin/env bash
# Build the Apple Silicon development image. Developer ID signing is a release step.
set -euo pipefail
cd "$(dirname "$0")/.."
if [[ "$(uname -s)-$(uname -m)" != Darwin-arm64 ||
      "$(rustc -vV | sed -n 's/^host: //p')" != aarch64-apple-darwin ]]; then
    echo "Build this image on an Apple Silicon Mac with native Rust." >&2
    exit 1
fi
dist="$PWD/target/dist"
mkdir -p "$dist"
work=$(mktemp -d "$dist/macos.XXXXXXXX")
trap 'rm -rf "$work"' EXIT
app="$work/image/AXON.app"
contents="$app/Contents"
res="$contents/Resources"
mkdir -p "$contents/MacOS" "$contents/Helpers" "$res/licenses" "$work/AXON.iconset"
cp packaging/macos/Info.plist "$contents/"
version=$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml)
plutil -insert CFBundleShortVersionString -string "$version" "$contents/Info.plist"
plutil -insert CFBundleVersion -string "$version" "$contents/Info.plist"
export MACOSX_DEPLOYMENT_TARGET
MACOSX_DEPLOYMENT_TARGET=$(plutil -extract LSMinimumSystemVersion raw "$contents/Info.plist")

# Compile against the same pristine lessons that ship on disk. Some are
# embedded with include_bytes! and the user's working copies may be edited.
mkdir -p "$work/source/python"
git archive HEAD examples | tar xf - -C "$work/source"
export AXON_EXAMPLES_DIR="$work/source/examples"
cp -R Cargo.toml Cargo.lock build.rs axon.rc src crates assets "$work/source/"
cp python/*.py "$work/source/python/"
cargo rustc --locked --release --bin axon --manifest-path "$work/source/Cargo.toml" \
    --target-dir "$PWD/target" -- "--remap-path-prefix=$work/source=."
install -m755 target/release/axon "$contents/MacOS/AXON"
cp -R "$AXON_EXAMPLES_DIR" "$res/examples"
cp python/pyproject.toml "$res/"
cp LICENSE assets/fonts/{OFL,AUTHORS}.txt assets/licenses/{Alacritty-APACHE,Symbols-MIT,Harper-APACHE}.txt "$res/licenses/"
install -m755 packaging/macos/setup-runtime.sh "$res/"
./scripts/setup-harper.sh
install -m755 target/tools/harper-ls "$contents/Helpers/"

./scripts/setup-macos-uv.sh
install -m755 target/tools/uv "$contents/Helpers/"
cp target/tools/uv-{APACHE,MIT}.txt "$res/licenses/"

swift packaging/macos/icon.swift assets/axon.svg "$work/AXON.iconset"
iconutil -c icns "$work/AXON.iconset" -o "$res/AXON.icns"
for tool in "$contents"/Helpers/*; do
    codesign --force --timestamp=none --sign - "$tool"
done
codesign --force --timestamp=none --sign - "$app"
codesign --verify --deep --strict "$app"
ln -s /Applications "$work/image/Applications"
cp packaging/macos/Install.txt "$work/image/"
install -m755 "packaging/macos/Setup AXON.command" "$work/image/"
name=AXON-macos-arm64.dmg
hdiutil create -volname AXON -srcfolder "$work/image" -format UDZO "$work/$name"
hdiutil verify "$work/$name"
mv "$work/$name" "$dist/"
cd "$dist"
shasum -a 256 "$name" > "$name.sha256"
shasum -a 256 -c "$name.sha256"
