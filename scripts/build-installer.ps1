<#
.SYNOPSIS
    LookAhead kurulum paketini (Inno Setup) derler.

.DESCRIPTION
    1. cargo build --release ile sunucuyu, NPClient64.dll'i, TrackIR.exe'yi ve HUD eklentisini derler.
    2. Dosyaların varlığını ve 64-bit olduğunu kontrol eder.
    3. Sürümü Cargo.toml'dan okuyup Inno Setup ile dist\LookAhead-Setup-<sürüm>.exe üretir.

    Gerekenler: Rust (MSVC araç zinciri + Windows SDK) ve Inno Setup 6
    (winget install JRSoftware.InnoSetup).
#>
[CmdletBinding()]
param([switch]$SkipBuild)

$ErrorActionPreference = 'Stop'
$RepoRoot   = Split-Path -Parent $PSScriptRoot
$ReleaseDir = Join-Path $RepoRoot 'target\release'
$Files      = @('lookahead-server.exe', 'NPClient64.dll', 'TrackIR.exe', 'lookahead_telemetry.dll')

function Write-Step($text) { Write-Host "==> $text" -ForegroundColor Cyan }
function Write-Ok($text)   { Write-Host "  [OK] $text" -ForegroundColor Green }
function Fail($text)       { Write-Host "  [HATA] $text" -ForegroundColor Red; exit 1 }

function Test-Pe64([string]$path) {
    $bytes = [IO.File]::ReadAllBytes($path)
    $peOffset = [BitConverter]::ToInt32($bytes, 0x3C)
    return [BitConverter]::ToUInt16($bytes, $peOffset + 4) -eq 0x8664
}

function Find-Iscc {
    $command = Get-Command iscc.exe -ErrorAction SilentlyContinue
    if ($command) { return $command.Source }
    $candidates = @(
        (Join-Path ${env:ProgramFiles(x86)} 'Inno Setup 6\ISCC.exe'),
        (Join-Path $env:ProgramFiles 'Inno Setup 6\ISCC.exe'),
        (Join-Path $env:LOCALAPPDATA 'Programs\Inno Setup 6\ISCC.exe')
    )
    foreach ($candidate in $candidates) {
        if ($candidate -and (Test-Path -LiteralPath $candidate)) { return $candidate }
    }
    return $null
}

if (-not $SkipBuild) {
    Write-Step 'Derleniyor (cargo build --release)'
    if (-not (Get-Command cargo -ErrorAction SilentlyContinue)) {
        Fail 'cargo bulunamadı. Rust kurun: https://rustup.rs'
    }
    Push-Location $RepoRoot
    try {
        & cargo build --release
        if ($LASTEXITCODE -ne 0) { Fail "cargo build başarısız (çıkış kodu $LASTEXITCODE)" }
    } finally {
        Pop-Location
    }
}

Write-Step 'Derleme çıktıları kontrol ediliyor'
foreach ($f in $Files) {
    $path = Join-Path $ReleaseDir $f
    if (-not (Test-Path -LiteralPath $path)) { Fail "$f bulunamadı: $ReleaseDir" }
    if (-not (Test-Pe64 $path)) { Fail "$f 64-bit (x64) değil" }
    Write-Ok $f
}

$cargoToml = Get-Content -LiteralPath (Join-Path $RepoRoot 'Cargo.toml') -Raw
$match = [regex]::Match($cargoToml, '(?ms)^\[workspace\.package\].*?^version\s*=\s*"([^"]+)"')
if (-not $match.Success) { Fail 'Cargo.toml içinde [workspace.package] version bulunamadı' }
$version = $match.Groups[1].Value
Write-Ok "Sürüm $version"

Write-Step 'Kurulum paketi derleniyor (Inno Setup)'
$iscc = Find-Iscc
if (-not $iscc) {
    Fail 'Inno Setup 6 bulunamadı. Kurun: winget install JRSoftware.InnoSetup  (veya https://jrsoftware.org/isdl.php)'
}
& $iscc "/DAppVersion=$version" (Join-Path $RepoRoot 'installer\LookAhead.iss')
if ($LASTEXITCODE -ne 0) { Fail "Inno Setup başarısız (çıkış kodu $LASTEXITCODE)" }

$output = Join-Path $RepoRoot "dist\LookAhead-Setup-$version.exe"
Write-Host ''
Write-Host "Kurulum paketi hazır: $output" -ForegroundColor Green
Write-Host '  İmzasız: indirildiğinde Windows SmartScreen "Bilinmeyen yayımcı" uyarısı gösterir.'
