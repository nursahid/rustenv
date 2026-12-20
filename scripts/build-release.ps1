# RustEnv Release & Code-Signing Build Script
#
# Unsigned build (default):
#   .\scripts\build-release.ps1
#
# Signed build with a PFX certificate from a trusted CA:
#   $env:SIGN_PFX = "C:\path\to\codesign.pfx"
#   $env:SIGN_PASSWORD = "your-pfx-password"
#   .\scripts\build-release.ps1
#
# Signed build with a custom command (e.g. Microsoft Trusted Signing / SignPath):
#   $env:SIGN_TOOL_CMD = 'signtool sign /v /fd sha256 /tr http://timestamp.acs.microsoft.com /td sha256 /dlib Azure.CodeSigning.Dlib.dll /dmdf metadata.json $f'
#   .\scripts\build-release.ps1

$ErrorActionPreference = "Stop"
$root = Split-Path -Parent $PSScriptRoot
Set-Location $root

Write-Host "==> Building release binary (cargo build --release)..."
cargo build --release
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

$exePath = Join-Path $root "target\release\rustenv.exe"
$signToolCmd = $env:SIGN_TOOL_CMD
if (-not $signToolCmd -and $env:SIGN_PFX) {
    $ts = if ($env:SIGN_TIMESTAMP_URL) { $env:SIGN_TIMESTAMP_URL } else { "http://timestamp.digicert.com" }
    $pwArg = if ($env:SIGN_PASSWORD) { "/p `"$($env:SIGN_PASSWORD)`"" } else { "" }
    $signToolCmd = "signtool sign /fd sha256 /tr $ts /td sha256 /f `"$($env:SIGN_PFX)`" $pwArg `$f"
}

if ($signToolCmd) {
    Write-Host "==> Signing target\release\rustenv.exe..."
    $exeCmd = $signToolCmd -replace '\$f', "`"$exePath`""
    cmd /c $exeCmd
    if ($LASTEXITCODE -ne 0) { throw "Signing rustenv.exe failed (exit $LASTEXITCODE)" }
}

$isccCandidates = @(
    "C:\Program Files\Inno Setup 7\ISCC.exe",
    "C:\Program Files (x86)\Inno Setup 7\ISCC.exe",
    "C:\Program Files (x86)\Inno Setup 6\ISCC.exe",
    "C:\Program Files\Inno Setup 6\ISCC.exe"
)
$iscc = $isccCandidates | Where-Object { Test-Path $_ } | Select-Object -First 1
if (-not $iscc) { throw "Inno Setup ISCC.exe not found." }

Write-Host "==> Compiling RustEnv.iss with $iscc..."
if ($signToolCmd) {
    & $iscc /Q /DEnableSigning "/Srustenv_sign=$signToolCmd" "RustEnv.iss"
} else {
    & $iscc /Q "RustEnv.iss"
}
if ($LASTEXITCODE -ne 0) { exit $LASTEXITCODE }

$out = Get-Item (Join-Path $root "distribution\RustEnv-Setup-0.2.16.exe")
$mb = [math]::Round($out.Length / 1MB, 2)
Write-Host "==> Done: $($out.FullName) ($mb MB)"
