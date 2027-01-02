<p align="center">
  <img src="assets/branding/app_icon.png" alt="Mapveil Level Design icon" width="96" />
</p>

<h1 align="center">Mapveil Level Design</h1>

<p align="center">
  A 2D level editor written in Rust and egui.
</p>

<p align="center">
  <a href="https://github.com/Museveil/mapveil-level-design">
    <img src="https://img.shields.io/badge/GitHub-Museveil%2Fmapveil--level--design-181717?style=for-the-badge&logo=github&logoColor=white" alt="GitHub repository" />
  </a>
  <a href="https://discord.gg/edQ3bvAV6">
    <img src="https://img.shields.io/badge/Discord-Join%20Community-5865F2?style=for-the-badge&logo=discord&logoColor=white" alt="Discord community" />
  </a>
</p>

Mapveil combines a hierarchical project model inspired by LDtk (project, worlds, levels, layers, entities, enums, and tilesets) with a tabbed desktop workspace inspired by Tiled. Everything opens in tabs inside the main editor, side panels dock or collapse into icon rails, and a collapsible console and asset explorer sit at the bottom.

## Screenshots

### Editor workspace

![Mapveil editor workspace](docs/screenshots/editor.png)

### Launcher

![Mapveil launcher](docs/screenshots/launcher.png)

## Features

- Multi-world projects saved as `project.mvproj` with separate definition files for worlds (`.mvw`), levels (`.mvlevel`), layers (`.mvl`), tilesets (`.mvt`), entities (`.mve`), and enums (`.mvn`).
- Unified level and world canvas tabs, plus an isolated level mode that shows a single level without neighbors.
- Layer types for tiles, IntGrid, auto-rule layers, and entities.
- Entity definitions with custom fields (including a modal text editor for multi-line values), level custom fields, and entity references across levels.
- Tileset atlas viewer with tile marking, collision shapes, and per-tile custom data.
- Global quick-search palette (`Ctrl+K` / `Ctrl+F`) with separate scopes for levels, worlds, definitions, and workspaces.
- Undo and redo backed by a command stack.
- Unsaved-changes prompt when closing the window.
- Built-in light and dark themes, custom fonts (Inter, Archivo, Geist Mono), and English/Indonesian localization files.

## User guide (English & Bahasa Indonesia)

A multi-page interactive guide with real Mapveil screenshots, hover/click tooltips, collapsible sidebar rail, and mobile portrait support. English is the default; switch to Bahasa Indonesia anytime with the **EN | ID** toggle in the top bar.

- **Read online (English, default)**: [https://museveil.github.io/mapveil-level-design/](https://museveil.github.io/mapveil-level-design/)
- **Baca online (Bahasa Indonesia)**: [https://museveil.github.io/mapveil-level-design/id/](https://museveil.github.io/mapveil-level-design/id/)

Pages included:

- [Project Setup & Launcher](https://museveil.github.io/mapveil-level-design/setup-proyek.html)
- [Tilesets Workspace](https://museveil.github.io/mapveil-level-design/tilesets.html) (`TILESET DEF`, `MARKING`, `COLLISION`, `ANIMATION`, `CUSTOM DATA`)
- [Enums Workspace](https://museveil.github.io/mapveil-level-design/enums.html)
- [Entities Workspace](https://museveil.github.io/mapveil-level-design/entities.html)
- [Fields & Custom Data](https://museveil.github.io/mapveil-level-design/fields.html) (all 12 `FieldType` variants, constraints, and canvas display modes)
- [Layers, Auto-Tile & Parallax](https://museveil.github.io/mapveil-level-design/layers.html)
- [Editor Canvas & World Overview](https://museveil.github.io/mapveil-level-design/editor.html)
- [Settings, JSON Export & Godot Live Sync](https://museveil.github.io/mapveil-level-design/pengaturan.html)
- [Keyboard Shortcuts](https://museveil.github.io/mapveil-level-design/shortcut.html)

*(Source files live in [`docs/guide/`](docs/guide/) and are published via [`.github/workflows/pages.yml`](.github/workflows/pages.yml). To browse offline, open `docs/guide/index.html` in your browser.)*

## Download prebuilt binaries

Every push to `main` runs the desktop release workflow and builds packages for four desktop targets:

- Linux x86_64: Debian/Ubuntu (`.deb`), Fedora/RHEL/openSUSE (`.rpm`), Arch Linux (`.pkg.tar.zst`), portable `.AppImage`, and `.tar.gz`
- Windows x86_64 (`mapveil-windows-x86_64.zip`)
- macOS Apple Silicon (`mapveil-macos-arm64.tar.gz`)
- macOS Intel (`mapveil-macos-x86_64.tar.gz`)

Open the **Actions** tab on GitHub, pick the latest **Build Desktop Platforms** run on `main`, and download the package for your OS from the **Artifacts** section. Artifacts are kept for 30 days.

On Linux, install the package that matches your distro (replace `0.1.0` with the downloaded version):

```bash
# Debian / Ubuntu / Linux Mint / Pop!_OS
sudo apt install ./mapveil-0.1.0-x86_64.deb

# Fedora / RHEL / openSUSE
sudo dnf install ./mapveil-0.1.0-x86_64.rpm

# Arch Linux / Manjaro / EndeavourOS
sudo pacman -U ./mapveil-0.1.0-x86_64.pkg.tar.zst

# Any Linux distro (AppImage, no install needed)
chmod +x mapveil-0.1.0-x86_64.AppImage
./mapveil-0.1.0-x86_64.AppImage
```

The `.deb`, `.rpm`, and `.pkg.tar.zst` packages register the desktop launcher entry, app icon, and MIME types for `.mvproj`, `.mvw`, `.mvlevel`, `.mvl`, `.mvt`, `.mve`, and `.mvn` files.

## Build from source

### Prerequisites

Install Rust using [rustup](https://rustup.rs/). The repository pins toolchain `1.99.0` with `rustfmt` and `clippy` in `rust-toolchain.toml`, so rustup will download the right version automatically when you run Cargo.

On Linux, install the GUI and audio development libraries first:

```bash
# Ubuntu / Debian
sudo apt-get update
sudo apt-get install -y --no-install-recommends \
  libasound2-dev \
  libgl1-mesa-dev \
  libx11-xcb-dev \
  libxkbcommon-x11-dev \
  libwayland-dev \
  libxcursor-dev \
  libxi-dev
```

Windows and macOS do not need extra system packages beyond the standard platform build tools (Visual Studio C++ Build Tools on Windows, Xcode Command Line Tools on macOS).

### Clone and build

```bash
git clone https://github.com/Museveil/mapveil-level-design.git
cd mapveil-level-design
cargo build --release -p mv_app
```

The compiled binary is placed at:

- Linux and macOS: `target/release/mapveil`
- Windows: `target\release\mapveil.exe`

### Run Mapveil

Open the launcher:

```bash
./target/release/mapveil --launcher
```

Or open a project file directly in the editor:

```bash
./target/release/mapveil /path/to/your_project/project.mvproj
```

### Install on Linux (optional)

```bash
sudo install -m 755 target/release/mapveil /usr/bin/mapveil
```

### Windows installer and portable ZIP (optional)

From PowerShell on Windows:

```powershell
# Build release binary, portable ZIP, and Inno Setup installer
.\scripts\build_installer.ps1

# Build only the portable ZIP (no Inno Setup required)
.\scripts\build_installer.ps1 -PortableOnly
```

Outputs are written to `dist/`. See `installer/README.md` for Inno Setup details and file association setup.

## Running checks

The workspace uses `cargo xtask check` to run formatting, clippy with `-D warnings`, unit and integration tests, and architecture lints:

```bash
cargo xtask check
```

To fix formatting issues before committing:

```bash
cargo fmt --all
```

## Project layout

```text
crates/
  mv_core/              Data model, commands, undo stack, search, auto-rules
  mv_io/                Project and definition file serialization (.mvproj, .mvw, ...)
  mv_ui_api/            UI traits, Registry, EditorCtx, and EditorEvent contracts
  mv_canvas/            Shared theme tokens, bundled fonts, icons, and egui widgets
  mv_feature_level/     Level canvas view and overlays
  mv_feature_world/     World overview canvas
  mv_feature_layers/    Layer definitions and auto-tile rules UI
  mv_feature_tileset/   Tileset atlas, marking, collisions, and custom data UI
  mv_feature_enums/     Enum definitions UI
  mv_feature_entities/  Entity definitions, field editors, and inspector sections
  mv_shell/             Main window chrome, docking, launcher, settings, search palette
  mv_app/               Desktop binary entry point (mapveil)
xtask/                  Workspace check runner and architecture lint
assets/                 Branding, bundled fonts, icons, and localization files
docs/                    Architecture notes, data model docs, and screenshots
```

Feature crates do not depend on each other. Shared behavior goes through types in `mv_core` or traits and events in `mv_ui_api`, and project edits go through `Command` objects so undo and redo stay consistent.

## Contributing and branches

- **`dev`**: integration branch for pull requests. Every push and pull request targeting `dev` runs `.github/workflows/ci.yml` on Linux and Windows.
- **`main`**: release branch. Changes move from `dev` to `main` after CI passes, and every push to `main` runs `.github/workflows/release-desktop.yml`.

Both branches are protected against direct deletion and force pushes. Fork the repository, create a branch from `dev`, run `cargo xtask check` locally, and open a pull request targeting `dev`.

## License and attribution

Source code is dual-licensed under `MIT OR Apache-2.0`. See `Cargo.toml` for workspace license metadata.

Bundled assets and design references are credited in [ATTRIBUTION.md](ATTRIBUTION.md):

- Fonts: Inter, Archivo, and Geist Mono (SIL Open Font License 1.1)
- Icons: Phosphor Icons (MIT) via `egui-phosphor` (MIT OR Apache-2.0)
- Editor design system: adapted from ArtCraft Launcher (MIT OR Apache-2.0)
