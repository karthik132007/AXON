#Requires -Version 7.3
param([switch] $CheckInstall, [string] $ReleaseAssets)
# Run from the repository root. Only -CheckInstall exercises the MSI on a disposable hosted runner.
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true
$stage = & "$PSScriptRoot/bundle-windows.ps1" -PassThru
& (Join-Path $PSScriptRoot 'windows' 'pack.ps1') -Stage $stage
if ($CheckInstall) { & "$PSScriptRoot/windows/check-install.ps1" -Stage $stage }
if ($ReleaseAssets) {
    $installer = @(Get-ChildItem -Path "$(Split-Path $stage)/setup-*/AXON Setup.exe" -File)
    if ($installer.Count -ne 1) { throw 'Expected one AXON Setup executable in the current build.' }
    New-Item -ItemType Directory -Path $ReleaseAssets -ErrorAction Stop | Out-Null
    Copy-Item -LiteralPath "$stage.zip" -Destination "$ReleaseAssets/AXON-windows-x64.zip"
    Copy-Item -LiteralPath $installer[0].FullName -Destination "$ReleaseAssets/AXON-windows-x64-setup.exe"
}
