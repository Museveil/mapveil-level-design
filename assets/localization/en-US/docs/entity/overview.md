# Entities — Complete Workspace Guide

The **Entities** workspace defines reusable game-object templates such as players, enemies, NPCs, doors, portals, triggers (`Area2D`), lights, and spawn markers.

---

## Left Panel — Entity Definitions
- **`+ New Entity`**: create a new entity template.
- **Search box**: filter by name or tag.
- **Drag Handle (`⋮⋮`)**: reorder entities.
- **Tag Grouping**: entities automatically group by tags.
- **`⋮` / Right-click menu**: **Duplicate** or **Delete**.

---

## 1. Identity & Sizing (`ENTITY DEF`)
- **Entity Identifier**: unique name (spaces allowed while typing, normalized to `_` on **Enter / blur**; `-` is valid and equivalent to `_`).
- **Show Identifier**: display the entity name label above its canvas box.
- **Width / Height (`px`)**: default dimensions (also drives `CollisionShape2D` sizing in Godot).
- **Resizable (X / Y)**, **Keep Aspect Ratio**, and **Allow Out of Bounds**.

---

## 2. 3×3 Pivot
Choose any of the 9 anchor points (top-left through bottom-right):
- Becomes the node origin (`position`) in Godot.
- Tip: **bottom-center** for grounded characters; **center** for circular areas (`Area2D` + `CircleShape2D`).

---

## 3. Visuals & Render Modes
- **Color / Fill Opacity**: preview fill and outline colors.
- **Render Modes**: `Rectangle`, **`Ellipse`** (circles & ovals / circular colliders), `Tile` (`FitInside`, `Stretch`, `Repeat`, **`NineSlice`**), and `Cross` (`Marker2D`).
- **Nine-Slice Borders** (`Top / Right / Bottom / Left`) and **Tile Opacity**.

---

## 4. Instance Limits
- **Max Count (`0` = unlimited)**, **Scope** (`Level` / `World` / `Project`), and **Behavior** (`Discard Old`, `Prevent Adding`, `Move Last One`).

---

## 5. Typed Custom Fields
Customize per-instance values directly on the level canvas:
- **Types**: `Int`, `Float`, `Bool`, `String`, `Multiline`, `Color`, `Enum`, `Point`, `Tile`, `EntityRef` (cross-level within the same world, with **Pick** & **Next Level Candidate**).
- Both **Single** and **Array** modes are supported.
- Constraints: defaults, nullable, min/max, regex, editor display mode, and tooltips.

---

## 6. Level Canvas Shortcuts
- **Cross-Layer Selection**: click an entity on any `Entities` layer to select it and switch active layer automatically.
- **`LMB`**: select/move/place · **`Shift + LMB Drag`**: box select · **`RMB`**: delete · **`Delete/Backspace`**: delete selected · **`Ctrl + D`**: duplicate · **`X/Y`**: flip · **`Z / Shift+Z`**: rotate CW/CCW.

---

## 7. Godot Integration (`mapveil_importer`)
- **Identifier → Node Type**: when no scene mapping or explicit `node_type` field is present, the importer checks the entity **identifier** via `ClassDB` (`Area2D`, `StaticBody2D`, `CharacterBody2D`, or prefix like `Area2D_Hazard` → `Area2D`).
- **Circle Areas**: for `CollisionObject2D` entities with render mode **`Ellipse`**, creates **`CircleShape2D`** (`radius = width / 2`) when square, or **`CapsuleShape2D`** when oval.
- **Fields → Node Properties**: fields matching built-in Godot node properties (`monitoring`, `monitorable`, `collision_layer`, `collision_mask`, `energy`, `color`, etc.) are applied directly on import/Live Sync.
- **`script` field**: attach any `res://...gd` script to the root node.
