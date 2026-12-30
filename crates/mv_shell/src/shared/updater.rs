//! Non-blocking GitHub Releases auto-updater service.
//!
//! Uses OS-native HTTP tools (`curl`, with PowerShell fallback on Windows) on a
//! background thread so the editor requires zero extra Cargo dependencies and
//! never blocks the UI thread.

use std::path::PathBuf;
use std::process::Command;
use std::sync::mpsc::{self, Receiver};

use mv_io::updater::{
    can_self_replace, find_file_recursive, is_newer_version, mark_executable,
    parse_latest_release_json, replace_binary_file, select_platform_asset, update_staging_dir,
    ReleaseAsset, ReleaseInfo, GITHUB_LATEST_RELEASE_API, GITHUB_RELEASES_PAGE,
};

/// Current application version from `Cargo.toml`.
pub const APP_VERSION: &str = env!("CARGO_PKG_VERSION");

/// High-level state of the optional auto-update workflow.
#[derive(Debug, Clone, Default)]
pub enum UpdateState {
    #[default]
    Idle,
    Checking,
    UpToDate,
    Available {
        release: ReleaseInfo,
        asset: Option<ReleaseAsset>,
    },
    Downloading {
        release: ReleaseInfo,
        asset: ReleaseAsset,
    },
    ReadyToRestart {
        release: ReleaseInfo,
        staged_exe: PathBuf,
    },
    DownloadedManual {
        release: ReleaseInfo,
        file_path: PathBuf,
    },
    Error(String),
}

enum UpdateJobResult {
    CheckOk {
        release: ReleaseInfo,
        asset: Option<ReleaseAsset>,
        newer: bool,
        auto_triggered: bool,
    },
    CheckErr {
        message: String,
        auto_triggered: bool,
    },
    DownloadOk {
        release: ReleaseInfo,
        file_path: PathBuf,
        staged_exe: Option<PathBuf>,
    },
    DownloadErr(String),
}

/// Manages background update checks, downloads, and modal dialog visibility.
#[derive(Default)]
pub struct UpdateService {
    /// Current state shown in Settings and the Update modal dialog.
    pub state: UpdateState,
    /// Whether the blocking Update modal dialog is currently visible.
    pub dialog_open: bool,
    /// Whether the one-shot startup check has already been kicked off this session.
    pub startup_checked: bool,
    /// Optional release tag the user dismissed for this session.
    pub dismissed_tag: Option<String>,
    /// Last human-readable status message.
    pub status_line: String,
    rx: Option<Receiver<UpdateJobResult>>,
}

impl UpdateService {
    /// Returns `true` when a background check or download is currently running.
    pub fn is_busy(&self) -> bool {
        matches!(
            self.state,
            UpdateState::Checking | UpdateState::Downloading { .. }
        )
    }

    /// Returns the currently known release info (if an update check found one).
    pub fn release_info(&self) -> Option<&ReleaseInfo> {
        match &self.state {
            UpdateState::Available { release, .. }
            | UpdateState::Downloading { release, .. }
            | UpdateState::ReadyToRestart { release, .. }
            | UpdateState::DownloadedManual { release, .. } => Some(release),
            _ => None,
        }
    }

    /// Triggers a one-shot silent startup update check if enabled and not yet run.
    pub fn maybe_check_on_startup(&mut self, enabled: bool) {
        if self.startup_checked || !enabled {
            return;
        }
        self.startup_checked = true;
        #[cfg(not(test))]
        self.start_check(true);
    }

    /// Starts a background check against GitHub's latest release endpoint.
    ///
    /// When `auto_triggered` is `true`, errors and "up to date" results stay
    /// quiet and only a strictly newer version opens the modal dialog.
    pub fn start_check(&mut self, auto_triggered: bool) {
        if self.is_busy() {
            return;
        }
        self.state = UpdateState::Checking;
        self.status_line = "Checking GitHub Releases…".to_string();
        if !auto_triggered {
            self.dialog_open = true;
        }
        let (tx, rx) = mpsc::channel();
        self.rx = Some(rx);
        std::thread::spawn(move || {
            let outcome = match fetch_url_text(GITHUB_LATEST_RELEASE_API) {
                Ok(body) => match parse_latest_release_json(&body) {
                    Ok(release) => {
                        let newer = is_newer_version(APP_VERSION, &release.tag_name);
                        let exe_path = std::env::current_exe().ok();
                        let asset = select_platform_asset(
                            &release.assets,
                            std::env::consts::OS,
                            std::env::consts::ARCH,
                            exe_path.as_deref(),
                        )
                        .cloned();
                        UpdateJobResult::CheckOk {
                            release,
                            asset,
                            newer,
                            auto_triggered,
                        }
                    }
                    Err(err) => {
                        let msg = err.to_string();
                        let friendly = if msg.to_ascii_lowercase().contains("not found") {
                            "No published releases found on GitHub yet.".to_string()
                        } else {
                            format!("Failed to parse release info: {msg}")
                        };
                        UpdateJobResult::CheckErr {
                            message: friendly,
                            auto_triggered,
                        }
                    }
                },
                Err(err) => UpdateJobResult::CheckErr {
                    message: err,
                    auto_triggered,
                },
            };
            let _ = tx.send(outcome);
        });
    }

    /// Downloads the platform-matching release asset on a background thread.
    pub fn start_download(&mut self) {
        let (release, asset) = match &self.state {
            UpdateState::Available {
                release,
                asset: Some(asset),
            } => (release.clone(), asset.clone()),
            _ => return,
        };
        self.state = UpdateState::Downloading {
            release: release.clone(),
            asset: asset.clone(),
        };
        self.status_line = format!("Downloading {}…", asset.name);
        let (tx, rx) = mpsc::channel();
        self.rx = Some(rx);

        std::thread::spawn(move || {
            let staging = match update_staging_dir() {
                Ok(d) => d,
                Err(err) => {
                    let _ = tx.send(UpdateJobResult::DownloadErr(format!(
                        "Failed to create temp folder: {err}"
                    )));
                    return;
                }
            };
            let dest_file = staging.join(&asset.name);
            if let Err(err) = download_url_to_file(&asset.download_url, &dest_file) {
                let _ = tx.send(UpdateJobResult::DownloadErr(err));
                return;
            }

            let exe_path = std::env::current_exe().ok();
            let writable = exe_path.as_deref().is_some_and(can_self_replace);
            let staged_exe = if writable {
                extract_staged_binary(&dest_file, &staging, &asset.name)
            } else {
                None
            };

            let _ = tx.send(UpdateJobResult::DownloadOk {
                release,
                file_path: dest_file,
                staged_exe,
            });
        });
    }

    /// Polls any active background job without blocking the UI thread.
    ///
    /// Returns `true` when state changed so the caller can request a repaint.
    pub fn poll(&mut self) -> bool {
        let Some(rx) = self.rx.as_ref() else {
            return false;
        };
        let Ok(msg) = rx.try_recv() else {
            return false;
        };
        self.rx = None;
        match msg {
            UpdateJobResult::CheckOk {
                release,
                asset,
                newer,
                auto_triggered,
            } => {
                if newer {
                    let already_dismissed =
                        self.dismissed_tag.as_deref() == Some(release.tag_name.as_str());
                    self.status_line = format!("Update available: {}", release.tag_name);
                    self.state = UpdateState::Available { release, asset };
                    if !auto_triggered || !already_dismissed {
                        self.dialog_open = true;
                    }
                } else {
                    self.status_line = format!("You are up to date (v{APP_VERSION}).");
                    self.state = UpdateState::UpToDate;
                }
            }
            UpdateJobResult::CheckErr {
                message,
                auto_triggered,
            } => {
                self.status_line = message.clone();
                if auto_triggered {
                    self.state = UpdateState::Idle;
                } else {
                    self.state = UpdateState::Error(message);
                }
            }
            UpdateJobResult::DownloadOk {
                release,
                file_path,
                staged_exe,
            } => {
                if let Some(staged_exe) = staged_exe {
                    self.status_line = format!(
                        "Update {} downloaded. Ready to restart and apply.",
                        release.tag_name
                    );
                    self.state = UpdateState::ReadyToRestart {
                        release,
                        staged_exe,
                    };
                } else {
                    self.status_line = format!("Downloaded update to {}", file_path.display());
                    self.state = UpdateState::DownloadedManual { release, file_path };
                }
            }
            UpdateJobResult::DownloadErr(message) => {
                self.status_line = message.clone();
                self.state = UpdateState::Error(message);
            }
        }
        true
    }

    /// Closes the optional Update modal dialog and remembers the skipped tag.
    pub fn dismiss_dialog(&mut self) {
        if let Some(info) = self.release_info() {
            self.dismissed_tag = Some(info.tag_name.clone());
        }
        self.dialog_open = false;
    }

    /// Replaces the running binary with the staged update and relaunches the app.
    ///
    /// Returns `Ok(true)` if the current window should close so the new version runs.
    pub fn apply_and_restart(&mut self) -> Result<bool, String> {
        let staged = match &self.state {
            UpdateState::ReadyToRestart { staged_exe, .. } => staged_exe.clone(),
            _ => return Ok(false),
        };
        let current_exe =
            std::env::current_exe().map_err(|e| format!("Failed to locate current binary: {e}"))?;

        #[cfg(target_os = "windows")]
        {
            let pid = std::process::id();
            let ps_script = format!(
                "while (Get-Process -Id {pid} -ErrorAction SilentlyContinue) {{ Start-Sleep -Milliseconds 200 }}; \
                 Copy-Item -LiteralPath '{}' -Destination '{}' -Force; \
                 Start-Process -FilePath '{}'",
                staged.display().to_string().replace('\'', "''"),
                current_exe.display().to_string().replace('\'', "''"),
                current_exe.display().to_string().replace('\'', "''"),
            );
            Command::new("powershell")
                .args([
                    "-NoProfile",
                    "-WindowStyle",
                    "Hidden",
                    "-Command",
                    &ps_script,
                ])
                .spawn()
                .map_err(|e| format!("Failed to launch Windows updater script: {e}"))?;
            return Ok(true);
        }

        #[cfg(not(target_os = "windows"))]
        {
            mark_executable(&staged).map_err(|e| format!("chmod failed: {e}"))?;
            replace_binary_file(&staged, &current_exe)
                .map_err(|e| format!("Failed to replace binary: {e}"))?;
            let _ = Command::new(&current_exe).spawn();
            Ok(true)
        }
    }

    /// Returns the URL to open when manually visiting the release page.
    pub fn release_page_url(&self) -> &str {
        self.release_info()
            .map(|r| r.html_url.as_str())
            .unwrap_or(GITHUB_RELEASES_PAGE)
    }
}

fn fetch_url_text(url: &str) -> Result<String, String> {
    let curl = Command::new("curl")
        .args([
            "-fsSL",
            "--max-time",
            "15",
            "-H",
            "Accept: application/vnd.github+json",
            "-H",
            "User-Agent: mapveil-updater",
            url,
        ])
        .output();

    if let Ok(output) = curl {
        if output.status.success() {
            return String::from_utf8(output.stdout)
                .map_err(|e| format!("Invalid UTF-8 response: {e}"));
        }
        let stderr = String::from_utf8_lossy(&output.stderr);
        if stderr.contains("404") {
            return Err("No published releases found on GitHub yet.".to_string());
        }
        if !cfg!(target_os = "windows") {
            return Err(format!(
                "Update check failed: {}",
                stderr.trim().lines().next().unwrap_or("network error")
            ));
        }
    }

    #[cfg(target_os = "windows")]
    {
        let script = format!(
            "[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12; \
             (Invoke-WebRequest -UseBasicParsing -Headers @{{'User-Agent'='mapveil-updater';'Accept'='application/vnd.github+json'}} -Uri '{url}').Content"
        );
        let output = Command::new("powershell")
            .args(["-NoProfile", "-Command", &script])
            .output()
            .map_err(|e| format!("Failed to run updater HTTP client: {e}"))?;
        if output.status.success() {
            return String::from_utf8(output.stdout)
                .map_err(|e| format!("Invalid UTF-8 response: {e}"));
        }
        let stderr = String::from_utf8_lossy(&output.stderr);
        if stderr.contains("404") {
            return Err("No published releases found on GitHub yet.".to_string());
        }
        return Err(format!("Update check failed: {}", stderr.trim()));
    }

    #[cfg(not(target_os = "windows"))]
    Err("`curl` is not available to check for updates.".to_string())
}

fn download_url_to_file(url: &str, dest: &std::path::Path) -> Result<(), String> {
    let dest_str = dest.to_string_lossy().into_owned();
    let curl = Command::new("curl")
        .args([
            "-fsSL",
            "--max-time",
            "180",
            "-H",
            "User-Agent: mapveil-updater",
            "-o",
            &dest_str,
            url,
        ])
        .output();

    if let Ok(output) = curl {
        if output.status.success() {
            return Ok(());
        }
        let stderr = String::from_utf8_lossy(&output.stderr);
        if !cfg!(target_os = "windows") {
            return Err(format!(
                "Download failed: {}",
                stderr.trim().lines().next().unwrap_or("network error")
            ));
        }
    }

    #[cfg(target_os = "windows")]
    {
        let script = format!(
            "[Net.ServicePointManager]::SecurityProtocol = [Net.SecurityProtocolType]::Tls12; \
             Invoke-WebRequest -UseBasicParsing -Headers @{{'User-Agent'='mapveil-updater'}} -Uri '{}' -OutFile '{}'",
            url.replace('\'', "''"),
            dest_str.replace('\'', "''")
        );
        let output = Command::new("powershell")
            .args(["-NoProfile", "-Command", &script])
            .output()
            .map_err(|e| format!("Failed to download update: {e}"))?;
        if output.status.success() {
            return Ok(());
        }
        return Err(format!(
            "Download failed: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ));
    }

    #[cfg(not(target_os = "windows"))]
    Err("`curl` is not available to download updates.".to_string())
}

fn extract_staged_binary(
    archive: &std::path::Path,
    staging: &std::path::Path,
    asset_name: &str,
) -> Option<PathBuf> {
    let low = asset_name.to_ascii_lowercase();
    if low.ends_with(".appimage") {
        let _ = mark_executable(archive);
        return Some(archive.to_path_buf());
    }
    let extract_dir = staging.join("extracted");
    mv_io::ensure_dir(&extract_dir).ok()?;

    if low.ends_with(".tar.gz") {
        let status = Command::new("tar")
            .args(["-xzf"])
            .arg(archive)
            .arg("-C")
            .arg(&extract_dir)
            .status()
            .ok()?;
        if !status.success() {
            return None;
        }
        let bin = find_file_recursive(&extract_dir, "mapveil")?;
        let _ = mark_executable(&bin);
        return Some(bin);
    }

    if low.ends_with(".zip") {
        #[cfg(target_os = "windows")]
        {
            let script = format!(
                "Expand-Archive -LiteralPath '{}' -DestinationPath '{}' -Force",
                archive.display().to_string().replace('\'', "''"),
                extract_dir.display().to_string().replace('\'', "''"),
            );
            let status = Command::new("powershell")
                .args(["-NoProfile", "-Command", &script])
                .status()
                .ok()?;
            if !status.success() {
                return None;
            }
            return find_file_recursive(&extract_dir, "mapveil.exe");
        }
        #[cfg(not(target_os = "windows"))]
        {
            return None;
        }
    }

    None
}
