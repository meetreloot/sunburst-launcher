//! Auto-detection of BS Sunburst.exe in the folders where players usually keep it.

use std::path::{Path, PathBuf};

const GAME_EXE: &str = "BS Sunburst.exe";

/// Folders to scan and how many levels of subfolders to look into.
fn search_roots(own_exe: Option<&Path>) -> Vec<(PathBuf, u32)> {
    let mut roots = Vec::new();

    // Next to the launcher, then one folder up.
    if let Some(dir) = own_exe.and_then(Path::parent) {
        roots.push((dir.to_path_buf(), 2));
        if let Some(parent) = dir.parent() {
            roots.push((parent.to_path_buf(), 1));
        }
    }

    if let Some(home) = std::env::var_os("USERPROFILE").map(PathBuf::from) {
        for name in ["Desktop", "Downloads", "Documents", "Games"] {
            roots.push((home.join(name), 2));
        }
        roots.push((home.join("OneDrive").join("Desktop"), 2));
    }
    if let Some(local) = std::env::var_os("LOCALAPPDATA").map(PathBuf::from) {
        roots.push((local.join("Programs"), 2));
    }
    for var in ["ProgramFiles", "ProgramFiles(x86)"] {
        if let Some(dir) = std::env::var_os(var) {
            roots.push((PathBuf::from(dir), 2));
        }
    }
    for drive in fixed_drives() {
        roots.push((drive.join("Games"), 2));
        roots.push((drive.join("Игры"), 2));
        roots.push((drive, 1));
    }
    roots
}

/// Roots of local disks (no network, optical or removable drives).
#[cfg(windows)]
fn fixed_drives() -> Vec<PathBuf> {
    use windows_sys::Win32::Storage::FileSystem::GetDriveTypeW;
    const DRIVE_FIXED: u32 = 3;

    ('A'..='Z')
        .map(|letter| format!("{letter}:\\"))
        .filter(|root| unsafe { GetDriveTypeW(crate::win::wide(root).as_ptr()) } == DRIVE_FIXED)
        .map(PathBuf::from)
        .collect()
}

#[cfg(not(windows))]
fn fixed_drives() -> Vec<PathBuf> {
    Vec::new()
}

/// An .exe that looks like the game, but is not the launcher or an (un)installer.
fn looks_like_game(name: &str) -> bool {
    let name = name.to_lowercase();
    name.ends_with(".exe")
        && name.contains("sunburst")
        && !["launcher", "setup", "install", "unins"]
            .iter()
            .any(|word| name.contains(word))
}

/// Breadth-first search. Returns an exact name match; the first file with a
/// similar name is remembered in `fallback`.
fn search(
    root: &Path,
    depth: u32,
    own_exe: Option<&Path>,
    fallback: &mut Option<PathBuf>,
) -> Option<PathBuf> {
    let mut level = vec![root.to_path_buf()];
    for _ in 0..=depth {
        let mut next = Vec::new();
        for dir in level {
            let Ok(entries) = std::fs::read_dir(dir) else {
                continue; // missing folder or no access
            };
            for entry in entries.flatten() {
                let Ok(kind) = entry.file_type() else {
                    continue;
                };
                let path = entry.path();
                if kind.is_dir() {
                    next.push(path);
                } else if kind.is_file() && own_exe != Some(path.as_path()) {
                    let name = entry.file_name();
                    let name = name.to_string_lossy();
                    if name.eq_ignore_ascii_case(GAME_EXE) {
                        return Some(path);
                    }
                    if fallback.is_none() && looks_like_game(&name) {
                        *fallback = Some(path);
                    }
                }
            }
        }
        level = next;
    }
    None
}

/// Look for the game in the usual folders (prefers the exact file name).
pub fn find_game() -> Option<PathBuf> {
    let own_exe = std::env::current_exe().ok();
    let own_exe = own_exe.as_deref();
    let mut fallback = None;
    search_roots(own_exe)
        .into_iter()
        .find_map(|(root, depth)| search(&root, depth, own_exe, &mut fallback))
        .or(fallback)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_tree(name: &str, files: &[&str]) -> PathBuf {
        let root = std::env::temp_dir().join(format!("sunburst-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        for file in files {
            let path = root.join(file);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, b"").unwrap();
        }
        root
    }

    #[test]
    fn launcher_and_installers_are_not_the_game() {
        assert!(looks_like_game("Sunburst.exe"));
        assert!(looks_like_game("BS-Sunburst-win64.EXE"));
        assert!(!looks_like_game("sunburst-launcher.exe"));
        assert!(!looks_like_game("SunburstLauncher-Setup-0.0.4.exe"));
        assert!(!looks_like_game("BS Sunburst Setup.exe"));
        assert!(!looks_like_game("Sunburst.txt"));
        assert!(!looks_like_game("other.exe"));
    }

    #[test]
    fn exact_name_wins_over_similar_one() {
        let root = temp_tree("exact", &["Sunburst.exe", "Game/bin/BS Sunburst.exe"]);
        let mut fallback = None;
        let found = search(&root, 2, None, &mut fallback);
        assert_eq!(found, Some(root.join("Game/bin/BS Sunburst.exe")));
        assert_eq!(fallback, Some(root.join("Sunburst.exe")));
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn search_respects_depth_and_skips_own_exe() {
        let root = temp_tree("depth", &["BS Sunburst.exe", "a/b/BS Sunburst.exe"]);
        let own = root.join("BS Sunburst.exe");
        let mut fallback = None;
        assert_eq!(search(&root, 1, Some(&own), &mut fallback), None);
        assert!(search(&root, 2, Some(&own), &mut fallback).is_some());
        assert_eq!(fallback, None);
        std::fs::remove_dir_all(root).unwrap();
    }
}
