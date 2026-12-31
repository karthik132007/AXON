# Axon IDE for Microsoft Store

The submission file is `target/store/RoviumLabs.AxonIDE_1.2.0.0_x64.msix` for AXON 0.2.0. Select the **MSIX** product in Partner Center for [Axon IDE, 9NV3T2F4R85L](https://apps.microsoft.com/detail/9NV3T2F4R85L). Upload only the original unsigned MSIX after the checks below. Microsoft signs it during publication. The build requires no paid certificate or Store credentials. [Microsoft's package requirements](https://learn.microsoft.com/windows/apps/publish/publish-your-app/msix/app-package-requirements) cover signing and versioning.

## Build

Use a short checkout path on x64 Windows with Git, Python 3.13, stable x64 MSVC Rust, Visual Studio C++ build tools and a Windows SDK with MakeAppx. Run in PowerShell from the repository root.

```powershell
python -m venv target/store-builder
target/store-builder/Scripts/python.exe scripts/windows/msix.py
Get-FileHash target/store/*.msix -Algorithm SHA256
```

The **Microsoft Store x64 package** workflow runs on pushes to dev and main and supports manual runs. Download the `store-msix-x64` artifact, extract it and compare the package hash with the adjacent `.sha256`. This workflow has read-only repository access. Its output stays separate from GitHub Releases, ZIP, Setup/MSI, DMG and Linux packages. It has no submission step.

- The builder maps stable Cargo `M.m.p` to `(M+1).m.p.0` for a positive Store major and a reserved revision. Check that this exceeds every previous submission for this identity before uploading. Bump the Cargo version for a replacement.
- The manifest uses `RoviumLabs.AxonIDE`, `CN=31B309B6-7F88-4A87-A63D-1C1598947E17`, `Rovium Labs` and x64. The expected family is `RoviumLabs.AxonIDE_nagnsjdg51w06`. The SID, family name and MSA ID are not manifest fields. The app targets Windows Desktop build 19041 and later.
- The build compiles the `microsoft-store` feature in a separate tree with examples from HEAD. It excludes the GitHub updater, its command and its installer worker. The Store supplies updates and the [Visual C++ desktop framework](https://learn.microsoft.com/troubleshoot/developer/visualstudio/cpp/libraries/c-runtime-packages-desktop-bridge).
- CPython 3.13.17, Jupyter, CPU PyTorch, plotting, ML and language tools ship in the package. The bridge and fonts are embedded in AXON. The default kernel works offline. Git commands use a separately installed Git. The package is read-only. Project environments can use a chosen external interpreter. Creating one from the packaged Python uses uv to fetch a stable managed base outside the versioned WindowsApps path and can require network access.
- When updating `packaging/windows/requirements.txt`, resolve the Windows CPython 3.13 wheels for `python/pyproject.toml` including the Lens extra and the CPU index. Include the Pyrefly group without transitive dependencies and the reviewed uv wheel. Pin each exact wheel hash. Recheck native DLL dependencies on a clean machine. PyTorch 2.16.0+cpu requires `VCRUNTIME140_THREADS.dll`, absent in Desktop 14.0.33321.0. The pinned 2.10.0+cpu wheel passed the import check against that framework. Recreate logos with `rsvg-convert -w SIZE -h SIZE assets/axon.svg -o packaging/windows/Assets/LogoSIZE.png` for 44, 50 and 150.

## Verify the candidate

MakeAppx packs with semantic validation and unpacks the package. The builder checks the identity, entry point, capability, PNG dimensions, x64 binaries, updater exclusion, required runtime files, SHA-256 block map and every round-tripped file. Windows builds then run `scripts/windows/test_msix_runtime.py` against the extracted files with a system-only PATH and temporary Unicode workspace. This exercises uv, a virtual environment, Pyrefly, Ruff, the Jupyter bridge, CPU gradients, a cmd child, and read/write of a notebook copy. No lesson code runs.

To repeat on a downloaded package, run from the same source revision in a Windows SDK developer shell. Use a new empty destination each time.

```powershell
$package = (Resolve-Path .\target\store\RoviumLabs.AxonIDE_1.2.0.0_x64.msix).Path
$work = New-Item -ItemType Directory -Path "$env:TEMP\axon-$([guid]::NewGuid())"
MakeAppx.exe unpack /p $package /d "$work\files"
if ($LASTEXITCODE) { throw 'SDK unpack failed' }
target/store-builder/Scripts/python.exe scripts/windows/test_msix_runtime.py "$work\files"
```

## Install and certify in a disposable Windows VM

Use a clean interactive x64 VM with Developer Mode enabled and the Windows App Certification Kit (WACK) installed. Check for the x64 `Microsoft.VCLibs.140.00.UWPDesktop` framework at least 14.0.33321.0 with `Get-AppxPackage Microsoft.VCLibs.140.00.UWPDesktop`. If missing, install Microsoft's [x64 Desktop framework](https://aka.ms/Microsoft.VCLibs.x64.14.00.Desktop.appx) with `Add-AppxPackage`. The Store normally supplies it.

Register the SDK-extracted files from the previous step as a development layout in Windows PowerShell. Use a fresh extraction for registration so the smoke test leaves no caches in the layout. Keep this directory until removal. This checks activation with package identity. Use a private Store flight for the final install and update tests.

```powershell
MakeAppx.exe unpack /p $package /d "$work\layout"
if ($LASTEXITCODE) { throw 'SDK unpack failed' }
Add-AppxPackage -Register "$work\layout\AppxManifest.xml" -ErrorAction Stop
$app = Get-AppxPackage RoviumLabs.AxonIDE
if ($app.PackageFamilyName -ne 'RoviumLabs.AxonIDE_nagnsjdg51w06' -or $app.Architecture -ne 'X64') { throw 'Identity mismatch' }
```

1. Launch from Start as a standard user with no Python, uv or developer PATH. Verify the logo, a writable initial directory and absence of **Check for updates**. Disconnect from the network, run a new cell with Ctrl+Enter, import torch, draw a plot, interrupt and restart. Confirm no setup prompt, GitHub updater request or elevation.
2. Open a disposable notebook with a space and accented character in its path through **Open with → Axon IDE** and the picker. Verify no cell runs on open. Save, Save As, close and reopen. Test recovery on a copy. Check the original remains unchanged after Save As.
3. Reconnect. Create a project environment in a writable project, install a test package, select it, run `import sys; print(sys.executable)`, then restart. Check the same interpreter in a new integrated terminal. Test PowerShell and cmd, child processes, splits and exit. Confirm the bundled runtime rejects edits. Test diagnostics and a Markdown spelling suggestion.
4. Run the [Windows App Certification Kit](https://learn.microsoft.com/windows/uwp/debug-test-perf/windows-app-certification-kit) on the installed app. Select the Store package tests, save the XML report and resolve all required failures.
5. Uninstall with `Get-AppxPackage RoviumLabs.AxonIDE | Remove-AppxPackage`. Confirm the Start entry disappears and saved projects remain. On a separate test VM verify upgrade to a higher version through a private Store flight, including project environment, notebook and settings survival.

## Manual submission

In Partner Center, choose the reserved product and a draft submission, add the **original** MSIX and check package acceptance, architecture and version. Keep publishing under manual control. Review the listing, privacy declarations and age rating before requesting certification. A local validation pass cannot establish Partner Center acceptance.

Suggested explanation for the restricted capability `runFullTrust` follows.

> Axon IDE is a native Win32 notebook editor. It opens and saves user-selected projects, runs Python code at the user's request in local Jupyter kernels, manages user-selected virtual environments and starts interactive terminal shells and language tools. These operations need ordinary desktop process and file access. The application runs as the signed-in user. Microsoft Store manages application updates.
