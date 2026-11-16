param([string]$OutputPath = (Join-Path (Split-Path -Parent $PSScriptRoot) 'daevanion_check.exe'), [switch]$Offline)
$ErrorActionPreference = 'Stop'
$taskArguments = @('build','--release','--locked','--bin','daevanion-check','--target','x86_64-pc-windows-msvc','-j','2')
if ($Offline) { $taskArguments += '--offline' }
Push-Location $PSScriptRoot
try {
    & cargo @taskArguments
    if ($LASTEXITCODE -ne 0) { throw 'Rust build failed' }
} finally { Pop-Location }
$taskDestination = [IO.Path]::GetFullPath($OutputPath)
New-Item -ItemType Directory -Path (Split-Path -Parent $taskDestination) -Force | Out-Null
Copy-Item -LiteralPath (Join-Path $PSScriptRoot 'target/x86_64-pc-windows-msvc/release/daevanion-check.exe') -Destination $taskDestination -Force
Get-FileHash -LiteralPath $taskDestination -Algorithm SHA256
