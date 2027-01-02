# Naskah Voiceover — Panduan Lengkap Mapveil Level Design (v0.1.5)

Durasi total video: **01:26** (`1280x720`, 24 fps).
Gunakan naskah ini bila ingin merekam suara sendiri atau memakai TTS natural lalu menggabungkannya dengan `ffmpeg`.

| Timestamp | Bab | Naskah |
|---|---|---|
| `00:00-00:04` | **INTRO** | Selamat datang di panduan lengkap Mapveil Level Design versi 0.1.5, editor level 2D desktop berbasis Rust dan egui. |
| `00:04-00:09` | **01 · LAUNCHER** | Di Project Launcher, Anda bisa melanjutkan proyek terbaru, membuka file project.mvproj, atau membuat proyek baru. |
| `00:09-00:13` | **01 · SETUP PROYEK** | Tentukan nama proyek, lokasi folder, dan ukuran grid default. Mapveil otomatis membuat format multi-file versi 3 lengkap dengan IID stabil. |
| `00:13-00:18` | **02 · TILESETS** | Di workspace Tilesets, tab TILESET DEF mengatur sumber PNG serta pemotongan grid untuk Atlas maupun Image Collection. |
| `00:18-00:23` | **02 · TILESETS** | Tab MARKING menandai setiap ubin memakai nilai Enum seperti Solid, Water, Spike, atau OneWay langsung di atas atlas. |
| `00:23-00:28` | **02 · TILESETS** | Tab COLLISION mendukung bentuk Box dan Polygon slope dengan snapping piksel, siap diekspor otomatis ke Godot TileSetPhysicsLayer. |
| `00:28-00:34` | **02 · TILESETS** | Tab ANIMATION mendukung animasi klasik 1 kali 1 maupun mode Stamp multi-tile dengan kartu pratinjau langsung di sudut atlas. |
| `00:34-00:39` | **02 · TILESETS** | Tab CUSTOM DATA menyimpan metadata bertipe tunggal maupun array langsung pada masing-masing tile, ditandai badge emas kecil. |
| `00:39-00:43` | **03 · ENUMS** | Workspace Enums mendefinisikan konstanta bernama lengkap dengan ikon tileset dan warna badge untuk dipakai di Entity, Marking, dan Biome. |
| `00:43-00:49` | **04 · ENTITIES** | Workspace Entities mengelola template objek seperti Archer dan Area2D, termasuk Pivot 3 kali 3, batas instance, dan pemetaan node Godot. |
| `00:49-00:55` | **05 · FIELDS** | Mapveil mendukung 12 tipe data terstruktur termasuk Int, Float, Bool, String, Multilines, Color, Enum, Point, FilePath, EntityRef lintas level, Tile, dan Array. |
| `00:55-01:00` | **06 · LAYERS** | Di workspace Layers, kelola lima jenis layer termasuk Auto-Layer yang membaca sumber IntGrid untuk menghasilkan ubin secara otomatis. |
| `01:00-01:06` | **06 · AUTO TILE** | Tab AUTO TILE menyediakan Pattern Grid 7 kali 7, Exclude Tiles, dan Rule Assistant untuk membuat aturan 16 atau 47 tile sekaligus. |
| `01:06-01:11` | **07 · EDITOR** | Editor kanvas mendukung dock fleksibel, Flip dan Rotate tile, Stack Mode, seleksi entity lintas layer, serta Floating Properties di dalam kanvas. |
| `01:11-01:16` | **07 · WORLD MODE** | Pada World Mode, Anda bisa mengatur posisi banyak level dengan layout GridVania, mengelola world_depth, biome, serta custom fields level. |
| `01:16-01:22` | **08 · SETTINGS & GODOT** | Terakhir, atur 11 tema dan bahasa di Settings, ekspor JSON lewat menu FILE, atau hubungkan Godot langsung dengan Live Sync TCP port 47621. |
| `01:22-01:26` | **SELESAI** | Terima kasih telah menonton. Panduan interaktif lengkap beserta referensi shortcut tersedia di folder docs guide. |
