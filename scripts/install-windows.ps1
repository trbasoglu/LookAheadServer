<#
.SYNOPSIS
    LookAhead sunucusunu ve NPClient64.dll'i kurar, TrackIR kayıt defteri yönlendirmesini yapar.

.DESCRIPTION
    1. (İsteğe bağlı) cargo build --release ile derler.
    2. lookahead-server.exe, NPClient64.dll ve TrackIR.exe'yi kurulum klasörüne kopyalar.
    3. HKCU\Software\NaturalPoint\NATURALPOINT\NPClient Location\Path değerini
       kurulum klasörüne (sonunda '\' ile) yönlendirir. Oyunlar DLL'i
       "Path + NPClient64.dll" olarak yüklediği için sondaki '\' zorunludur.
    4. Önceki değeri (ör. opentrack) yedekler; -Uninstall ile geri yükler.
    5. lookahead_telemetry.dll'i bulunan ETS2/ATS kurulumlarının bin\win_x64\plugins
       klasörüne kopyalar (HUD telemetrisi). Bulunamazsa -GameDir ile oyun klasörünü verin.

.EXAMPLE
    .\install.cmd
    .\install.cmd -SkipBuild
    .\install.cmd -AddFirewallRule      (yönetici olarak)
    .\install.cmd -Uninstall
    .\install.cmd -GameDir "D:\Games\Euro Truck Simulator 2"
#>
[CmdletBinding()]
param(
    [string]$InstallDir = (Join-Path $env:LOCALAPPDATA 'LookAhead'),
    [switch]$SkipBuild,
    [switch]$AddFirewallRule,
    [switch]$Uninstall,
    [string[]]$GameDir = @()
)

$ErrorActionPreference = 'Stop'

$RepoRoot      = Split-Path -Parent $PSScriptRoot
$ReleaseDir    = Join-Path $RepoRoot 'target\release'
$Files         = @('lookahead-server.exe', 'NPClient64.dll', 'TrackIR.exe')
$NpKey         = 'HKCU:\Software\NaturalPoint\NATURALPOINT\NPClient Location'
$BackupKey     = 'HKCU:\Software\LookAhead'
$BackupValue   = 'PreviousNPClientPath'
$GameProcesses = @('eurotrucks2', 'amtrucks')
$FirewallName  = 'LookAhead Server (4242)'
$PluginFile    = 'lookahead_telemetry.dll'
$GameFolders   = @('Euro Truck Simulator 2', 'American Truck Simulator')

function Write-Step($text) { Write-Host "==> $text" -ForegroundColor Cyan }
function Write-Ok($text)   { Write-Host "  [OK] $text" -ForegroundColor Green }
function Write-Warn2($text){ Write-Host "  [!] $text" -ForegroundColor Yellow }
function Fail($text)       { Write-Host "  [HATA] $text" -ForegroundColor Red; exit 1 }

function Get-RegistryPath {
    if (Test-Path $NpKey) {
        return (Get-ItemProperty -Path $NpKey -Name 'Path' -ErrorAction SilentlyContinue).Path
    }
    return $null
}

function Assert-GamesClosed {
    $running = Get-Process -Name $GameProcesses -ErrorAction SilentlyContinue
    if ($running) {
        Fail "Önce oyunu kapatın ($($running.ProcessName -join ', ')). Oyun açıkken NPClient64.dll kilitli olur."
    }
}

function Stop-InstalledProcesses {
    $full = [IO.Path]::GetFullPath($InstallDir)
    Get-Process -Name 'lookahead-server', 'TrackIR' -ErrorAction SilentlyContinue |
        Where-Object { $_.Path -and $_.Path.StartsWith($full, [StringComparison]::OrdinalIgnoreCase) } |
        ForEach-Object {
            Write-Warn2 "Çalışan $($_.ProcessName) (PID $($_.Id)) kapatılıyor"
            Stop-Process -Id $_.Id -Force
            $_.WaitForExit(3000) | Out-Null
        }
}

function Test-Pe64([string]$path) {
    $bytes = [IO.File]::ReadAllBytes($path)
    $peOffset = [BitConverter]::ToInt32($bytes, 0x3C)
    $machine = [BitConverter]::ToUInt16($bytes, $peOffset + 4)
    return $machine -eq 0x8664
}

function Get-GameDirs {
    # [IO.Path]::Combine instead of Join-Path: Windows PowerShell's Join-Path throws for a drive
    # that no longer exists (e.g. an unplugged Steam library still listed in libraryfolders.vdf).
    $dirs = New-Object System.Collections.Generic.List[string]
    foreach ($d in $GameDir) { if (Test-Path -LiteralPath $d) { $dirs.Add([IO.Path]::GetFullPath($d)) } }

    $steam = (Get-ItemProperty -Path 'HKCU:\Software\Valve\Steam' -Name 'SteamPath' -ErrorAction SilentlyContinue).SteamPath
    if ($steam) {
        $libraries = @($steam)
        $vdf = [IO.Path]::Combine($steam, 'steamapps', 'libraryfolders.vdf')
        if (Test-Path -LiteralPath $vdf) {
            foreach ($m in [regex]::Matches((Get-Content -LiteralPath $vdf -Raw), '"path"\s+"([^"]+)"')) {
                $libraries += $m.Groups[1].Value -replace '\\\\', '\'
            }
        }
        foreach ($lib in ($libraries | Select-Object -Unique)) {
            if (-not (Test-Path -LiteralPath $lib)) {
                Write-Warn2 "Steam kütüphanesi erişilemiyor, atlanıyor: $lib"
                continue
            }
            foreach ($game in $GameFolders) {
                $candidate = [IO.Path]::Combine($lib, 'steamapps', 'common', $game)
                if (Test-Path -LiteralPath ([IO.Path]::Combine($candidate, 'bin', 'win_x64'))) { $dirs.Add($candidate) }
            }
        }
    }
    return $dirs | Select-Object -Unique
}

function Test-IsAdmin {
    $id = [Security.Principal.WindowsIdentity]::GetCurrent()
    return (New-Object Security.Principal.WindowsPrincipal $id).IsInRole(
        [Security.Principal.WindowsBuiltInRole]::Administrator)
}

# ───────────────────────────── Kaldırma ─────────────────────────────
if ($Uninstall) {
    Write-Step 'LookAhead kaldırılıyor'
    Assert-GamesClosed
    Stop-InstalledProcesses

    $previous = $null
    if (Test-Path $BackupKey) {
        $previous = (Get-ItemProperty -Path $BackupKey -Name $BackupValue -ErrorAction SilentlyContinue).$BackupValue
    }
    if ($previous) {
        Set-ItemProperty -Path $NpKey -Name 'Path' -Value $previous
        Write-Ok "Kayıt defteri önceki değere geri alındı: $previous"
    } elseif (Test-Path $NpKey) {
        Remove-ItemProperty -Path $NpKey -Name 'Path' -ErrorAction SilentlyContinue
        Write-Ok 'Kayıt defteri Path değeri silindi'
    }
    if (Test-Path $BackupKey) { Remove-Item -Path $BackupKey -Recurse -Force }

    foreach ($dir in Get-GameDirs) {
        $plugin = [IO.Path]::Combine($dir, 'bin', 'win_x64', 'plugins', $PluginFile)
        if (Test-Path -LiteralPath $plugin) {
            Remove-Item -Path $plugin -Force
            Write-Ok "Telemetri eklentisi silindi: $plugin"
        }
    }

    if (Get-NetFirewallRule -DisplayName $FirewallName -ErrorAction SilentlyContinue) {
        if (Test-IsAdmin) {
            Remove-NetFirewallRule -DisplayName $FirewallName
            Write-Ok 'Güvenlik duvarı kuralı silindi'
        } else {
            Write-Warn2 'Güvenlik duvarı kuralını silmek için yönetici olarak çalıştırın'
        }
    }

    if (Test-Path $InstallDir) {
        Remove-Item -Path $InstallDir -Recurse -Force
        Write-Ok "Silindi: $InstallDir"
    }
    Write-Host "`nKaldırma tamamlandı." -ForegroundColor Green
    exit 0
}

# ───────────────────────────── Kurulum ─────────────────────────────
Write-Step 'Ön kontroller'
Assert-GamesClosed
if (Get-Process -Name 'opentrack' -ErrorAction SilentlyContinue) {
    Write-Warn2 'opentrack açık. Takibi başlattığında kayıt defterini kendi klasörüne geri yazar; opentrack''i kapatın.'
}

if (-not $SkipBuild) {
    Write-Step 'Derleniyor (cargo build --release)'
    if (-not (Get-Command cargo -ErrorAction SilentlyContinue)) {
        Fail 'cargo bulunamadı. Rust kurun (https://rustup.rs) veya -SkipBuild ile hazır derlemeyi kullanın.'
    }
    Push-Location $RepoRoot
    try {
        & cargo build --release
        if ($LASTEXITCODE -ne 0) { Fail "cargo build başarısız (çıkış kodu $LASTEXITCODE)" }
    } finally {
        Pop-Location
    }
}

foreach ($f in ($Files + $PluginFile)) {
    if (-not (Test-Path (Join-Path $ReleaseDir $f))) {
        Fail "$f bulunamadı: $ReleaseDir (önce derleyin veya -SkipBuild kullanmayın)"
    }
}
if (-not (Test-Pe64 (Join-Path $ReleaseDir 'NPClient64.dll'))) {
    Fail 'NPClient64.dll 64-bit (x64) değil. ETS2/ATS 64-bit DLL bekler.'
}
Write-Ok 'Derleme çıktıları hazır, NPClient64.dll x64'

Write-Step "Dosyalar kopyalanıyor: $InstallDir"
Stop-InstalledProcesses
New-Item -ItemType Directory -Force -Path $InstallDir | Out-Null
foreach ($f in $Files) {
    Copy-Item -Path (Join-Path $ReleaseDir $f) -Destination (Join-Path $InstallDir $f) -Force
    Write-Ok $f
}

Write-Step 'Kayıt defteri yönlendiriliyor'
$newPath = (([IO.Path]::GetFullPath($InstallDir)).TrimEnd('\', '/')) + '\'
$oldPath = Get-RegistryPath
if ($oldPath -and ($oldPath -ne $newPath)) {
    $alreadyBackedUp = (Test-Path $BackupKey) -and
        (Get-ItemProperty -Path $BackupKey -Name $BackupValue -ErrorAction SilentlyContinue)
    if (-not $alreadyBackedUp) {
        New-Item -Path $BackupKey -Force | Out-Null
        Set-ItemProperty -Path $BackupKey -Name $BackupValue -Value $oldPath
        Write-Ok "Önceki değer yedeklendi: $oldPath"
    }
}
New-Item -Path $NpKey -Force | Out-Null
Set-ItemProperty -Path $NpKey -Name 'Path' -Value $newPath -Type String

# Oyunun yapacağı birleştirmeyi aynen doğrula.
$loaded = (Get-RegistryPath) + 'NPClient64.dll'
if (Test-Path $loaded) {
    Write-Ok "Oyun bu DLL'i yükleyecek: $loaded"
} else {
    Fail "Doğrulama başarısız, dosya yok: $loaded"
}

Write-Step 'HUD telemetri eklentisi'
$games = @(Get-GameDirs)
if ($games.Count -eq 0) {
    Write-Warn2 'ETS2/ATS kurulumu bulunamadı. HUD için: install.cmd -GameDir "<oyun klasörü>"'
}
foreach ($dir in $games) {
    $pluginDir = [IO.Path]::Combine($dir, 'bin', 'win_x64', 'plugins')
    New-Item -ItemType Directory -Force -Path $pluginDir | Out-Null
    Copy-Item -Path (Join-Path $ReleaseDir $PluginFile) -Destination (Join-Path $pluginDir $PluginFile) -Force
    Write-Ok "$PluginFile -> $pluginDir"
}
if ($games.Count -gt 0) {
    Write-Warn2 'Oyun her açılışta "SDK eklentisi" uyarısı gösterir; Tamam deyin.'
}

if ($AddFirewallRule) {
    Write-Step 'Güvenlik duvarı kuralı'
    if (Test-IsAdmin) {
        Get-NetFirewallRule -DisplayName $FirewallName -ErrorAction SilentlyContinue | Remove-NetFirewallRule
        $exe = Join-Path $InstallDir 'lookahead-server.exe'
        New-NetFirewallRule -DisplayName $FirewallName -Direction Inbound -Program $exe `
            -Protocol UDP -LocalPort 4242 -Action Allow -Profile Private | Out-Null
        New-NetFirewallRule -DisplayName $FirewallName -Direction Inbound -Program $exe `
            -Protocol TCP -LocalPort 4242 -Action Allow -Profile Private | Out-Null
        Write-Ok 'UDP/TCP 4242 gelen bağlantılara izin verildi (Özel ağ)'
    } else {
        Write-Warn2 'Güvenlik duvarı kuralı için PowerShell''i yönetici olarak açıp tekrar çalıştırın.'
    }
}

Write-Host ''
Write-Host 'Kurulum tamamlandı.' -ForegroundColor Green
Write-Host "  Sunucu : $(Join-Path $InstallDir 'lookahead-server.exe')"
Write-Host '  Sıra   : 1) Sunucuyu başlat  2) Telefondan bağlan  3) ETS2/ATS''yi aç'
Write-Host '  Kontrol: Sunucu penceresinde Veri akışı''nda oyun adımı yeşil, "TrackIR okunuyor" görünmeli.'
Write-Host '           Pencere kapatılınca sunucu görev çubuğu tepsisinde çalışmaya devam eder.'
Write-Host "  Kaldır : $(Join-Path $PSScriptRoot 'install.cmd') -Uninstall"
