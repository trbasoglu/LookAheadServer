# LookAhead — Windows PC Server & TrackIR Bridge (ETS2 / ATS)

> **⚠️ TEST DERLEMESİ — 21 Aralık 2026'da sona erer.**
> Bu derleme yalnızca test amaçlıdır. Production sürümüne geçmeden önce
> `main.rs` içindeki `EXPIRY` sabitini ve `check_expiry()` fonksiyonunu kaldırın.

<p align="center">
  <b>Android LookAhead uygulamasından gelen baş pozlarını okuyarak Euro Truck Simulator 2 ve American Truck Simulator'e doğrudan TrackIR verisi sağlayan bağımsız, yüksek performanslı Rust sunucusu.</b>
</p>

---

## 🚀 Temel Özellikler

1. **Opentrack Gerektirmez:**
   - Kendi ürettiği `NPClient64.dll` ile oyunun aradığı TrackIR arayüzünü doğrudan sunar. Harici köprü veya sanal joystick yazılımlarına gerek kalmaz.
2. **Ultra Düşük Gecikme (UDP):**
   - 30–60 Hz ikili (binary) UDP soketi üzerinden telefon pozlarını anlık okur.
   - Sıra dışı veya eski paketleri anında eler, HMAC-SHA256 ile sahte paketleri engeller.
3. **PC Tarafı Filtreleme & Eşleme:**
   - **One Euro Filter:** Ağ titreşimlerini süzer, durgunken sıfır titreme, hızlı hareketlerde sıfır gecikme sağlar.
   - **Kopma Davranışı:** 500 ms poz gelmezse son pozu tutar; 2 saniye boyunca gelmezse kamera görüntüsünü yumuşakça merkeze (0, 0, 0) çeker.
4. **Paylaşımlı Bellek (Shared Memory):**
   - Windows üzerinde `NPClient_SharedMemory` alanına pozları yazar; `NPClient64.dll` bu bellekten sıfır gecikmeyle okuyarak oyuna aktarır.
5. **Otomatik Keşif & QR Kod Eşleşmesi:**
   - `_lookahead._tcp` mDNS yayını ile telefon yerel ağda PC'yi otomatik keşfeder.
   - Tray menüsünden tek tuşla QR kod üretilir.
6. **Kendi Kendini Teşhis (Tanı Motoru):**
   - "Neden çalışmıyor?" özelliğiyle:
     1. Registry (`HKCU\Software\NaturalPoint\NATURALPOINT\NPClient Location`) yönlendirmesi
     2. `NPClient64.dll` dosya varlığı ve mimarisi
     3. ETS2 `config.cfg` `uset g_trackir "1"` ayarı
     4. ATS `config.cfg` `uset g_trackir "1"` ayarı
     5. Güvenlik duvarı UDP/TCP 4242 port durumu
     6. Son 2 saniyede gelen paket istatistikleri
     sırasıyla kontrol edilir.
7. **Çıkışı Bana Ver:**
   - Başka bir yazılım (Opentrack, FreeTrack vb.) kayıt defterini değiştirdiyse tek tuşla LookAhead'e geri alır.

---

## 🏗️ Çalışma Alanı (Workspace) Mimarisi

```text
LookAhead-Server/
├── Cargo.toml                # Kök workspace manifestosu
├── crates/
│   ├── protocol/             # İkili PosePacket ayrıştırma, HMAC, OneEuroFilter, PoseMapper, Shm struct
│   ├── npclient/             # NPClient64.dll (cdylib) TrackIR C-ABI istemci kütüphanesi
│   └── server/               # Tokio async UDP/TCP sunucusu, mDNS, SharedMemoryWriter, Tanı motoru, Tray menüsü
└── assets/                   # İkonlar ve kaynaklar
```

---

## 🛠️ Derleme ve Çalıştırma

### Gereksinimler:
- Rust 1.80+ (Önerilen: Rust 1.99+)
- Windows 10/11 x64 (Derleme geliştirme aşamasında Linux ve macOS üzerinde de çalışır)

### Derleme:
```bash
cargo build --release
```

Çıktılar:
- `target/release/lookahead-server` (veya `lookahead-server.exe`)
- `target/release/NPClient64.dll` (veya macOS'ta `.dylib`, Linux'ta `.so`)

### Çalıştırma:
```bash
cargo run --bin lookahead-server
```

### Dağıtım (kurulum paketi):
Windows'ta, depo kökünden:
```bat
scripts\build-installer.cmd             :: derler ve dist\LookAhead-Setup-<sürüm>.exe üretir
scripts\build-installer.cmd -SkipBuild  :: hazır target\release çıktısını paketler
```
Bağımlılıklar değiştiğinde `python3 scripts/third_party_licenses.py` ile `THIRD-PARTY-LICENSES.txt` yeniden üretilir; kurulum paketi bu dosyayı program klasörüne koyar.

Gerekenler: Rust (MSVC + Windows SDK) ve Inno Setup 6 (`winget install JRSoftware.InnoSetup`). Sürüm `Cargo.toml` içindeki `[workspace.package] version` değerinden alınır.

Kurulum paketi yönetici izniyle Program Files'a kurar; güvenlik duvarı kuralını (UDP/TCP 4242) ekler, isteğe bağlı olarak Windows açılışında tepside başlatır ve HUD eklentisini Steam'deki ETS2/ATS'ye kopyalar. TrackIR yönlendirmesini sunucunun kendisi yapar; kaldırıcı önceki yönlendirmeyi (ör. opentrack) geri yükler. Paket imzasızdır, indirildiğinde SmartScreen uyarısı çıkar.

### Windows Kurulumu (NPClient64.dll):
Geliştirme için (kurulum paketi olmadan):
Oyun (ETS2/ATS) kapalıyken depo kökünden:
```bat
scripts\install.cmd                  :: derler, %LOCALAPPDATA%\LookAhead'e kurar, registry'yi yönlendirir
scripts\install.cmd -SkipBuild       :: hazır target\release çıktısını kurar
scripts\install.cmd -AddFirewallRule :: (yönetici) UDP/TCP 4242 için güvenlik duvarı kuralı
scripts\install.cmd -Uninstall       :: önceki NPClient yolunu (ör. opentrack) geri yükler, dosyaları siler
```
Oyunlar DLL'i `Path + "NPClient64.dll"` şeklinde yüklediği için registry `Path` değeri sonunda `\` ile yazılır. Kurulumdan sonra sunucuyu `%LOCALAPPDATA%\LookAhead\lookahead-server.exe` konumundan başlatın. Sunucu, opentrack'te olduğu gibi bazı oyunların aradığı sahte `TrackIR.exe` sürecini de başlatır.
