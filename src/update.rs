//! Launcher self-update via GitHub Releases.
//!
//! The downloaded file is verified against SHA256SUMS.txt from the same release.
//! - Installed copy: runs the new setup silently, it restarts the launcher.
//! - Portable copy: replaces its own .exe and starts the new one.

use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::Arc;
use std::time::Duration;

use serde_json::{json, Value};
use sha2::{Digest, Sha256};

use crate::error::{AppError, Result};
use crate::settings;

const API_LATEST: &str =
    "https://api.github.com/repos/meetreloot/sunburst-launcher/releases/latest";
const DOWNLOAD_PREFIX: &str = "https://github.com/meetreloot/sunburst-launcher/releases/download/";
const USER_AGENT: &str = concat!("sunburst-launcher/", env!("CARGO_PKG_VERSION"));
const PORTABLE_ASSET: &str = "sunburst-launcher.exe";
const CHECKSUMS_ASSET: &str = "SHA256SUMS.txt";
const MAX_DOWNLOAD: u64 = 200 * 1024 * 1024;

/// Give up when the server sends nothing for this long.
const READ_TIMEOUT: Duration = Duration::from_secs(30);

/// Passed to the new portable .exe so it waits for the old process to exit.
pub const AFTER_UPDATE_ARG: &str = "--after-update";

fn agent(read_timeout: Duration) -> Result<ureq::Agent> {
    // ureq never picks native-tls on its own: without an explicit connector
    // every HTTPS request fails with "no TLS backend is configured".
    let tls = ureq::native_tls::TlsConnector::new().map_err(|e| AppError::new("network", e))?;
    Ok(ureq::AgentBuilder::new()
        .tls_connector(Arc::new(tls))
        .timeout_connect(Duration::from_secs(15))
        .timeout_read(read_timeout)
        .timeout_write(read_timeout)
        .user_agent(USER_AGENT)
        .build())
}

fn latest_release(agent: &ureq::Agent) -> Result<Value> {
    agent
        .get(API_LATEST)
        .set("Accept", "application/vnd.github+json")
        .call()
        .map_err(|e| match e {
            ureq::Error::Status(404, _) => AppError::code("no_release"),
            e => AppError::new("network", e),
        })?
        .into_json()
        .map_err(|e| AppError::new("network", e))
}

/// Compare dotted versions numerically ("0.10.0" > "0.9.9").
fn version_gt(a: &str, b: &str) -> bool {
    let parse = |v: &str| -> Vec<u64> {
        v.trim()
            .trim_start_matches(['v', 'V'])
            .split('.')
            .map(|p| p.parse().unwrap_or(0))
            .collect()
    };
    let (a, b) = (parse(a), parse(b));
    for i in 0..a.len().max(b.len()) {
        let (x, y) = (
            a.get(i).copied().unwrap_or(0),
            b.get(i).copied().unwrap_or(0),
        );
        if x != y {
            return x > y;
        }
    }
    false
}

fn release_version(release: &Value) -> &str {
    release["tag_name"]
        .as_str()
        .unwrap_or_default()
        .trim_start_matches(['v', 'V'])
}

fn is_newer(release: &Value) -> bool {
    version_gt(release_version(release), env!("CARGO_PKG_VERSION"))
}

/// Returns { available, version, notes } for the newest GitHub release.
pub fn check() -> Result<Value> {
    let release = latest_release(&agent(READ_TIMEOUT)?)?;
    Ok(json!({
        "available": is_newer(&release),
        "version": release_version(&release),
        "notes": release["body"].as_str().unwrap_or_default(),
    }))
}

fn download(agent: &ureq::Agent, url: &str) -> Result<Vec<u8>> {
    if !url.starts_with(DOWNLOAD_PREFIX) {
        return Err(AppError::new("update_data", url));
    }
    let response = agent
        .get(url)
        .call()
        .map_err(|e| AppError::new("network", e))?;
    let mut bytes = Vec::new();
    response
        .into_reader()
        .take(MAX_DOWNLOAD)
        .read_to_end(&mut bytes)
        .map_err(|e| AppError::new("network", e))?;
    Ok(bytes)
}

/// Download URL of a release asset.
fn asset_url<'a>(release: &'a Value, name: &str) -> Result<&'a str> {
    release["assets"]
        .as_array()
        .into_iter()
        .flatten()
        .find(|asset| asset["name"] == name)
        .and_then(|asset| asset["browser_download_url"].as_str())
        .ok_or_else(|| AppError::new("update_data", name))
}

/// SHA-256 of `name` from a `sha256sum`-style list ("<hash>  <file>").
fn checksum_for(sums: &str, name: &str) -> Option<String> {
    sums.lines()
        .filter_map(|line| line.split_once("  "))
        .find(|(_, file)| file.trim() == name)
        .map(|(hash, _)| hash.trim().to_lowercase())
}

fn with_suffix(path: &Path, suffix: &str) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(suffix);
    name.into()
}

/// Swap a running .exe: Windows allows renaming it, but not overwriting it.
/// The old file is deleted on the next start by `remove_old_exe`.
fn replace_exe(exe: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let (new, old) = (with_suffix(exe, ".new"), with_suffix(exe, ".old"));
    let swap = || {
        std::fs::write(&new, bytes)?;
        let _ = std::fs::remove_file(&old);
        std::fs::rename(exe, &old)?;
        std::fs::rename(&new, exe).inspect_err(|_| {
            let _ = std::fs::rename(&old, exe); // roll back
        })
    };
    swap().inspect_err(|_| {
        let _ = std::fs::remove_file(&new);
    })
}

/// Delete the previous .exe left by a portable update.
pub fn remove_old_exe() {
    let Ok(exe) = std::env::current_exe() else {
        return;
    };
    let old = with_suffix(&exe, ".old");
    if !old.exists() {
        return;
    }
    std::thread::spawn(move || {
        // The old process may still be shutting down.
        for _ in 0..20 {
            if std::fs::remove_file(&old).is_ok() {
                break;
            }
            std::thread::sleep(Duration::from_millis(250));
        }
    });
}

/// Download the latest release, verify it and start the new version.
/// The UI closes the launcher right after this succeeds.
pub fn install() -> Result<Value> {
    let agent = agent(READ_TIMEOUT)?;
    let release = latest_release(&agent)?;
    if !is_newer(&release) {
        return Err(AppError::code("up_to_date"));
    }

    let exe = std::env::current_exe().map_err(|e| AppError::new("update_write", e))?;
    // The uninstaller next to the .exe tells an installed copy from a portable one.
    let installed = exe.with_file_name("unins000.exe").is_file();
    let asset = if installed {
        format!("SunburstLauncher-Setup-{}.exe", release_version(&release))
    } else {
        PORTABLE_ASSET.to_string()
    };

    let sums = download(&agent, asset_url(&release, CHECKSUMS_ASSET)?)?;
    let expected = checksum_for(&String::from_utf8_lossy(&sums), &asset)
        .ok_or_else(|| AppError::new("update_data", CHECKSUMS_ASSET))?;
    let bytes = download(&agent, asset_url(&release, &asset)?)?;
    if format!("{:x}", Sha256::digest(&bytes)) != expected {
        return Err(AppError::code("update_checksum"));
    }

    let mut command = if installed {
        let setup = std::env::temp_dir().join(&asset);
        std::fs::write(&setup, &bytes).map_err(|e| AppError::new("update_write", e))?;
        let mut command = Command::new(setup);
        command.args(["/SILENT", "/NORESTART", "/CLOSEAPPLICATIONS"]);
        command.arg(settings::tr("/LANG=english", "/LANG=russian"));
        command
    } else {
        replace_exe(&exe, &bytes).map_err(|e| AppError::new("update_write", e))?;
        let mut command = Command::new(&exe);
        command.arg(AFTER_UPDATE_ARG);
        command
    };
    command
        .spawn()
        .map_err(|e| AppError::new("update_start", e))?;
    Ok(json!(true))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_are_compared_numerically() {
        assert!(version_gt("0.10.0", "0.9.9"));
        assert!(version_gt("v0.0.5", "0.0.4"));
        assert!(version_gt("0.0.4", "0.0.3"));
        assert!(!version_gt("0.0.4", "0.0.4"));
        assert!(!version_gt("0.0.4", "0.1.0"));
        assert!(!version_gt("", "0.0.4"));
    }

    #[test]
    fn checksum_is_found_by_exact_file_name() {
        let sums = "AA11  sunburst-launcher.exe\r\nbb22  SunburstLauncher-Setup-0.0.4.exe\r\n";
        assert_eq!(checksum_for(sums, PORTABLE_ASSET), Some("aa11".into()));
        assert_eq!(checksum_for(sums, "launcher.exe"), None);
    }

    #[test]
    fn asset_url_reports_missing_file() {
        let release = json!({ "assets": [{ "name": "a.exe", "browser_download_url": "url" }] });
        assert_eq!(asset_url(&release, "a.exe").unwrap(), "url");
        assert_eq!(
            asset_url(&release, "b.exe").unwrap_err().code,
            "update_data"
        );
        assert!(asset_url(&json!({}), "a.exe").is_err());
    }

    #[test]
    fn portable_exe_is_replaced() {
        let dir = std::env::temp_dir().join(format!("sunburst-replace-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let exe = dir.join("launcher.exe");
        std::fs::write(&exe, b"v1").unwrap();
        replace_exe(&exe, b"v2").unwrap();
        replace_exe(&exe, b"v3").unwrap(); // a stale .old file must not break it
        assert_eq!(std::fs::read(&exe).unwrap(), b"v3");
        assert_eq!(std::fs::read(with_suffix(&exe, ".old")).unwrap(), b"v2");
        assert!(!with_suffix(&exe, ".new").exists());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn stalled_server_times_out() {
        // Accepts connections, but never answers.
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let url = format!("http://{}/", listener.local_addr().unwrap());
        let started = std::time::Instant::now();
        let result = agent(Duration::from_millis(300)).unwrap().get(&url).call();
        assert!(result.is_err());
        assert!(started.elapsed() < Duration::from_secs(10));
    }

    /// Needs internet: `cargo test -- --ignored`.
    #[test]
    #[ignore = "requires network access"]
    fn https_requests_work() {
        let response = agent(READ_TIMEOUT)
            .unwrap()
            .get("https://github.com/")
            .call();
        if let Err(e @ ureq::Error::Transport(_)) = response {
            panic!("HTTPS request failed: {e}");
        }
    }
}
