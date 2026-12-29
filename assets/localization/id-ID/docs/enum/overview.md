# Panduan Lengkap Workspace Enums

Workspace **Enums** digunakan untuk mendefinisikan daftar konstanta terstruktur (seperti tipe musuh, kelangkaan item, jenis portal, arah gerak, atau kategori penanda tile).

---

## Panel Kiri — Daftar Enum
- **`+ Enum Baru`**: tombol full-width (ukuran & gaya seragam dengan **`+ Tileset Baru`**) untuk membuat definisi enum baru.
- **Catatan Export**: tombol menu `⋮` lama di samping `+ Enum Baru` telah dihapus. Untuk mengekspor proyek/data ke JSON, gunakan **`BERKAS → Ekspor…` (`FILE → Export…`)**.
- **Kolom Pencarian**: mencari enum berdasarkan nama atau tag.
- **Drag Handle (`⋮⋮`)**: menyusun ulang urutan enum.
- **Klik Kanan / `⋮` per kartu**: **Duplikat** atau **Hapus** enum.

---

## Tab `ENUM DEF`
- **Enum Identifier**: nama unik enum (spasi bebas diketik sebelum **Enter**, berubah menjadi `_` saat konfirmasi, `-` tetap valid setara `_`).
- **Tileset**: opsional — hubungkan tileset bila nilai enum ingin menampilkan ikon/thumbnail tile.
- **Tags**: pengelompokan enum agar rapi saat daftar semakin banyak.
- **Daftar Nilai Enum (`Values`)**:
  - Tambah nilai baru, edit nama/key, pilih warna badge, dan (bila tileset terhubung) pilih thumbnail tile.
  - Drag handle untuk menyusun ulang urutan pilihan dropdown.
  - Hapus nilai (hati-hati bila masih direferensikan oleh entity atau tileset marking).

---

## Tempat Enum Dipakai di Mapveil
1. **Entity Custom Fields**: field bertipe `Enum` (single maupun array) otomatis menampilkan dropdown nilai enum dengan warna badge & ikonnya.
2. **Tileset Marking (`MARKING` tab)**: pilih enum sebagai `Marking enum` untuk menandai tile di atlas (`Solid`, `Water`, `Spike`, dll.).
3. **Export JSON & Godot**: nilai enum diekspor secara konsisten bersama definisi sehingga mudah dibaca di GDScript maupun engine lain.
