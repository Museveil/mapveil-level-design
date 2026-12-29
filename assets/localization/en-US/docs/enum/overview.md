# Enums — Complete Workspace Guide

The **Enums** workspace defines structured constants (enemy types, item rarities, portal modes, directions, or tileset marking tags).

---

## Left Panel — Enum List
- **`+ New Enum`**: full-width button matching **`+ New Tileset`** (`28 px`, hairline stroke, `3 px` corner radius).
- **Centralized Export**: the legacy `⋮` menu next to `+ New Enum` was removed — use **`FILE → Export…`** for JSON export.
- **Search box**: filter enums by name or tag.
- **Drag Handle (`⋮⋮`)**: reorder enums.
- **Right-click / card `⋮`**: **Duplicate** or **Delete** an enum.

---

## `ENUM DEF` Tab
- **Enum Identifier**: unique key (spaces allowed while typing, normalized to `_` on **Enter / blur**; `-` is valid and equivalent to `_`).
- **Tileset**: optionally attach a tileset to bind thumbnail graphics to enum values.
- **Tags**: organize enum definitions.
- **Values List**: add, rename, recolor, bind tileset icons, drag-reorder, and delete enum values.

---

## Where Enums Are Used
1. **Entity Custom Fields**: `Enum` fields (Single or Array) render dropdowns with badge colors and thumbnails.
2. **Tileset Marking (`MARKING` tab)**: assign an enum as `Marking enum` to tag tiles (`Solid`, `Water`, `Spike`, etc.).
3. **JSON Export & Godot**: exported consistently for use across engines.
