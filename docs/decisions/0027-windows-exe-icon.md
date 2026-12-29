# ADR-0027: Embed Windows executable icon with `winresource`

- **Status**: Accepted
- **Date**: 2026-12-27

## Context
Mapveil already displays `assets/branding/app_icon.png` at runtime on editor and export windows via `ViewportBuilder::with_icon`. However, on Windows Explorer, shortcuts, and file-association fallbacks, `mapveil.exe` still lacks an embedded PE icon resource.

## Decision
Add `winresource = "0.1"` strictly as a `[target.'cfg(windows)'.build-dependencies]` entry in `crates/mv_app/Cargo.toml`, driven by `crates/mv_app/build.rs`, to embed `assets/branding/app_icon.ico` (multi-resolution 16/32/48/256 px).

## Consequences
- Zero runtime dependencies added.
- Non-Windows builds remain completely unaffected (`cfg(windows)` scoped).
- `mapveil.exe` and Windows Explorer file associations now display native Mapveil branding.
