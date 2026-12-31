#Requires -Version 7.3
param([switch] $CheckInstall, [string] $OutputDirectory)
# Run from the repository root. Only -CheckInstall exercises the MSI on a disposable hosted runner.
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true
$stage = & "$PSScriptRoot/bundle-windows.ps1" -PassThru
& (Join-Path $PSScriptRoot 'windows' 'pack.ps1') -Stage $stage
# Publish only this build's two user-facing packages, never the MSI work tree,
# temporary profiles or installer logs. Each bundle gets its own staging folder.
$parent = Split-Path $stage
$setup = @(Get-ChildItem -LiteralPath $parent -Directory -Filter 'setup-*' |
    ForEach-Object { Get-Item -LiteralPath (Join-Path $_.FullName 'AXON Setup.exe') })
if ($setup.Count -ne 1) { throw 'Expected one AXON Setup.exe for this build.' }
if (!$OutputDirectory) { $OutputDirectory = Join-Path $parent 'review' }
$review = New-Item -ItemType Directory -Path $OutputDirectory
$packages = Copy-Item -LiteralPath @($setup[0].FullName, "$stage.zip") -Destination $review.FullName -PassThru
$hashes = foreach ($file in $packages) {
    $hash = (Get-FileHash -Algorithm SHA256 -LiteralPath $file.FullName).Hash.ToLowerInvariant()
    "$hash  $($file.Name)"
}
$hashes | Set-Content -LiteralPath (Join-Path $review.FullName 'SHA256SUMS') -Encoding ascii
Write-Host "Unsigned Windows x64 test candidate in $($review.FullName)"
$hashes | Write-Host
if ($CheckInstall) { & "$PSScriptRoot/windows/check-install.ps1" -Stage $stage }
