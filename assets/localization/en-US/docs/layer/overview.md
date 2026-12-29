# Layers — Complete Auto-Tile & Parallax Guide

The **Layers** workspace manages all five Mapveil layer kinds: **`Tiles`**, **`IntGrid`**, **`Auto`**, **`Entities`**, and **`Parallax`**.

---

## Layer Kinds
1. **`Tiles`**: manual tilemap layer with **Flip X/Y (`X`/`Y`)**, **Rotate 90° (`Q`/`E`)**, and **Stack Mode** (stack distinct tiles without duplicates).
2. **`IntGrid`**: colored integer grid (`1 = Ground`, `2 = Water`, etc.) feeding **Auto-Tile** rules.
3. **`Auto`**: automatically renders tiles from a bound `IntGrid` source via rules.
4. **`Entities`**: hosts placed game object instances (`Player`, `Enemy`, `Area2D`, etc.).
5. **`Parallax`**: multi-item background/foreground layers with **X/Y looping**, **parallax speed**, **auto-scroll**, and **Image or Layer Tag sources**.

---

## Tab 1 — `LAYERS DEF`
- **Identifier**, **Documentation**, **Grid Size (`px`)**, **Tileset Binding**, **Opacity & Visibility**, **Tags**, **`is_parallax`**, and **IntGrid Values**.
- **Layer Order**: reordering inside **Layers Workspace** sets defaults; dragging layers inside the **editor `Layers` panel** adjusts render order **only for that level** (including across groups).

---

## Tab 2 — `AUTO TILE` (IntGrid → Tile Rules)

### A. Left Top — `Rules`
- **`+ GROUP`**: create a rule group (`Ceiling Tiles`, `Ground`, `Platformer`).
- **`RANDOMIZE`**: reroll probabilistic variation seeds.
- **Visibility toggles** per group or rule, **`+ Add`** new rules, drag-and-drop priority, and right-click/`⋮` actions.

### B. Left Bottom — `Exclude Tiles`
- Define excluded tiles/regions so specific rules do not overwrite them.

### C. Center — `7×7` Pattern Grid & Output Strip
- **Output mode dropdown (`Rectangles of tiles` / single tile)** & **`+`** tile picker strip for single tiles or multi-tile stamps.
- **`7×7` Pattern Grid**: `LMB` marks **Must match**, `RMB` marks **Must NOT match** (`⊘`), or use **`"Any value" / "No value"`** to ignore a cell.

### D. Right Top — `Layer | Group Props`
- **`Layer`**: pick target `IntGrid` / `Auto` layer, view source layer, and pick active **INTGRID VALUE** brush.
- **`Group Props`**: edit group name, **Active**, **Optional**, **Biome**, **Color**, **Icon**, and management actions.

### E. Right Bottom — `Preview | Rule Props`
- **`Preview`**: filter/preview **Biomes** and inspect the live `7×7` preview grid.
- **`Rule Props`**: configure **`Chance`**, **`Break on Match`**, **`Flip X / Y`**, **`Perlin Noise`**, **`Modulo X / Y`**, **`Offset`**, **`Opacity`**, and **`Out of Bounds`**.

### F. `AUTO-LAYER RULES ASSISTANT` (Rule Wizard)
1. **`EXCLUDE TILES`**: optional exclusion list.
2. **`1. INTGRID VALUES`**: choose **`Main IntGrid value`** and **`Outer IntGrid value`**.
3. **`2. GROUP OF RULES NAME`**: set the new group name.
4. **`3. AUTO-RENDERED TILES`**: choose **`Visual Autotile Assistant (Mapped Slots)`**, pick the atlas tileset, map tiles to the 16/47-tile slots (or use **`AUTO SELECT`** / **`CLEAR`**).
5. Click **`CREATE RULES`** to generate the complete group and rules in one undoable step.

---

## `Parallax` Layers & Mini Camera
- **1 Shared Mini Camera per Level**, default size in **Settings → Project → Defaults → Camera Defaults** (+ **`Apply to all levels`**).
- **`Parallax` Panel**: collapsible groups, drag-and-drop, multi-select, Copy/Paste across layers/levels, and pinned **`MINI CAMERA`** card.
- **Inspector Groups**: `PARALLAX ITEM`, `SOURCE`, `MOTION & REPEAT` (`SPEED`, `LOOP`, `REPEAT`, `GAP`, `SCROLL`), and `TRANSFORM & STYLE` (`OFFSET`, `SCALE`, `OPACITY`, `TINT`).
- **Direct Canvas Gizmos**: drag **`CAMERA`** badge/frame; select an item to reveal the dashed box + **8 resize handles** on the **single closest image copy** (`Shift` locks axis).
- **Preview Bar (`Flat / Parallax`, `Play/Pause`, `Reset`)**: shown only when the level has a `Parallax` layer and automatically disabled behind modal dialogs.

---

## Canvas Shortcuts
| Action | Shortcut |
|---|---|
| Flip X / Y (Tilemap) | **`X`** / **`Y`** |
| Rotate CCW / CW (Tilemap) | **`Q`** / **`E`** |
| Rectangle draw (`IntGrid / Tiles`) | **`Shift + LMB Drag`** (releasing `Shift` cancels and clears preview) |
| Fill / Erase | `Ctrl + LMB` / `F` / `RMB` |
| Area Select / Eyedropper | `Ctrl + Shift + Drag` / `Alt + LMB` |
