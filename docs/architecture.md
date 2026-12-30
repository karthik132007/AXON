# Architecture

- A Rust workspace separates the notebook document from GPUI entities and IPC. Retain the
  original JSON tree including metadata and MIME bundles. Stable IDs anchor queued work.
- Use [GPUI](https://gpui.rs/) via [GPUI Kit](https://github.com/longbridge/gpui-kit)
  for GPU rendering and the reusable Tree-sitter editor. A variable-height list creates
  visible editors on demand. Avoid a vendored editor or browser runtime.
- One lazily started local bridge per active kernel owns Jupyter channels and matches parent
  message IDs. Versioned JSON lines travel over owned pipes. Kernel credentials remain in
  jupyter_client. Avoid arbitrary serialization. Keep commands separate from output data.
- Explicit inspection uses the live IPython namespace. Trace with PyTorch dispatch and bounded
  numerical snapshots instead of symbolic tracing. Replay reads immutable data in Rust.
- References checked during implementation include the [Jupyter protocol](https://jupyter-client.readthedocs.io/en/stable/messaging.html),
  [notebook schema](https://nbformat.readthedocs.io/en/latest/format_description.html) and
  [PyTorch extension modes](https://docs.pytorch.org/docs/stable/notes/extending.html).

## Runtime 

The bundled [GPUI Kit](https://github.com/longbridge/gpui-kit) release is pinned to 1.1.0 and uses GPUI 0.3.0. Both Linux backends are enabled. The component editor uses Tree-sitter Python 0.23.6. An editor is allocated when GPUI requests a visible row or a small overdraw area. The tab retains touched editors for their selection and undo history and keeps a queue of 48 untouched editor keys. The minimap retains miniature line data keyed by cell identity and a weak reference to its current JSON. Ordinary scrolling needs no per-cell Python work.

The desktop process opens two pipes to an isolated Python interpreter. A writer thread drains a bounded Rust channel. A separate reader parses messages and forwards them to the GPUI foreground executor. This keeps Jupyter waits off the event loop without running a second async runtime. Each tab has its own generation counter. Old replies cannot update a replacement kernel. A bounded execution queue sends one cell at a time. The bridge owns the private temporary directory, connection file and IPC sockets. Its reader thread accepts interrupt, stop and input while the main thread handles Jupyter. Closing the pipes signals shutdown. The bridge never sends a PID-based kill to an arbitrary interpreter.

Version 1 uses one JSON object per line. Every request has a command, a tab-local cell key and a Python executable. Run requests add source, mode and optional budgets. The bridge checks protocol version and command, correlates shell, IOPub and stdin messages with the parent ID, and waits for idle and the execution reply. Events include starting, ready, busy, output, prompt, lens, done, warning, cancelled, reset and crash. The Rust reader checks version, event and a 64 MiB line limit. Requests and results are local and assume a trusted execution environment. These checks are not a sandbox for notebook code.

Normal Run uses the original source string in a Jupyter execution request. Explicit inspection lazily loads a private helper namespace inside IPython. Only the separate Evaluate expression command uses eval. Instrumentation sends detached primitive summaries via a private display MIME type in correlated silent executions. The kernel never sends full model objects or pickles to Rust. Sampled summaries use a deterministic index sequence. Complex values use magnitude. Finite statistics exclude NaN and infinity. Scalar loss history uses the name `loss` by convention.

Visualize enters a [PyTorch dispatch mode](https://docs.pytorch.org/docs/stable/notes/extending.html) around a cell. Autograd context distinguishes backward and accumulation events. Captured input identities are matched against weak references to previous outputs. Repeated parameter writes remain separate events. The first SGD momentum buffer becomes available after the optimizer step, so [post-step hooks](https://docs.pytorch.org/docs/2.16/generated/torch.optim.Optimizer.register_step_post_hook.html) collect optimizer state. The recorder releases hooks in cleanup paths. A trace contains only JSON-compatible data. Playback has no command path into the kernel.

Language requests use a transient Python module composed of all code cells with blank separators. [Jedi](https://jedi.readthedocs.io/en/latest/docs/api.html) supplies explicit completions, documentation, signatures and definition lookup. [Ruff](https://docs.astral.sh/ruff/formatter/) formats the active code cell or checks the concatenated document. A line-start table maps results to notebook cells. [Matplotlib MathText](https://matplotlib.org/stable/api/mathtext_api.html) renders bounded equation batches in an isolated worker using Agg with external TeX disabled.

## Appearance and terminals

The UI thread selects one palette in `src/theme.rs`. GPUI Kit consumes the same text and highlight colors as AXON's native controls. The embedded JetBrains Mono files are registered with the application text system. The editor and terminal share the chosen font. The terminal measures its cell dimensions against that font and reports the pane size to the PTY.

Each shell runs in a separate PTY managed by `alacritty_terminal` 0.26. A terminal event loop owns the PTY and a bounded channel coalesces redraw requests. The GPUI canvas snapshots visible spans and releases the grid lock before shaping and painting. Hidden sessions retain their scrollback and continue processing output. Dropping a session sends a shutdown message. PTY escape sequences cannot read or write the system clipboard. Multiline pastes require confirmation when bracketed paste is unavailable.

Shell and notebook state are independent. Shell processes start on explicit request, with the explorer directory as the working directory. The kernel Python selector has no effect on running shells.

## Projects and preferences

`src/project.rs` owns folder roots, expansion, selection and file actions. GPUI renders the visible rows in a virtual list. Directory reads run on the background executor. Each refresh has a sequence number so an older result cannot replace a newer tree. Workspace search builds a separate results table indexed by displayed paths and line labels. Clicking a match opens the file, then focuses the corresponding cell and byte range once the editor exists.

A UTF-8 text tab reuses one internal editor cell. Normal saves serialize its text. Recovery writes use the notebook snapshot format. Notebook structural actions are disabled for text tabs. Copies stage data in the destination directory. Linux and macOS use exclusive rename for moves and the final copy step. GPUI opens a desktop portal on Linux and native panels on macOS. The command palette also accepts typed paths.

On macOS, AXON canonicalizes a document’s parent while preserving its final component for symlink checks. Preview reads reject parent traversal and use a directory-relative open with `O_NOFOLLOW_ANY`. Explorer sends confirmed deletions to Finder Trash through Foundation. The app resolves helper binaries relative to its own `Contents` directory and keeps the Python bridge in the user’s Application Support directory.

`src/preferences.rs` keeps an in-memory copy of the last applied settings while the popup is open. Preview changes update the UI, Apply saves the current values as the new baseline, and Cancel restores that baseline.

## Figures and Python environments

The bridge sends the bundled plots.py into the selected kernel when the first code cell runs. It registers an IPython PNG formatter and watches the last Matplotlib draw to capture tightly cropped axis bounds. Each output carries regular image/png bytes and optional metadata for numeric coordinates. The viewer interpolates in image coordinates, with log transforms for log axes. The renderer caches up to 16 rasters with a 32 MiB compressed-byte budget. Weak references invalidate entries on document changes.

The environment manager runs a separate copy of environments.py under the bridge interpreter. Scanning reads paths and pyvenv.cfg files. Inspecting a trusted selection invokes Python explicitly with isolated mode. Mutating commands validate the interpreter prefix, exclude the bridge runtime and pass argument arrays directly to uv or pip. Neither process is a sandbox. Selection is stored in local session data by project root, separate from notebook metadata. Live tabs have independent kernel generations.
