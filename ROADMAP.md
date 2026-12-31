# AXON engineering roadmap

A checked task describes a delivered path. Remaining work under each phase includes acceptance checks that have not been demonstrated.

**Beta release gates** are clean-machine installation, sustained recovery testing and a green Windows packaging and picker run. See [the latest checks](PROGRESS.md#beta-preparation--2026-12-29).

## Microsoft Store

- [x] Build a dedicated x64 MSIX, package the offline kernel, remove custom updates and verify the package contents. See the [candidate results](PROGRESS.md#microsoft-store-x64-candidate).
- [ ] Run the MSVC workflow and [installed Windows checks](docs/microsoft-store.md) on a clean x64 desktop. Verify file activation, project environments, ConPTY, updates and uninstall.
- [ ] Save a passing WACK report and confirm Partner Center accepts the identity, version and full-trust explanation before manual release.

## Desktop updates

- [x] Check GitHub for stable releases, verify package size and SHA-256, and require an explicit install choice.
- [ ] Exercise upgrades between published versions on Windows, macOS and Linux, including recovery after an interrupted update.

## 0–1 · Native foundation

- [x] Pin upstream GPUI through GPUI Kit, compile on Arch, verify IPC, dispatch and native windows.
- [x] Build and run on Apple Silicon. Verify native pickers, Finder Trash, notebook saves, Python IPC, language tools, Git, terminal and CPU/MPS gradients. See [macOS verification](PROGRESS.md#apple-silicon).
- [x] Cross-compile for Intel and check wheel availability. The Python 3.13 Lens environment lacks an Intel PyTorch wheel.
- [ ] Test the base notebook workflow on an Intel Mac before considering a separate build.
- [x] Add tabs, explorer, outline, status, resizable side panels, commands, settings and Zen.
- [x] Remove New, Open and Save from the tab row and keep Code and Markdown insertion in the notebook footer.
- [x] Remove Run/Interrupt and Settings beside the Carbon environment selector while keeping cell Run and sidebar Settings.
- [x] Add rounded notebook cells, inset panels, five theme presets with Carbon as the default, per-token color overrides and embedded JetBrains Mono with a font picker.
- [x] Integrate Alacritty PTYs, tabs, resizable splits, scrollback search, selection, copy, paste, shell choice and terminal focus handling.
- [x] Add a multi-root explorer, native file and folder choosers, project and tab shortcuts, recursive expansion, safe file operations, workspace search and text editing.
- [x] Integrate the Windows caption into the workspace toolbar with native window hit testing and preserve the controls in Zen and dialogs.
- [x] Port local kernels, interpreter discovery, background tools, terminal sessions and project paths to Windows x64. Add portable ZIP and MSI setup scripts.
- [ ] Confirm the bounded picker test prints `AXON CHOOSER PASS` on `windows-latest` and packaging starts in the same job (#6).
- [ ] Verify Pyrefly discovery in a base Windows Python installation and confirm that completions resume after a stalled helper exits.
- [ ] Run the integrated Windows CI job and test Setup on a clean Windows desktop. Verify per-user runtime setup, shortcuts, elevation, upgrades and removal. Sign Windows release builds.
- [ ] Add native Windows Recycle Bin support and check Windows GPU reporting on hardware.
- [ ] Verify dragging, Snap Layouts, minimize, maximize, restore and close prompts on a Windows desktop at mixed display scales.
- [x] Toggle the sidebar from the AXON logo and keep the terminal action above Settings.
- [x] Use the monochrome A in both toolbars, the Linux launcher, X11 window and Windows executable resources.
- [ ] Check the Windows executable icon in Explorer, the taskbar and Alt+Tab at multiple display scales.
- [x] Search file names, current sources and workspace contents with live results, match previews, case, whole-word and regex options, and keyboard navigation.
- [x] Add searchable Settings tabs with per-tab defaults, save on close and explicit Cancel. Verify persistence after restart.
- [x] Compare themes, choose an accent and adjust notebook typography, corners and syntax colors alongside a live cell preview.
- [x] Replace the execution History panel with Git source control. Show local and remote branches, commit graphs, file and notebook diffs, staging, commits, fetch, fast-forward pull and confirmed push.
- [ ] Add hunk staging, a three-way conflict editor, stash management and remote authentication tests against a hosted repository.
- [ ] Add a keybinding editor, Git ignore support, incremental indexing, cross-filesystem moves and desktop-specific picker and Trash testing.
- [ ] Add full keyboard accessibility, panel docking, shell integration for command navigation, URL detection and richer terminal input method support.

## 2–4 · Editor and notebooks

- [x] Preview Symbols and AXON in Settings and use the selected icons in Explorer, tabs, Quick Open and search results.
- [x] Preview Markdown files in a standalone pane or beside unsaved source, including local PNG and JPEG images.
- [x] Integrate Harper spelling, grammar diagnostics and undoable fixes in the active source editor.
- [ ] Synchronize Markdown pane scrolling and add Harper dictionary and ignore controls.

- [x] Implement v4 document round trips, atomic saves, conflict checks, recovery, cell operations, folding, session files and a variable-height list.
- [x] Add project interpreter management, uv and venv creation, package checks, installation and removal, terminal inheritance and saved project selections.
- [x] Add high-resolution Matplotlib and Seaborn, Ember and editor palettes, native zoom, pan, cursor coordinates, gallery and PNG export.
- [ ] Add point snapping, vector and widget viewers, environment lockfile controls, explicit cancellation and dependency conflict previews.
- [x] Integrate Python environment selection, queues, standard Jupyter outputs, stream handling, stdin, plots, kernel lifecycle and crash recovery.
- [x] Size cells to the editor pane and displayed lines. Check vertical scrolling, wrapping after resize and keyboard navigation in tall cells.
- [x] Prepare Markdown on open, reuse parsed previews and cache rendered equations. Exercise real pointer events, typing, undo and preview with notebook copies.
- [x] Align inline math with prose, center display equations, and render full-size display fractions and distinct matrix delimiters.
- [x] Add native Markdown, equations, a minimap, Tree-sitter, Ruff and notebook-wide Jedi requests.
- [x] Fix the notebook footer buttons and verify insertion and focus with native pointer events.
- [x] Connect Pyrefly to the caret menu and hover popover, with cross-cell type inference and PyTorch and NumPy tensor shapes.
- [x] Coordinate saves across AXON instances. Race two edits from the same version and retain the conflicting edit in recovery.
- [x] Compare recovery sources and reload files. Exercise process exits around snapshot, replacement and commit and model loss of the unsynced rename.
- [ ] Validate storage durability with a power-cut test on a disposable VM and run an extended editing and recovery soak.
- [ ] Handle multiple headings in a single cell, recursive directory expansion, optimized rich tables, widgets, broad SVG and more math syntax.
- [x] Show Pyrefly shape inlays and shape diagnostics alongside Harper findings in Python files and notebook cells.
- [x] Start Pyrefly on window open and show Python call signatures with active parameter highlighting in the editor.
- [ ] Add broader Pyrefly diagnostics, auto-import edits, multi-cursor workflows, search include/exclude patterns and full syntax-coloured minimap tokens.

## Classical ML

- [x] Profile dense NumPy arrays with bounded row and column paging, shared-storage hints, distributions, IQR counts and correlations.
- [x] Inspect native scikit-learn estimators and pipeline steps, fitted feature counts, coefficients, PCA, tree ensembles, centroids and completed single-metric searches.
- [x] Evaluate existing label, probability and regression vectors. Test matrix row selection, threshold changes, ROC AUC, residuals and large logical views against known results.
- [ ] Support sparse matrices, mixed object columns, multi-output evaluation, richer feature names through transformers and multi-metric search results.
- [ ] Capture opt-in fit and transform timing, compare fitted experiments and add checks for leakage. Explore tree paths, test-set explanations and clustering metrics.

## 5–8 · Lens

- [x] Add Carbon's compact Code / Lens workspace, dark neutral panels and warm Python syntax. Keep saved preferences and Ayu outlines.
- [x] Use one Lens panel. Detect scikit-learn imports and qualified references in code cells before execution, default to Network otherwise and follow edits and kernel resets.
- [x] Check numerical stability and peak sampled tanh saturation. Exclude untouched parameters from previous cells in the gradient chart.
- [x] Remove Visualize from the notebook toolbar while keeping the panel actions and Ctrl+Shift+V.
- [x] Keep Visualize on Architecture through recording, comparisons and partial failures. Show empty capture guidance and preserve explicit Tensor inspection.
- [x] Render the recorded forward graph with parallel branches, joins, residual edges, reused layers and output ports. Support pan, zoom, Fit and frame-by-frame forward and backward animation.
- [x] Inspect recorded activations, direct parameters and gradients. Check multi-output and in-place view gradients against plain PyTorch.
- [ ] Validate alias provenance across tensor subclasses, fused and compiled execution. Distinguish multiple backwards through one retained graph and test CUDA workloads.

- [x] Separate Ayu workspace, panel and cell surfaces. Add explicit outlines around workspace islands.
- [x] Add a training overview, per-cell scalar histories, full dense gradient comparison and failure results that replace stale inspections.
- [x] Record eager source lines and multiple tensor results. Link findings to recorded events and unchanged source. Measure full real parameter update norms, gradient arrival and optimizer membership.
- [x] Check ten synthetic training workloads against plain PyTorch. Keep an independent challenge set for numerical faults, silent logic errors and false alarms.
- [x] Check declared objective direction, class axis, expected output shape and one optimizer scope against runtime evidence. Show observed backward targets and allow direction selection.
- [x] Store named experiment summaries locally. Compare per-step gradient distributions and objective histories, aligned training and validation scores, and gaps across captures.
- [x] Support explicit numeric comparison tolerances. Audit full rows for duplicate inputs, conflicting targets, split overlap and row-count mismatches.
- [x] Evaluate seven new synthetic tasks, paired automatic and guided fault probes and independent dataset corruptions before tuning any rules.
- [x] Check registered sample IDs across shuffles, batches and splits for same-length target permutations.
- [x] Guard selected cells with a one-batch PyTorch forward and backward check and stop queued runs on failure.
- [x] Show the last Pre-flight result on guarded cells and the toolbar. Select live kernel variables from searchable, role-specific dropdowns and separate missing gradients from blocking errors.
- [x] Stream training and validation loss, raw and smoothed curves, step, epoch, ETA, system hardware readings and non-finite alerts. Compare two tracked cells by step and follow local summaries after reopening a notebook.
- [ ] Add main-metric baselines, learning rate and throughput, per-layer gradient links, run diffs and automatic loader timing. Validate multi-GPU selection and long-running GPU overhead.
- [x] Save per-cell local execution records with source, Git revision, environment, seed evidence, settings, metrics and dataset fingerprints.
- [ ] Extend checks to transformed datasets, multiple model inputs and loader-driven training. Measure hashing and copy costs on GPU. Add environment restoration and retention controls.
- [ ] Distinguish teacher, alternating optimizers, closure steps and evaluation phases with explicit per-phase scopes.
- [ ] Align runs by explicit global step or epoch, show uncertainty across seeds and compare checkpoint metadata. Handle distributed and accumulated gradients across cells.

- [x] Measure tensors and arrays, slice by axis, inspect gradients, pin measurements and export previews.
- [x] Traverse module hierarchies and autograd dependencies. Capture real manual, module and optimizer execution.
- [x] Add recorded flow and dependency views, step, seek, play, speed presets, metrics, formulas and warnings.
- [ ] Add graph layout across entire traces, cross-cell source mapping, alias and multi-output edge tracking, neuron selection, animated transitions and detailed operation lessons.
- [ ] Add iteration and layer filters, in-flight cancellation and per-unit longitudinal diagnostics.
- [ ] Validate ROCm and CUDA, mixed precision, distributed, fused, compiled and memory-constrained workloads.

## 9–10 · Quality and release

- [x] Test 1,200-cell files, measure first frame and idle resource use separately, bound queues and snapshots and evict untouched editors.
- [x] Build and exercise a native release, ship examples, local installer, Linux archive tooling, desktop files, an Arch packaging recipe and CI definition.
- [x] Add Apple Silicon CI and an app and DMG with per-user Python setup, clean tracked examples and a temporary-home installation test.
- [x] Add `dev` CI and a versioned stable workflow that verifies Linux, Windows and Apple Silicon packages before publishing a GitHub Release.
- [x] Package the x64 AppImage and require it alongside Windows Setup and the Apple Silicon DMG for a merged upstream `dev` release PR.
- [ ] Test AppImage mounting and host library compatibility on a clean non-Arch Linux desktop.
- [ ] Verify promotion cancellation on GitHub and confirm macOS workspace search and short-viewport scrolling on Metal.
- [ ] Apply the repository rulesets and verify the first stable release from a successful `dev` to `main` promotion.
- [ ] Test the downloaded image on a clean Mac at the minimum supported version. Verify Gatekeeper, upgrades and removal.
- [x] Rebuild both Linux packages with clean tracked lessons. Check eight examples, Harper, Pyrefly, real kernels and application startup with isolated profiles using `scripts/check-linux-release.sh`.
- [ ] Repeat on a clean Arch desktop with ordinary online dependency resolution and package-manager ownership checks.
- [x] Defer Harper during notebook browsing and keep Pyrefly warm, handle closed Pyrefly output pipes and measure scroll callback intervals. See [local performance](PROGRESS.md#local-performance-check--2026-12-29).
- [x] Reuse Python highlighting during scroll and profile native wheel events with Pyrefly running. Track slow intervals separately from average callback rate.
- [ ] Verify sustained 60 FPS with compositor timings on long, wrapped and output-heavy notebooks, measure cold-cache startup, add soak tests, profile foreground data work and reduce large-output memory use.
- [ ] Verify clean machines, the hosted pipeline, long-running sessions, multiple displays, keyboard layouts, accessibility and safe packaging upgrades.
