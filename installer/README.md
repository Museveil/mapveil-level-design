# Packaging & Installer — Mapveil Level Design (Windows x64)

Seluruh bahan installer sudah disiapkan di repo ini. Semua font, ikon SVG, lokalisasi (`en-US`/`id-ID`), dan gambar branding sudah **tertanam di dalam `mapveil.exe`**, sehingga installer hanya perlu membundel:
- `target\release\mapveil.exe`
- `assets\file_icons\*.ico` (ikon asosiasi file Explorer)
- `assets\branding\app_icon.ico` (ikon installer/uninstaller)
- File lisensi di `installer\THIRD_PARTY_NOTICES.txt` & `assets\fonts\*.txt`

## Prasyarat
- **Rust toolchain** (`cargo`) — sudah terpasang
- **Inno Setup 6** (`ISCC.exe`) — **belum terpasang** di mesin ini:
  ```powershell
  winget install JRSoftware.InnoSetup
  ```
  (atau unduh dari https://jrsoftware.org/isinfo.php)

## Cara Build
1. **Build release + Portable ZIP + Installer `.exe`**:
   ```powershell
   .\scripts\build_installer.ps1
   ```
2. **Hanya Portable ZIP** (tanpa perlu Inno Setup):
   ```powershell
   .\scripts\build_installer.ps1 -PortableOnly
   ```
3. **Compile ulang installer saja** setelah `target\release\mapveil.exe` ada:
   ```powershell
   .\scripts\build_installer.ps1 -SkipBuild
   ```

## Output (di folder `dist\`)
- `Mapveil-Setup-<version>-x64.exe` — Installer Inno Setup (mendukung install per-user tanpa admin atau system-wide, shortcut Desktop/Start Menu opsional, serta asosiasi file `.mvproj`, `.mvw`, `.mvlevel`, `.mvl`, `.mvt`, `.mve`, `.mvn`)
- `Mapveil-Portable-<version>-x64.zip` — Paket portable siap ekstrak (sudah termasuk `register_file_associations.ps1`)

## Catatan
- Versi dibaca otomatis dari `[workspace.package].version` di `Cargo.toml`.
- Saat meng-update rilis berikutnya, cukup naikkan `version` di `Cargo.toml` — jangan ubah `AppId` di `installer\mapveil.iss` agar upgrade menimpa instalasi lama dengan bersih.
- Jika ingin mendaftarkan asosiasi file dari versi portable, jalankan `.\register_file_associations.ps1 -ExePath ".\mapveil.exe"`.
