param(
    [string]$Version = "0.1.0"
)

$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot
$buildScript = Join-Path $PSScriptRoot "build.ps1"

Write-Host "=== Building Release Artifacts ===" -ForegroundColor Cyan
& $buildScript -Configuration Release -Offline:$true
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

$appBin = Join-Path $root "src\desktop\SSDGuardian.App\bin\x64\Release\net10.0-windows10.0.26100.0"
$distDir = Join-Path $root "dist\SSDGuardian-v$Version-win-x64"

if (Test-Path $distDir) { Remove-Item -Recurse -Force $distDir }
New-Item -ItemType Directory -Force -Path $distDir | Out-Null

Copy-Item -Recurse -Force "$appBin\*" $distDir

$zipPath = Join-Path $root "dist\SSDGuardian-v$Version-win-x64.zip"
if (Test-Path $zipPath) { Remove-Item -Force $zipPath }
Compress-Archive -Path "$distDir\*" -DestinationPath $zipPath -CompressionLevel Optimal

Write-Host "Package created: $zipPath" -ForegroundColor Green
