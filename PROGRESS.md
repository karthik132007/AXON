# AXON 0.2.0 development report

This local development release runs on the tested Arch Linux desktop. It is suitable for evaluating real notebooks on copies of your files. The complete research IDE described in the brief remains unfinished.

## Microsoft Store x64 candidate

- Built the AXON 0.2.0 Store variant on Linux for x86_64-pc-windows-gnu. Microsoft's schema-validating MSIX SDK packed and unpacked version 1.2.0.0 with the expected family `RoviumLabs.AxonIDE_nagnsjdg51w06`. The unsigned file was 329,838,971 bytes. All 21,150 files matched, including eight notebooks from HEAD. All 32,961 SHA-256 blocks passed verification. The local candidate's SHA-256 is `b268ebcfdc25976f0716466cb3ce71a147c84a6f9cf66e94054efa666a6cf427`.
- The CPU PyTorch 2.16 wheel referenced a missing runtime DLL. The pinned 2.10.0+cpu payload passed a Visual C++ import check against Desktop 14.0.33321.0. With those framework DLLs available under Wine, the Windows runtime smoke passed uv environment creation, interpreter write guards, Pyrefly and Ruff probes, a real Jupyter kernel, CPU backward, cmd child output and a temporary notebook round trip. The kernel reported unencrypted local loopback TCP.
- Linux passed the locked release build, strict Clippy, 66 Rust tests (one ignored), 103 Python tests including plain and instrumented gradients, 11 release tests and edit, project, chooser, terminal and plots smoke checks. The Store workflow passed actionlint.
- Wine could not resolve GPUI fonts and its Windows SDK MakeAppx probe stopped at unimplemented Windows APIs. Native MSVC CI, installed activation, shell and file handling under package identity, upgrade, uninstall, WACK and Partner Center validation remain pending. See the [manual procedure](docs/microsoft-store.md). No submission or publication was attempted.

## GitHub Actions

[PR #17](https://github.com/karthik132007/AXON/pull/17) passed Linux and Windows in [run 52988155506](https://github.com/karthik132007/AXON/actions/runs/52988155506). Apple Silicon Clippy rejected a redundant boolean in the disk image updater. An isolated check with that branch enabled reproduced the error before the fix and passed both mode assertions afterward. Local strict Clippy, 66 Rust tests (one ignored), 11 release tests and macOS shell syntax checks passed. The release pipeline now uses the tested ZIP and Setup directly and omits explicit code signing on both platforms. Hosted validation of the changes and a fresh Mac launch remain pending.

## 0.2.0 update checks

- Local Linux validation passed the locked release build, strict Clippy, 66 Rust tests (one ignored) and 11 release tests. Updater tests cover stable version ordering, asset origin, SHA-256 and file size. The release tests cover a delayed draft appearing after creation.
- A Windows upgrade from an earlier updater-enabled version, macOS disk image replacement and Arch package authorization still need end-to-end testing. Windows v0.2.0 is unsigned.

## Two-branch CI and stable releases

- The first v0.1.0 release attempt stopped at macOS workspace search. A parallel check also expected an offscreen cell editor on a 497-pixel viewport. The smoke tests now wait for search results and scroll the next cell into view. Linux project, settings reopen and scroll tests passed locally, including 497- and 682-pixel viewports. The next hosted macOS check passed the Metal smoke tests and advanced to DMG packaging.
- The Linux runner verified AppImage extraction but failed the Arch dependency check for `gcc-libs`. CI now installs the declared runtime package explicitly before invoking makepkg.
- A promotion PR cancels a running push check for its head SHA. Release planning cancels that PR’s checks before rebuilding the merged commit in a separate concurrency group.

- Upstream `dev` pushes and PRs to `dev` or `main` run the platform checks. The stable workflow checks the exact merge commit of an upstream `dev` PR merged into `main`. A new Cargo version requires the Windows installer and ZIP, Apple Silicon DMG, Linux AppImage, tarball and Arch package before publication as Latest.
- The locked Linux release build, 66 Rust tests (one ignored), 103 Python tests and 10 simulated release tests passed. All three Linux packages passed SHA-256 verification. The 38,238,712-byte x64 AppImage extracted with a matching payload and displayed its first frame in extract-and-run mode on Arch Linux. The temporary notebook remained unchanged. This host lacks /dev/fuse, so mounted launch remains unverified.
- Workflow YAML and actionlint passed with a targeted exception for GitHub's `concurrency.queue` key, which actionlint 1.7.12 does not recognize. Native hosted validation of these workflow changes and the first stable publication remain open. Administrator ruleset instructions are in [CONTRIBUTING.md](CONTRIBUTING.md#repository-settings).

## Apple Silicon

Local checks for [#7](https://github.com/karthik132007/AXON/issues/7) on 2026-12-29 used an Apple M2, macOS 27.3, Rust 1.101.0, CPython 3.13.15 and PyTorch 2.16.0.

- The locked arm64 release built and launched. `scripts/test.sh` passed formatting, Clippy, 67 Rust tests and 104 Python tests. The opt-in real Harper 3.4.0 test brought the Rust total to 68. The notebook tests covered concurrent writers, interrupted replacement and recovery.
- A real Jupyter kernel reproduced an MPS dropout RNG change during Pre-flight. Forking the MPS generator fixed it. The regression test checks the original model and generator after Pre-flight and compares Lens backward gradients against plain PyTorch on CPU and MPS.
- All 11 desktop smoke scripts passed, including 14 notebook stages, 10 ML stages, live detach and reopen, two plot exports, Pyrefly, Harper, Git, zsh splits, recovery, editing, scrolling and settings. When macOS stopped presenting covered windows, timed smoke builds drove GPUI layout offscreen. A separate visible native picker test chose a temporary folder and its README and logged `AXON CHOOSER PASS`. Explorer moved a generated file to Finder Trash without gio.
- A repeat run exposed stale Pre-flight dropdown coordinates in the smoke driver. With the last menu delay reduced to 1 ms for diagnosis, the old driver clicked 42 pixels above the IDs entry. After refreshing layout before measuring click targets, all 17 accelerated picker cycles and the remaining notebook stages passed.
- In a clean checkout, a custom zsh alias replaced `ls` and the test PATH lacked a global `python` command. With a temporary `ZDOTDIR` and the checkout's virtual environment on PATH, three consecutive zsh split-pane checks passed. This setup applies only to the macOS test.
- The disk image mounted read-only. A fresh temporary home with a system-only PATH installed the packaged runtime, repeated setup after eject and ran a real IPC kernel. The release app drew its first frame and left the example unchanged. A separate test build exercised notebook execution and project uv environments using the installed interpreter and helpers. The installer uses verified uv 0.12.21 after an older uv release repeatedly timed out fetching Python.
- Before setup, the installed app now points to `Setup AXON.command` instead of showing a generic Pyrefly error. Opening a two-cell test notebook created no runtime and ran no cells. After setup, Shift-Return, Command-Return and Command-S in the release app produced an MPS gradient of 6 for x² at x = 3 and a second result of 42. Reopening in another profile displayed both results offline. The notebook bytes and execution marker were unchanged on reopen.
- The editor test reproduced a missing close prompt on Command-Q. Quit now uses the window-close checks, and Escape keeps the unsaved edit. A separate 1.05-second delay in a disposable checkout reproduced a stale Markdown read seen in Windows CI. Waiting for the save to complete passed twice with the delay and three times at normal speed.
- The Intel target passed a locked all-target, all-feature Rust cross-check and linked an x86_64 Mach-O executable. With macOS 15 and Python 3.13, uv resolved wheels for the notebook dependencies and Pyrefly, but found no Intel wheel for Lens's `torch>=2.5`. The same Lens resolution passed on arm64. No Intel executable was run.
- In two Windows checks, both picker submissions completed but stderr stayed open after AXON exited. Both jobs reported a surviving Harper process during cleanup. Opening the same README on macOS started Harper with default settings. Setting `harper = false` prevented startup. Only the Windows picker test now sets this in its temporary profile. The separate writing test still exercises Harper.
- Outstanding checks include a fresh physical Mac and Gatekeeper installation. An isolated home on the development Mac does not test those conditions.

## Beta preparation · 2026-12-29

CI fixes for the environment tests and Windows chooser (#6). On Linux, `scripts/test.sh` passed Clippy, 63 Rust tests (one ignored) and 102 Python tests. The private-bus chooser passed both selections. PowerShell 7.7.1 compiled the helper and simulated Win32 controls passed process, label and selection checks. Native Windows picker and packaging results are pending.

Adapted Pyrefly discovery and timeout recovery from [PR #11](https://github.com/karthik132007/AXON/pull/11). On Linux, 51 tool, Lens and bridge tests passed, including real kernels and plain PyTorch gradient comparisons. Windows path and timeout behavior was simulated. Native Windows verification remains open.

- Removed Visualize beside Pre-flight. Offline `cargo check --locked` and formatting checks passed. Source checks confirmed Pre-flight, Live training and the Visualize shortcut remain. The updated toolbar has not been inspected in a running window.
- Local Linux candidates only. The locked release build and `scripts/test.sh` passed 61 Rust tests with one ignored and 97 Python tests, including real kernels and gradient comparisons. The Rust run with Harper enabled passed all 62. Native recovery, private-bus chooser, editing, project, settings reopen and plot checks passed. The project smoke now waits for rendered settings bounds and checks each tab transition even with a scratch tab.
- The save regression exits a child after the recovery copy, file preparation, replacement and commit. It models loss of the unsynced rename by restoring the old file and verifying recovery. In 100 consecutive runs the two competing writers produced one save and one recoverable conflict each time. Locks coordinate AXON writers only. This does not prove physical power-loss durability or long-session reliability.
- The Linux archive and Arch build 9 were extracted under isolated prefixes. Eight notebooks matched Git HEAD, Harper 3.4.0 and Pyrefly 1.5.3 ran, and kernels used the portable Python 3.13 and system Python 3.14 respectively. The portable kernel checked a PyTorch gradient. Both apps rendered temporary ML lesson copies without changing them. An isolated pacman database exercised build 8 to 9 and removal with dependency checks skipped and file ownership warnings under fakeroot.
- Initial offline checks used cached NumPy 2.5.5 and locally reconstructed Pyrefly wheels while downloads were pending. The registry downloads later completed, including NumPy 2.6.0 and Pyrefly 1.5.3. The downloaded Pyrefly binary matched the local copy. Use `scripts/check-linux-release.sh` on an Arch desktop to rebuild and check both packages. A clean machine without a warmed dependency cache remains unverified.
- [Windows CI on the previous revision](https://github.com/karthik132007/AXON/actions/runs/52340270384/job/161881509594) failed on an unsupported UI Automation pattern. The picker script now checks capability and can set the native edit control directly. The hosted build is configured to test portable setup, MSI installation, shortcuts, repair and removal even after a picker failure. All seven PowerShell files passed Tree-sitter syntax parsing. These changes still need a Windows run, interactive Setup and upgrade testing. Nothing has been published.

## Windows x64 integration · 2026-12-28

- Adapted the local Windows work from [Vijayapardhu's PR #5](https://github.com/karthik132007/AXON/pull/5) at `f716f46` to the current workspace. Kept the existing caption, icon, settings, search, automatic Lens selection and live dashboard. Colab and Drive remain separate.
- Added local loopback kernel transport, Windows interrupts and virtual environments, console-free background tools, Pyrefly timeouts, Harper paths, math limits, Git path handling, terminal support, starter lessons, portable ZIP and unsigned Setup builds. The Windows CI job now includes kernel and desktop tests and both packaging paths.
- On Linux, the locked Rust workspace passed `cargo check` for `x86_64-pc-windows-msvc` with all targets and features and separately with default binary features. This used Rust 1.100.1, clang-cl and Wine headers. No Windows executable was linked or run.
- `scripts/test.sh` passed 61 Rust tests with one ignored and 97 Python tests, including real kernels, selected environment checks, Unicode, interruption and gradient comparisons with plain PyTorch. The separate run including Harper passed all 62 Rust tests. The Linux release build passed.
- The Linux desktop with the Windows caption preview at scale 1 passed the editor, project and settings reopen, private-bus chooser, temporary uv plot environment, Git, terminal, recovery and live training smokes, plus all 14 notebook smoke stages. The preview exercised outside-click dismissal and settings persistence.
- Verified SHA-256 values for the Windows Harper archive and server and the uv 0.9.30 wheel and executable. PowerShell 7.5.4 parsed all six scripts and Roslyn parsed Setup.cs. A staging check verified the Cargo workspace, icon resources and all eight examples against Git HEAD.
- [First hosted Windows run](https://github.com/karthik132007/AXON/actions/runs/52332651302/job/161855413825) passed the Rust checks and tests, then passed 95 of 97 Python tests. The bridge now closes the history writer before replacing the file and handles Windows EINVAL on a disconnected stdout pipe. Three focused Linux kernel tests passed after the fix. A disconnected run saves its live summary but may lack a separate history snapshot.
- [Second hosted Windows run](https://github.com/karthik132007/AXON/actions/runs/52334277847/job/161860983754) passed 72 Rust tests, all 97 Python tests, editor and plot smokes. The project smoke missed the icon theme selector. It now scrolls the appearance controls into view and uses the rendered row bounds for pointer clicks. The updated project and settings reopen smokes passed in the Linux caption preview.
- [Third hosted Windows run](https://github.com/karthik132007/AXON/actions/runs/52336902894/job/161869936258) passed project, settings reopen, Git and recovery. The runner provided a 710 px notebook viewport. The scroll smoke now checks the available width and opens the sidebar to force reflow on small displays. The Linux caption preview passed with 245 and 405 px scroll offsets and wrapping from 3 to 9 rows. CI reports all failing native scripts together.
- Native file dialogs, GPU readings, installer compilation, elevation, upgrades and uninstall still need verification. Windows Recycle Bin support and code signing are pending.

## Automatic Lens selection · 2026-12-28

- Lens detects scikit-learn imports and qualified references in Python code cells before execution. Mixed notebooks start with scikit-learn. Other notebooks start on Network. Editing the first or last reference updates the view. Explicit inspections and recordings still open their own results.
- On Linux X11 at scale 1, `scripts/smoke-ml.sh` verified the editor changed a fresh notebook from Network to scikit-learn with no kernel, queued task or execution count. All ten stages passed, including a return from Tensor to the regression result after a single execution. The bundled ML example opened offline. All 14 stages of `scripts/smoke.sh` passed.
- `scripts/test.sh` passed 59 Rust tests and 95 Python tests, including real kernels and gradient comparisons with plain PyTorch. A separate run including the optional Harper server passed all 60 Rust tests. The locked release build, all-feature Clippy and the native editor smoke passed. Unit tests covered aliases, mixed imports, source edits, Markdown conversion, undo, redo and kernel reset.
- Detection uses syntax only. It cannot resolve dynamic imports or distinguish a locally defined object called `sklearn` from the package in a qualified reference. Native checks covered Linux X11 only.

## Live training · 2026-12-27

- **Live training** sits between Pre-flight and Plots. **Run & track** executes one selected cell. The chart uses the scalar PyTorch backward target or explicit `axon_live.log` readings, with raw samples, an exponential moving average and a second run aligned by step. Device and host readings cover system activity. Loader wait requires an explicit measurement.
- `scripts/smoke-live.sh` passed on Linux X11 at 1280×800. Two 80-step runs streamed before completion. The test clicked Run & track, quit AXON during the second run, reopened a temporary notebook in a new process, confirmed step 80, clicked Compare and closed the dashboard with Escape. No kernel started on reopen. Visual review confirmed toolbar placement, both curves per run and Linux DRM utilization and VRAM readings.
- The real bridge test observed PyTorch backward targets of 4, 1 and 0.25 and the same final parameter as plain PyTorch. Tests covered NaN and infinity alerts, interruption, kernel death, closing both UI pipes before a file write, a simulated 61-second stall and 5,001 steps with sparse validation. The display retains up to 1,024 sampled points per run.
- `scripts/test.sh` passed with 56 Rust and 95 Python tests. A separate Rust run with the optional Harper server test passed all 57 tests. The locked release build, all-feature Clippy, `scripts/smoke-plots.sh` and `scripts/smoke-edit.sh` passed. The two-process smoke uses the UI smoke build. A separate attempt to drive the release window externally could not interact with a hidden X11 window.
- Reopened runs are read-only and require a saved path and enabled history. Only an active tracked cell can finish after disconnect. Interactive input, queued cells, notebook output after exit and live kernel reattachment are outside this path. Automatic backward counts can differ from optimizer steps. NVIDIA hardware, distributed workloads and GPU synchronization overhead remain unverified.

## Application icon · 2026-12-27

- The approved monochrome A matched the 264 px preview with zero differing pixels. Both toolbar layouts displayed the mark in release builds on Linux. The X11 window reported a 128 × 128 icon and class `axon`. Wayland reported app ID `axon`. KDE resolved the SVG and the local launcher opened AXON.
- The isolated icon changes passed 50 Rust tests with one ignored. The working tree including other local changes passed the locked release build, installation staging with tracked examples, desktop entry validation, `scripts/smoke-project.sh` and `scripts/test.sh` (53 Rust and 89 Python tests passed, one Rust test ignored).
- The Windows build script produced nine icon sizes from 16 to 256 px. LLVM linked them into a test executable under group ID 1. The full Windows application and Explorer display remain untested.

## Pre-flight dropdowns · 2026-12-27

- On a repeat run, the default desktop smoke stopped after stage 4 because the fourth cell had no visible bounds for a simulated click. All 14 stages passed on X11 with `GPUI_X11_SCALE_FACTOR=1`. The cause of the difference remains unverified.
- Five searchable dropdowns use the current kernel's variable list. The list includes up to 1,000 public entries. Type names remains available for other variables. Filtered choices use metadata only, and custom PyTorch modules can appear under both Model and Loss.
- All 14 native Linux smoke stages passed. The test selected five live variables by mouse and keyboard, filtered Labels with a partial name, and checked the registered IDs before training. Visual review covered the open Inputs menu and completed setup in Carbon at 1280×800.
- The locked release build and `scripts/test.sh` passed with 53 Rust tests and 89 Python tests. One Rust test was ignored. Other display scales and platforms were not visually tested.

## Notebook toolbar · 2026-12-27

- Removed the Run/Interrupt and Settings buttons beside Carbon’s environment selector. `scripts/smoke-project.sh` passed the workspace and settings restart checks. Button placement was checked in source only.
- Removed New, Open and Save from the tab row and Code and Markdown from beside Minimap. The locked UI smoke build and `scripts/smoke-edit.sh` passed, including insertion of both cell types from the notebook footer. The test does not check toolbar appearance.

## Pre-flight UI · 2026-12-27

- The setup dialog identifies each variable by role. The cell and toolbar shields show the last result. Diagnostics separates the batch metrics, ID status, missing gradients and errors.
- The native Linux smoke passed all 14 stages using a temporary notebook. It kept incomplete setup open, submitted five names with Enter and verified a 16-row batch with registered IDs before training. Visual review at 1280×800 in Carbon caught an editor hover covering the dialog. Opening setup now clears those previews, and a second capture confirmed the fix.
- The full suite passed 51 Rust tests and 88 Python tests with one ignored Rust test. Formatting, Clippy, the Rust tests, desktop smoke and locked release build passed after the hover fix. Unit tests cover the warning and failure icons. Visual review covered setup and success only.

## Windows title bar · 2026-12-27

- The Windows workspace toolbar now includes minimize, maximize or restore, and close. GPUI draws the icons and routes caption hit tests through Win32. Close uses the existing window close callback for settings, unsaved tabs and live terminals. Other platforms retain their standard window decorations.
- The locked workspace check passed for `x86_64-pc-windows-msvc` with all targets and features from Linux using Rust 1.100.1, clang-cl and Wine headers. This checks compilation only. GPUI uses placeholder D3D shaders for this cross-check. No Windows executable was produced.
- On Linux, Clippy and 50 default Rust tests passed. With `GPUI_X11_SCALE_FACTOR=1 AXON_PREVIEW_TITLEBAR=1`, the project, editor, private-bus chooser and plot smokes passed. The project test clicked Exit Zen, checked that Settings blocks the sidebar toggle and verified saved settings after restart. The preview exercises the layout only. Windows caption clicks, snapping, resizing and mixed-DPI behavior still need desktop testing.

## Settings redesign · 2026-12-27

- Six searchable tabs replace the category tree. Appearance shows five theme previews, seven accent choices plus the theme default, and a sample notebook cell alongside the typography controls. Line height is adjustable from 1.0× to 3.0×. The sample never runs.
- On Linux at 1280×800 with `GPUI_X11_SCALE_FACTOR=1`, the native editor and project smokes passed. The project smoke clicked Nord, Lime, 1.6× line height and AXON file icons. It verified that Cancel reversed a reset and that the saved choices survived restart. Visual checks covered Carbon and Nord. Narrow windows, higher display scales and Windows remain unverified.
- The locked release build passed. With local IPC enabled, `scripts/test.sh` passed 50 Rust tests and 88 Python tests including real kernels and comparisons with plain PyTorch. The separate real Harper server test passed.

## Sidebar and search · 2026-12-27

- The AXON logo and Ctrl+B share the sidebar toggle. Carbon keeps the terminal button above Settings and drops the duplicate from the status bar. If both panels cannot fit, opening the sidebar hides Lens.
- The native project smoke clicked the logo twice, opened a notebook with a fuzzy file query, selected a workspace match and switched between file and workspace search without losing the query. Down and Enter selected the second occurrence in a Python file. The settings reopen check passed. The editor smoke initially could not see the notebook footer at the desktop scale. Both the editor and terminal smokes passed with `GPUI_X11_SCALE_FACTOR=1`.
- The locked release build and `scripts/test.sh` passed on Linux with 50 Rust tests and 88 Python tests. The separate Harper test passed. Four search tests cover Unicode offsets, repeated matches, filters, invalid patterns, unsaved source, exclusions, the result cap and file ranking.
- Text matching is line-based and skips zero-length matches. The picker shows up to 500 results. Workspace scans still have file count and size limits. Windows and very large workspaces were not tested.

## Training safeguards · 2026-12-26

- The locked release build and `scripts/test.sh` passed with 45 default Rust tests and 88 Python tests. The separate real Harper server test passed. The native writing smoke passed, as did all 14 stages of the desktop smoke with a temporary notebook. It exercised sample registration, guarded training, a saved execution record and a shape diagnostic without executing the invalid cell.
- Real Pyrefly requests checked a cross-cell matrix multiplication, a Linear input mismatch, NumPy dimensions and an error after an emoji. Unknown dimensions and unsupported operations can still lack inlays. Results use source order through the target cell.
- On PyTorch 2.16.0+cpu, the seven training controls still matched plain PyTorch. The training challenge scored 5/12 automatically and 11/12 with expectations. The original unregistered data audit scored 6/7. A separate stable-ID test accepted a joint shuffle and detected the same-length independent label shuffle. Registration requires trusted source rows and IDs that travel with the data. A baseline cannot recover pairings lost before registration.
- In a real kernel a changed label stopped a guarded cell before its counter advanced. A CPU test checked that a one-batch dry run preserved parameters, existing gradients, BatchNorm buffers and random state. The guard handles single-input tensor models and scalar losses. Deep-copying a model needs extra memory. Custom Python callbacks can have side effects.
- A temporary execution history for the README example contained the current Git revision, sources, dataset digests, optimizer settings and loss. Tests covered linked executions, metadata changes, error records, private permissions and an unavailable directory. Exact source can expose secrets, so pause run history before sensitive work. Hashing and package discovery add work per cell. No GPU, distributed training, large-data throughput or exact environment restoration was tested.

## Local progress check · 2026-12-25

**Save conflict risk.** Avoid editing the same file in two windows or processes. In a temporary Rust probe, two threads started together and called `axon_notebook::atomic` with the same expected bytes and different edits to an existing 1 MiB notebook. Both calls reported success in 28 of 40 trials. The file always contained one complete version, but the other edit was silently lost whenever both succeeded. The comparison and replacement in `crates/notebook/src/lib.rs` are separate operations. This probe exercised the storage API directly. It did not measure how often the desktop UI encounters the race.

The locked release build and `scripts/test.sh` passed with local IPC enabled. All 34 default Rust tests, the separate Harper server test and 78 Python tests passed. Seven synthetic CPU training workloads again matched plain PyTorch exactly. Lens detected 5 of 12 injected faults automatically and 11 with expectations. Both modes missed shuffled ratings. The data audit detected 6 of 7 corruptions.

The working tree includes untracked build inputs such as `assets/symbols.json`, `examples/classical_ml.ipynb`, `python/ml.py` and `python/training.py`. The existing Linux archive and Arch build 8 each contain seven examples and omit Harper. A clean checkout and rebuilt packages still need verification. This check did not repeat native UI smoke tests.

## Git source control · 2026-12-26

- `scripts/test.sh` passed with 47 Rust tests, one ignored and 80 Python tests. The locked release build finished in 34.79 seconds.
- The Source Control sidebar replaces the execution History list. The branch indicator, local and remote branches, commit graph, staged and unstaged files, unified diffs and notebook source comparisons use the system Git executable. Repository reads and changes run off the GPUI thread. The visible panel refreshes every three seconds. Fetch, pull and push require a user action.
- Five Git integration tests exercised temporary repositories with literal filenames, renames, partial staging, concurrent index changes, source and JSON notebook views, branch comparisons, conflicts, merge parents and detached HEAD. A temporary bare remote covered publishing, tracking, fetch, fast-forward pull and refusal of diverged history.
- The native Git smoke test opened Source Control with Ctrl+Shift+G and showed three branches, three commits, one staged file and two unstaged files. It opened file and commit diffs, staged and committed with Ctrl+Enter, created a branch, blocked a switch with a dirty editor and reloaded a clean editor on switch. No notebook kernel started. The project, chooser, edit and nine-stage ML checks also passed.
- The graph loads 60 commits at a time up to 600. The diff preview caps Git output at 8 MiB, 40,000 lines and 1,024 characters per line. Notebook source comparisons inherit the recovery preview limits. Remote authentication against a hosted service remains untested. Hunk staging, a visual merge editor and stash management remain open.

## Notebook math · 2026-12-26

- Markdown cells use 16 px body text. The isolated MathText worker renders STIX at twice the displayed resolution, with separate cache entries for inline and display math. Display equations use full-size outer fractions. Matrix columns share widths and row baselines, and `matrix`, `bmatrix` and `pmatrix` have distinct delimiters.
- Native 1280 × 800 window captures covered inline scripts, a softmax fraction, aligned updates, a boxed loss and matrices. `scripts/smoke-edit.sh` round-tripped two temporary notebooks with matching JSON and verified typing and undo in a math cell without starting a kernel. `scripts/smoke-writing.sh` passed in split preview. `scripts/test.sh` passed with 42 Rust tests, one ignored and 80 Python tests. The locked release build passed.
- The renderer supports a MathText subset. Nested matrices and arbitrary LaTeX packages remain unsupported. Cold previews can briefly show a placeholder while the worker builds the image.

## Build and launch

From the checkout, run `./scripts/setup.sh`, then `cargo run --release`. On this workstation the private environment and release binary have already been built. For the manual PyTorch workflow run `target/release/axon examples/makemore.ipynb`, select the first code cell and press Ctrl+Shift+V. Autosave is on. Use a copy to keep the sample unchanged.

See [the user guide](GUIDE.md) for Linux dependencies, environment selection, commands, recovery and removal. The [architecture notes](docs/architecture.md) describe design choices and [the roadmap](ROADMAP.md) lists remaining work.

## Delivered

- Notebook cells span the available editor pane. Code and output scroll together. Input height follows visual rows after wrapping or folding. Cells over 512 displayed rows retain an inner scrollbar to limit rendering work.

- Notebook editors retain keyboard focus on pointer input. Markdown has explicit Edit and Preview controls. The outline and minimap can reveal distant cells before their heights have been measured.
- Nearby Markdown previews are prepared on open. AXON keeps up to 64 parsed previews and reuses rendered equations through a bounded 4 MiB local image cache. Previously unseen formulas can take longer on first paint and fall back to source if MathText fails.
- A monospace Settings window offers expandable categories, filtered navigation and shortcuts, compact controls, a live Python sample and direct access to settings.toml.

- High-resolution Matplotlib and Seaborn figures, three plot presets, a native figure viewer with zoom, pan, coordinate inspection, copy and original-image export, and a runnable training diagnostics example.
- Project interpreter manager with uv and standard venv creation, package listing and filtering, installation, removal confirmation, notebook package setup and per-folder defaults for new tabs and terminal sessions.
- Multi-folder Explorer with a native chooser, session and expansion restore, recent projects, lazy tree, file and folder operations, drag and drop, guarded Trash and a terminal in the chosen folder. Quick Open and workspace search include notebook sources. File tabs edit UTF-8 text and highlight Python.
- Keyboard navigation and two-step workspace shortcuts. A rounded Settings popup groups appearance, editor, workspace, terminal, Neural Lens and keymap controls. Apply establishes the point to which Cancel reverts.
- Rounded cells, inset panels, a searchable settings dialog, Carbon (default), Ayu Dark, Tokyo Night, One Dark Pro, Nord, 19 editable syntax colors and four bundled JetBrains Mono faces.
- Native Alacritty terminal sessions, configurable shell executable, tabs, split panes, panel resizing, zoom, selection, scrollback, search, copy and paste. See the [terminal shortcuts](GUIDE.md#integrated-terminal).

- Native Rust and GPUI Kit shell, multiple tabs, local file navigation, section outline, command palette, keyboard modes, draggable cell headers, resize handles, Zen, TOML configuration, session paths and collapse state.
- Notebook v4 JSON preservation, stable cell keys, atomic replacement, debounced autosave, recovery copies, external change checks, undo of structural edits, range selection, split, merge, copy, paste, conversion, search, replace, folding, script export and stripped copies.
- Virtual cells, Tree-sitter Python editor, Markdown, inline and display equations including basic matrices, interactive minimap and a persistent Pyrefly language server for Python completions, hover types and tensor shapes. Explicit Jedi documentation and definition requests and Ruff commands remain available.
- Private per-tab Jupyter IPC, interpreter selection, interrupt, restart, execution ranges, input prompts, counters, duration, memory, display updates, clear-output handling and native rendering of plots, text, JSON and errors.
- Tensor and array summaries, gradients, axis permutation, slice and page controls, heatmap, numerical preview, bars, lines, histogram, pinning, SVG and PNG export, nested model inspection, shared-parameter accounting and dense-weight diagrams.
- Module observations, manual network recording, backward/accumulation classification, measured in-place updates, optimizer state, autograd traversal, local operation graph, recorded playback, selected numerical formulas, loss history and heuristic diagnostic warnings.
- Eight notebooks, scriptable development and test commands, desktop entry, SVG icon, Arch package, Linux tarball tooling and an unexecuted hosted CI definition. No push, publication, global Python installation or system-wide installation was performed.

## File icons, Harper and Markdown files

- A pointer test reproduced the Settings close button reverting Nord to Carbon. Closing with × or Escape now saves via the OK action. Cancel alone restores the last applied values. After a close and a separate Cancel check, a second process loaded Nord, AXON icons and 16 px text from the temporary profile. A regression check also caught stale GPUI backgrounds and popovers. The shared theme update now synchronizes both with the active palette.
- Symbols is the default for files and folders. Settings → Appearance → Icon Theme also offers AXON. All 332 Symbols entries parsed into nonempty render trees.
- AXON runs Harper LS 3.4.0 locally over stdio. The real-server test covered Markdown, plain text, Python comments, a repeated word, a spelling correction, ignored inline code and Unicode positions after an emoji. Source checks wait 450 ms after editing, accept at most 512 KiB and show up to 64 findings for the active editor. Only explicit single-range replacements are applied. Dictionary and ignore commands remain unavailable.
- Markdown files open in source mode. Full preview and split view share a live document and support equations and relative PNG/JPEG images. The file loader blocks remote URLs, symlinks, directory escapes and oversized images. The two panes scroll independently.
- `scripts/smoke-writing.sh` passed on a temporary CRLF Markdown file. The native split laid out a 297 × 833 px source editor next to a 314 × 833 px preview. The test verified heading rendering, a Harper correction in the unsaved preview, undo, read-only preview focus, a separate notebook Markdown correction without a kernel, and persistence of the icon and Harper settings.
- `scripts/test.sh` passed with 34 Rust and 78 Python tests, including real Jupyter kernels and PyTorch gradient comparisons. Running `cargo test --locked --workspace -- --include-ignored` also exercised the real Harper process for 35 passing Rust tests. Project, chooser, editing and plot smoke checks passed. The locked release build completed in 27.95 s. An isolated x86_64 Linux install staged from tracked examples launched its own Harper executable and reached the first frame callback in 486 ms on one run. The aarch64 download and final archive formats were not exercised in this pass.

## NumPy and scikit-learn

The scikit-learn view runs on top of the existing kernel bridge. It accepts live variable names and numeric page, step or matrix selections. Opening **Open ML example** creates an unsaved notebook. Its four code cells ran locally with NumPy 2.5.5 and scikit-learn 1.10.0. The synthetic classification split had 150 held-out rows, 101 true negatives, 6 false positives, 27 false negatives and 16 true positives. Accuracy was 0.78, macro F1 was 0.67594 and ROC AUC was 0.75831. The separate Ridge example gave MAE 21.36405 and R² 0.94611. These measurements describe the fixtures only.

A 16 GB logical broadcast view with reversed columns produced under 12 KB of profile JSON. The profile used 1,024 rows, with two rows on the last requested preview page. Exact scikit-learn reference comparisons cover forest importance, PCA, search scores, macro F1, confusion counts, ROC AUC with tied scores, MAE and R². A real Jupyter kernel performed inspection and evaluation without loading PyTorch. Native X11 checks clicked a fitted pipeline step and a matrix cell, then verified the returned rows. The nine ML stages used one execution. Run `scripts/smoke-ml.sh` to repeat them.

Profiles are sampled. Classification, binary probabilities and regression require aligned single-output vectors. Only native estimators are followed. Up to 32 steps and eight nested levels are available. The first four rows of learned matrices can be previewed. Ranked coefficients and importances examine up to 10,000 entries per row. Tree aggregation stops above 512 trees or one million combined nodes and feature counts. Single-metric search ranks up to 10,000 trials and displays the best 12 finite scores. No automatic training hooks, timings for individual pipeline steps, SHAP explanations or live search progress are included.

## Neural Lens evaluation

### Visualize navigation · 2026-12-26

Two new tests reproduced a switch to Tensor when a recording included a comparison and a switch to Diagnostics when the cell failed after a forward pass. Both passed after the fix. Visualize selects Architecture on request and on completion. A comparison stays available in Tensor. A partial trace keeps its error visible. A capture with no operations clears the old graph and explains how to record a forward pass.

The isolated native test started from Tensor with Tensor flow as the remembered network view. A branched classifier ran backward and then called `torch.allclose`. Architecture stayed selected, the comparison was stored and clicking the right projection exposed the recorded gradient. Zoom, Fit and playback in both directions passed with the 384-event and 256 MiB settings. The test used a temporary notebook and a CPU kernel. Only operations executed within the recording limits can appear.

### Carbon workspace and native replay

The new default for profiles without an explicit theme is Carbon. Saved selections, including Ayu Dark, remain available. Carbon combines a compact title bar, a Code / Lens switch, charcoal workspace panes, warm keywords, blue functions and lime execution controls. The Lens tabs use the notebook’s live kernel and local snapshots. Diagnostics contains the earlier training controls.

A 1280 × 800 X11 run in a temporary profile recorded a synthetic classifier. Native clicks selected a tanh operation and switched among Architecture, Graph and Tensor flow without another cell execution. The live gradient view showed the 30 × 100 tensor, a 30 × 32 slice and its distribution. The comparison helper replaced a previously selected scalar graph and located the changed value at [11, 20]. A second model in the same kernel confirmed the first model's gradient was excluded from its chart. All 13 native stages passed, including nbformat validation, run save and reload, split overlap and kernel shutdown. Editing, project, private picker and plotting checks passed in isolated profiles.

### Branched network replay and scikit-learn navigation

The title switch keeps scikit-learn separate from Network, Tensor and Diagnostics. Switching back restores the previous view. Native pointer tests switched modes three times, opened a fitted pipeline stage and selected a confusion count. The isolated ML run completed all nine stages with a single notebook execution.

Architecture fits the recorded forward graph, including parallel operations and skip connections. Ordinary built-in layer internals remain in Tensor flow. The graph uses recorded tensor identities and output ports. A 10-node classifier with two parallel projections and a residual connection produced 20 forward and backward frames. Native clicks selected the right projection, checked its 12 × 12 weight gradient, opened the output gradient, zoomed in and restored Fit. Playback reached backward with no execution queued.

Tests include shared projections, split outputs, detached and unused branches, a model constructed inside the recorded cell, repeated steps and functional autograd. A separate bidirectional GRU probe exposed an in-place transpose issue. Binding gradient capture to the autograd node and output port fixed the batch and time order. All 128 sequence gradient values, all 32 hidden-state gradient values and parameter gradients matched plain PyTorch on CPU. A fresh multiscale convolution, a residual attention block and a gated bidirectional GRU matched plain PyTorch across 15 module calls and 30 parameter tensors. These runs recorded 38, 142 and 459 events respectively. The seven synthetic training controls still matched the reference across four optimizer steps each.

Only executed paths within the recording limits are visible. Fused operations, tensor subclasses, aliases that lose Python identity and unobserved internal branches can leave gaps. Previews are bounded. A recording stores the first observed gradient at each watched output. Shared tensor gradients aggregate uses, and animation represents recorded dependencies and gradient arrival order, not per-edge derivative magnitudes or measured wall time. GPU and compiled execution remain unverified.

### Training intent, longitudinal gradients, experiments and data

Run `.venv/bin/python python/evaluate_training.py` from the checkout. This separate exercise uses seeded synthetic tensors on PyTorch 2.16.0+cpu with one thread. No user notebook or earlier challenge input is used. The detector was held fixed before running the probes. The driver supplies ordinary model, optimizer and tensor variables, plus the same optional expectations for healthy and faulty runs. Case labels and expected warning kinds stay in the driver. Scores below count only relevant structured findings. Additional UI thresholds and unrelated flags receive no credit.

| Probe | Measured result |
| --- | --- |
| Seven new workloads | Graph message passing, a stochastic bandit policy, FFT reconstruction, quantile forecasting, twin-encoder retrieval, an ODE residual using higher derivatives and embedding-based ratings. Four steps each. All 28 recorded targets agreed with plain PyTorch. Objectives, gradients, model state and CPU RNG matched at every step. |
| Automatic first pass | 5/12 relevant diagnoses. Lens found a softmax inconsistent with the classification loss, a cut graph path, early gradient clearing, missing optimizer coverage and non-finite distances. Without direction, ownership or shape expectations it missed three reversed objectives, a policy normalization error, swapped forecast axes, an unintended extra parameter group and permuted ratings. |
| Declared expectations, same faults | 11/12 on the first pass. Naming the objective, class axis, shape or optimizer scope exposed six additional issues. Inverting the policy objective was detected even with optimizer maximization enabled. Permuted ratings still passed. |
| Healthy controls | All 7 guided traces were quiet. A follow-up run without expectations kept 6/7 quiet. An intentional exclusion of a trainable simulator offset generated a coverage review. Rerunning the fault probes reproduced 5/12 and 11/12. |
| Data audit | 6/7 injected problems detected. These were leakage, unequal sample counts, conflicting targets for identical rows, unseen classes, incompatible sample shapes and non-finite values. A clean split stayed quiet. Rolling labels by one on unique rows with unchanged counts escaped detection. |
| Native UI and kernel | A real kernel captured three steps before gradients were cleared and reported the wrong policy direction and axis. An expression submitted as a dataset name was rejected without mutation. A separate 13-stage X11 run verified the comparison click, four recorded optimizer steps, saving an experiment, refusal to overwrite, starting a new run, reloading a baseline and finding 16 shared validation rows. Visually reviewed all four Train views in Ayu. |

**Assessment.** Lens is useful for checking a stated training objective. Its automatic findings cover observable inconsistencies. A scalar alone cannot establish whether a user intended to maximize it, and target permutations need evidence such as stable sample IDs. The probes are small, hand-authored and deliberately stress the new checks. These fractions do not estimate accuracy on arbitrary notebooks.

Pre-step measurements include full L2, median and 95th percentile absolute gradient, zero percentage and learning rate. The history marks zero, unavailable or over tenfold changes relative to 3–20 prior norms. Named JSON summaries persist only on explicit save. Train and validation observations are paired within a capture. Curves align by reading number, so skipped or differently spaced observations, reused names and cells with different semantics can lead to misleading comparisons. Overfitting warnings describe only the latest three paired observations.

Direction checks require a public, differentiable scalar and an observed optimizer step. A temporary gradient hook observes the sign during the existing backward call. This does not measure the net effect of momentum, weight decay, competing terms or future performance. Parameters and optimizers must be visible at capture start. Closures, shared parameters, multiple optimizers consuming the same backward pass, frozen or alternating phases and truncated traces can leave incomplete or ambiguous evidence. A target is associated with the next observed step. Dataset matching uses temporary per-row digests on finite values. It cannot identify near-duplicates or verify label semantics. Full scans and statistics can consume significant CPU time and memory. Active history grows until a new run or kernel reset. No GPU or distributed validation was performed.

### Earlier recorder evaluation

Tested with PyTorch 2.16.0+cpu and Python 3.13.14. All workloads used synthetic inputs. The ten model checks measure whether the recorder changes training. The separate fault probes measure whether the findings help explain a problem. Matching the reference alone says nothing about diagnosis.

| Exercise | Observed result |
| --- | --- |
| Training equivalence in `python/tests/test_workloads.py` | 10/10 matched plain PyTorch exactly on objective, gradients, parameters, buffers and RNG state. The suite covers a CNN with BatchNorm, LSTM, GRU, Transformer encoder, sparse embedding, dropout MLP, LayerNorm, CPU bfloat16 autocast, masked multi-head attention and transposed convolution. All ten completed within 384 events without a structured finding. |
| Diagnostic regression cases in the same file | 13/13 injected faults produced the expected finding. Cases cover a detached path, omitted optimizer parameters, gradients cleared to None or zeros before stepping, missing backward, double softmax, inconsistent normalization axes before NLL, zero learning rate, NaN gradients, an invalid mask, incompatible matrix shapes, an invalid class index and overflow. Four controls stayed quiet, including evaluation and gradient accumulation with clipping. These cases guided development. |
| Separate challenge in `python/evaluate_lens.py` | First pass signaled 7/10 faults and kept 3/4 controls quiet. After checking opposite singleton axes and excluding layers run under no_grad from missing-backward checks, a rerun signaled 8/10 and kept 4/4 controls quiet. The rerun uses the same cases and is not an estimate of general accuracy. |
| Real kernels and native X11 | A CNN with an omitted encoder parameter group linked back to line 1. A syntax error replaced the previous inspection and left the kernel usable. A pointer click on a synthetic comparison helper replaced an earlier scalar graph and located the single mismatch at [11, 20] among 3,000 entries. The helper cell stayed unexecuted. Visual review confirmed distinct Ayu panel and cell edges. Notebook save, nbformat reload and kernel shutdown passed. |
| Limits and cost | A 12-step synthetic SGD loop stopped recording at the old limit of 384 events. With 2,048 allowed, all 540 events were available. Ten single-step in-process CPU observations with one PyTorch thread took approximately 24–319 ms each and produced 90–1,674 KiB of JSON. These are individual warm measurements including instrumentation, without Jupyter transport or GPUI rendering. No GPU or production-scale timing was measured. |

To reproduce, run `.venv/bin/python -m pytest -q python/tests/test_workloads.py` and `.venv/bin/python python/evaluate_lens.py`. A challenge hit requires a relevant structured finding. A non-finite signal locates the symptom and does not necessarily identify the cause. The challenge excludes sampled UI hints, console output and exceptions on their own. Valid two-optimizer training, tied weights, numerically stable logsumexp and a teacher running under no_grad stayed quiet on the rerun.

The earlier challenge missed a standalone normalization-axis error and a reversed reward. The newer intent checks above were evaluated on fresh tasks. Unintended evaluation mode remains an open problem.

## Acceptance evidence

Tested on Arch Linux with the Ryzen 5 5500U, Rust 1.100.1, GPUI 0.3.0 via gpui-kit 1.1.0, Python 3.13.14, jupyter_client 8.10.0, ipykernel 7.4.0, nbformat 5.11.1, NumPy 2.5.5, PyTorch 2.16.0+cpu, Matplotlib 3.11.2, Seaborn 0.13.2, SciPy 1.18.1, uv 0.14.0, Pyrefly 1.5.3, Jedi 0.20.2 and Ruff 0.17.8. The renderer used native Linux windows. Tensor tests ran on CPU.

| Check | Observed result |
| --- | --- |
| Setup, Cargo lock and optimized build | Passed. Release binary in target/release |
| Cargo fmt, check, Clippy with warnings denied | Passed, including test-only code for Clippy |
| Rust tests | 45 passed by default, plus the optional real Harper server test. Branched trace navigation, intent validation, step history, run serialization, paired scores and divergence, Lens selection, cell-local metrics and stale inspection replacement. Completion triggers for identifiers, members and imports. Theme defaults, saved selections and syntax overrides. Markdown delimiter handling, cached equation reuse, settings search, plot coordinate transforms, terminal environment selection, project file safety, directory expansion, links, CRLF, text search, keyboard sequences, RGB overrides and a real PTY test covering resize, history search, alternate screen and exit. Round trips, nested sections, malformed and large input, concurrent destination protection, display updates, ANSI, SVG restrictions, replay and PNG export |
| Ruff format, Ruff check, ty 1.5.0, pytest | Runtime source type checks passed. 80 Python tests passed including real kernel subprocesses and persistent Pyrefly requests |
| Manual Makemore and BatchNorm | Matched plain loss, gradients, parameters and RNG state. Five actual manual writes captured. Weak-reference cleanup checked |
| Modules and optimizers | Sequential layer observations, non-leaf hooks, shared and disconnected parameters, SGD momentum, Adam and AdamW verified against reference updates |
| Kernel lifecycle | Variables persisted, input succeeded, sleep interrupted, restart cleared variables, forced kernel death was detected and a fresh execution succeeded |
| Plot and environment smoke | AXON created a fresh uv environment, persisted its interpreter, ran Matplotlib and Seaborn cells, read back linear-axis metadata, opened both figures, exported distinct PNG files and reloaded the saved notebook with nbformat. Independent uv and standard venv checks created environments, installed a pinned package and removed it. Discovery left a test executable untouched. |
| Desktop smoke | Passed on X11 and Wayland. GPUI opened the palette, typed 42, executed it, recorded Makemore, stepped stored data, inspected W1.grad, ran Matplotlib, saved and reopened a temporary file. Python nbformat validated it. Jupyter Server 2.21.3 reopened the three cells, the result 42 and the PNG through FileContentsManager. The kernel PID disappeared after disconnect |
| Workspace smoke | A temporary project opened, a Python file was edited, saved and renamed, a notebook was created, a search match selected and tabs switched. The driver traversed the Settings pages, checked Apply and Cancel, copied and moved files across two roots, then removed the additional root. A separate private D-Bus fixture received native Open Folder and Open File requests and returned working paths. The Trash prompt defaulted to Cancel. Confirming moved a disposable copy to isolated GIO Trash on ext4 while preserving its original. GIO refused Trash on the system temporary mount. The installed desktop picker and pointer-driven drag and drop were not exercised end to end. |
| Ayu Dark | An isolated profile started in Ayu Dark. Checked Python highlighting visually and verified the terminal yellow, theme picker and saved switch to One Dark Pro. Visually checked Settings in Ayu Dark and Nord. The edit smoke test now checks that Escape clears the settings search first and then saves Nord. |
| Terminal smoke | A native window started Fish, executed pwd, split the terminal, ran Python and ls, checked the resized grid, searched, expanded, hid, reopened and closed sessions. Theme, syntax and font settings persisted in a temporary profile. |
| Notebook scrolling | In a 1660 × 830 X11 test window with a temporary BatchNorm notebook copy, the 42-line cell used 1222 pixels of a 1288-pixel pane. A 245-pixel input scrolled the notebook by 245 pixels, with zero inner movement. Ctrl+Home and Ctrl+End kept the caret in view. A generated wrapped line grew from four rows to ten when resized to 950 × 720. |
| Notebook insertion and Pyrefly | Reproduced the ignored Code footer click. After the fix, native pointer checks appended and focused Markdown and code cells. Verified cross-cell suggestions, Tab, Ctrl+Space, Escape, Down and Enter. A keyboard lookup showed the 32 × 10 output of a tensor product. Hovering in the previous cell showed the 32 × 128 input without moving focus or launching a kernel. An isolated copy of mlp_batchnorm.ipynb returned randn, Linear, zeros and manual_seed. Python tests checked Unicode ranges, local modules, inert interpreter and source fixtures, type changes after edits and NumPy shapes. |
| Notebook editing | Native mouse and keyboard checks covered click to type, double-click to edit Markdown, preview, save and reopen, Shift+Enter, new cells and cancelling command search. Sixteen temporary notebook copies round-tripped with matching JSON. Four were opened for typing and undo checks without running their cells. All 29 distinct formulas in the local sample rendered. A fresh process displayed cached gradients with the Python bridge disabled. |
| Visual review | X11 captures showed real syntax colours, native Markdown, matrix and fraction rendering, dependency rows, sampled previews, gradient heatmap and inline Matplotlib output |
| Packaging | Desktop entry validated, user-prefix staging tested. The Linux bundle launched a sample notebook with a separately provisioned runtime. The previous Arch build opened the MLP example. Both new packages were checked against the committed MLP sample. The archive executable matched the release build byte for byte. makepkg succeeded with AXON_PREBUILT=1 using the project release binary. The independent Arch-flag rebuild was interrupted to reuse the completed release build |

## Local performance check · 2026-12-29

Optimized Linux build on a Ryzen 5 5500U, 12 logical CPUs, 14.9 GiB RAM, on battery. These are medians of three starts per notebook in temporary profiles with warm caches. Idle samples span seconds 3–7.7. Memory uses decimal MB. RSS counts all resident pages of the native process. Tree PSS apportions shared pages across processes and includes AXON and its helpers. CPU is measured against one logical core. First frame is GPUI's callback, not compositor presentation.

| Notebook | First frame | AXON RSS | Tree PSS | Tree CPU |
| --- | ---: | ---: | ---: | ---: |
| One two-line code cell | 383 ms | 151.5 | 373.8 | 0.23% |
| 1,200 two-line code cells | 480 ms | 156.0 | 382.1 | 0.00% |
| Plots example with saved outputs | 417 ms | 164.9 | 254.3 | 0.46% |

- No notebook kernel ran on open. The one-cell PSS breakdown was approximately 85 MB native, 172 MB Harper, 106 MB Pyrefly and 11 MB Python tooling. A separate fresh start with Harper disabled measured 201.3 MB total. The plots example opens in Markdown preview without a Harper process. Idle CPU varied, reaching 6.05% in one plots run.
- Scrolling 60 logical pixels for 120 callbacks ended at item 64 with 48 resident editors in all three runs. Rates were 38.6, 40.3 and 32.5 callbacks/s, below the 60 target. Peak sampled tree PSS was 390.4 MB. The Pyrefly wrapper logged a broken pipe on each rapid scroll-test exit. No compositor FPS, GPU allocation, cold-cache or extended leak test was performed.

- With the plots example left open for 30 seconds, tree PSS stayed around 253 MB and CPU averaged 0.07% of one core over the final 15 seconds.
- A separate optimized UI test on X11 with Harper passed all 14 stages. The process tree measured 503 MB after evaluating 42, 831 MB after a small PyTorch trace and 870 MB after plotting. The sampled peak of 896 MB included 384 MB for the kernel and 129 MB for native AXON. A first attempt under the default display with the test binary outside the Harper search path stopped at a missing cell bound after stage 4 in the test harness. The cause remains unconfirmed.

### Earlier experiment with both language tools deferred

In this experiment, opening or scrolling a code notebook left Harper and Pyrefly dormant. The following measurements predate automatic Pyrefly startup. Pyrefly starts on Python edit mode or explicit requests. Harper filters plain Python before launching. Each helper has a two-minute idle timeout. A closed output pipe now lets the Python wrapper run its cleanup. The timeout and restart cycle still needs a timed soak test.

While scrolling, AXON keeps up to 48 highlighted previews of short, untouched code cells. Selected, edited, wrapped and large cells keep full editors. Previews expire after 100 ms without movement. The minimap skips unsampled rows before building their miniature content.

The native scroll test exercised pixel and line wheel events, preview creation and editor restoration, caret navigation and wrapped resize. It detected no Python tooling request while browsing. The writing test verified real Harper suggestions. The editing test initially missed the footer after undo, so the harness now brings the third row into view before clicking. The rerun covered typing, completion, shape hints, hover and Markdown preview. The full suite passed 98 Python tests and 62 Rust tests, plus the opt-in real Harper server test.

Final optimized Linux build using `scripts/profile.py`, one warm idle sample per notebook, no kernel or helper processes, decimal MB. Compared with the earlier medians above, total proportional memory fell about 75%. Native RSS increased slightly.

| Code cells | First callback | Native RSS | Tree PSS | Native idle CPU |
| --- | ---: | ---: | ---: | ---: |
| 1 | 379 ms | 155.8 MB | 90.9 MB | 0.7% |
| 1,200 | 465 ms | 160.6 MB | 95.7 MB | 0.5% |

The final display reported 144 Hz. Rerunning the original binary in this session gave a median 44.2 scroll callbacks/s over three runs. The new build reached 59.6, 57.8 and 56.2 callbacks/s, a median improvement of 31%. Each run advanced 120 times by 60 logical pixels to item 64 with 8 resident editors instead of 48. No broken pipes were logged. The window lacked keyboard focus in all three final trials. Median intervals were 18.0–18.5 ms and p95 intervals 25.5–28.5 ms. Intermediate builds varied from 59.6 to 64.7 callbacks/s across batches. Sustained 60 FPS remains open. These numbers measure callbacks, not compositor presentation, and exclude long wrapped cells and large outputs.

### Automatic Pyrefly startup and parameter hints

AXON now starts Pyrefly in the background when a window opens and keeps it available throughout the session. Harper retains its on-demand startup and two-minute idle timeout. Opening a notebook does not start the kernel.

Python calls show the signature selected by Pyrefly and highlight the active argument. Ctrl+Shift+Space reopens the popup and Escape dismisses it. Tests include calls across cells, keyword arguments, nested and multiline calls, Unicode, comments and `torch.nn.Linear(32, )`. The popup shows one overload at a time. Static analysis may miss dynamic callables. Signature requests skip cells over 512 KiB.

The Linux release build passed. The suite passed 62 Rust tests and 99 Python tests. The separate real Harper test passed too. The native editing test verified popup layout, typing a comma, cursor movement, dismissal, reopening, completion, shape inference and hover. The scroll test verified Pyrefly startup during notebook browsing with Harper dormant. The final receiver formatting change also passed all 10 Python tooling tests and the native edit test.

With Pyrefly restored, `scripts/profile.py` observed Python and Pyrefly on both idle starts, with no Harper process. One cell measured 142.1 MB tree PSS and 154.1 MB native RSS. The 1,200-cell notebook measured 139.2 MB tree PSS and 159.2 MB native RSS. These are single warm samples. The three 120-callback scroll runs reached 42.0, 57.0 and 65.6 callbacks/s, with 8 resident editors at item 64. The median was 57.0 callbacks/s. Sustained 60 FPS remains unverified.

### Scroll stability with Pyrefly active

AXON compiles the Python preview highlighter in the background and reuses its query across cells, replacing the previous syntax tree contents. A timeout discards the parser before the next cell. One timer tracks the end of a scroll gesture and GPUI draws minimap marks in a single layer. Pyrefly startup, analysis, hover, completion and signature help are unchanged.

The Linux release build, Clippy and all 63 Rust tests passed. Native scroll and edit checks covered wheel offsets, wrapped resize, editor restoration, caret navigation, completion, parameter hints, shapes and hover. The scroll check compared reused and fresh highlighting for multiline Python, Unicode, incomplete code and empty cells.

Run `.venv/bin/python scripts/profile.py` after `scripts/build.sh`. The original test starts immediately and advances the list directly. The added test waits one second for layout, then dispatches GPUI wheel events at the viewport center. Each event moves 60 logical pixels. Both tests report the slowest interval, percentiles and count over 16.67 ms. They measure GPUI callbacks rather than compositor presentation.

On a 144 Hz Linux desktop with 1,200 two-line code cells, the final direct test reached item 64 at a median 100.4 callbacks/s. All three slowest intervals occurred at startup (88–91 ms). Three 600-event wheel runs reached item 324 with eight resident editors. The median rate was 114.1 callbacks/s. The p95 intervals were 13.94, 10.25 and 14.29 ms. 24 of 1,800 intervals exceeded 16.67 ms, with a worst interval of 29.37 ms. The window reported no keyboard focus in these three wheel runs. Idle samples confirmed Python and Pyrefly running with 186.0 MB tree PSS for one cell and 193.6 MB for 1,200 cells. Sampled native CPU was 0.0% on both starts.

The original build retested at a median 55.3 callbacks/s on the same direct test. The optimized build also completed one uninterrupted 1,800-event wheel run in 15.421 s to item 972, with p95 13.72 ms, p99 14.27 ms and worst 15.70 ms. All 1,800 intervals met the 60 Hz budget in that run. Across all four final wheel runs 3,576 of 3,600 met budget. Desktop load and focus varied. Displayed FPS, large outputs and sustained scrolling through wrapped cells remain unverified.

## Release measurements

`scripts/profile.py` generated simple two-line code cells, started the release build under Wayland and sampled only the AXON process. The measurements below are from an isolated run with the third local build, warm filesystem caches and the terminal closed. Time starts at entry to main and ends at GPUI's first frame callback. This is not a cold machine boot or a display presentation timestamp. Idle CPU was sampled for four seconds after three seconds of startup time.

| Cells | First frame callback | Idle RSS, decimal MB | Idle CPU | Children |
| ---: | ---: | ---: | ---: | ---: |
| 1 | 251 ms | 149.4 | 0.0% | 0 |
| 1,200 | 412 ms | 146.7 | 1.0% | 0 |

The synthetic scroll advanced 60 logical pixels per callback for 120 callbacks. It took 2.045 seconds to reach item 63, approximately 58.7 callbacks/s. A separate run overlapping other desktop work took 5.479 seconds for the same distance. These samples show substantial variability. The final sample retained 48 untouched editors. This misses the 60 FPS target. No compositor presentation measurements were taken. A separate debug parser fixture with 1,200 cells and a 1 MB stream parsed in 29 ms in an early run.

## Partial features and engineering risks

- The plot viewer inspects raster snapshots. Values describe cursor positions on the axes. Live widget backends, point snapping, 3D interactions and native vector export are outstanding. Metadata covers up to 32 rectilinear axes with linear or log scales. Raster limits are 16 megapixels and 8192 pixels per side.
- The project environment manager leaves dependency manifests and lockfiles to the terminal. The package editor supports simple names and exact pins, and lists the first 200 matches. Environments require user selection. Failed provisioning can leave a partially created local environment.

- The terminal covers interactive local shells. Extension-driven shell integration, remote session restoration, automatic command navigation, clickable links and comprehensive IME support are outstanding. Keyboard support targets common VT sequences. SGR mouse tracking covers left-button events and scrolling. The PTY supports alternate screens, but broad compatibility with full-screen programs remains untested. Font overrides should use a monospace family. Zoom and split proportions are session-local.

- The tree refreshes every three seconds when visible. Search reads saved files with size and result limits. Full Git ignore rules, cross-filesystem moves, a custom keybinding editor and an exhaustive VS Code keymap are outstanding. Trash requires a supported filesystem. Some startup reads, file operations, small exports, image decoding and session writes still occur on the foreground thread. Notebook JSON and saved MIME bundles are materialized in memory. Edited editors and up to 64 structural checkpoints can consume additional memory. There has been no long-session leak or power-loss test.
- Only Python kernels are supported. Discovery extracts executable paths. Full kernelspec options, widget comms, late out-of-band output, complex interactive displays and nonlocal kernels are unsupported. New cell output capture stops at 32 MiB of JSON or 4,096 messages and inserts a notice. Existing outputs are preserved. HTML becomes inert text, SVG accepts only a restricted shape subset, external Markdown images are blocked, and MathText covers a subset of LaTeX.
- The editor uses the GPUI Kit engine. Pyrefly uses a virtual Python module containing code through the target cell. Shape inference depends on supported operations and statically known dimensions. Kernel execution order, magics and dynamic imports can differ from this view. AXON uses an isolated configuration, skips interpreter discovery by Pyrefly and reads standard Linux site-packages directories directly. Editable installs relying on .pth hooks may not resolve. The dropdown is capped at 150 matches. The editor displays shape-related Pyrefly diagnostics. General type diagnostics remain out of scope. Definition and diagnostic jumps primarily target cells. Static dependencies are approximate and stale flags conservatively include later executed cells. Heading sections use the first heading at the start of a Markdown cell. Minimap colours are line heuristics. Panel placement remains fixed. All five presets use dark palettes.
- Tensor previews are bounded. A live matrix page is at most 32 × 32. A recorded matrix preview can be a packed sequence of deterministic samples, so its preview positions need not be original tensor indices. Complex statistics use magnitude. Sparse, quantized and unsupported inputs may provide metadata only. GPU transfers and nonstandard tensor subclasses have not been validated. Mixed precision coverage is limited to CPU probes. Pinning compares summaries. Full 3D stacks, feature-map mosaics and arbitrary colour normalization remain open.
- The recorder uses eager ATen dispatch and depends on PyTorch internals. It captures a prefix limited by a configurable operation count and estimated snapshot budget. New profiles default to 2,048 events and 512 MiB per recording. Existing saved settings take precedence. A previous recording can coexist with the latest one. The estimate is not a process RSS cap. Sampling and Python dispatch can substantially slow training. Use one short step. A stop in recording does not interrupt training. Module hooks and optimizer context require objects to exist before the recorded cell. Some aliases, fused operations, writes, scalar operands and multi-output edges may be absent. Updates identify observed writes to trainable leaves with gradients. Multiple writes can belong to a single optimizer step. Dense real update norms use full temporary copies. Timings measure host calls. Very large captures can still exceed the 64 MiB bridge message limit. Full checks can incur device synchronization, CPU copies and extra memory use.
- The diagram shows bounded dense weights, and graph navigation follows nearby captured edges. The exported dependency diagram includes a window around the selected operation. Full graph layout, mapping across cells and transformed code, smooth animated neuron and derivative lessons, breakpoints, selective iteration capture, checkpoint alignment and comprehensive anomaly detection remain incomplete.
- No clean-machine, Windows, macOS, hosted CI, GPU training, VS Code UI or full JupyterLab GUI validation was performed. Notebook interoperability was checked with nbformat and the Jupyter Server file loader. Use version control and keep originals when testing.
