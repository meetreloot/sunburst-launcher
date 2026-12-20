//! Launcher self-update via GitHub Releases.
//! Downloads the setup installer, verifies its SHA-256 against SHA256SUMS.txt
//! from the same release, then runs it silently and exits the launcher.

use std::io::Read;

use serde_json::{json, Value};
use sha2::{Digest, Sha256};

const API_LATEST: &str =
    "https://api.github.com/repos/meetreloot/sunburst-launcher/releases/latest";
const DOWNLOAD_PREFIX: &str = "https://github.com/meetreloot/sunburst-launcher/releases/download/";
const USER_AGENT: &str = concat!("sunburst-launcher/", env!("CARGO_PKG_VERSION"));

fn http_get(url: &str) -> Result<ureq::Response, String> {
    ureq::get(url)
        .set("User-Agent", USER_AGENT)
        .set("Accept", "application/vnd.github+json")
        .call()
        .map_err(|e| format!("Request failed: {e}"))
}

fn latest_release() -> Result<Value, String> {
    http_get(API_LATEST)?
        .into_json()
        .map_err(|e| format!("Invalid release JSON: {e}"))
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

/// Returns { available, version, notes } for the newest GitHub release.
pub fn check() -> Result<Value, String> {
    let release = latest_release()?;
    let tag = release["tag_name"].as_str().unwrap_or_default();
    let version = tag.trim_start_matches(['v', 'V']);
    Ok(json!({
        "available": !version.is_empty() && version_gt(version, env!("CARGO_PKG_VERSION")),
        "version": version,
        "notes": release["body"].as_str().unwrap_or_default(),
    }))
}

fn download(url: &str) -> Result<Vec<u8>, String> {
    if !url.starts_with(DOWNLOAD_PREFIX) {
        return Err("Unexpected download URL".into());
    }
    let response = http_get(url)?;
    let mut bytes = Vec::new();
    response
        .into_reader()
        .take(200 * 1024 * 1024) // hard cap: 200 MB
        .read_to_end(&mut bytes)
        .map_err(|e| format!("Download failed: {e}"))?;
    Ok(bytes)
}

/// Download the setup for the latest release, verify SHA-256, run it silently.
/// The caller exits the launcher right after this succeeds; the installer
/// relaunches it via its postinstall [Run] entry.
pub fn install() -> Result<Value, String> {
    let release = latest_release()?;
    let assets = release["assets"]
        .as_array()
        .ok_or("Release has no assets")?;

    let asset_url = |name_pred: &dyn Fn(&str) -> bool| -> Result<String, String> {
        assets
            .iter()
            .filter_map(|a| a["name"].as_str().zip(a["browser_download_url"].as_str()))
            .find(|(name, _)| name_pred(name))
            .map(|(_, url)| url.to_string())
            .ok_or("Required asset missing from release".into())
    };

    let setup_url =
        asset_url(&|n| n.starts_with("SunburstLauncher-Setup-") && n.ends_with(".exe"))?;
    let sums_url = asset_url(&|n| n == "SHA256SUMS.txt")?;

    let sums = String::from_utf8(download(&sums_url)?).map_err(|_| "Invalid checksums file")?;
    let setup = download(&setup_url)?;

    let setup_name = setup_url.rsplit('/').next().unwrap_or("setup.exe");
    let expected = sums
        .lines()
        .filter_map(|line| line.split_once("  "))
        .find(|(_, name)| name.trim() == setup_name)
        .map(|(hash, _)| hash.trim().to_lowercase())
        .ok_or("Checksum for the setup not found")?;

    let actual = format!("{:x}", Sha256::digest(&setup));
    if actual != expected {
        return Err("SHA-256 mismatch — update aborted".into());
    }

    let path = std::env::temp_dir().join(setup_name);
    std::fs::write(&path, &setup).map_err(|e| format!("Failed to write update: {e}"))?;

    std::process::Command::new(&path)
        .args(["/SILENT", "/NORESTART", "/CLOSEAPPLICATIONS"])
        .spawn()
        .map_err(|e| format!("Failed to start the installer: {e}"))?;

    Ok(json!(true))
}
