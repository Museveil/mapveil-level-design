# Tilesets — Complete Workspace Guide

The **Tilesets** workspace manages image sources, grid slicing, enum markings, collision shapes, **Single & Stamp animations**, and per-tile custom data.

---

## Left Panel — Tileset Definitions
- **`+ New Tileset`**: choose between:
  1. **Atlas (Tilesheet)**: one PNG grid sliced by `Tile Size`, `Spacing`, and `Padding`.
  2. **Image Collection**: individual PNG files (ideal for skies, clouds, props, and Parallax layers).
- **Search box**: filter tilesets by name or tag.
- **Drag Handle (`⋮⋮`)**: reorder tilesets in the list.
- **Right-click / `⋮` menu**: **Duplicate** or **Delete** a tileset (warns before clearing references).

---

## 1. `TILESET DEF` Tab (Definition & Attributes)
- **Identifier**: unique name. Spaces can be typed freely before confirming; on **Enter / blur**, spaces become `_`, and `-` is treated identically to `_`.
- **Source Image**: picks a PNG inside the project folder (offers to copy external files into project assets).
- **Tiles Layout**: `Tile Size (W × H px)`, `Spacing (px)`, and `Padding (px)`.
- **Tags**: organize tilesets (`terrain`, `bg`, `props`, etc.).
- **Marking Enum**: binds an `EnumDef` used in the **`MARKING`** tab.
- **Image Collection Grid**: add/remove individual images used by **Parallax** items and tile pickers.

---

## 2. `MARKING` Tab (Enum-Based Tile Tagging)
Tag tiles for gameplay or filtering (`Solid`, `Water`, `Spike`, `OneWay`, `Ladder`):
1. Select a **Marking Enum**.
2. Pick an **Enum Value** in the right panel.
3. **`LMB` (click / drag)** adds the tag; **`RMB` (click / drag)** removes it.
4. Select **`Custom Data`** in the right panel to inspect all nested markings simultaneously.

---

## 3. `COLLISION` Tab (Per-Tile Physics Shapes)
- **Tools**: **`Select`** (move/edit handles), **`Box`** (drag rectangle), **`Polygon`** (click vertices, close or press `Enter`).
- **Snapping**: `Pixel`, `Tile`, or `Off`.
- **Isolate Tile (`Alt + LMB`)**: focus on a single tile for detailed shape editing (`Esc` to exit).
- **Copy / Paste Shapes**: copy collision geometry between tiles from the right panel.
- **Visibility Toggle**: show/hide collision overlays on the atlas.

---

## 4. `ANIMATION` Tab (`Single` & `Stamp` Modes)
### Toolbar Controls
- **`Play / Pause`**: toggle live preview playback.
- **Mode Dropdown (`Single` / `Stamp`)**: matched height (`22 px`) with `Pause` & `Loop`.
- **Playback Mode**: `Loop`, `Ping-Pong`, or `Once`.
- **`Dur (ms)`**: per-frame duration (`10–5000 ms`).
- **Random Start Phase (Sparkle icon)**: desynchronize starting frames across map instances.
- **Stamp Badge (`W×H`)**: shown automatically for multi-tile animations.
- **Preview Toggle (Eye icon)**: show/hide the bottom-left floating preview card.

### `Single` Mode (1×1 Tiles)
- **`Ctrl + LMB`**: create or select an animation anchor.
- **`LMB` click**: append 1 tile as the next frame.
- **`LMB` drag**: append each tile inside the rect as separate `1×1` frames.
- **`RMB`**: delete matching frame · **`Ctrl + RMB`**: delete anchor.

### `Stamp` Mode (Flexible Multi-Tile Frames)
Not locked to the anchor's dimensions and requires no manual `W/H` entry:
- **`Ctrl + Shift + LMB Drag`**: create a **Stamp Anchor** (`F1`) sized to the drag rect.
- **`Shift + LMB Drag`**: append the entire dragged region as **1 combined Stamp Frame** (`F2`, `F3`, ...).
- **`LMB` click**: append a `1×1` frame.
- **`RMB`**: delete frame · **`Ctrl + RMB`**: delete anchor.
- **Preview Card**: renders all `W × H` sub-tiles proportionally with `F{i}/{n} · W×H (dur ms)`.

### Right Panel
- Lists all anchors and ordered frames (`F1`, `F2`, ...).
- **Drag-and-drop** reorders frames while keeping per-frame `frame_sizes` synchronized.

---

## 5. `CUSTOM DATA` Tab (Typed Custom Fields & Arrays per Tile)
Attach structured **custom data fields (`Single` or `Array`)** directly to individual tiles — not just a single plain text blob:
- **Right `Custom Data` Panel**: add, edit, change types, toggle **Single / Array** mode, and **drag-reorder** entries for the selected tile.
- **Integrated Editors**: includes a multi-line text editor dialog for long values and a tile picker for tile references.
- **Atlas Interactions**:
  - **`LMB`**: select a tile to inspect/edit its custom data fields in the right panel.
  - **`RMB`**: clear custom data from that tile.
- Annotated tiles display a corner indicator badge on the atlas.

---

## 6. `DOCUMENT` Tab
Displays this guide in English or Bahasa Indonesia following **`Settings → General → Language`**.
