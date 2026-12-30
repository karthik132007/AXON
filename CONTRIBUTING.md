# Development

Use a recent stable Rust and uv. Read [AGENTS.md](AGENTS.md), [the design](docs/architecture.md) and [the test record](PROGRESS.md). Run from the checkout root.

```sh
./scripts/setup.sh
./scripts/dev.sh examples/mlp.ipynb
./scripts/test.sh
./scripts/build.sh
./scripts/smoke.sh
./scripts/smoke-edit.sh
./scripts/smoke-scroll.sh
./scripts/smoke-project.sh
./scripts/smoke-git.sh
./scripts/smoke-plots.sh
./scripts/smoke-chooser.sh
AXON_TEST_SHELL=/usr/bin/fish ./scripts/smoke-terminal.sh
.venv/bin/python scripts/profile.py
./scripts/bundle.sh
```

The main test script checks formatting, workspace compilation, Clippy with warnings denied, Rust tests, Ruff, ty and pytest. The bridge tests require local Unix sockets and CPU PyTorch. The smoke script requires a working native display. It builds a test-only driver, creates a temporary notebook, drives GPUI, validates the result with nbformat and checks kernel exit. Set `AXON_JUPYTER_TEST_PYTHON` to the path of a Python interpreter with jupyter_server installed to also verify the saved code, result and image through Jupyter Server. The scroll smoke checks full-width layout, wheel input, caret visibility and wrapping after resizing. It uses a generated 42-line cell by default. For the BatchNorm fixture, point AXON_NOTEBOOK_FIXTURES at a temporary directory containing a copy of mlp_batchnorm.ipynb with its 42-line code cell. The project smoke script creates temporary folders and tests the Explorer, file tabs, workspace search, shortcuts and settings. The chooser smoke uses a private D-Bus session with a test portal. It requires dbus-run-session and the system Python bindings for D-Bus and GLib. The plots smoke creates a disposable uv environment with Python 3.13 and the notebook plotting packages. It needs a populated cache or network access. It tests the interpreter selection, a real kernel, both charts, coordinates, export and nbformat validation. The terminal smoke script opens the MLP example, types a working-directory command, splits the panel, checks both PTYs, exercises settings in an isolated directory and exits. Run it in a trusted checkout with a trusted shell. The profiling script generates its own fixtures. Record the display backend, build type, GPU and sample window with any performance numbers.

Do not add a notebook to CI which imports private data, calls external services or installs packages. Keep code execution opt-in. Pass structured JSON over the bridge, avoid Python repr of arbitrary objects and test dispatch against an uninstrumented reference. Keep graph and gradient data independent of the live autograd graph. Recheck compatibility before updating the pinned GPUI release or lockfile.

## macOS

On Apple Silicon, install the Apple Command Line Tools and native stable Rust with rustfmt and Clippy. The following commands use the same private uv executable as the DMG.

```sh
./scripts/setup-macos-uv.sh
export PATH="$PWD/target/tools:$PATH"
./scripts/setup.sh
./scripts/test.sh
cargo test --locked --workspace -- --ignored
./scripts/smoke-chooser.sh
./scripts/bundle-macos.sh
./scripts/check-macos-release.sh
```

The chooser check opens two native panels. Press **⌘⇧G** and enter the printed folder in the first panel and the printed file in the second. The test verifies both paths. The Linux chooser uses D-Bus. On a disposable Mac account, `AXON_TEST_TRASH=1 ./scripts/smoke-project.sh` also sends one generated file to Finder Trash. Use `AXON_TEST_SHELL=/bin/zsh` for the terminal check.

The image and SHA-256 file appear in `target/dist`. Packaging compiles against the tracked examples at HEAD. The release check mounts the image read-only, installs into a temporary home with only system tools on PATH, ejects it and repeats setup. It tests a real IPC kernel, an unchanged notebook after app launch, and a separate GPUI test executable using the installed interpreter and helpers. CI explicitly reports a missing Metal device and uses `--no-metal` to limit the release check to installation and kernel execution. Timed UI smoke builds keep laying out covered windows when AppKit suspends display callbacks.

For distribution outside development, sign nested helpers and then the app with a Developer ID Application identity, hardened runtime and a secure timestamp. Verify the signed payload, sign the disk image, submit it with `xcrun notarytool`, staple the accepted ticket and test the downloaded image on a fresh Mac with Gatekeeper enabled. Follow [Apple’s notarization guidance](https://developer.apple.com/documentation/security/notarizing-macos-software-before-distribution). CI uses ad-hoc signatures and has no signing credentials.

## Application icon

The toolbars and Linux desktop use `assets/axon.svg`. After editing it, regenerate the Windows icon with librsvg and ImageMagick. Keep resource ID 1 in `axon.rc` so GPUI can load it from the executable.

```sh
rsvg-convert -w 1024 assets/axon.svg | magick png:- -define icon:format=png -define icon:auto-resize=256,128,64,48,40,32,24,20,16 assets/axon.ico
```
