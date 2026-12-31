#Requires -Version 7.3
$ErrorActionPreference = 'Stop'
$PSNativeCommandUseErrorActionPreference = $true
python -m venv "$env:RUNNER_TEMP/axon-builder"
$tools = "$env:RUNNER_TEMP/axon-builder/Scripts"
'uv==0.9.30 --hash=sha256:88a2190810684830a1ba4bb1cf8fb06b0308988a1589559404259d295260891c' |
    Set-Content "$env:RUNNER_TEMP/axon-builder.txt" -Encoding ascii
& "$tools/python.exe" -m pip install --only-binary :all: --require-hashes -r "$env:RUNNER_TEMP/axon-builder.txt"
$tools | Out-File -FilePath $env:GITHUB_PATH -Encoding utf8 -Append
