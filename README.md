# LookAhead — Windows PC Server & TrackIR Bridge (ETS2 / ATS)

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
