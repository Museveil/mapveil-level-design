# Panduan Lengkap Workspace Entities

Workspace **Entities** digunakan untuk mendefinisikan template objek game seperti pemain (*Player*), musuh (*Enemy*), NPC, pintu (*Door*), portal, pemicu (*Trigger / Area2D*), lampu, dan titik spawn.

---

## Panel Kiri — Daftar Definisi Entity
- **`+ Entity Baru`**: menambahkan template entity baru.
- **Kolom Pencarian**: mencari berdasarkan nama atau tag entity.
- **Drag Handle (`⋮⋮`)**: menyusun ulang urutan entity di panel kiri.
- **Pengelompokan Tag**: entity dikelompokkan otomatis sesuai tag (mis. `Characters`, `Triggers`, `Props`).
- **Menu `⋮` / Klik Kanan**: **Duplikat** atau **Hapus** entity.

---

## 1. Identitas & Ukuran (`ENTITY DEF`)
- **Entity Identifier**: nama unik entity. Spasi bebas diketik sebelum menekan **Enter**; saat dikonfirmasi otomatis berubah menjadi `_`, dan tanda `-` valid setara `_`.
- **Show Identifier**: menampilkan/menyembunyikan label nama entity di atas kotaknya pada canvas level.
- **Width / Height (`px`)**: ukuran default kotak entity (juga menentukan ukuran awal `CollisionShape2D` saat diimpor ke Godot).
- **Resizable (X / Y)**: menentukan apakah instance di canvas boleh diubah ukurannya secara bebas per sumbu.
- **Keep Aspect Ratio**: mempertahankan rasio lebar-tinggi saat di-resize.
- **Allow Out of Bounds**: mengizinkan entity diletakkan/di-resize melewati batas level.

---

## 2. Pivot 3×3
Pilih satu dari **9 titik jangkar** (kiri-atas, tengah-atas, kanan-atas, tengah-kiri, **tengah**, tengah-kanan, kiri-bawah, tengah-bawah, kanan-bawah):
- Titik pivot ini menjadi **origin (`position`) node** ketika diimpor ke Godot.
- Contoh umum: gunakan **tengah-bawah** untuk karakter/musuh yang berdiri di tanah, dan **tengah** untuk area lingkaran (`Area2D` / `CircleShape2D`).

---

## 3. Tampilan Visual & Mode Render
- **Color & Fill / Hollow Opacity**: warna kotak/lingkaran di editor dan saat preview tanpa sprite.
- **Render Mode**:
  - **`Rectangle`**: kotak penuh/garis tepi (cocok untuk trigger persegi atau platform bergerak).
  - **`Ellipse`**: lingkaran / oval (cocok untuk **area lingkaran / circle collider**!).
  - **`Tile`**: menampilkan satu tile/region dari tileset (`FitInside`, `Stretch`, `Repeat`, atau **`NineSlice`**).
  - **`Cross`**: tanda silang kecil (cocok untuk `Marker2D` / titik spawn).
- **Tile & Nine-Slice Borders**: memilih sprite/icon dari tileset (atau *image collection*) serta mengatur margin `Top / Right / Bottom / Left` bila memakai mode `NineSlice`.
- **Tile Opacity**: transparansi visual sprite di editor.

---

## 4. Batas Instance (*Limits*)
- **Max Count (`0` = tanpa batas)**: membatasi jumlah maksimal instance entity ini.
- **Limit Scope**: berlaku per **Level**, per **World**, atau seluruh **Project**.
- **Limit Behavior**:
  - **Discard Old**: menghapus instance terlama saat melebihi batas.
  - **Prevent Adding**: menolak penempatan baru saat sudah mencapai batas.
  - **Move Last One**: memindahkan instance terakhir ke posisi klik baru.

---

## 5. Custom Fields (Properti Kustom Bertipe)
Setiap entity dapat memiliki daftar field yang bisa diedit berbeda-beda pada setiap instance di level canvas (melalui panel floating di canvas):
- **Tipe Field yang Didukung**:
  - `Int`, `Float`, `Bool`, `String`, `Multiline`
  - `Color`, `Enum`, `Point` (titik koordinat grid dengan visualisasi garis/pin di canvas!)
  - `Tile` (pemilih tile dari tileset)
  - `EntityRef` (tautan antar entity — termasuk **lintas level dalam world yang sama**, lengkap dengan tombol **Pick** & **Next Level Candidate**!)
  - Seluruh tipe juga mendukung mode **Single Value** maupun **Array**.
- **Pengaturan Field**: default value, nullable/required, min/max constraint, regex, editor visibility (`Hidden`, `ValueOnly`, `NameAndValue`, `EntityTile`, `Points`, dll.), dan dokumentasi tooltip.

---

## 6. Penggunaan di Canvas Level
- **Pilih Entity Lintas Layer**: klik langsung entity pada layer `Entities` lain di canvas — editor otomatis memilih entity tersebut dan memindahkan layer aktif ke layer pemiliknya.
- **Shortcut Canvas**:
  - `LMB`: pilih, geser, atau tempatkan entity.
  - `Shift + LMB Drag`: seleksi kotak banyak entity sekaligus.
  - `RMB`: hapus entity di bawah kursor.
  - `Delete` / `Backspace`: hapus entity terpilih.
  - `Ctrl + D`: duplikat entity terpilih.
  - `X` / `Y`: Flip horizontal / vertikal.
  - `Z` / `Shift + Z`: putar CW / CCW.

---

## 7. Integrasi Godot (`mapveil_importer`)
- **Identifier → Tipe Node Otomatis**:
  - Bila tidak ada scene mapping khusus dan field `node_type` kosong, importer membaca **identifier entity** melalui `ClassDB`:
    - `Area2D` → membuat node `Area2D`
    - `StaticBody2D` → membuat node `StaticBody2D`
    - `CharacterBody2D` → membuat node `CharacterBody2D`
    - `Area2D_Hazard` / `PointLight2D-Torch` → mengambil prefix sebelum `_` / `-` (`Area2D`, `PointLight2D`)
- **Area Lingkaran Otomatis**:
  - Untuk `CollisionObject2D` (`Area2D`, `StaticBody2D`, dll.) dengan mode render **`Ellipse`**:
    - Bila **lebar = tinggi** → otomatis membuat **`CircleShape2D`** (`radius = width / 2`).
    - Bila **lebar ≠ tinggi** → otomatis membuat **`CapsuleShape2D`** menyesuaikan proporsi oval.
    - Mode lain → membuat **`RectangleShape2D`**.
- **Fields → Properti Node**:
  - Setiap field yang namanya cocok dengan properti node Godot (`monitoring`, `monitorable`, `collision_layer`, `collision_mask`, `energy`, `color`, dll.) otomatis diterapkan langsung ke node tersebut saat import / Live Sync.
- **Custom Field `script`**: isi path `res://...gd` untuk memasang script GDScript otomatis ke root node.
