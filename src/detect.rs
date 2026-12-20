//! Auto-detection of BS Sunburst.exe in Steam libraries.

use std::path::{Path, PathBuf};

/// Steam install path from the registry, plus common defaults.
fn steam_roots() -> Vec<PathBuf> {
    let mut roots = Vec::new();
    #[cfg(windows)]
    if let Some(p) = steam_path_from_registry() {
        roots.push(p);
    }
    for default in [r"C:\Program Files (x86)\Steam", r"C:\Program Files\Steam"] {
        let p = PathBuf::from(default);
        if !roots.contains(&p) {
            roots.push(p);
        }
    }
    roots
}

#[cfg(windows)]
fn steam_path_from_registry() -> Option<PathBuf> {
    use windows_sys::Win32::System::Registry::{RegGetValueW, HKEY_CURRENT_USER, RRF_RT_REG_SZ};

    let subkey: Vec<u16> = "Software\\Valve\\Steam\0".encode_utf16().collect();
    let value: Vec<u16> = "SteamPath\0".encode_utf16().collect();
    let mut buf = [0u16; 1024];
    let mut len = (buf.len() * 2) as u32;
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            subkey.as_ptr(),
            value.as_ptr(),
            RRF_RT_REG_SZ,
            std::ptr::null_mut(),
            buf.as_mut_ptr().cast(),
            &mut len,
        )
    };
    if status != 0 {
        return None;
    }
    let chars = (len as usize / 2).saturating_sub(1); // exclude NUL
    let path = String::from_utf16_lossy(&buf[..chars]);
    (!path.is_empty()).then(|| PathBuf::from(path.replace('/', "\\")))
}

/// All Steam library folders (main install + libraryfolders.vdf entries).
fn steam_libraries() -> Vec<PathBuf> {
    let mut libs = Vec::new();
    for root in steam_roots() {
        if !root.is_dir() {
            continue;
        }
        libs.push(root.clone());
        let vdf = root.join("steamapps").join("libraryfolders.vdf");
        if let Ok(text) = std::fs::read_to_string(&vdf) {
            // Valve VDF: lines like  "path"  "D:\\SteamLibrary"
            for line in text.lines() {
                let mut parts = line.split('"').filter(|s| !s.trim().is_empty());
                if let (Some(key), Some(value)) = (parts.next(), parts.next()) {
                    if key.eq_ignore_ascii_case("path") {
                        let p = PathBuf::from(value.replace("\\\\", "\\"));
                        if p.is_dir() && !libs.contains(&p) {
                            libs.push(p);
                        }
                    }
                }
            }
        }
    }
    libs
}

fn is_game_exe(path: &Path) -> bool {
    let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
        return false;
    };
    let lower = name.to_lowercase();
    lower.ends_with(".exe") && lower.contains("sunburst") && !lower.contains("unins")
}

/// Look for the game exe in steamapps/common of every library.
/// Returns the first match (prefers an exact "BS Sunburst.exe" name).
pub fn find_game() -> Option<PathBuf> {
    let mut fallback = None;
    for lib in steam_libraries() {
        let common = lib.join("steamapps").join("common");
        let Ok(entries) = std::fs::read_dir(&common) else {
            continue;
        };
        for entry in entries.flatten() {
            let dir = entry.path();
            if !dir.is_dir() {
                continue;
            }
            let exact = dir.join("BS Sunburst.exe");
            if exact.is_file() {
                return Some(exact);
            }
            if fallback.is_none() {
                if let Ok(files) = std::fs::read_dir(&dir) {
                    for file in files.flatten() {
                        if is_game_exe(&file.path()) {
                            fallback = Some(file.path());
                            break;
                        }
                    }
                }
            }
        }
    }
    fallback
}
