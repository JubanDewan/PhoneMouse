# PhoneMouse (Windows `.exe` + Android `.apk`)

Aplikasi untuk menggunakan layar HP Android sebagai **Touchpad + Tombol Klik Kiri/Tengah/Kanan + Scroll + Keyboard** bagi komputer Windows **tanpa memerlukan Bluetooth**.

Tampilan Android mendukung **Mode Split** (area putih di bagian atas untuk touchpad, klik kiri/kanan, dan scroll; sementara **keyboard bawaan Android tetap aktif** di bagian bawah) serta tombol toggle kapan saja ke mode layar penuh dan tema gelap.

---

## File Siap Pakai (Download)

Unduh binary siap pakai dari halaman **[GitHub Releases](https://github.com/JubanDewan/PhoneMouse/releases)** (atau hasil build lokal di folder `dist/`):

- `PhoneMouse.exe` — Aplikasi server mandiri untuk komputer Windows (tidak butuh instalasi Python/Java, berjalan di System Tray, dan mendukung Mode Admin agar klik kiri/kanan berfungsi pada Taskbar & aplikasi Admin).
- `PhoneMouse.apk` — Aplikasi Android (Android 7.0 / API 24 ke atas, sudah di-sign dan siap di-install).

---

## Cara Menggunakan

### Langkah 1: Jalankan di Komputer Windows
1. Buka `dist\PhoneMouse.exe`.
2. Jika muncul peringatan **Windows Defender Firewall**, pilih **Allow access** (Izinkan akses di jaringan Private) agar HP bisa terhubung lewat Wi-Fi/LAN.
3. Jendela **PhoneMouse Server** akan menampilkan alamat IP lokal komputer dan tombol bantuan USB.
4. **Berjalan di System Tray:** Menekan tombol tutup (`X`), minimize (`_`), atau **Sembunyikan ke Tray** akan menyembunyikan jendela ke **System Tray** (pojok kanan bawah taskbar) sementara server tetap aktif.
   - Klik kiri ikon **PhoneMouse** di System Tray untuk membuka kembali jendelanya.
   - Klik kanan ikon di System Tray untuk mengaktifkan USB (ADB) atau memilih **Keluar (Hentikan Server)**.
   - Kamu juga bisa menjalankan `PhoneMouse.exe --tray` (misalnya di folder Startup Windows) agar langsung berjalan senyap di System Tray.

### Langkah 2: Install di HP Android
- **Cara cepat lewat kabel USB:** Colok HP ke PC (USB Debugging aktif), lalu klik tombol **Install APK ke HP (USB)** di jendela `PhoneMouse.exe`.
- **Cara manual:** Salin file `dist\PhoneMouse.apk` ke HP Android, buka lewat File Manager, dan izinkan instalasi dari sumber lokal.

### Langkah 3: Hubungkan HP ke PC (Tanpa Bluetooth)

#### Opsi A: Lewat Wi-Fi / Kabel LAN (Router Sama)
1. Pastikan komputer (kabel LAN atau Wi-Fi) dan HP tersambung ke router yang sama.
2. Buka **PhoneMouse** di Android.
3. Ketuk tombol **PC** (atau status di pojok kiri atas). Komputer akan terdeteksi otomatis di daftar **PC Terdeteksi**, lalu ketuk nama komputermu.
   *(Atau masukkan alamat IP yang tampil di `PhoneMouse.exe` secara manual.)*

#### Opsi B: Lewat Kabel USB Langsung (ADB — Latensi Terendah, Tanpa Wi-Fi)
1. Sambungkan kabel data USB dari HP ke PC dan aktifkan **USB Debugging** di HP.
2. Di jendela `PhoneMouse.exe`, klik tombol **Aktifkan USB (ADB)**.
3. Di aplikasi Android, ketuk **PC** → pilih **Hubungkan via Kabel USB (ADB)**.

#### Opsi C: Lewat USB Tethering (Tanpa Wi-Fi & Tanpa USB Debugging)
1. Colok kabel USB dari HP ke PC lalu aktifkan **USB Tethering** di pengaturan HP.
2. Klik **Refresh IP** di `PhoneMouse.exe` agar IP jaringan USB tampil.
3. Buka aplikasi Android dan pilih PC yang terdeteksi otomatis (atau masukkan IP tersebut).

---

## Gestur & Kontrol di HP Android

| Area / Gestur | Fungsi di Windows |
| :--- | :--- |
| **Geser 1 jari** di area touchpad putih | Gerakkan kursor (dengan akselerasi halus) |
| **Tap 1 jari** | Klik kiri |
| **Tap 2 jari** | Klik kanan |
| **Geser 2 jari** | Scroll vertikal & horizontal |
| **Double-tap lalu tahan & geser** | Drag & drop |
| **Rel Scroll kanan** | Geser 1 jari naik/turun untuk scroll cepat (tap `▲`/`▼` untuk 1 langkah) |
| **Tombol `KLIK KIRI` / `MID` / `KLIK KANAN`** | Klik fisik virtual; tahan `KLIK KIRI` sambil geser di touchpad untuk drag & drop |
| **Baris `Esc Tab Ctrl Alt Win ← ↑ ↓ →`** | Tombol khusus Windows (`Ctrl`/`Alt`/`Win` bersifat *sticky*: ketuk lalu ketik `c` untuk `Ctrl+C`) |
| **Keyboard bawaan Android** | Tetap terbuka di bawah; ketik huruf, swipe, angka, emoji, Backspace, Enter langsung ke PC |
| **Tombol `KB` di pojok kanan atas** | Sembunyikan/tampilkan keyboard bawaan kapan saja |
| **Tombol `Atur`** | Ubah sensitivitas kursor, kecepatan scroll, *Natural Scroll*, dan Tema Terang/Gelap |

---

## Cara Build Ulang dari Source

- **Windows `.exe` (Rust):**
  ```powershell
  cd pc-server
  cargo build --release
  Copy-Item target\release\phonemouse.exe ..\dist\PhoneMouse.exe
  ```
- **Android `.apk` (Android SDK):**
  ```powershell
  powershell -ExecutionPolicy Bypass -File android-app\build.ps1
  ```
