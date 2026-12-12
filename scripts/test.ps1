param(
    [ValidateSet("Debug", "Release")]
    [string]$Configuration = "Debug",
    [switch]$Offline = $true
)

$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot
$engineManifest = Join-Path $root "src\engine\Cargo.toml"
$testProj = Join-Path $root "tests\dotnet\SSDGuardian.Tests\SSDGuardian.Tests.csproj"

Write-Host "=== Running Rust Tests ===" -ForegroundColor Cyan
$cargoArgs = @("test", "--manifest-path", $engineManifest)
if ($Configuration -eq "Release") { $cargoArgs += "--release" }
if ($Offline) { $cargoArgs += "--offline" }
& cargo @cargoArgs
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

Write-Host "=== Running .NET Tests ===" -ForegroundColor Cyan
& dotnet test $testProj -c $Configuration -p:Platform=x64 --no-build --verbosity normal
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }
