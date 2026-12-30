//! GitHub Release metadata parsing, version comparison, and platform asset selection.
//!
//! All JSON parsing and staging filesystem operations live here so `mv_shell`
//! stays free of `serde_json` and `std::fs` calls (enforced by `xtask` arch-lint).

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::error::IoError;

/// Canonical GitHub API URL for the latest published release.
pub const GITHUB_LATEST_RELEASE_API: &str =
    "https://api.github.com/repos/Museveil/mapveil-level-design/releases/latest";

/// Human-facing GitHub Releases page URL.
pub const GITHUB_RELEASES_PAGE: &str =
    "https://github.com/Museveil/mapveil-level-design/releases/latest";

/// Downloadable binary asset attached to a GitHub Release.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReleaseAsset {
    /// File name of the asset (e.g. `mapveil-linux-x86_64.AppImage`).
    pub name: String,
    /// Direct HTTPS browser download URL.
    pub download_url: String,
    /// Size in bytes reported by GitHub (`0` if omitted).
    pub size: u64,
}

/// Parsed metadata for a published GitHub Release.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ReleaseInfo {
    /// Git tag name (e.g. `v0.2.0`).
    pub tag_name: String,
    /// Human-readable release title (falls back to `tag_name` if blank).
    pub title: String,
    /// Normalized version string without a leading `v` (e.g. `0.2.0`).
    pub version: String,
    /// Release HTML page URL.
    pub html_url: String,
    /// Patch notes / changelog body (Markdown text from GitHub Release).
    pub notes: String,
    /// Publication timestamp string if present (ISO-8601).
    pub published_at: Option<String>,
    /// All attached downloadable assets.
    pub assets: Vec<ReleaseAsset>,
}

impl ReleaseInfo {
    /// Returns patch notes suitable for UI display, or a friendly fallback when blank.
    pub fn display_notes(&self) -> &str {
        let trimmed = self.notes.trim();
        if trimmed.is_empty() {
            "No patch notes provided for this release."
        } else {
            trimmed
        }
    }

    /// Formats a compact revision summary (e.g. `v0.2.0 — Release Title` or `v0.2.0`).
    pub fn revision_label(&self) -> String {
        let title = self.title.trim();
        if title.is_empty() || title == self.tag_name || title == self.version {
            self.tag_name.clone()
        } else {
            format!("{} — {}", self.tag_name, title)
        }
    }
}

/// Parsed semantic version `(major, minor, patch, pre_release)`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SemVer {
    pub major: u64,
    pub minor: u64,
    pub patch: u64,
    pub pre_release: Option<String>,
}

/// Parses a semantic version tag like `"v0.2.1"`, `"0.2.1"`, or `"v1.0.0-beta.1"`.
pub fn parse_semver(raw: &str) -> Option<SemVer> {
    let trimmed = raw.trim();
    let stripped = trimmed
        .strip_prefix('v')
        .or_else(|| trimmed.strip_prefix('V'))
        .unwrap_or(trimmed);
    let core_and_pre = stripped.split('+').next()?;
    let (core, pre_release) = match core_and_pre.split_once('-') {
        Some((c, p)) if !p.is_empty() => (c, Some(p.to_string())),
        Some((c, _)) => (c, None),
        None => (core_and_pre, None),
    };
    let mut parts = core.split('.');
    let major = parts.next()?.parse::<u64>().ok()?;
    let minor = parts.next()?.parse::<u64>().ok()?;
    let patch = parts.next().unwrap_or("0").parse::<u64>().ok()?;
    if parts.next().is_some() {
        return None;
    }
    Some(SemVer {
        major,
        minor,
        patch,
        pre_release,
    })
}

/// Returns `true` when `latest` represents a strictly newer release than `current`.
pub fn is_newer_version(current: &str, latest: &str) -> bool {
    let (Some(cur), Some(lat)) = (parse_semver(current), parse_semver(latest)) else {
        return false;
    };
    match (cur.major, cur.minor, cur.patch).cmp(&(lat.major, lat.minor, lat.patch)) {
        std::cmp::Ordering::Less => true,
        std::cmp::Ordering::Greater => false,
        std::cmp::Ordering::Equal => matches!(
            (cur.pre_release.as_deref(), lat.pre_release.as_deref()),
            (Some(_), None)
        ),
    }
}

/// Parses the JSON payload returned by GitHub's `releases/latest` endpoint.
pub fn parse_latest_release_json(json: &str) -> Result<ReleaseInfo, IoError> {
    let value: serde_json::Value = serde_json::from_str(json).map_err(|source| IoError::Json {
        path: PathBuf::from(GITHUB_LATEST_RELEASE_API),
        source,
    })?;

    if let Some(msg) = value.get("message").and_then(serde_json::Value::as_str) {
        if value.get("tag_name").is_none() {
            return Err(IoError::Corrupt {
                path: PathBuf::from(GITHUB_LATEST_RELEASE_API),
                details: msg.to_string(),
            });
        }
    }

    let tag_name = value
        .get("tag_name")
        .and_then(serde_json::Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| IoError::Corrupt {
            path: PathBuf::from(GITHUB_LATEST_RELEASE_API),
            details: "Release response missing tag_name".to_string(),
        })?
        .to_string();

    let version = tag_name
        .strip_prefix('v')
        .or_else(|| tag_name.strip_prefix('V'))
        .unwrap_or(&tag_name)
        .to_string();

    let title = value
        .get("name")
        .and_then(serde_json::Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .unwrap_or(&tag_name)
        .to_string();

    let html_url = value
        .get("html_url")
        .and_then(serde_json::Value::as_str)
        .unwrap_or(GITHUB_RELEASES_PAGE)
        .to_string();

    let notes = value
        .get("body")
        .and_then(serde_json::Value::as_str)
        .unwrap_or("")
        .replace("\r\n", "\n");

    let published_at = value
        .get("published_at")
        .and_then(serde_json::Value::as_str)
        .map(str::to_string);

    let mut assets = Vec::new();
    if let Some(raw_assets) = value.get("assets").and_then(serde_json::Value::as_array) {
        for raw in raw_assets {
            let Some(name) = raw.get("name").and_then(serde_json::Value::as_str) else {
                continue;
            };
            let Some(download_url) = raw
                .get("browser_download_url")
                .and_then(serde_json::Value::as_str)
            else {
                continue;
            };
            let size = raw
                .get("size")
                .and_then(serde_json::Value::as_u64)
                .unwrap_or(0);
            assets.push(ReleaseAsset {
                name: name.to_string(),
                download_url: download_url.to_string(),
                size,
            });
        }
    }

    Ok(ReleaseInfo {
        tag_name,
        title,
        version,
        html_url,
        notes,
        published_at,
        assets,
    })
}

/// Selects the best matching release asset for the given OS, architecture, and running binary.
pub fn select_platform_asset<'a>(
    assets: &'a [ReleaseAsset],
    os: &str,
    arch: &str,
    exe_path: Option<&Path>,
) -> Option<&'a ReleaseAsset> {
    let find_exact = |needle: &str| assets.iter().find(|a| a.name.eq_ignore_ascii_case(needle));
    let find_suffix = |suffix: &str| {
        assets
            .iter()
            .find(|a| a.name.to_ascii_lowercase().ends_with(suffix))
    };

    match (os, arch) {
        ("windows", "x86_64") => find_exact("mapveil-windows-x86_64.zip")
            .or_else(|| find_suffix(".exe"))
            .or_else(|| {
                assets.iter().find(|a| {
                    let low = a.name.to_ascii_lowercase();
                    low.contains("windows") && low.ends_with(".zip")
                })
            }),
        ("macos", "aarch64") => find_exact("mapveil-macos-arm64.tar.gz").or_else(|| {
            assets.iter().find(|a| {
                let low = a.name.to_ascii_lowercase();
                low.contains("macos") && low.contains("arm64")
            })
        }),
        ("macos", "x86_64") => find_exact("mapveil-macos-x86_64.tar.gz").or_else(|| {
            assets.iter().find(|a| {
                let low = a.name.to_ascii_lowercase();
                low.contains("macos") && (low.contains("x86_64") || low.contains("intel"))
            })
        }),
        ("linux", "x86_64") => {
            let running_appimage = exe_path
                .and_then(|p| p.extension())
                .and_then(|e| e.to_str())
                .is_some_and(|e| e.eq_ignore_ascii_case("appimage"))
                || std::env::var_os("APPIMAGE").is_some();
            if running_appimage {
                find_suffix(".appimage").or_else(|| find_exact("mapveil-linux-x86_64.tar.gz"))
            } else {
                find_suffix(".appimage")
                    .or_else(|| find_exact("mapveil-linux-x86_64.tar.gz"))
                    .or_else(|| find_suffix(".deb"))
            }
        }
        _ => None,
    }
}

/// Returns a human-readable size string (e.g. `12.4 MB` or `840 KB`).
pub fn format_asset_size(bytes: u64) -> String {
    if bytes == 0 {
        return "unknown size".to_string();
    }
    const KB: f64 = 1024.0;
    const MB: f64 = 1024.0 * 1024.0;
    if bytes as f64 >= MB {
        format!("{:.1} MB", bytes as f64 / MB)
    } else if bytes as f64 >= KB {
        format!("{:.0} KB", bytes as f64 / KB)
    } else {
        format!("{bytes} B")
    }
}

/// Returns `true` when the parent directory of `exe_path` appears writable for self-update.
///
/// System package installs (`/usr/bin`, `/opt`, etc.) return `false` so the UI
/// directs the user to download/install through the package manager or release page.
pub fn can_self_replace(exe_path: &Path) -> bool {
    let Some(parent) = exe_path.parent() else {
        return false;
    };
    let probe = parent.join(format!(".mapveil_write_probe_{}", std::process::id()));
    match std::fs::write(&probe, b"") {
        Ok(()) => {
            let _ = std::fs::remove_file(&probe);
            true
        }
        Err(_) => false,
    }
}

/// Creates and returns a dedicated temporary staging directory for downloading updates.
pub fn update_staging_dir() -> Result<PathBuf, IoError> {
    let dir = std::env::temp_dir().join(format!("mapveil-update-{}", std::process::id()));
    crate::ensure_dir(&dir)?;
    Ok(dir)
}

/// Replaces `target` with `staged` (backing up `target` temporarily on Unix/Windows).
pub fn replace_binary_file(staged: &Path, target: &Path) -> Result<(), IoError> {
    let backup = target.with_extension("old");
    let _ = std::fs::remove_file(&backup);
    if target.exists() {
        std::fs::rename(target, &backup).map_err(|source| IoError::Fs {
            path: target.to_path_buf(),
            source,
        })?;
    }
    if let Err(source) = std::fs::rename(staged, target) {
        // Attempt copy fallback when staging lives on a different mount point.
        if let Err(copy_err) = std::fs::copy(staged, target) {
            if backup.exists() {
                let _ = std::fs::rename(&backup, target);
            }
            return Err(IoError::Fs {
                path: target.to_path_buf(),
                source: if copy_err.kind() != std::io::ErrorKind::Other {
                    copy_err
                } else {
                    source
                },
            });
        }
        let _ = std::fs::remove_file(staged);
    }
    let _ = std::fs::remove_file(&backup);
    Ok(())
}

/// Marks a downloaded Unix binary executable (`0o755`). No-op on Windows.
pub fn mark_executable(path: &Path) -> Result<(), IoError> {
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let perms = std::fs::Permissions::from_mode(0o755);
        std::fs::set_permissions(path, perms).map_err(|source| IoError::Fs {
            path: path.to_path_buf(),
            source,
        })?;
    }
    #[cfg(not(unix))]
    {
        let _ = path;
    }
    Ok(())
}

/// Recursively finds the first file matching `file_name` inside `dir`.
pub fn find_file_recursive(dir: &Path, file_name: &str) -> Option<PathBuf> {
    let entries = std::fs::read_dir(dir).ok()?;
    for entry in entries.flatten() {
        let p = entry.path();
        if p.is_dir() {
            if let Some(found) = find_file_recursive(&p, file_name) {
                return Some(found);
            }
        } else if p
            .file_name()
            .and_then(|n| n.to_str())
            .is_some_and(|n| n.eq_ignore_ascii_case(file_name))
        {
            return Some(p);
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE_RELEASE_JSON: &str = r###"{
        "tag_name": "v0.2.0",
        "name": "Mapveil 0.2.0 — Launcher & Auto-Update",
        "html_url": "https://github.com/Museveil/mapveil-level-design/releases/tag/v0.2.0",
        "published_at": "2026-12-30T10:00:00Z",
        "body": "## What's New\r\n- Remove & Rename projects from Launcher\r\n- Deduplicate project names with (1)\r\n- Fixed macOS release build queue",
        "assets": [
            {
                "name": "mapveil-0.2.0-x86_64.AppImage",
                "browser_download_url": "https://example.com/mapveil.AppImage",
                "size": 19293798
            },
            {
                "name": "mapveil-linux-x86_64.tar.gz",
                "browser_download_url": "https://example.com/mapveil-linux.tar.gz",
                "size": 10485760
            },
            {
                "name": "mapveil-windows-x86_64.zip",
                "browser_download_url": "https://example.com/mapveil-win.zip",
                "size": 11534336
            },
            {
                "name": "mapveil-macos-arm64.tar.gz",
                "browser_download_url": "https://example.com/mapveil-mac-arm64.tar.gz",
                "size": 9961472
            },
            {
                "name": "mapveil-macos-x86_64.tar.gz",
                "browser_download_url": "https://example.com/mapveil-mac-x86_64.tar.gz",
                "size": 10223616
            }
        ]
    }"###;

    #[test]
    fn parses_release_metadata_and_patch_notes() {
        let res = parse_latest_release_json(SAMPLE_RELEASE_JSON);
        assert!(res.is_ok(), "expected valid release JSON, got {res:?}");
        if let Ok(info) = res {
            assert_eq!(info.tag_name, "v0.2.0");
            assert_eq!(info.version, "0.2.0");
            assert_eq!(
                info.revision_label(),
                "v0.2.0 — Mapveil 0.2.0 — Launcher & Auto-Update"
            );
            assert!(info.display_notes().contains("## What's New"));
            assert!(info
                .display_notes()
                .contains("Remove & Rename projects from Launcher"));
            assert!(
                !info.display_notes().contains('\r'),
                "CRLF line endings must be normalized to LF for clean UI rendering"
            );
            assert_eq!(info.assets.len(), 5);
        }
    }

    #[test]
    fn empty_patch_notes_falls_back_to_friendly_message() {
        let json = r#"{
            "tag_name": "v0.3.0",
            "name": "v0.3.0",
            "body": "   \r\n  ",
            "assets": []
        }"#;
        let res = parse_latest_release_json(json);
        assert!(res.is_ok(), "expected valid release JSON, got {res:?}");
        if let Ok(info) = res {
            assert_eq!(info.revision_label(), "v0.3.0");
            assert_eq!(
                info.display_notes(),
                "No patch notes provided for this release."
            );
        }
    }

    #[test]
    fn missing_patch_notes_body_falls_back_gracefully() {
        let json = r#"{ "tag_name": "v0.4.0", "assets": [] }"#;
        let res = parse_latest_release_json(json);
        assert!(res.is_ok(), "expected valid release JSON, got {res:?}");
        if let Ok(info) = res {
            assert_eq!(
                info.display_notes(),
                "No patch notes provided for this release."
            );
        }
    }

    #[test]
    fn semver_comparison_handles_v_prefix_and_prerelease() {
        assert!(is_newer_version("0.1.0", "v0.2.0"));
        assert!(is_newer_version("0.1.0", "0.1.1"));
        assert!(is_newer_version("0.2.0-beta.1", "0.2.0"));
        assert!(!is_newer_version("0.2.0", "v0.2.0"));
        assert!(!is_newer_version("0.3.0", "v0.2.9"));
        assert!(!is_newer_version("0.2.0", "0.2.0-beta.1"));
    }

    #[test]
    fn selects_matching_asset_for_every_desktop_platform() {
        let res = parse_latest_release_json(SAMPLE_RELEASE_JSON);
        assert!(res.is_ok(), "expected valid release JSON, got {res:?}");
        if let Ok(info) = res {
            assert_eq!(
                select_platform_asset(&info.assets, "windows", "x86_64", None)
                    .map(|a| a.name.as_str()),
                Some("mapveil-windows-x86_64.zip")
            );
            assert_eq!(
                select_platform_asset(&info.assets, "macos", "aarch64", None)
                    .map(|a| a.name.as_str()),
                Some("mapveil-macos-arm64.tar.gz")
            );
            assert_eq!(
                select_platform_asset(&info.assets, "macos", "x86_64", None)
                    .map(|a| a.name.as_str()),
                Some("mapveil-macos-x86_64.tar.gz")
            );
            assert_eq!(
                select_platform_asset(&info.assets, "linux", "x86_64", None)
                    .map(|a| a.name.as_str()),
                Some("mapveil-0.2.0-x86_64.AppImage")
            );
        }
    }

    #[test]
    fn github_not_found_error_message_is_reported() {
        let json = r#"{ "message": "Not Found" }"#;
        let err = parse_latest_release_json(json);
        assert!(err.is_err());
    }
}
