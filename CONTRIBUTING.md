# Development

Use a recent stable Rust and uv. Read [AGENTS.md](AGENTS.md), [the design](docs/architecture.md) and [the test record](PROGRESS.md). Run from the checkout root.

## Branches and pull requests

`main` is the default branch and represents stable AXON. `dev` is the permanent branch for features, bug fixes, experiments and integration. Send contributor pull requests to `dev`. The upstream `dev` branch is the source of release pull requests to `main`.

```mermaid
flowchart LR
    A[Fork dev or work on upstream dev] --> B[Push to dev or open a pull request to dev]
    B --> C[Linux, Windows and macOS CI]
    C --> D[Update the Cargo version on dev]
    D --> E[Open dev to main pull request]
    E --> F[Pass CI and merge with a merge commit]
    F --> G[Build and verify all stable packages]
    G --> H[Publish the complete GitHub Release]
    H --> I[Merge main back into dev]
    I --> B
```

Fork AXON on GitHub, then clone your fork. Replace `YOUR_GITHUB_LOGIN` with your account name.

```sh
git clone https://github.com/YOUR_GITHUB_LOGIN/AXON.git
cd AXON
git remote add upstream https://github.com/karthik132007/AXON.git
git fetch upstream dev
git switch --create dev --track upstream/dev
```

If `dev` already exists locally, run `git switch dev` instead of creating it. Before starting work or updating a pull request, sync your local branch and push it to your fork.

```sh
git switch dev
git fetch upstream dev
git merge --no-edit upstream/dev
git push origin dev
```

Commit changes with a short imperative subject, for example `Fix notebook tab save prompts`. Use the body to explain why the change is needed and how you tested it. On GitHub, open a pull request with `karthik132007/AXON` `dev` as the base and your fork’s `dev` as the head. Describe behavior changes, include the checks you ran and report any platform gaps. `main` accepts release promotions from upstream `dev`, so a direct contributor PR to `main` fails the branch-policy check.

GitHub Actions runs `AXON CI` on upstream `dev` pushes and pull requests targeting `dev` or `main`. The check requires the Linux, Windows and macOS jobs to pass. CI covers formatting, lint, Rust and Python tests, platform builds, packaging, and available native workflows. Harper’s real-server and writing checks are opt-in local checks. Fork PRs use a read-only workflow token.

## Build and test locally

### Linux

Install the Rust, uv and native packages in the [Arch Linux prerequisites](GUIDE.md#arch-linux-prerequisites). For formatting, add `rustfmt` and `clippy` to your stable toolchain when using rustup. Use a temporary notebook copy for manual editing and smoke fixtures.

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

Use `cargo fmt --all` for Rust and `.venv/bin/ruff format python` for Python. Keep Clippy, Ruff and ty checks passing. Follow the repository’s module boundaries for GPUI presentation, notebook transforms and kernel code. Use isolated Python environments for dependency changes and test commands.

### macOS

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

### Windows x64

Use native x64 MSVC Rust with `rustfmt` and `clippy`, Visual Studio Build Tools with the C++ workload and Windows SDK, Git for Windows, uv and PowerShell 7.3 or newer. Run the following in PowerShell from the checkout root.

```powershell
./scripts/setup-windows.ps1
cargo fmt --all --check
cargo clippy --locked --workspace --all-targets --all-features -- -D warnings
cargo test --locked --workspace
.venv/Scripts/ruff.exe format --check python
.venv/Scripts/ruff.exe check python
.venv/Scripts/ty.exe check --python .venv python/*.py
.venv/Scripts/python.exe -m pytest -q python
cargo build --release --locked
```

Run Bash-based desktop smokes with Git Bash and a native display. Run `./scripts/smoke-chooser.ps1` from PowerShell for the Windows picker. The standalone Setup build additionally needs the reviewed x64 uv wheel pinned in [ci.yml](.github/workflows/ci.yml). Only the disposable GitHub-hosted runner runs `./scripts/build-setup.ps1 -CheckInstall`, which installs, repairs and removes a machine-wide MSI. When switching released installer versions, uninstall the existing AXON installer first. In-place upgrades across versions still need validation.

## Maintainer releases

Work from the upstream clone (`origin` points to `karthik132007/AXON`). Keep both branches permanently and use ordinary merges to synchronize them. Use the GitHub CLI for the PR command or open the same PR in GitHub’s web interface.

```sh
git switch dev
git pull --ff-only origin dev
# Edit [package].version in Cargo.toml and update the changelog.
cargo update --workspace
./scripts/test.sh
cargo build --release --locked
git add Cargo.toml Cargo.lock CHANGELOG.md
git commit -m "Prepare AXON 0.2.0"
git push origin dev
gh pr create --repo karthik132007/AXON --base main --head dev --fill
```

Use `MAJOR.MINOR.PATCH` with no suffix. Increment the major for breaking stable changes, the minor for compatible features, and the patch for compatible fixes. The Windows MSI format limits these components to 255, 255 and 65535 respectively. Update the version only for a release. Wait for `AXON CI` on the promotion PR, then choose **Create a merge commit**. Keep `dev` after merging.

Merging an upstream `dev` pull request into `main` triggers **Stable release**. Direct pushes and unmerged PRs skip publication. The workflow checks the Cargo version against Git tags and GitHub Releases. An already published current version skips packaging. Downgrades and conflicting tags fail. A new version reruns platform validation at the exact merged commit, then publishes a draft as Latest only after verifying the complete asset set and each SHA-256 on GitHub. GitHub generates the release notes and Actions creates the commit-bound `vMAJOR.MINOR.PATCH` tag. No PAT or signing secrets are currently required. The Windows Setup executable is unsigned and Apple Silicon uses the existing ad-hoc signatures. CI cannot exercise native UI on a macOS runner without Metal. The DMG and installer retain their experimental platform status.

The latest release exposes these fixed filenames under `https://github.com/karthik132007/AXON/releases/latest/download/`.

| Platform | Files |
| --- | --- |
| Windows x64 | `AXON-windows-x64-setup.exe`, `AXON-windows-x64.zip` |
| Linux x64 | `AXON-linux-x64.AppImage`, `AXON-linux-x64.tar.gz`, `AXON-linux-x64.pkg.tar.zst` (Arch Linux) |
| Apple Silicon macOS | `AXON-macos-arm64.dmg` |
| Checksums | `SHA256SUMS` |

On Arch Linux, install `squashfs-tools` alongside the existing packaging dependencies and run `./scripts/check-linux-release.sh --packages-only`. The AppImage uses the same native binary and tracked examples as the archive. It requires compatible host libraries and a separately selected Python environment. Run `chmod +x AXON-linux-x64.AppImage` after downloading, then launch `./AXON-linux-x64.AppImage`. Add `--appimage-extract-and-run` if FUSE is unavailable.

After merging the promotion, synchronize `dev` even if development has advanced since the release PR opened.

```sh
git switch dev
git pull --ff-only origin dev
git fetch origin main
git merge --no-edit origin/main
git push origin dev
```

If a build or publication fails, inspect the **Stable release** run’s logs. Use **Re-run failed jobs** for transient errors. Use **Re-run all jobs** if the retained artifacts expired or need rebuilding. A rerun for the same commit can resume its draft and tag. A code fix goes through `dev` and a new promotion. If the failed attempt owns a draft or tag for the older commit, use a new version for the fix. Keep existing tags bound to their original commits. Native host cancellations require a successful retry before a release can publish.

### Repository settings

Apply these settings as a repository administrator after the first `AXON CI` check is visible in GitHub.

1. In **Settings → General**, set the default branch to `main`, enable **Allow merge commits**, and clear **Automatically delete head branches**.
2. In **Settings → Rules → Rulesets**, create an **Active** branch ruleset targeting `main` with an empty bypass list. Enable **Restrict deletions**, **Block force pushes**, **Require a pull request before merging**, and **Require status checks to pass**. Set required approvals to `0`, allow the **Merge** method, and add the **AXON CI** status check from GitHub Actions. Enable **Require branches to be up to date before merging**. Leave linear history off so merge commits are possible.
3. Create a second **Active** branch ruleset targeting `dev` with an empty bypass list. Enable **Restrict deletions** and **Block force pushes**. Leave the PR and required-status rules off to allow maintainer pushes to `dev`. GitHub still accepts contributor PRs targeting it.
4. In **Settings → Actions → General**, keep default workflow permissions read-only and fork PR write-token settings disabled where shown. Permit the actions referenced by the workflows. The publication job requests its own `contents: write` token on upstream `main`.

## Application icon

The toolbars and Linux desktop use `assets/axon.svg`. After editing it, regenerate the Windows icon with librsvg and ImageMagick. Keep resource ID 1 in `axon.rc` so GPUI can load it from the executable.

```sh
rsvg-convert -w 1024 assets/axon.svg | magick png:- -define icon:format=png -define icon:auto-resize=256,128,64,48,40,32,24,20,16 assets/axon.ico
```
