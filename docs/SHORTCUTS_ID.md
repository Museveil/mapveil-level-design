# Panduan Fitur & Shortcut Terbaru — Mapveil (Bahasa Indonesia)

Dokumen ini merangkum seluruh fitur dan shortcut terkini Mapveil Level Design.

## 1. Navigasi & Chrome Editor
| Aksi | Shortcut / Lokasi |
|---|---|
| Pencarian cepat (Level & Workspace) | **`Ctrl + K`** |
| Simpan proyek | **`Ctrl + S`** |
| Muat ulang proyek dari disk | **`F5`** |
| Mengembalikan panel yang tertutup | Header **`VIEW`** (checkbox + `Reset Layout`) |
| Koneksi Godot | Header **`CONNECT → Godot`** (`File Watcher (On Save)` / `Live Sync (TCP 127.0.0.1:47621)`) |
| Ekspor JSON (window terpisah) | **`FILE → Export…`** |
| Pan canvas | `Middle Mouse Drag` atau `Space + LMB Drag` |
| Zoom canvas | Scroll Wheel / `+` / `-` / `0` (100%) |

## 2. Tilemap & IntGrid Layer
| Aksi | Shortcut |
|---|---|
| Flip horizontal / vertikal | **`X`** / **`Y`** |
| Putar CCW / CW | **`Q`** / **`E`** |
| Menggambar persegi panjang (`Rect`) | **`Shift + LMB Drag`** (melepas `Shift` langsung membatalkan & menghapus preview) |
| Fill / Erase | `Ctrl + LMB` / `F` / `RMB` |
| Select / Eyedropper | `Ctrl + Shift + Drag` / `Alt + LMB` |

## 3. Tileset Animation (`Single` / `Stamp`)
| Mode | Aksi | Shortcut |
|---|---|---|
| `Single` | Anchor baru | `Ctrl + LMB` |
| `Single` | Tambah frame | `LMB` |
| `Stamp` | Stamp Anchor baru (`W×H`) | **`Ctrl + Shift + LMB Drag`** |
| `Stamp` | Tambah 1 frame gabungan | **`Shift + LMB Drag`** |
| Keduanya | Hapus frame / Hapus anchor | `RMB` / `Ctrl + RMB` |

## 4. Parallax Layer & Mini Camera
- **1 kamera gabungan per level** (dipakai bersama oleh semua layer `Parallax` di level tersebut).
- **Ukuran kamera default**: **Settings → Project → Defaults → Camera Defaults** (+ tombol `Apply to all levels`).
- **Drag `CAMERA` badge / frame** untuk menggeser kamera; **`Shift`** mengunci sumbu.
- **Drag & 8 resize handle** otomatis menempel ke **1 copy gambar terdekat** dengan kamera.
- **`SPEED` (`scroll_scale`)** & **`SCROLL` (`autoscroll`)** tersedia di **Inspector → `MOTION & REPEAT`**.

## 5. Entities & Integrasi Godot
- **Cross-layer selection**: klik entity pada layer Entity lain untuk langsung memilih & berpindah layer.
- **Area Lingkaran**: mode render **`Ellipse`** otomatis menghasilkan `CircleShape2D` (`w = h`) atau `CapsuleShape2D` (oval) di Godot.
- **Identifier → Tipe Node Godot**: contoh `Area2D`, `StaticBody2D`, `Area2D_Hazard` → `Area2D` (via `ClassDB`).
- **Fields → Properti Node Godot**: semua field yang cocok dengan properti node langsung diterapkan otomatis.

## 6. Normalisasi Identifier & World Render
- **Identifier**: spasi boleh diketik bebas sebelum konfirmasi; saat **Enter / klik di luar**, spasi otomatis menjadi `_`, dan `-` tetap valid setara `_`.
- **World Render (`Tile Color` & `Tiles`)**: telah dioptimasi dengan *viewport culling*, *horizontal run-length merging* (RLE), dan *LOD stride* saat zoom-out jauh.
