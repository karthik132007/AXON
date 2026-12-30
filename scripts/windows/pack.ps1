#Requires -Version 7.3
param([Parameter(Mandatory)][string] $Stage)
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true
$stage = (Resolve-Path -LiteralPath $Stage).Path
$source = (Resolve-Path -LiteralPath (Join-Path (Split-Path $PSCommandPath) 'Setup.cs')).Path
$work = (New-Item -ItemType Directory -Path (Join-Path (Split-Path $stage) "setup-$([guid]::NewGuid())")).FullName
$uv = (Get-Command uv.exe -CommandType Application).Source
# Pin the uv 0.9.30 win_amd64 Python wheel executable and ship its notices.
if ((Get-FileHash -LiteralPath $uv).Hash -ne '4ABABEEF840290AE27E56C41A45813189497BF8AB20AC56BB44160A0BDDBAC17') {
    throw 'This builder requires the reviewed uv 0.9.30 x64 Windows wheel executable.'
}
$licenses = Join-Path (Split-Path $uv) '../Lib/site-packages/uv-0.9.30.dist-info/licenses'
$installer = New-Object -ComObject WindowsInstaller.Installer
$msi = "$work/AXON.msi"
$db = $installer.OpenDatabase($msi, 3)
function Import-SetupTable($name, $columns, $types, $keys, $rows) {
    $lines = @($columns, $types, "$name;$keys") + $rows
    $lines.Replace(';', [string][char]9).Replace('~',';') | Set-Content -LiteralPath "$work/$name.idt" -Encoding ascii
    try { $db.Import($work, "$name.idt") } catch { throw "Importing $name failed. $_" }
}
$metadata = cargo metadata --locked --no-deps --format-version 1 | ConvertFrom-Json
$version = ($metadata.packages | Where-Object name -EQ 'axon').version
if ($version -notmatch '^(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)\.(0|[1-9][0-9]*)$' -or
    [long]$Matches[1] -gt 255 -or [long]$Matches[2] -gt 255 -or [long]$Matches[3] -gt 65535) {
    throw 'Cargo version must be a stable MAJOR.MINOR.PATCH within Windows Installer limits.'
}
$summary = $db.SummaryInformation(20)
$summary.Property(2) = 'Installation Database'
$summary.Property(3) = 'AXON'
$summary.Property(4) = 'AXON'
$summary.Property(7) = 'x64;1033'
$summary.Property(9) = [guid]::NewGuid().ToString('B').ToUpperInvariant()
$summary.Property(14) = 500
$summary.Property(15) = 2
$summary.Persist()
Import-SetupTable Property 'Property;Value' 's72;l0' Property @(
    'ProductName;AXON','Manufacturer;AXON',"ProductVersion;$version",'ProductLanguage;1033',
    'ProductCode;{BA2644E4-F551-4675-95C6-9226EF75294C}','ALLUSERS;1','ARPNOMODIFY;1',
    'SecureCustomProperties;AXONSTART~AXONDESKTOP'
)
Import-SetupTable Directory 'Directory;Directory_Parent;DefaultDir' 's72;S72;l255' Directory @(
    'TARGETDIR;;SourceDir','ProgramFiles64Folder;TARGETDIR;.',
    'APP;ProgramFiles64Folder;AXON','BIN;APP;bin','LIB;APP;lib','TOOLS;LIB;axon',
    'SHARE;APP;share','DATA;SHARE;axon','EXAMPLES;DATA;examples','LICENSES;SHARE;licenses','NOTICES;LICENSES;axon',
    'ProgramMenuFolder;TARGETDIR;.','DesktopFolder;TARGETDIR;.','PersonalFolder;TARGETDIR;.'
)
Import-SetupTable Feature 'Feature;Feature_Parent;Title;Description;Display;Level;Directory_;Attributes' 's38;S38;L64;L255;I2;i2;S72;i2' Feature @('Main;;AXON;;1;1;APP;0')
$folders = [ordered]@{'bin'='BIN';'lib/axon'='TOOLS';'share/axon'='DATA';'share/axon/examples'='EXAMPLES';'share/licenses/axon'='NOTICES'}
$components = @()
$files = @()
$ddf = @('.OPTION EXPLICIT','.Set CabinetNameTemplate=app.cab','.Set DiskDirectoryTemplate=.','.Set Cabinet=on','.Set Compress=on','.Set CompressionType=MSZIP','.Set MaxDiskSize=0')
function Add-SetupFile($folder,$path,$name) {
    $file = Get-Item -LiteralPath $path
    if ($name -notmatch '^[a-zA-Z0-9._-]+$') { throw "Unexpected filename $name" }
    $n = $script:files.Count + 1
    $key = if ($name -eq 'axon.exe') {'AxonExe'} else {"F$n"}
    # Keep the component ID stable when the file contents or sequence changes.
    $digest = [Security.Cryptography.SHA256]::HashData([Text.Encoding]::UTF8.GetBytes("AXON/$folder/$name"))
    $guid = [guid]::new([byte[]]$digest[0..15]).ToString('B').ToUpperInvariant()
    $script:components += "C$n;$guid;$folder;256;;$key"
    $script:files += "$key;C$n;F$n|$name;$($file.Length);;;512;$n"
    $script:ddf += ('"' + $file.FullName + '" ' + $key)
}
foreach ($folder in $folders.Keys) {
    foreach ($file in Get-ChildItem -LiteralPath "$stage/$folder" -File | Sort-Object Name) {
        Add-SetupFile $folders[$folder] $file.FullName $file.Name
    }
}
foreach ($name in 'LICENSE','README.md','GUIDE.md') { Add-SetupFile APP "$stage/$name" $name }
foreach ($name in 'LICENSE-MIT','LICENSE-APACHE') { Add-SetupFile NOTICES "$licenses/$name" "uv-$name.txt" }
'AXON Setup runtime-313' | Set-Content "$work/installed.txt"
Add-SetupFile DATA "$work/installed.txt" installed.txt
$components += 'StartLink;{54552486-4653-47E9-90BE-24DA37C595DD};ProgramMenuFolder;256;AXONSTART=1;'
$components += 'DeskLink;{916F10A8-69B3-4C61-8A5F-471727ECD1B1};DesktopFolder;256;AXONDESKTOP=1;'
Import-SetupTable Component 'Component;ComponentId;Directory_;Attributes;Condition;KeyPath' 's72;S38;s72;i2;S255;S72' Component $components
Import-SetupTable FeatureComponents 'Feature_;Component_' 's38;s72' 'Feature_;Component_' @($components | ForEach-Object { 'Main;' + $_.Split(';')[0] })
Import-SetupTable File 'File;Component_;FileName;FileSize;Version;Language;Attributes;Sequence' 's72;s72;l255;i4;S72;S20;I2;i4' File $files
Import-SetupTable Media 'DiskId;LastSequence;DiskPrompt;Cabinet;VolumeLabel;Source' 'i2;i4;L64;S255;S32;S72' DiskId @("1;$($files.Count);;#app.cab;;")
Import-SetupTable Shortcut 'Shortcut;Directory_;Name;Component_;Target;Arguments;Description;Hotkey;Icon_;IconIndex;ShowCmd;WkDir' 's72;s72;l128;s72;s72;S255;L255;I2;S72;I2;I2;S72' Shortcut @(
    'Start;ProgramMenuFolder;AXON;StartLink;[#AxonExe];;AXON notebooks;;;;1;PersonalFolder',
    'Desktop;DesktopFolder;AXON;DeskLink;[#AxonExe];;AXON notebooks;;;;1;PersonalFolder'
)
Import-SetupTable InstallExecuteSequence 'Action;Condition;Sequence' 's72;S255;I2' Action @(
    'CostInitialize;;800','FileCost;;900','CostFinalize;;1000','InstallValidate;;1400','InstallInitialize;;1500',
    'ProcessComponents;;1600','UnpublishFeatures;;1800','RemoveShortcuts;;3200','RemoveFiles;;3500',
    'RemoveFolders;;3600','CreateFolders;;3700','InstallFiles;;4000','CreateShortcuts;;4500',
    'RegisterUser;;6000','RegisterProduct;;6100','PublishFeatures;;6300','PublishProduct;;6400','InstallFinalize;;6600'
)
Push-Location $work
try {
    $ddf | Set-Content app.ddf -Encoding oem
    & "$env:WINDIR/System32/makecab.exe" /F app.ddf | Out-Null
    $record = $installer.CreateRecord(1)
    $record.SetStream(1,"$work/app.cab")
    $view = $db.OpenView("INSERT INTO _Streams (Name, Data) VALUES ('app.cab', ?)")
    $view.Execute($record)
    $view.Close()
    $db.Commit()
    foreach ($obj in $view,$record,$summary,$db) { [void][Runtime.InteropServices.Marshal]::FinalReleaseComObject($obj) }
    Add-Type -AssemblyName System.Drawing
    $icon = [Drawing.Icon]::ExtractAssociatedIcon("$stage/bin/axon.exe")
    $stream = [IO.File]::Create("$work/axon.ico")
    try { $icon.Save($stream) } finally { $stream.Dispose(); $icon.Dispose() }
    ('[assembly: System.Reflection.AssemblyFileVersion("' + $version + '.0")]') | Set-Content SetupVersion.cs -Encoding ascii
    & "$env:WINDIR/Microsoft.NET/Framework64/v4.0.30319/csc.exe" /nologo /target:winexe /platform:x64 /optimize+ /win32icon:axon.ico '/out:AXON Setup.exe' '/resource:AXON.msi,app' "/resource:$uv,uv" "/resource:$stage/share/axon/pyproject.toml,project" $source SetupVersion.cs
    Get-FileHash -LiteralPath "$work/AXON Setup.exe" | Format-List -Property @('Path', 'Hash')
} finally { Pop-Location }
