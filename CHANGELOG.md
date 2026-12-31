# Changelog

## 0.2.0

- Use **Check for updates** in Commands to look for a newer stable release. Supported installations also check GitHub in the background.
- AXON verifies the size and SHA-256 digest before opening an installer or replacing the portable executable. Installation requires your approval. Save changes and close active terminals before restarting.
- Download this release manually if you use 0.1.0. On Windows, uninstall the old Setup installation in Settings before running the new installer. Your notebooks and Python environments stay on disk.
- Windows builds remain unsigned. See the [code signing policy](https://www.roviumlabs.me/axon/code-signing-policy).

## 0.1.0 · eighth local build

- Fixed Code and Markdown insertion below the final cell. Both buttons focus the new cell immediately.
- Added a native Pyrefly completion menu for Python files and notebooks. Hover or use Ctrl+K then Ctrl+I for inferred types and supported PyTorch and NumPy shapes.
- Setup installs pinned language tools in AXON's private environment. The Arch package includes a private copy.

## 0.1.0 · seventh local build

- Added Ayu Dark for the workspace, editor and terminal. New profiles and profiles without a saved theme now use Ayu Dark. Existing theme selections and custom syntax colors are preserved.
- Settings now uses the workspace palette for its sidebar, controls, text and buttons. Theme previews update both together.

## 0.1.0 · sixth local build

- Notebook cells use the full editor width with narrow side margins.
- Scrolling moves through code and output together. Wrapped lines change the cell height when the window resizes, and keyboard navigation keeps the caret in view.

## 0.1.0 · fifth local build

- Fixed notebook mouse focus, keyboard editing, Markdown preview and navigation to distant cells.
- Prepared Markdown on open, cached equation images and added aligned and boxed formulas. Improved Markdown table contrast.
- Reworked Settings with expandable navigation, search, compact controls, a live Python preview and a shortcut to settings.toml.

## 0.1.0 · fourth local build

- Added Matplotlib and Seaborn plot styling, a high-resolution figure viewer with coordinate inspection, and the training diagnostics notebook.
- Added project Python selection, environment creation with uv or venv, package management and new terminal activation.

## 0.1.0 · third local build

- Added multi-folder projects, a keyboard-driven file tree, native choosers and editing for Python and other text files.
- Added Quick Open, content search, folder actions and workspace shortcuts. Ctrl+Shift+F now searches files and Ctrl+Shift+I formats code.
- Replaced the settings list with a rounded popup with six sections, preview, Apply, Cancel and page defaults.

## 0.1.0 · second local build

- Redesigned the editor with rounded cells, separate workspace panels, compact controls and a searchable settings dialog.
- Added Tokyo Night, One Dark Pro and Nord, custom token colors, and embedded JetBrains Mono.
- Added a native interactive terminal with separate shells, split panes, scrollback, search and keyboard controls.

## 0.1.0 · initial local development release

- Added the GPUI notebook editor, document engine, virtualized list, file navigation, Markdown, MathText, language tools and recovery.
- Added per-tab Jupyter kernels and native output rendering.
- Added Neural Lens tensor and module inspection, PyTorch dispatch recording, replay, optimizer snapshots, exports and diagnostic summaries.
- Added six examples, automated checks, native smoke and profiling scripts, Linux installation scripts and an Arch packaging recipe.

See [PROGRESS.md](PROGRESS.md) for constraints and acceptance evidence.
