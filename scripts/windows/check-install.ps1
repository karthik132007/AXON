#Requires -Version 7.3
# Exercise the machine-wide MSI only on a disposable GitHub-hosted runner.
param([Parameter(Mandatory)][string] $Stage)
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true
if (!$IsWindows -or $env:GITHUB_ACTIONS -ne 'true' -or $env:AXON_RUNNER_ENVIRONMENT -ne 'github-hosted') {
    throw 'This check requires a disposable Windows GitHub-hosted runner.'
}
$root = Join-Path $env:ProgramFiles 'AXON'
$product = '{BA2644E4-F551-4675-95C6-9226EF75294C}'
$menu = Join-Path ([Environment]::GetFolderPath('CommonPrograms')) 'AXON.lnk'
$desktop = Join-Path ([Environment]::GetFolderPath('CommonDesktopDirectory')) 'AXON.lnk'
foreach ($path in $root, $menu, $desktop, "HKLM:/Software/Microsoft/Windows/CurrentVersion/Uninstall/$product") {
    if (Test-Path -LiteralPath $path) { throw "Existing installation at $path" }
}
$parent = Split-Path $Stage
$builds = @(Get-ChildItem -LiteralPath $parent -Filter 'setup-*' -Directory)
if ($builds.Count -ne 1) { throw 'Expected one Setup build' }
$build = $builds[0].FullName
$msi = Join-Path $build 'AXON.msi'
if (!(Test-Path -LiteralPath "$build/AXON Setup.exe")) { throw 'Missing Setup' }
$portable = Join-Path $parent 'portable test'
[IO.Compression.ZipFile]::ExtractToDirectory("$Stage.zip", $portable)
$zipRoot = Join-Path $portable (Split-Path $Stage -Leaf)
& "$zipRoot/setup-runtime.ps1"
& "$zipRoot/share/axon/venv/Scripts/python.exe" -I -c 'import torch, sklearn, ipykernel, win32api'
& "$zipRoot/share/axon/venv/Scripts/pyrefly.exe" --version

function Invoke-Installer($verb, $name) {
    $argsLine = "$verb `"$msi`" /qn /norestart /L*v `"$build/$name.log`" AXONSTART=1 AXONDESKTOP=1"
    $child = Start-Process msiexec.exe -ArgumentList $argsLine -Wait -PassThru
    if ($child.ExitCode) {
        Select-String -LiteralPath "$build/$name.log" -Pattern 'Return value 3' -Context 10,1
        throw "$name failed with code $($child.ExitCode)"
    }
}
$examples = @(Get-ChildItem -LiteralPath "$Stage/share/axon/examples" -Filter '*.ipynb')
if ($examples.Count -ne 8) { throw 'Incomplete lesson set' }
$files = @('bin/axon.exe','lib/axon/harper-ls.exe','share/axon/pyproject.toml')
$files += @($examples | ForEach-Object { "share/axon/examples/$($_.Name)" })
Invoke-Installer '/i' 'install'
try {
    foreach ($prefix in $root, $zipRoot) {
        foreach ($file in $files) {
            if ((Get-FileHash -LiteralPath "$prefix/$file").Hash -ne (Get-FileHash -LiteralPath "$Stage/$file").Hash) {
                throw "Payload mismatch for $prefix/$file"
            }
        }
    }
    foreach ($path in $menu, $desktop, "$root/share/axon/installed.txt") {
        if (!(Test-Path -LiteralPath $path)) { throw "Missing $path" }
    }
    Invoke-Installer '/fa' 'repair'
} finally {
    Invoke-Installer '/x' 'uninstall'
}
foreach ($path in $menu, $desktop, "$root/share/axon/installed.txt", "$root/bin/axon.exe") {
    if (Test-Path -LiteralPath $path) { throw "Unexpected leftover at $path" }
}
