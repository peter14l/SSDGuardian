param(
    [ValidateSet("Debug", "Release")]
    [string]$Configuration = "Debug",
    [switch]$Offline = $true
)

$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot
$engineManifest = Join-Path $root "src\engine\Cargo.toml"
$slnPath = Join-Path $root "src\desktop\SSDGuardian.sln"
$nugetCache = if ($env:NUGET_PACKAGES) { $env:NUGET_PACKAGES } else { Join-Path $env:USERPROFILE ".nuget\packages" }

Write-Host "=== Building Rust Engine ($Configuration) ===" -ForegroundColor Cyan
$cargoArgs = @("build", "--manifest-path", $engineManifest)
if ($Configuration -eq "Release") { $cargoArgs += "--release" }
if ($Offline) { $cargoArgs += "--offline" }
& cargo @cargoArgs
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

$rustTargetDir = Join-Path $root ("src\engine\target\" + $Configuration.ToLowerInvariant())
$dllPath = Join-Path $rustTargetDir "guardian_ffi.dll"
$appOutDir = Join-Path $root "src\desktop\SSDGuardian.App\bin\x64\$Configuration\net10.0-windows10.0.26100.0"
$testOutDir = Join-Path $root "tests\dotnet\SSDGuardian.Tests\bin\x64\$Configuration\net10.0\win-x64"

Write-Host "=== Restoring & Building .NET Solution ($Configuration) ===" -ForegroundColor Cyan
if ($Offline) {
    & dotnet restore $slnPath --source $nugetCache -p:Platform=x64
} else {
    & dotnet restore $slnPath -p:Platform=x64
}
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

& dotnet build $slnPath -c $Configuration -p:Platform=x64 --no-restore
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

if (Test-Path $dllPath) {
    foreach ($dest in @($appOutDir, $testOutDir)) {
        New-Item -ItemType Directory -Force -Path $dest | Out-Null
        Copy-Item -Force $dllPath (Join-Path $dest "guardian_ffi.dll")
    }
    Write-Host "Copied guardian_ffi.dll to .NET output directories." -ForegroundColor Green
}
