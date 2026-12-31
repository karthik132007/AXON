# AXON user guide

[Linux](#linux) · [macOS](#macos-on-apple-silicon) · [Windows](#windows-x64) · [Updates](#updating-axon) · [Lens](#using-lens) · [Plots](#matplotlib-and-seaborn) · [Projects](#projects-and-files) · [Editor](#editor) · [Terminal](#integrated-terminal) · [Recovery](#environments-and-recovery)

## Linux

From the repository root on Linux, run the following. The setup script creates a private Python environment, fetches development dependencies and downloads a checksum-verified Harper 3.4.0 server with curl. It installs CPU PyTorch by default. All scripts are executable from Fish or Bash.

```sh
./scripts/setup.sh
cargo run --release -- examples/makemore.ipynb
```

To use an existing PyTorch environment, run `env AXON_TORCH=skip ./scripts/setup.sh` and select that environment in the status bar. Plain notebooks work without torch. The Lens tests require it.

The other entry points are `cargo run --release`, `./scripts/dev.sh`, `./scripts/build.sh`, and `target/release/axon /path/to/workspace`. Use one path at a time. With no argument AXON restores saved paths from the previous session. Opening a notebook does not run its cells. Treat **Run**, **Run & track**, **Visualize**, **Inspect run**, **Track metrics**, **Run dependents** and **Evaluate expression** as local code execution. Run only notebooks and interpreters you trust.

**Run history is on by default.** Executing notebook cells saves their exact source locally, including any embedded secrets. Use **Toggle run history** in the command palette before executing sensitive code. [Read about what AXON collects](#local-run-history).

### Arch Linux prerequisites

Use a current Rust toolchain with Cargo, rustfmt and Clippy, plus uv. The native build needs a C/C++ toolchain, pkg-config, Clang, fontconfig, libxcb, libxkbcommon with X11 support, Wayland and OpenSSL. Install a Vulkan loader and GPU driver. The expected Arch package names include `base-devel rust clang pkgconf uv fontconfig libxcb libxkbcommon-x11 wayland openssl vulkan-icd-loader`. Radeon users normally use `vulkan-radeon`. AXON embeds JetBrains Mono 2.304 with its SIL Open Font License. System fonts supply the interface and missing glyphs. Check [Zed GPUI](https://gpui.rs/) and the [GPUI Kit repository](https://github.com/longbridge/gpui-kit) if your distribution differs.

The tested interpreter is CPython 3.13. The bridge uses jupyter_client and the selected interpreter needs ipykernel. Setup includes Pyrefly with PyTorch and NumPy shape stubs, NumPy, scikit-learn, Matplotlib, Seaborn, SciPy and pandas. Add PyTorch to a project interpreter when needed. The setup script chooses Python 3.13 via uv. Set `AXON_PYTHON_VERSION` before first setup to request a different supported interpreter. Development dependencies live under `.venv`. No activation is required.

### Install or use the binary bundle

- `./scripts/install.sh` builds and installs under `~/.local`, including a separate virtual environment in `share/axon/venv`. Put `~/.local/bin` on your desktop session's PATH. Choose an alternate user-owned location with `PREFIX`.
- For the **Linux archive**, extract it, enter `axon-linux-x86_64`, run `./setup-runtime.sh` once, then `./bin/axon share/axon/examples/mlp.ipynb`. The archive needs compatible Linux system libraries and uv for setup. The native program embeds the bridge sources. Keep its directory structure intact after setup.
- The [Arch PKGBUILD](packaging/arch/PKGBUILD) builds from the checkout. Run `makepkg` inside `packaging/arch`. The package uses system Python unless `AXON_PYTHON` points to a separate bridge environment. Install it with your usual package manager. The package does not install PyTorch.
- To uninstall a user installation, remove the AXON-specific files under the chosen prefix. These are `bin/axon`, `lib/axon/harper-ls`, `share/applications/axon.desktop`, `share/icons/hicolor/scalable/apps/axon.svg`, `share/licenses/axon` and `share/axon`. Save any edited example notebooks before removing that directory. For an Arch package, uninstall `axon` with your package manager. Leave `~/.config/axon` intact until any recovery files have been checked.

## macOS on Apple Silicon

The experimental arm64 build targets macOS 15 or newer and needs a Metal display. Intel Macs have no tested runtime or disk image. See the [test record](PROGRESS.md#apple-silicon) for the hardware and versions exercised.

Apple has not notarized the development DMG. Gatekeeper may block downloaded copies. For a local build, follow the [macOS build instructions](CONTRIBUTING.md#macos).

1. Open `AXON-macos-arm64.dmg` and drag **AXON.app** to **Applications**.
2. Double-click **Setup AXON.command** on the mounted image. Wait for **AXON is ready** before ejecting. Setup needs internet access. The app includes uv and Harper, so installing the image requires neither Rust nor Homebrew.
3. Open **AXON.app**. Use **⌘O** for a file or **⌘K**, then **⌘O** for a folder. Review the notebook before pressing **⌘Return** to run a cell. Use **⌘S** to save and **⌘⇧P** for commands. [Run history](#local-run-history) saves executed source locally by default.
4. Use **⌘Q** to quit. AXON checks for unsaved changes and running terminal sessions, just as it does when you close the window.

Setup installs CPython 3.13 and a private Jupyter bridge with PyTorch and Pyrefly under `~/Library/Application Support/AXON/runtime-313`. To repeat setup after an update, run `/Applications/AXON.app/Contents/Resources/setup-runtime.sh`. Moving the app leaves the runtime and your notebooks in place. If you install elsewhere, adjust that path.

Use the interpreter picker to create or select a project environment with `ipykernel`. Package changes target that separate environment. The bundled runtime supports CPU execution. For [PyTorch on Metal](https://developer.apple.com/metal/pytorch/), check `torch.backends.mps.is_available()` and move both the model and its tensors to `"mps"` before using Pre-flight or Lens. Git features require Git on your Mac.

## Windows x64

The Microsoft Store edition of **Axon IDE** includes its own Python 3.13 interpreter, Jupyter kernel and CPU PyTorch. Open a notebook in a writable project directory. Select **Python environment** to use an existing environment or create a new one. Creating a project environment can download Python and packages. The Store manages AXON updates, so this edition omits **Check for updates**. See the [MSIX build and test procedure](docs/microsoft-store.md).

For a source build, install Git for Windows, PowerShell 7.3 or later, uv, stable Rust for x64 MSVC, the Visual Studio C++ build tools and the Windows SDK. From the repository root in PowerShell, run

```powershell
./scripts/setup-windows.ps1
cargo run --locked --release
```

Setup creates a Python 3.13 environment in `.venv`, installs notebook packages, CPU PyTorch and Pyrefly, and verifies Harper in `target/tools`. Choose **Get started** in an empty notebook to open a lesson. Select its code cell and press **Ctrl+Enter** to run it. Windows kernels connect over loopback TCP. Use **Terminal shell** to choose PowerShell instead of the default Command Prompt.

### Portable ZIP

Run `./scripts/bundle-windows.ps1` after setup. The script prints the archive path and SHA-256 hash. It uses all eight examples from Git HEAD. Extract the ZIP to a writable folder where you plan to keep it. With uv and PowerShell 7.3+ on PATH, open **Setup AXON.cmd** and type `INSTALL` to download the runtime into `share/axon/venv`. Launch `bin/axon.exe` after setup.

### Installer preview

Run `./scripts/build-setup.ps1` to build the ZIP and an unsigned **AXON Setup.exe**. The builder needs Windows Installer, MakeCab, the .NET Framework C# compiler and the Windows x64 uv 0.9.30 Python wheel. To prepare the pinned builder in a separate environment, run

```powershell
uv venv --python 3.13 --no-project target/axon-builder
uv pip install --python target/axon-builder/Scripts/python.exe uv==0.9.30
$env:PATH = "$PWD\target\axon-builder\Scripts;$env:PATH"
./scripts/build-setup.ps1
```

Start a trusted build of Setup as a regular user. **Install** downloads Python and dependencies for your account under `%LOCALAPPDATA%\AXON`. Windows requests administrator approval for the application in Program Files and the selected shortcuts. Each account needs its own runtime. Uninstalling from Windows Settings leaves user environments, notebooks and recovery data in place.

Run `bash -o igncr scripts/test.sh` in Git Bash and `./scripts/smoke-chooser.ps1` in PowerShell on an interactive desktop. Native Windows installation, upgrades and removal still need verification. Explorer's **Move to Trash** requires Linux's `gio` and has no Windows Recycle Bin integration yet.

## Updating AXON

Starting with 0.2.0, supported installations check the official GitHub Releases feed after startup and periodically while open. You can also choose **Check for updates** from the command palette. AXON offers a newer stable version and verifies the platform download against the SHA-256 reported by GitHub after you accept.

- On Arch Linux, **Install** uses `pacman` through the system’s authorization prompt. A graphical Polkit agent is needed for that prompt.
- In a writable Linux or Windows portable bundle, or a Linux install under your home directory, **Install** replaces the AXON executable in place. Your notebooks, settings, bundled helpers and installed Python environment stay in place. Use a fresh bundle when a release calls for changes to those supporting files.
- A Windows system installation opens AXON Setup in upgrade mode. Windows can ask for approval before applying the MSI.
- On Apple Silicon, **Open installer** opens the verified DMG. Quit AXON, replace the app through Finder, and reopen it. macOS applies its usual security checks.
- AppImages, source builds and installations without a compatible update asset can open the GitHub release page from the update dialog.

If you installed 0.1.0 with Windows Setup, uninstall it from Windows Settings before running the new installer. Version 0.1.0 has no built-in updater.

Save edits, finish active work and close integrated terminals before restarting. If a download finishes while work is active, AXON keeps it ready and lets you resume through **Check for updates**. After an in-app installation, AXON reopens saved files, and kernels start offline.

## Explore scikit-learn and NumPy

**Lens** checks code cells when you open or edit a notebook. It opens the scikit-learn tools when it finds code such as `import sklearn`, `from sklearn import metrics` or `sklearn.metrics`, even if the notebook also imports PyTorch. Other notebooks start on **Network**. Detection runs locally without starting a kernel. Markdown, comments, strings and saved outputs don't affect the choice.

Press **Ctrl+Shift+P**, choose **Open ML example** and click **Run all** to try an unsaved copy of [the classical ML notebook](examples/classical_ml.ipynb). It uses synthetic data and runs locally without PyTorch. In your own notebook, run the setup and training cells to make their variables available.

- **Inspect** or the search icon lists compatible arrays and estimators. With scikit-learn active, click a known variable in code to inspect it. **Ctrl+I** on a model opens ML directly. In the Tensor tab, use **Explore columns in ML** for a NumPy vector or matrix.
- Choose `X_train`. Page through rows and columns, hover values and check possible shared storage. Profiles use up to 1,024 evenly spaced rows and six columns at a time. Correlations use rows that are finite across those columns. Constant columns have undefined correlations. Outlier counts use the 1.5 × IQR rule. Frequencies show up to eight common categories. In Tensor, non-finite counts for arrays over one million entries also use a sample.
- Choose `search` to see the best parameters, cross-validation scores, variation across folds and mean fit times. Open **Best estimator** and click **project** for PCA or **classify** for coefficients. Choose `forest` for impurity-based importance. Fitted status is inferred from public learned attributes. Inspection reads stored results. It never runs fit, transform or predict.
- The scikit-learn view marks previous results stale after a cell runs. **Refresh** reads the current kernel values. Closing or restarting the kernel clears the snapshots.

| ML action | Enter these example names | What to inspect |
| --- | --- | --- |
| Classify | `y_test y_pred X_test` | Click a confusion matrix count for row indices and feature previews. Rows are actual classes and columns are predictions. |
| Probabilities | `y_test p_positive X_test` | Use binary 0/1 labels and a vector of positive-class probabilities. Adjust the inclusive threshold in five percentage point steps. ROC AUC uses all scores. |
| Regression | `actual predicted features` | Compare actual and predicted values, the residual histogram and the ten largest absolute errors. R² is undefined for constant targets. |

Enter existing NumPy names separated by spaces or commas. The third name is optional. It supplies the first six feature values per row in the same order as the labels. AXON checks lengths and cannot verify row identity. Use nonempty 1D or 2D real numeric or fixed-width string arrays. Targets and predictions must each have one value per row. Evaluation covers up to one million rows, 32 MB of combined targets and predictions and 24 classes. Larger inputs require an explicit subset. Plots show at most 256 paired points. Accuracy, macro scores and error metrics use every supplied row. Undefined per-class precision, recall and F1 contribute zero.

## First recorded step

1. Open a **copy** of [Makemore](examples/makemore.ipynb). Autosave includes outputs, so a run can modify the file.
2. Select the first code cell. Click **Visualize** or press **Ctrl+Shift+V**. That executes the cell once. Prefer one training step per cell. A recording limit stops capture, while Python continues until completion or interruption.
3. In **Network → Tensor flow**, click an operation, scrub, or step. **Graph** shows its recorded producers and consumers. Click **update** to examine a parameter before and after an in-place write. **Diagnostics → Overview** shows new or changed scalar values, gradient norms, recorded layer outputs and parameter writes. Click a finding to open the operation, then its line number to return to the unchanged source when available. The backward pass computes gradients. The manual update loop changes the parameters.
4. Use **Tensor → Choose tensor** to select `W1`. Try **Gradients**, **Histogram**, and **Grid**. Expand **Slice** for higher ranks. Select `loss` to browse its autograd dependencies. Select an identifier and press **Ctrl+I** to inspect it directly. Complex expressions require the explicit **Evaluate expression** command.
5. For [the Sequential example](examples/mlp.ipynb), run setup normally first. Visualize the training cell, then inspect `model`. **Visualize** captures eager modules, including modules created during recording. **Inspect run** observes activations and backward gradients for modules present at capture start. Normal execution does not install recorder hooks.

Other examples cover [manual BatchNorm](examples/batchnorm.ipynb), [bigram counts and plots](examples/bigram.ipynb), [convolutions](examples/cnn.ipynb), and [attention](examples/transformer.ipynb).

## Using Lens

The **Carbon** theme has a **Code / Lens** switch in the title bar. Switching to Lens hides the file sidebar to leave room for the editor and inspector. Toggle the sidebar back on with **Ctrl+B**. Expand the inspector with the diagonal arrows, or drag the divider. A saved theme still takes precedence. Commands such as **Visualize** and **ML inspector** open their results directly. If they take you away from the notebook’s default tools, use the back arrow in the Lens header to return.

- **Network → Architecture** opens the full recorded forward graph. Parallel paths, functional operations and skip connections follow observed tensor dependencies. Each layer call gets a separate column, including calls that share weights. Use **+** and **−** to zoom, drag to pan and choose **Fit** to see every branch. Expand Lens for more space. On narrow windows it expands over the editor.
- **Play** animates forward execution and then the observed backward traversal. The arrows jump to each pass. Pause, scrub or click a layer to inspect its inputs, outputs, direct parameters and available **Gradients**. Shared input and parameter gradients include all uses of the tensor in that backward call. The recorder saves the first gradient observed for each output. An absent gradient is different from a gradient of zero.
- Each column shows up to eight preview values. Mint and violet indicate positive and negative values, scaled within the column. A line bundle represents a tensor dependency. **Graph** lists raw producers and consumers. **Tensor flow** follows the complete event stream, including accumulation and updates. Replay uses saved values without running Python.
- **Tensor** shows live values and stored gradients. With the tab selected and the kernel idle, click a known tensor name in code. Hover the heatmap to inspect values. A live slice reports original tensor coordinates, while a packed recording reports preview indices. Expand **Details & export** for storage information, zoom, palettes and exports.
- **Diagnostics** groups the overview, intent checks, gradient history, experiment comparisons and data audit. Non-finite counts cover recorded outputs, which may include repeated values and intentional masks. Peak tanh saturation uses sampled values from the current trace.
- **Visualize** runs the selected cell once and opens **Network → Architecture**. Select a cell that executes a forward pass. If the same cell compares tensors, open **Tensor** for the comparison. If execution fails after recording starts, the graph shows the captured operations and **Details** opens the error. For the best coverage, create the model and optimizer in a preceding cell. Review flags such as possible broadcasting or parameters outside an optimizer can be intentional. A clean run does not establish that your objective is correct.
- **Track** runs the selected cell without PyTorch hooks. Keep training and validation scores in public Python, NumPy or PyTorch scalar names. Overview plots up to 2,048 finite readings per cell and name until kernel reset. The recorder compares the namespace before and after execution. A reused constant can be skipped and a loop contributes its final values.
- **Compare** takes two names such as `manual, activation.grad`. **Tensor → Check grads** pairs unambiguous derivative names with stored gradients, ignoring underscores. For intermediate activations call `retain_grad()` before backward. Real arrays and dense tensors must have identical shapes. Lens compares every entry using float64 with `atol=1e-8` and `rtol=1e-5` relative to the second operand. For custom tolerances, enter `actual, reference, rtol, atol` in **Compare**. Both tolerances must be finite and nonnegative. Non-finite pairs fail. Expand a difference to inspect a window around the largest error.
- With Lens open and an idle kernel, click a simple comparison call's function name, or select the call and press **Ctrl+I**. Lens recognizes common comparison functions and some Python helpers reading a gradient. It uses live names without executing the selected call. Complex arguments, custom tolerances and function semantics are not inferred. Use **Compare** to specify operands directly.
- Full checks copy data to the CPU and can slow down training. For long runs, prefer **Track** or trace a short step. Snapshot settings limit the recorded prefix. They do not limit temporary allocations. Existing settings are preserved.

### Check a training cell before it runs

In a fresh notebook, run this setup cell once.

```python
import torch

seed = 42
torch.manual_seed(seed)
X = torch.randn(64, 8)
y = (X[:, 0] > 0).long()
ids = torch.arange(len(X))
model = torch.nn.Linear(8, 2)
criterion = torch.nn.CrossEntropyLoss()
optimizer = torch.optim.Adam(model.parameters(), lr=0.001)
```

1. Open **Lens → Diagnostics → Data → Register** and enter `X y ids`. Register trusted data before shuffling. Each integer ID must be unique. AXON keeps one reference in kernel memory using feature and label digests. A successful new registration replaces it.
2. In a second cell, run `order = torch.randperm(len(X))` and `xb, yb, ib = X[order], y[order], ids[order]`. Use **Audit dataset** with `xb yb ib`. For two splits use `X_train y_train ids_train X_val y_val ids_val`. A joint shuffle should pass. Try `yb = yb.roll(1)` and repeat the audit to see mismatched labels. Rerun the second cell to restore alignment.
3. Put the code below in a third cell. Select it and choose **Pre-flight** in the toolbar or **Guard training cell** in the command palette. Select `model` for **Model**, `criterion` for **Loss**, `xb` for **Inputs**, `yb` for **Labels** and `ib` for **IDs**. Choose **Check & guard** to test the batch. Click **Run** to train. The check repeats before each execution of this cell, including **Run all** and **Visualize**. A failure stops the queue and preserves the previous cell output.

```python
optimizer.zero_grad()
logits = model(xb)
loss = criterion(logits, yb)
loss.backward()
optimizer.step()
```

The guard accepts existing names only. Omit the fifth name to skip the ID check. With IDs, AXON checks all supplied rows against the registered reference. Unknown or repeated IDs, changed feature or label bytes, and dtype changes merit review. Apply the check before augmentation. A reference made after corruption cannot reveal the original pairing.

The dry run copies the PyTorch module and loss, clones the first 32 rows or fewer, and runs one forward and backward pass. It checks finite inputs, outputs, scalar loss and gradients. It reports unused trainable parameters and stops if no gradient reaches the model. It restores Python, NumPy and PyTorch default random generators and never calls the optimizer. Allow memory for the copies. Use trusted code only. Custom forwards, hooks and losses can have external side effects. The check covers the specified call `criterion(model(xb), yb)`. A cell that loads other data or changes the model later can still fail.

Pre-flight lists variables from the current kernel. Run your setup cells first. Search a dropdown by name, type or shape, then click a result or use the arrow keys and Enter. Escape closes the dropdown. Leave **IDs** empty to skip verification. Use **Type names** to paste a full set of names or supply a variable outside the first 1,000 public entries. Browsing the lists never runs a model or loss. Hover over the shield on the cell or toolbar for the last result. An amber alert means the check passed with missing gradients. A red cross means the check failed. Open **Lens → Diagnostics → Data** for details.

Choose **Remove pre-flight** to disarm the selected cell. Guards live in the open tab. Restarting the kernel clears registered IDs, so run setup and register the original data again before using an ID guard. Closing the tab clears its guards.

### Live training

Select a training cell and open **Live training** next to **Pre-flight**. Opening the dashboard only reads local summaries. **Run & track** executes that cell once in the current kernel, including its Pre-flight guard if configured. Use **Interrupt** to stop it. Escape closes the dashboard while training continues.

AXON counts scalar PyTorch backward calls as steps and plots their targets. Gradient accumulation, scaled losses and multiple backward passes can change what that means. AXON checks notebook globals for a new `val_loss`, `epoch` and `total_steps`. For exact alignment, other frameworks, or a different sampling interval, import the helper in the tracked cell and log directly. This replaces automatic capture for the cell.

```python
from axon_live import log

# Inside the loop, after computing the losses
log(loss, val_loss, step=i + 1, epoch=epoch, total_steps=total_steps)
```

Only the training loss is required. Omit validation or pass `None` between evaluations. Explicit steps must be increasing positive integers. Pass `wait_ms` for measured loader wait. The helper is available during **Run & track**. Reading device scalars can synchronize the GPU.

- The chart shows sampled losses and an exponential moving average with weight 0.2. Click **Raw + EMA** to hide smoothing. Choose a recent run to view it and **+ Compare** on another to overlay both by step. Fast loops and older history are downsampled to at most 1,024 points per run.
- The first NaN or infinite loss raises a persistent warning. Training continues until you interrupt it or the cell ends. **Stalled** means 60 seconds without a new loss sample. ETA uses average elapsed time per step when a total is available.
- CPU and RAM cover the whole system. GPU and VRAM show the first supported Linux DRM device or NVIDIA device 0 through `nvidia-smi`. Hardware figures can include unrelated work.
- With run history enabled, AXON stores dashboard summaries separately in `$AXON_HOME/live-training`, grouped by notebook path. Save before tracking to reopen the latest 12 runs. Pausing history keeps new summaries in memory only.
- An active tracked cell can finish after AXON closes. Reopen the same notebook to follow its saved measurements read-only. Save checkpoints from your code. Closing AXON drops queued cells, interactive input, later notebook output and access to the old kernel. Ordinary **Run** keeps its existing lifecycle.

### Local run history

**Diagnostics → Runs → Browse records** opens local JSON files, newest first. AXON saves one record per completed notebook cell, including Python errors, in `$AXON_HOME/run-history` (default `~/.config/axon/run-history`). Filenames use UTC, execution mode and outcome. The `previous` field links executions in kernel order. Use **Pause** or set `run_history = false` in settings to stop future writes. Existing files remain until you remove them.

- Records contain executed source, cell and notebook identity, Git HEAD when available, elapsed time, status, intent, guard results, interpreter, installed package versions and PyTorch build information. Failed writes and incomplete snapshots produce a warning.
- Before and after execution AXON reads common public seed and configuration names such as `seed`, `lr`, `config` and `hparams`, optimizer settings, default random state fingerprints and the PyTorch seed. Scalar metrics reflect changed names at cell end. Use named variables for settings and results you need to keep.
- AXON fingerprints dense numeric arrays with common names such as `X`, `y`, `X_train` and `labels`, along with registered, audited and guarded inputs. Hashing reads the full data and can involve device transfers. The records contain digests, shapes and dtypes. Keep dataset versions separately.
- Records are private local files. They can contain secrets in source or configuration. They omit notebook outputs and model weights. External files, uncommitted helper modules, custom random generators and intermediate loop values may be missing. A kernel crash can prevent the last write. Use the records to reconstruct an experiment and verify inputs. They cannot guarantee identical replay.

### Training intent and experiments

Run model and optimizer setup normally. Choose **Visualize** on a short training cell. **Overview** lists evidence from loss operations, backward targets and optimizer steps. It can flag disagreement between a classification loss and a softmax on the same scores. An unrelated softmax on a separate branch does not establish a mismatch.

Open **Lens → Diagnostics → Intent**. Choose **Minimize** or **Maximize** beside a recorded, named backward target, or enter the expectations below. Names refer to public variables in the current kernel. Clear a field by submitting it empty. Use **Visualize** again to check the new expectations.

| Field | Example | What Lens checks |
| --- | --- | --- |
| Objective direction | `max payoff` | The sign of the gradient reaching the named scalar during backward, combined with the optimizer's maximize setting. For `(-payoff).backward()`, select the original `payoff` by name. Mixed or missing evidence can leave direction unresolved. Momentum, regularization and other loss terms can change the actual update. |
| Prediction shape | `probabilities -1 * 10` | Last axis normalized over classes, any batch size, ten classes. Use `predictions * * 3` for shape only. The output is read at cell end. A live value can predate this trace. |
| Optimizer scope | `optimizer encoder head` | Compare the named optimizer's stepped trainable parameters with the requested module or parameter paths. Use names like `net.0` for submodules. Only one optimizer scope can be declared at a time. |
| Training curves | `min train_error validation_error` | Pair scalars recorded by the same **Track** or **Visualize** call. Use `max` for scores where higher is better. Positive gaps mean weaker validation. Two consecutive opposing changes trigger a review. |

- **Gradients** lets you step through optimizer calls. Expand a parameter to see pre-step L2 history, median and 95th percentile absolute gradient and zero percentage. Sparse COO values cover stored entries. A shift compares with the preceding 3–20 available norms. The highlighted range is a heuristic.
- **Runs** overlays measurements by reading number. Use consistent metric, optimizer and parameter names across cells. **New run** makes the current run a temporary baseline and starts fresh measurements without resetting model weights. **Save** stores a new named JSON file under `$AXON_HOME/lens-runs` (default `~/.config/axon/lens-runs`). **Baseline** opens one for comparison. Files contain names, cell keys, expectations, scalar readings and gradient summaries. Save before restarting the kernel to keep the active run. Named summaries link to the separate local execution records when available. They omit source and model weights.
- **Data → Audit dataset** accepts `X`, `X y` or `X y X_valid y_valid` as space-separated variable names. Use dense real PyTorch tensors or numeric NumPy arrays with samples first. Lens scans finite rows, compares exact row identities, checks repeated inputs with conflicting targets and reports shape, count, non-finite and class coverage issues. Single integer labels are treated as classes. Overlap deserves review even when it is intentional. Without stable IDs a permutation of unique targets can pass these checks. [Register a reference](#check-a-training-cell-before-it-runs) to detect it. Re-run after changing data.

Run `.venv/bin/python python/evaluate_training.py` for the training and data probes, or `.venv/bin/python python/evaluate_lens.py` for the earlier numerical diagnostics. See [the measurements and limitations](PROGRESS.md#neural-lens-evaluation).

## Matplotlib and Seaborn

In an empty notebook, open the command palette with **Ctrl+Shift+P**, choose **Open plotting example**, and press **Run all**. The [plotting example](examples/plots.ipynb) uses seeded synthetic data and demonstrates training curves and a Seaborn activation heatmap. It requires the plotting packages, without PyTorch or a GPU.

Normal `plt.show()`, inline figures and Seaborn charts use high-resolution PNG output. Under **Settings → Editor → Plot style**, choose **Ember** for orange and lavender on charcoal, **Match editor** to use your IDE colors, or **Library defaults**. Run the plotting cell again after changing styles. Saved images stay unchanged. Your own Matplotlib or Seaborn styling takes precedence until you switch presets or restart the kernel.

Click a figure or **Explore** to open the viewer. Use the wheel or **+ / −** to zoom up to 8×, drag to pan, press **0** to fit, and use **← / →** to browse figures. **Ctrl+C** copies the raster, **Ctrl+S** exports its original pixels and **Escape** closes the viewer. Export paths are relative to the primary workspace folder unless absolute. Existing destinations are protected.

The crosshair shows interpolated axis coordinates on supported linear and logarithmic plots. It works from saved axis metadata even after the kernel exits. Values describe the cursor location and may fall between data points. Category, time and heatmap axes use numeric coordinates. For vector export use `fig.savefig("figure.svg")` from the notebook.

## Projects and files

Click **Open Folder** in Explorer or press **Ctrl+K** followed by **Ctrl+O**. The Linux file chooser needs a working XDG desktop portal. You can also drop a local directory onto AXON, pass a directory on the command line, or open **Folder path** from the command palette. **Open path** accepts a filename. Relative paths start at the first workspace folder.

Opening a folder switches Explorer and keeps existing tabs open. Use **Add folder to workspace** to work across several independent roots. Right-click a root to remove it from a multi-folder workspace. Closing AXON remembers open files, roots and expanded directories. The clock above the tree opens recent folders.

| Action | Linux shortcut |
| --- | --- |
| Open a folder | Ctrl+K then Ctrl+O, or Ctrl+Alt+O |
| Toggle Explorer focus, return to editor | Ctrl+Shift+E, Ctrl+1 |
| Open Git Source Control | Ctrl+Shift+G |
| Toggle the sidebar | Click the AXON logo or press Ctrl+B |
| Find a file by name or path | Ctrl+P |
| Find text in the current file or notebook | Ctrl+F |
| Search workspace contents | Ctrl+Shift+F |
| Command palette, keyboard shortcuts | F1 or Ctrl+Shift+P, Ctrl+K then Ctrl+S |
| Next tab, previous tab, reopen closed file | Ctrl+Tab, Ctrl+Shift+Tab, Ctrl+Shift+T |
| Save all named files, close all saved tabs | Ctrl+K then S, Ctrl+K then Ctrl+W |
| Reveal in Explorer, copy active path, toggle Zen | Ctrl+K then R, Ctrl+K then P, Ctrl+K then Z |

With Explorer focused, use arrows to navigate, **Enter** to open, **F2** to rename and **Delete** to request Trash. **Ctrl+N** creates a file, **Ctrl+Shift+N** creates a folder, **Ctrl+D** duplicates, and **Ctrl+X/C/V** cuts, copies and pastes within AXON. Drag an item to move it or right-click for actions such as **Open in terminal**. Moves require a shared filesystem. AXON protects existing destinations and uses `gio trash` after confirmation. If the filesystem lacks Trash support the file stays in place. Recursive copies stop when encountering symlinks.

Open Python modules and UTF-8 text files up to 8 MiB beside notebooks. Click the AXON logo to show or hide the sidebar. If the window cannot fit both side panels, opening the sidebar closes Lens. The terminal button sits above Settings.

### Search

Switch between **Files**, **In file** and **Workspace** by clicking a tab or pressing its shortcut. Switching keeps your query. Use **↑** and **↓** to choose a result, **Enter** to open it or **Esc** to dismiss the picker.

- **Files** ranks file names, paths and fuzzy matches. For example, type `bgrm` to find `bigram.ipynb`. Recent files come first among equally ranked matches.
- **In file** searches the active document, including every notebook cell. **Workspace** searches text files and notebook sources across open folders. Both use the current editor text for open files. Select text before opening either search to start with that query.
- Text search ignores case by default. Toggle **Aa** for case sensitivity, **ab** for whole words or `.*` for regular expressions. Results show a highlighted excerpt, the file path, the cell number for notebooks and the line and column. Each nonempty match on a line has its own result.

The picker shows up to 500 results. Workspace scans skip links and common dependency and build directories and stop after 25,000 files. Content scans skip files over 4 MiB and read up to 96 MiB of files. Hidden entries follow **Settings → Workspace**.

### Git source control

Press **Ctrl+Shift+G**, click the branch icon in the left rail, or click the branch name in the status bar. AXON uses the system `git` executable. The path at the top identifies the repository. Click it to choose another workspace folder or the active file's directory. For a new project, choose **Initialize repository**.

- **Review changes.** Click a filename under **Changes** or **Staged changes** for a numbered diff. Notebook previews show cell sources by default. **Show JSON** includes saved outputs and metadata. Press **Esc** to return to the editor.
- **Commit.** Save the files you want to include. Use **+** to stage a file or **−** to unstage it. The controls beside section headings apply across the repository. Staging uses the entire saved file, including notebook outputs. Enter a message and press **Ctrl+Enter** in that field to commit the index.
- **Branches.** Click the branch name to search local and remote branches. Selecting a branch switches to it. The branch-plus button creates a branch and switches to it. Use the compare icon beside a branch to inspect differences from HEAD without switching, or the graph icon to filter the commit list.
- **Commits.** Select a graph entry to see its message, author, date, changed files and patch. Use **Copy SHA** for the full hash. Search by subject, author or abbreviated hash among the loaded commits. **Load more commits** adds 60 at a time, up to 600.
- **Remotes.** The cloud button fetches remote updates. **↓** shows incoming commits and **↑** shows outgoing commits relative to the upstream. Pull requires a fast-forward. Push asks you to confirm the destination. Remote commands use your configured Git credentials. Use the terminal for interactive authentication, conflict resolution, merges and rebases.

### Markdown files and writing tools

Open a `.md`, `.markdown`, `.mdown` or `.mkd` file in Explorer. The file toolbar offers **Source**, **Split** and **Preview**. **Ctrl+Shift+V** toggles full preview. **Ctrl+K** then **V** opens a live preview on the right. **Esc** returns to source. Preview uses the current buffer, including unsaved edits. Each tab keeps its own view while open. The panes scroll independently.

The native renderer supports headings, lists, tables, fenced code, equations and local PNG/JPEG images under the document directory. Remote images and symlinks are blocked. HTTP and HTTPS links open only on click. Previewing a file does not start a kernel or execute code blocks.

**Harper** checks English spelling and grammar locally after a pause in typing. Select an underline and press **Ctrl+.**, or click **Harper** in the status bar. Choose a replacement marked with an arrow to apply it, or select the message alone to highlight the original. **Ctrl+Z** undoes a replacement. Turn checks off in **Settings → Editor → Writing**.

AXON integrates the [Harper language server](https://writewithharper.com/docs/integrations/language-server) used by the [Zed extension](https://github.com/zed-extensions/harper). It checks the active Markdown or text file, supported source comments and notebook cells while editing. In Python, AXON skips empty sources and plain code without possible comments or docstrings. Browsing a notebook leaves Harper asleep. Checks cover up to 512 KiB and display the first 64 findings. For an existing checkout, `./scripts/setup-harper.sh` installs just the server for x86_64 or aarch64 Linux. Set `AXON_HARPER_LS` to an absolute executable path to override the bundled server.

## Editor

| Action | Shortcut |
| --- | --- |
| New, open, save, save a copy, close tab | Ctrl+N, Ctrl+O, Ctrl+S, Ctrl+Shift+S, Ctrl+W |
| Quick open, commands, sidebar, settings | Ctrl+P, Ctrl+Shift+P, Ctrl+B, Ctrl+, |
| Execute, advance, insert below and advance | Ctrl+Enter, Shift+Enter, Alt+Enter |
| Inspect, visualize | Ctrl+I, Ctrl+Shift+V |
| Find a matching cell, replace all across cells | Ctrl+F, Ctrl+H |
| Show inferred type and shape | Hover or Ctrl+K then Ctrl+I |
| Complete, documentation, definition, format | Ctrl+Space, Shift+F1, F12, Ctrl+Shift+I |
| Toggle cell comments, undo, redo | Ctrl+/, Ctrl+Z, Ctrl+Shift+Z |
| Edit, command mode | Enter, Escape |
| Move or extend cell selection in command mode | J / K, Shift+J / Shift+K |
| Insert above or below, delete, undo cell operation | A / B, D D, Z |
| Markdown or code in command mode | M / Y |

Click in code to type. Use **+ Code** or **Markdown** under the last cell to append a cell, or use the **+** in the selected cell's header to insert below it. Newly inserted cells take keyboard focus. Select a cell and press **Enter** to edit, or double-click a Markdown preview. The **Edit** button also opens Markdown source. Use **Preview**, **Esc** or **Ctrl+Enter** to render Markdown. **Shift+Enter** renders and advances. These Markdown shortcuts do not execute adjacent Python cells.

Notebook Markdown cells open in preview mode alongside saved outputs. AXON prepares nearby previews on open and reuses parsed cells while scrolling. Write `$x_i$` for math in a sentence or `$$y = \frac{a}{b}$$` for a larger, centered equation. Aligned equations, basic matrices and boxed formulas are supported. Unsupported formulas fall back to source.

Equations render in the background using the bridge's Matplotlib, independently of the notebook kernel. Rendering leaves notebook JSON unchanged. To clear the 4 MiB local equation image cache, close AXON and delete `equations-v2.json` in the AXON settings directory.

Drag a cell's empty header area to reorder. The command palette also exposes split, merge, duplicate, raw cells, folding, diagnostics, run ranges, script export, stripped copies, recent files, recovery, and Zen mode. Use a unique filename for Save As and exports. Existing destinations are protected.

### Python suggestions and types

AXON starts Pyrefly in the background when the window opens and keeps it running. Harper still loads on demand and shuts down after two idle minutes.

**Parameter hints** appear beside the caret when you type `(` after a Python callable or move inside an existing call. The highlighted parameter follows the caret as you type commas or keyword arguments. Pyrefly supplies names, types, defaults and return types when available. Press **Esc** to dismiss the hint and **Ctrl+Shift+Space** to reopen it. AXON can resolve functions from earlier notebook cells without executing them.

Type two letters, enter a dot after a name, or press **Ctrl+Space** to open suggestions at the caret. Use **↑** and **↓** to select, **Enter** or **Tab** to accept, and **Esc** to dismiss. The menu displays symbols and their kinds. It sends no code to an AI service.

AXON shows inferred dimensions beside supported PyTorch and NumPy assignments and underlines shape mismatches before execution. For example, `torch.randn(32, 128) @ torch.randn(64, 10)` has conflicting inner dimensions. Hover the underline to inspect the diagnostic. Inline labels leave the saved source unchanged. Shape checks cover up to 512 KiB in the target cell or Python file, 256 hints and 100 diagnostics. Select a dependent cell to refresh its results after upstream edits.

Press **Ctrl+K** then **Ctrl+I** to see an inferred type. You can also hover names across cells. For example, put `import torch` and `features = torch.randn(32, 128)` in one cell and `logits = features @ torch.randn(128, 10)` in the next. Hovering `logits` shows `torch.Tensor[[32, 10]]` without executing either cell. [Pyrefly shape stubs](https://pyrefly.org/en/docs/tensor-shapes-setup/) cover supported PyTorch and NumPy operations. Unknown dimensions and unsupported operations may produce incomplete types. Inspect a running kernel for actual values.

Pyrefly reads code in notebook order through the target cell. It can see unsaved source, local modules and packages in the selected environment. Out-of-order kernel state, magics and dynamic imports can differ from this static view. AXON installs its own analysis tools separately from project environments. Rerun `./scripts/setup.sh` when upgrading an older checkout.

### Appearance

Press **Ctrl+,** or use the Settings gear. Select a tab or press **↑/↓** to switch tabs. **Ctrl+F** filters tabs and shortcuts. **Esc** clears the search first. **Apply** or **Ctrl+S** saves and keeps Settings open. **Done**, **×** and **Esc** save and close. **Cancel** discards changes since the last save. **Reset tab** restores the defaults for the current tab.

Under **Appearance**, select a tile to preview Carbon (the default), [Ayu Dark](https://github.com/ayu-theme/ayu-colors/blob/master/themes/dark.yaml), Tokyo Night, One Dark Pro or Nord. Each theme sets the notebook chrome, editor syntax, terminal palette and selection colors. The first **Accent color** swatch follows the theme. Pick any of the seven other colors to keep that accent when switching themes.

The sample cell previews the font, line height, corner radius and syntax colors without running code. **Font family** searches installed fonts. The editor and terminal share the selected family and size. JetBrains Mono ships in regular, italic, bold and bold italic. Use a monospace family to keep the terminal grid aligned.

Click a dot beside **Syntax colors** to edit a common token, or open the menu for all tokens. Enter a six-digit hex value to override a color across themes. Clear the value to restore the theme color.

**File icons** switches between [Symbols](https://github.com/miguelsolorio/vscode-symbols) (default) and AXON in Explorer, tabs, Quick Open, search results and Source Control. The Symbols icons and associations come from [zed-symbols](https://github.com/sebastiandotdev/zed-symbols) 1.2.0 under the MIT license.

**Keymap** lists default shortcuts. To add custom bindings, open **settings.toml** from the footer and relaunch after saving.

### Integrated terminal

Press **Ctrl+J** or **Ctrl+grave** to show or hide the bottom panel. The first open starts an interactive shell in the explorer directory. Further toggles preserve the session. The down arrow beside **+** sets the default executable for new shells. Linux uses the login shell and Windows uses `COMSPEC` or `cmd.exe`. New shells inherit the project's selected virtual environment.

| Terminal action | Control |
| --- | --- |
| Start a separate session | Ctrl+Shift+grave or **+** |
| Split the active group | Ctrl+Shift+5 or the columns icon |
| Switch between shells | Ctrl+PageUp / Ctrl+PageDown or click a tab |
| Resize or maximize | Drag the top edge or a pane divider, or use the expand icon |
| Copy and paste | Ctrl+Shift+C / Ctrl+Shift+V |
| Select a word, a line or all history | Double-click, triple-click or Ctrl+Shift+A |
| Search backward, repeat search | Ctrl+Shift+F, F3 |
| Scroll a page, jump to top or bottom | Shift+PageUp / PageDown, Shift+Home / End |
| Zoom the terminal, reset zoom | Ctrl+wheel, Ctrl+0 |
| Clear scrollback and request a redraw | Ctrl+Shift+K |
| End the active shell | Ctrl+Shift+W or the trash icon |

Click inside a pane to focus it. Ctrl+C interrupts the foreground program. Right-click for terminal actions. Hold Shift for text selection while an application captures mouse input. Closing the panel with **×** hides running shells. Closing AXON ends them. Shell commands run with your own permissions.

### Environments and recovery

Open **Python environments** with the Python button at the top, the status bar interpreter, or **Ctrl+Shift+P → Python environment**. The heading shows the target folder. Opening the manager discovers paths without running project interpreters. Selecting a row runs that Python to read package information. Only select trusted executables and install trusted packages.

1. Choose **Create with uv**, enter a fresh directory name such as `.venv` or `.venv 3.13` to request a version, and press Enter. **Create with venv** uses the selected interpreter and pip. Both include ipykernel, NumPy, scikit-learn, Matplotlib, Seaborn and SciPy. Installation needs a package index or populated caches. AXON leaves existing directories alone.
2. To reuse an environment, select its row or enter the absolute path to its Python executable. AXON lists project environments, installed uv interpreters, common Conda paths, active environments and Python kernelspec executables. Missing dependencies appear beside their names. **Kernel + plots + ML** installs the notebook dependencies in a writable virtual environment. After an interrupted setup, refresh and inspect the folder before retrying.
3. Use **Install** for space-separated names or exact pins such as `numpy pandas==3.0.0`. Filter installed packages by name. The minus button requests confirmation before uninstalling. These changes target the selected venv directly. Use the terminal for project dependency declarations, `uv add` and `uv sync`. AXON leaves `pyproject.toml` and `uv.lock` unchanged.
4. Choose **Use for project** to switch the current tab and remember the interpreter for future tabs under this project root. Switching a running kernel requires confirmation and clears its live variables. Other open tabs keep their kernels. Open a new terminal to inherit the selected venv through PATH and VIRTUAL_ENV. Existing shells stay unchanged. Restart kernels after changing packages.

System Python, Conda environments and AXON's private bridge are read-only in the package manager. Kernels require ipykernel and use the selected executable directly. Kernelspec wrapper arguments and non-Python kernels are unsupported.

Settings, session data and recovery notebooks live under `~/.config/axon` or `AXON_HOME`. Edit the generated `settings.toml` and relaunch for other settings. Examples of accepted keys follow.

```toml
theme = "Carbon"
plot_style = "Ember"
font_family = "JetBrains Mono"
font_size = 14.0
cell_radius = 12.0
terminal_height = 264.0
shell = ""
scrollback = 10000
line_height = 1.5
wrap = false
autosave_ms = 1800
run_history = true
trace_mb = 512
trace_ops = 2048
minimap = 64.0
primary = 0x8b9cff
large_grad = 100.0
small_grad = 0.0000001
update_warning = 0.2

[syntax]
keyword = "#bb9af7"
function = "#7aa2f7"

[shortcuts]
ctrl-alt-r = "Restart and run all"
```

Set `autosave_ms = 0` for recovery snapshots only. Unsaved tabs also use recovery snapshots. **Recover** lists saved copies. Use Save As to write the selected copy to a new file. The interval before the first snapshot is unprotected. If a file changes on disk, use Save As and reconcile it with the changed file. AXON refuses to replace a symlink.

To diagnose a missing kernel, check that `/absolute/path/to/python -m ipykernel --version` works. Use `AXON_PYTHON` to override the bridge executable independently of a tab's kernel. Markdown math uses the bridge's Matplotlib. For testing, see [CONTRIBUTING.md](CONTRIBUTING.md).
