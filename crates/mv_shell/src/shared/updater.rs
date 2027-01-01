//! Non-blocking GitHub Releases auto-updater service.
//!
//! Uses OS-native HTTP tools (`curl`, with PowerShell fallback on Windows) on a
//! background thread so the editor requires zero extra Cargo dependencies and
//! never blocks the UI thread.

use std::path::PathBuf;
use std::process::Command;
use std::sync::mpsc::{self, Receiver};

use mv_io::updater::{
    can_self_replace, detect_install_format_from_paths, find_file_recursive, has_inno_uninstaller,
    is_newer_version, is_system_install_path, mark_executable, parse_latest_release_json,
    select_platform_asset_for_format, update_staging_dir, InstallFormat, ReleaseAsset, ReleaseInfo,
    GITHUB_LATEST_RELEASE_API, GITHUB_RELEASES_PAGE,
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
        format: InstallFormat,
    },
    Downloading {
        release: ReleaseInfo,
        asset: ReleaseAsset,
        format: InstallFormat,
    },
    ReadyToInstall {
        release: ReleaseInfo,
        file_path: PathBuf,
        format: InstallFormat,
    },
    Installing {
        release: ReleaseInfo,
        file_path: PathBuf,
        format: InstallFormat,
    },
    ReadyToRestart {
        release: ReleaseInfo,
        staged_exe: PathBuf,
    },
    DownloadedManual {
        release: ReleaseInfo,
        file_path: PathBuf,
        format: InstallFormat,
    },
    Error(String),
}

enum UpdateJobResult {
    CheckOk {
        release: ReleaseInfo,
        asset: Option<ReleaseAsset>,
        format: InstallFormat,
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
        format: InstallFormat,
        staged_exe: Option<PathBuf>,
    },
    DownloadErr(String),
    InstallOk {
        release: ReleaseInfo,
        format: InstallFormat,
    },
    InstallErr(String),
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
    /// Detected installation format of the running build (e.g. `.deb`, `.AppImage`, `.exe`).
    pub install_format: InstallFormat,
    /// Set when an auto-started installer/relaunch requires closing the current window.
    pending_close: bool,
    rx: Option<Receiver<UpdateJobResult>>,
}

impl UpdateService {
    /// Returns `true` once if the updater needs the host window to close so an installer
    /// or replacement binary can take over.
    pub fn take_pending_close(&mut self) -> bool {
        std::mem::take(&mut self.pending_close)
    }

    /// Returns `true` when a background check, download, or installer is currently running.
    pub fn is_busy(&self) -> bool {
        matches!(
            self.state,
            UpdateState::Checking
                | UpdateState::Downloading { .. }
                | UpdateState::Installing { .. }
        )
    }

    /// Returns the currently known release info (if an update check found one).
    pub fn release_info(&self) -> Option<&ReleaseInfo> {
        match &self.state {
            UpdateState::Available { release, .. }
            | UpdateState::Downloading { release, .. }
            | UpdateState::ReadyToInstall { release, .. }
            | UpdateState::Installing { release, .. }
            | UpdateState::ReadyToRestart { release, .. }
            | UpdateState::DownloadedManual { release, .. } => Some(release),
            _ => None,
        }
    }

    /// Returns the detected install format for the current state (or service default).
    pub fn current_format(&self) -> InstallFormat {
        match &self.state {
            UpdateState::Available { format, .. }
            | UpdateState::Downloading { format, .. }
            | UpdateState::ReadyToInstall { format, .. }
            | UpdateState::Installing { format, .. }
            | UpdateState::DownloadedManual { format, .. } => *format,
            _ => self.install_format,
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
                        let format = detect_system_install_format();
                        let asset = select_platform_asset_for_format(
                            &release.assets,
                            std::env::consts::OS,
                            std::env::consts::ARCH,
                            format,
                        )
                        .cloned();
                        UpdateJobResult::CheckOk {
                            release,
                            asset,
                            format,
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
        let (release, asset, format) = match &self.state {
            UpdateState::Available {
                release,
                asset: Some(asset),
                format,
            } => (release.clone(), asset.clone(), *format),
            _ => return,
        };
        self.state = UpdateState::Downloading {
            release: release.clone(),
            asset: asset.clone(),
            format,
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

            let staged_exe = if format.is_installer_package() {
                None
            } else {
                let exe_path = std::env::current_exe().ok();
                let writable = exe_path.as_deref().is_some_and(can_self_replace);
                if writable {
                    extract_staged_binary(&dest_file, &staging, &asset.name)
                } else {
                    None
                }
            };

            let _ = tx.send(UpdateJobResult::DownloadOk {
                release,
                file_path: dest_file,
                format,
                staged_exe,
            });
        });
    }

    /// Launches the downloaded system package/setup installer (`.deb`, `.rpm`,
    /// `.pkg.tar.zst`, or Windows `.exe`).
    ///
    /// Returns `Ok(true)` when the app should close immediately (Windows Inno Setup),
    /// or `Ok(false)` when a background polkit installer thread was spawned.
    pub fn start_package_install(&mut self) -> Result<bool, String> {
        let (release, file_path, format) = match &self.state {
            UpdateState::ReadyToInstall {
                release,
                file_path,
                format,
            } => (release.clone(), file_path.clone(), *format),
            _ => return Ok(false),
        };

        if format == InstallFormat::WindowsInstaller {
            Command::new(&file_path)
                .spawn()
                .map_err(|e| format!("Failed to launch installer: {e}"))?;
            return Ok(true);
        }

        self.state = UpdateState::Installing {
            release: release.clone(),
            file_path: file_path.clone(),
            format,
        };
        self.status_line = format!(
            "Installing {} ({})… Approve the password prompt if asked.",
            release.tag_name,
            format.short_ext()
        );
        let (tx, rx) = mpsc::channel();
        self.rx = Some(rx);

        std::thread::spawn(move || {
            let res = run_linux_package_installer(&file_path, format);
            let msg = match res {
                Ok(()) => UpdateJobResult::InstallOk { release, format },
                Err(err) => UpdateJobResult::InstallErr(err),
            };
            let _ = tx.send(msg);
        });
        Ok(false)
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
                format,
                newer,
                auto_triggered,
            } => {
                self.install_format = format;
                if newer {
                    let already_dismissed =
                        self.dismissed_tag.as_deref() == Some(release.tag_name.as_str());
                    self.status_line = format!("Update available: {}", release.tag_name);
                    self.state = UpdateState::Available {
                        release,
                        asset,
                        format,
                    };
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
                format,
                staged_exe,
            } => {
                if format.is_installer_package() {
                    self.status_line = format!(
                        "Downloaded {} ({}). Starting installer…",
                        release.tag_name,
                        format.short_ext()
                    );
                    self.state = UpdateState::ReadyToInstall {
                        release,
                        file_path,
                        format,
                    };
                    match self.start_package_install() {
                        Ok(true) => {
                            self.pending_close = true;
                            self.status_line =
                                "Launching installer… Mapveil will close now.".to_string();
                        }
                        Ok(false) => {}
                        Err(err) => {
                            // Keep ReadyToInstall so the user can retry manually.
                            self.status_line = format!("Auto-install failed: {err}");
                        }
                    }
                } else if let Some(staged_exe) = staged_exe {
                    self.status_line = format!(
                        "Update {} downloaded. Installing and restarting…",
                        release.tag_name
                    );
                    self.state = UpdateState::ReadyToRestart {
                        release,
                        staged_exe,
                    };
                    match self.apply_and_restart() {
                        Ok(true) => {
                            self.pending_close = true;
                            self.status_line =
                                "Installing update and restarting Mapveil…".to_string();
                        }
                        Ok(false) => {}
                        Err(err) => {
                            // Keep ReadyToRestart so the user can retry manually.
                            self.status_line = format!("Auto-install failed: {err}");
                        }
                    }
                } else {
                    self.status_line = format!("Downloaded update to {}", file_path.display());
                    self.state = UpdateState::DownloadedManual {
                        release,
                        file_path,
                        format,
                    };
                }
            }
            UpdateJobResult::DownloadErr(message) => {
                self.status_line = message.clone();
                self.state = UpdateState::Error(message);
            }
            UpdateJobResult::InstallOk { release, format } => {
                self.status_line = format!(
                    "Installed {} ({}). Restart Mapveil to use the new version.",
                    release.tag_name,
                    format.short_ext()
                );
                self.state = UpdateState::UpToDate;
            }
            UpdateJobResult::InstallErr(message) => {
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
            hidden_command("powershell")
                .args([
                    "-NoProfile",
                    "-WindowStyle",
                    "Hidden",
                    "-Command",
                    &ps_script,
                ])
                .spawn()
                .map_err(|e| format!("Failed to launch Windows updater script: {e}"))?;
            Ok(true)
        }

        #[cfg(not(target_os = "windows"))]
        {
            mark_executable(&staged).map_err(|e| format!("chmod failed: {e}"))?;
            mv_io::updater::replace_binary_file(&staged, &current_exe)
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

/// Detects the system install format of the running binary.
///
/// On Linux, queries `dpkg`/`rpm`/`pacman` ownership of the executable so a
/// `.deb` install selects `.deb`, an `.rpm` install selects `.rpm`, etc.
pub fn detect_system_install_format() -> InstallFormat {
    let exe_path = std::env::current_exe().ok();
    let has_appimage_env = std::env::var_os("APPIMAGE").is_some();
    let inno = exe_path.as_deref().is_some_and(has_inno_uninstaller);

    #[cfg(target_os = "linux")]
    {
        if !has_appimage_env {
            if let Some(ref exe) = exe_path {
                if is_system_install_path(exe) {
                    if let Some(fmt) = probe_linux_package_owner(exe) {
                        return fmt;
                    }
                }
            }
        }
    }

    let _ = is_system_install_path;
    detect_install_format_from_paths(
        std::env::consts::OS,
        std::env::consts::ARCH,
        exe_path.as_deref(),
        has_appimage_env,
        inno,
    )
}

#[cfg(target_os = "linux")]
fn probe_linux_package_owner(exe: &std::path::Path) -> Option<InstallFormat> {
    let path_str = exe.to_string_lossy();
    let dpkg_ok = Command::new("dpkg")
        .args(["-S", &path_str])
        .output()
        .is_ok_and(|o| o.status.success());
    if dpkg_ok {
        return Some(InstallFormat::Deb);
    }
    let rpm_ok = Command::new("rpm")
        .args(["-qf", &path_str])
        .output()
        .is_ok_and(|o| o.status.success());
    if rpm_ok {
        return Some(InstallFormat::Rpm);
    }
    let pacman_ok = Command::new("pacman")
        .args(["-Qo", &path_str])
        .output()
        .is_ok_and(|o| o.status.success());
    if pacman_ok {
        return Some(InstallFormat::ArchPkg);
    }
    None
}

fn run_linux_package_installer(
    file_path: &std::path::Path,
    format: InstallFormat,
) -> Result<(), String> {
    let args: &[&str] = match format {
        InstallFormat::Deb => &["apt", "install", "-y"],
        InstallFormat::Rpm => &["dnf", "install", "-y"],
        InstallFormat::ArchPkg => &["pacman", "-U", "--noconfirm"],
        _ => {
            return Err(format!(
                "Unsupported system package format: {}",
                format.label()
            ))
        }
    };
    let output = Command::new("pkexec")
        .args(args)
        .arg(file_path)
        .output()
        .map_err(|e| format!("Failed to launch pkexec installer: {e}"))?;
    if output.status.success() {
        Ok(())
    } else {
        let stderr = String::from_utf8_lossy(&output.stderr);
        let detail = stderr
            .trim()
            .lines()
            .last()
            .unwrap_or("installer cancelled or failed");
        Err(format!("Package installation failed: {detail}"))
    }
}

/// Builds a subprocess [`Command`] that suppresses flashing console windows on Windows.
fn hidden_command(program: &str) -> Command {
    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        // Win32 CREATE_NO_WINDOW prevents spawning a conhost window for background CLI tools.
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let mut cmd = Command::new(program);
        cmd.creation_flags(CREATE_NO_WINDOW);
        cmd
    }
    #[cfg(not(target_os = "windows"))]
    {
        Command::new(program)
    }
}

fn fetch_url_text(url: &str) -> Result<String, String> {
    let curl = hidden_command("curl")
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
        let output = hidden_command("powershell")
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
        Err(format!("Update check failed: {}", stderr.trim()))
    }

    #[cfg(not(target_os = "windows"))]
    Err("`curl` is not available to check for updates.".to_string())
}

fn download_url_to_file(url: &str, dest: &std::path::Path) -> Result<(), String> {
    let dest_str = dest.to_string_lossy().into_owned();
    let curl = hidden_command("curl")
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
        let output = hidden_command("powershell")
            .args(["-NoProfile", "-Command", &script])
            .output()
            .map_err(|e| format!("Failed to download update: {e}"))?;
        if output.status.success() {
            return Ok(());
        }
        Err(format!(
            "Download failed: {}",
            String::from_utf8_lossy(&output.stderr).trim()
        ))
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
            let status = hidden_command("powershell")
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn take_pending_close_resets_flag_after_read() {
        let mut svc = UpdateService::default();
        assert!(!svc.take_pending_close());
        svc.pending_close = true;
        assert!(svc.take_pending_close());
        assert!(!svc.take_pending_close());
    }
}
