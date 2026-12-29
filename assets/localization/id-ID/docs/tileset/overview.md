# Panduan Lengkap Workspace Tilesets

Workspace **Tilesets** adalah pusat pengelolaan seluruh sumber gambar tile, pemotongan grid, penandaan (*marking*), bentuk kolisi (*collision*), animasi **Single & Stamp**, serta data kustom per tile.

---

## Panel Kiri — Daftar Definisi Tileset
- **`+ Tileset Baru`**: membuka pilihan jenis tileset:
  1. **Atlas (Tilesheet)**: satu file PNG besar berisi banyak tile seragam berdasarkan `Tile Size`, `Spacing`, dan `Padding`.
  2. **Image Collection (Koleksi Gambar)**: kumpulan file PNG individual (misalnya langit, awan, pohon besar, atau latar parallax).
- **Kolom Pencarian**: memfilter daftar tileset berdasarkan nama atau tag.
- **Drag Handle (`⋮⋮`)**: mengubah urutan tileset di daftar.
- **Klik Kanan / Menu `⋮`**: **Duplikat** atau **Hapus** tileset (jika masih dipakai oleh layer/enum/level, editor akan menampilkan konfirmasi sebelum membersihkan referensi).

---

## 1. Tab `TILESET DEF` (Definisi & Atribut)
Digunakan untuk mengatur identitas dan geometri pemotongan gambar:
- **Identifier**: nama unik tileset. Spasi boleh diketik bebas sebelum konfirmasi; saat **Enter / klik di luar**, spasi otomatis menjadi `_`, dan tanda `-` dianggap valid setara `_`.
- **Source Image**: memilih file PNG di dalam folder proyek (jika file berada di luar folder proyek, editor menawarkan salin otomatis ke aset proyek).
- **Tiles Layout**:
  - **Tile Size (`W × H px`)**: ukuran satu sel tile (misal `16 × 16` atau `32 × 32`).
  - **Spacing (`px`)**: jarak antar tile di dalam atlas.
  - **Padding (`px`)**: jarak tepi luar gambar atlas sebelum tile pertama.
- **Tags**: memberi label pengelompokan (misal `terrain`, `bg`, `props`) untuk memudahkan filter & organisasi.
- **Marking Enum**: memilih `EnumDef` yang dipakai sebagai sumber penanda (*tags*) pada tab **`MARKING`**.
- **Image Collection Grid**: khusus tileset koleksi gambar, kamu dapat menambah/menghapus gambar satuan dan melihat pratinjau grid yang dapat dipakai oleh **Parallax Layer**.

---

## 2. Tab `MARKING` (Penandaan Tile Berbasis Enum)
Digunakan untuk menandai tile tertentu agar bisa dikenali oleh logika game atau filter (misalnya `Solid`, `Water`, `Spike`, `OneWay`, `Ladder`):
1. Pilih **Marking Enum** terlebih dahulu (di `TILESET DEF` atau dropdown toolbar `MARKING`).
2. Pilih **nilai Enum** yang ingin ditandai di panel kanan.
3. **Interaksi di Atlas**:
   - **`LMB` (klik / drag)**: menambahkan penanda nilai enum aktif ke tile.
   - **`RMB` (klik / drag)**: menghapus penanda nilai enum aktif dari tile.
   - Pilih baris **`Custom Data`** di panel kanan untuk melihat seluruh penanda sekaligus dengan garis tepi bertingkat.

---

## 3. Tab `COLLISION` (Bentuk Kolisi per Tile)
Digunakan untuk menggambar hitbox fisik pada masing-masing tile (otomatis diimpor ke Godot `TileSetPhysicsLayer`):
- **Tool Kolisi di Toolbar**:
  - **`Select`**: memilih, menggeser, dan mengubah titik sudut / handle bentuk kolisi yang sudah ada.
  - **`Box`**: drag kotak kolisi persegi panjang di atas tile.
  - **`Polygon`**: klik berurutan untuk membentuk sudut poligon bebas (tutup kembali ke titik awal atau tekan `Enter`).
- **Mode Snapping**: `Pixel` (presisi piksel), `Tile` (tempel ke grid/tepi tile), atau `Off` (bebas).
- **Isolasi Satu Tile (`Alt + LMB`)**: memfokuskan tampilan pada 1 tile tertentu agar mudah menggambar bentuk detail; tekan `Esc` atau klik keluar fokus untuk kembali ke atlas penuh.
- **Copy / Paste Kolisi**: salin bentuk kolisi satu tile dan tempel ke tile lain dengan cepat dari panel kanan.
- **Overlay Toggle**: ikon mata untuk menyalakan/mematikan tampilan bentuk kolisi di atlas.

---

## 4. Tab `ANIMATION` (Mode `Single` & `Stamp`)
Digunakan untuk membuat animasi tile yang langsung bergerak di level canvas maupun saat diekspor ke Godot.

### Kontrol Toolbar `ANIMATION`
- **`Play / Pause`**: menyalakan atau menghentikan pratinjau animasi di atlas & kartu preview.
- **Dropdown Mode (`Single` / `Stamp`)**: memilih jenis penggabungan frame (tinggi seragam `22 px`).
- **Playback Mode (`Loop` / `Ping-Pong` / `Once`)**: cara pemutaran urutan frame.
- **`Dur (ms)`**: durasi tampil per frame dalam milidetik (`10–5000 ms`).
- **Random Start Phase (Ikon Sparkle)**: mengacak frame awal antar instance tile agar animasi air/api tidak seragam kaku.
- **Badge Ukuran Stamp (`W×H`)**: tampil otomatis bila animasi memuat frame multi-tile.
- **Toggle Preview (Ikon Mata)**: menampilkan/menyembunyikan kartu pratinjau di sudut kiri bawah atlas.

### Mode `Single` (Animasi 1×1 Klasik)
- **`Ctrl + LMB`**: membuat **Anchor** animasi baru (atau memilih anchor yang sudah ada).
- **`LMB` (klik)**: menambahkan 1 tile sebagai frame berikutnya (`F2`, `F3`, ...).
- **`LMB` (drag multi-tile)**: menambahkan seluruh tile di dalam kotak sebagai frame `1×1` terpisah.
- **`RMB`**: menghapus frame terakhir yang cocok · **`Ctrl + RMB`**: menghapus seluruh anchor animasi.

### Mode `Stamp` (Animasi Multi-Tile Fleksibel)
Mode ini **tidak terikat pada ukuran anchor** dan **tidak memerlukan input manual `W/H`**:
- **`Ctrl + Shift + LMB Drag`**: membuat **Stamp Anchor** baru (`F1`) dengan ukuran sesuai kotak drag (misal `1×2` atau `2×2`).
- **`Shift + LMB Drag`**: menambahkan seluruh area drag sebagai **1 frame Stamp gabungan tunggal** (misal `F2`, bukan terpecah menjadi `F2, F3, F4, F5`).
- **`LMB` (klik tunggal)**: menambahkan frame `1×1` ke animasi aktif.
- **`RMB`**: menghapus frame · **`Ctrl + RMB`**: menghapus anchor.
- **Kartu Preview**: otomatis menampilkan seluruh sub-tile `W × H` dari stamp aktif secara proporsional dengan keterangan `F{i}/{n} · W×H (dur ms)`.

### Panel Kanan (`ANIMATION`)
- Menampilkan daftar seluruh **anchor** animasi serta daftar **urutan frame** (`F1`, `F2`, ...).
- Mendukung **drag-and-drop** untuk menyusun ulang urutan frame (ukuran stamp per frame ikut berpindah secara sinkron).

---

## 5. Tab `CUSTOM DATA` (Custom Fields & Array per Tile)
Digunakan untuk menyimpan **field data kustom bertipe (`Single` maupun `Array`)** langsung pada masing-masing tile — bukan sekadar satu kotak teks bebas:
- **Panel Kanan `Custom Data`**: kelola daftar entri field kustom untuk tile yang sedang dipilih di atlas (bisa menambah field baru, memilih tipe data, mode **Single / Array**, mengedit nilai, serta **drag-and-drop** urutan entri).
- **Tipe Data & Editor Pendukung**: mendukung editor teks multi-baris untuk nilai panjang serta pemilih tile (*tile picker*) untuk referensi tile.
- **Interaksi di Atlas**:
  - **`LMB` pada tile**: memilih tile untuk diedit pada panel kanan `Custom Data` (atau membuka dialog cepat sesuai mode).
  - **`RMB` pada tile**: menghapus seluruh custom data pada tile tersebut.
- Tile yang memiliki custom data ditandai dengan **badge kecil** di pojok tile pada atlas.

---

## 6. Tab `DOCUMENT`
Menampilkan dokumentasi lengkap ini dalam Bahasa Indonesia atau Bahasa Inggris (mengikuti pengaturan **`Settings → General → Language`**).
