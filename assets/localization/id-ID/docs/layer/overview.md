# Panduan Lengkap Workspace Layers, Auto-Tile & Parallax

Workspace **Layers** mengelola seluruh jenis layer dalam proyek Mapveil: **`Tiles`**, **`IntGrid`**, **`Auto`**, **`Entities`**, dan **`Parallax`**.

---

## 5 Jenis Layer
1. **`Tiles`**: layer tilemap manual untuk menggambar ubin dari tileset. Mendukung **Flip X/Y (`X`/`Y`)**, **Rotate 90° (`Q`/`E`)**, dan **Stack Mode** (menumpuk tile berbeda pada sel yang sama tanpa duplikat identik).
2. **`IntGrid`**: layer grid angka berwarna (contoh: `1 = Ground`, `2 = Water`, `3 = OneWay`). Menjadi sumber pola bagi aturan **Auto-Tile**.
3. **`Auto`**: layer otomatis yang merender tile dari sumber `IntGrid` memakai aturan **Auto-Tile**.
4. **`Entities`**: layer penempatan instance objek game (`Player`, `Enemy`, `Area2D`, dll.).
5. **`Parallax`**: layer latar belakang / depan multi-lapis dengan **loop X/Y**, **kecepatan parallax**, **auto-scroll**, dan sumber **Gambar** atau **Layer Tag**.

---

## Tab 1 — `LAYERS DEF` (Definisi Layer)
- **Layer Identifier**: nama unik layer (spasi bebas diketik sebelum **Enter**, berubah menjadi `_` saat konfirmasi; `-` valid setara `_`).
- **Documentation**: catatan desainer opsional.
- **Grid Size (`px`)**: ukuran sel grid khusus untuk layer ini.
- **Tileset Binding**: menghubungkan satu atau beberapa tileset ke layer `Tiles` / `Auto`.
- **Opacity & Visibility**: transparansi default dan status terlihat/tersembunyi.
- **Tags**: pengelompokan layer untuk filter World Render maupun sumber **`ParallaxSource::LayerTag`**.
- **Is Parallax Source (`is_parallax`)**: menandai layer biasa agar saat preview `Parallax` digerakkan oleh item parallax (tidak dirender statis dua kali).
- **IntGrid Values** (khusus `IntGrid`): tambah/ubah nilai angka, nama, warna, ikon tile, dan pengelompokan nilai.
- **Urutan Layer**:
  - Reorder di **Layers Workspace** mengatur urutan bawaan proyek.
  - Drag handle di panel **`Layers` editor canvas** mengatur urutan render **khusus level aktif** (termasuk memindahkan antar grup) tanpa mengubah Layers Workspace.

---

## Tab 2 — `AUTO TILE` (Aturan Otomatis IntGrid → Tile)

### A. Panel Kiri Atas — `Rules`
- **`+ GROUP`**: membuat grup aturan baru (mis. `Ceiling Tiles`, `Ground`, `Platformer`).
- **`RANDOMIZE`**: mengacak variasi seed tile yang dihasilkan oleh aturan probabilistik.
- **Toggle Visibility (Ikon Mata)**: menyalakan/mematikan seluruh aturan atau per grup/aturan.
- **Daftar Grup & Rule**:
  - Klik **`+ Add`** pada grup untuk menambah aturan baru.
  - **Drag handle (`⋮⋮`)** untuk menyusun ulang prioritas grup atau aturan (aturan di atas dievaluasi lebih dulu).
  - **Klik Kanan / `⋮`** untuk duplikat, hapus, atau mengatur warna/opsi grup.

### B. Panel Kiri Bawah — `Exclude Tiles`
- Daftar tile atau pola pengecualian agar aturan tertentu tidak menimpa/merender tile yang dikecualikan.
- Klik **`+ Add`** atau klik kanan untuk menempel (*paste*) daftar tile yang dikecualikan.

### C. Area Tengah — Editor Aturan (`Pattern Grid 7×7`)
- **Dropdown Mode Output (`Rectangles of tiles` / Single Tile)** & **Strip Output Tiles (`+`)**:
  - Klik **`+`** untuk memilih 1 tile atau **Stamp multi-tile** dari tileset yang akan dirender bila pola cocok.
- **Grid Pola `7×7`** (sel tengah bertanda bingkai oranye adalah tile target yang sedang dievaluasi):
  - **`LMB`**: siklus menjadi **`Harus cocok (Must match)`** dengan nilai IntGrid aktif.
  - **`RMB`**: siklus menjadi **`Harus BUKAN (Must NOT match)`** (ikon merah `⊘`).
  - Klik kembali sel yang sama atau pilih mode **`"Any value" / "No value"`** untuk mengabaikan sel.

### D. Panel Kanan Atas — `Layer | Group Props`
- **Sub-tab `Layer`**:
  - **Target Layer**: memilih layer `IntGrid` atau `Auto` yang sedang diedit.
  - **Source**: menampilkan layer `IntGrid` sumbernya.
  - **INTGRID VALUE Palette**: memilih nilai IntGrid atau **`"Any value" / "No value"`** sebagai kuas untuk mengisi grid pola `7×7`.
- **Sub-tab `Group Props` (Group Properties)**:
  - Mengedit nama grup, status **Active**, **Optional**, **Biome**, **Color**, **Icon**, serta aksi manajemen grup.

### E. Panel Kanan Bawah — `Preview | Rule Props`
- **Sub-tab `Preview`**:
  - **Biomes**: memilih biome target untuk pratinjau/filter aturan (`Any` atau biome tertentu).
  - **Live Mini Preview (`7×7`)**: melihat langsung hasil evaluasi aturan terhadap grid contoh.
- **Sub-tab `Rule Props` (Rule Properties)**:
  - Mengatur **`Chance` (`0–100%`)**, **`Break on Match`**, **`Flip X / Flip Y`**, **`Perlin Noise`**, **`Modulo X / Y`**, **`Offset`**, **`Opacity`**, dan **`Out of Bounds`**.

### F. Dialog `AUTO-LAYER RULES ASSISTANT` (Rule Wizard)
Asisten visual untuk membuat seluruh aturan 47-tile / 16-tile secara instan:
1. **`EXCLUDE TILES`**: pilih tile pengecualian bila ada.
2. **`1. INTGRID VALUES`**: tentukan **`Main IntGrid value`** (mis. `Ground (1)`) dan **`Outer IntGrid value`** (mis. `< Any other IntGrid value >`).
3. **`2. GROUP OF RULES NAME`**: beri nama grup baru (mis. `Ground`).
4. **`3. AUTO-RENDERED TILES`**:
   - Pilih mode **`Visual Autotile Assistant (Mapped Slots)`** dan pilih tileset atlas di kanan atas.
   - Klik slot hijau pada template **16-tile / 47-tile** lalu klik tile yang sesuai di atlas kanan, atau gunakan tombol **`AUTO SELECT`** / **`CLEAR`**.
5. Klik **`CREATE RULES`** untuk menghasilkan seluruh grup dan aturan otomatis dalam satu langkah (bisa di-undo!).

---

## Layer `Parallax` & Mini Camera
- **1 Mini Camera Gabungan per Level**: seluruh layer `Parallax` dalam 1 level dikendalikan oleh **1 kamera yang sama**.
- **Ukuran Kamera Default**: **Settings → Project → Defaults → Camera Defaults** (+ **`Apply to all levels`**).
- **Panel `Parallax`**: grup collapsible, drag-and-drop, multi-select, Copy/Paste antar layer/level, dan kartu **`MINI CAMERA`** (`Reset` & `Follow Entity`).
- **Inspector Groups**: `PARALLAX ITEM`, `SOURCE` (floating **Image Collection Picker** atau **`Layer / Layer Tag`**), `MOTION & REPEAT` (`SPEED`, `LOOP`, `REPEAT`, `GAP`, `SCROLL`), `TRANSFORM & STYLE` (`OFFSET`, `SCALE`, `OPACITY`, `TINT`).
- **Gizmo Canvas**: drag badge **`CAMERA`** / bingkai kamera; pilih 1 item untuk memunculkan kotak putus-putus + **8 resize handle** pada **1 copy gambar terdekat** dengan kamera (`Shift` mengunci sumbu).
- **Preview Bar (`Flat / Parallax`, `Play/Pause`, `Reset`)**: hanya tampil bila level memiliki layer `Parallax` dan otomatis *disabled* saat ada dialog modal terbuka.

---

## Shortcut Editor Canvas (Layers)
| Aksi | Shortcut |
|---|---|
| Flip horizontal / vertikal (Tilemap) | **`X`** / **`Y`** |
| Putar CCW / CW (Tilemap) | **`Q`** / **`E`** |
| Menggambar persegi panjang (`IntGrid / Tiles`) | **`Shift + LMB Drag`** (melepas `Shift` langsung membatalkan & menghapus preview) |
| Fill / Erase | `Ctrl + LMB` / `F` / `RMB` |
| Select Area / Eyedropper | `Ctrl + Shift + Drag` / `Alt + LMB` |
