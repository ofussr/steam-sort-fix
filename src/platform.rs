use anyhow::{Context, Result, ensure};
#[cfg(unix)]
use std::path::PathBuf;
use std::{fs, path::Path};

#[cfg(windows)]
mod windows;
#[cfg(windows)]
pub use windows::detect;
#[cfg(windows)]
pub(crate) use windows::{closed, writer_guard};

#[cfg(unix)]
pub(crate) fn writer_guard(root: &Path) -> Result<fs::File> {
    let guard = fs::File::open(root)?;
    guard.try_lock().context("Another writer is active")?;
    Ok(guard)
}

#[cfg(target_os = "macos")]
pub fn detect() -> Option<PathBuf> {
    let root = PathBuf::from(std::env::var_os("HOME")?).join("Library/Application Support/Steam");
    root.join("userdata").is_dir().then_some(root)
}

#[cfg(all(unix, not(target_os = "macos")))]
pub fn detect() -> Option<PathBuf> {
    let home = PathBuf::from(std::env::var_os("HOME")?);
    [
        ".local/share/Steam",
        ".steam/steam",
        ".steam/debian-installation",
        ".var/app/com.valvesoftware.Steam/data/Steam",
        ".var/app/com.valvesoftware.Steam/.local/share/Steam",
    ]
    .into_iter()
    .map(|s| home.join(s))
    .find(|p| p.join("userdata").is_dir())
}
pub fn accounts(path: &Path) -> Result<Vec<String>> {
    let mut ids = vec![];
    for entry in fs::read_dir(path.join("userdata")).context("userdata")? {
        let e = entry?;
        let id = e.file_name().to_string_lossy().into_owned();
        if e.file_type()?.is_dir()
            && id.bytes().all(|b| b.is_ascii_digit())
            && id.parse::<u32>().is_ok_and(|n| n > 0)
        {
            ids.push(id)
        }
    }
    ids.sort();
    ensure!(!ids.is_empty(), "No Steam accounts in userdata");
    Ok(ids)
}
#[cfg(all(unix, not(target_os = "macos")))]
pub(crate) fn closed() -> Result<()> {
    for e in fs::read_dir("/proc")? {
        let e = e?;
        if e.file_name().to_string_lossy().parse::<u32>().is_err() {
            continue;
        }
        let raw = match fs::read(e.path().join("comm")) {
            Ok(v) => v,
            Err(err) if err.kind() == std::io::ErrorKind::NotFound => continue,
            Err(err) => return Err(err.into()),
        };
        let name = String::from_utf8_lossy(&raw).trim().to_ascii_lowercase();
        ensure!(
            !matches!(
                name.as_str(),
                "steam" | "steam.exe" | "steamwebhelper" | "steamwebhelper."
            ),
            "Close Steam and Steam WebHelper first"
        );
    }
    Ok(())
}

#[cfg(any(target_os = "macos", test))]
fn check_macos_processes(list: &[u8]) -> Result<()> {
    let text = String::from_utf8_lossy(list);
    ensure!(!text.trim().is_empty(), "Empty process list");
    for line in text.lines() {
        let name = line
            .trim()
            .rsplit('/')
            .next()
            .unwrap_or_default()
            .to_ascii_lowercase();
        ensure!(
            !matches!(
                name.as_str(),
                "steam" | "steam_osx" | "steamwebhelper" | "steam helper"
            ) && !name.starts_with("steam helper ("),
            "Close Steam and Steam WebHelper first"
        );
    }
    Ok(())
}

#[cfg(target_os = "macos")]
pub(crate) fn closed() -> Result<()> {
    let output = std::process::Command::new("/bin/ps")
        .args(["-axww", "-o", "comm="])
        .output()
        .context("Cannot list processes")?;
    ensure!(
        output.status.success(),
        "Cannot verify whether Steam is closed"
    );
    check_macos_processes(&output.stdout)
}

#[cfg(test)]
mod tests {
    #[test]
    fn writer_guard_is_scoped_to_one_directory() {
        let a = tempfile::tempdir().unwrap();
        let b = tempfile::tempdir().unwrap();
        let first = super::writer_guard(a.path()).unwrap();
        let _other = super::writer_guard(b.path()).unwrap();
        let alias = a.path().canonicalize().unwrap();
        let error = super::writer_guard(&alias).unwrap_err();
        assert!(error.to_string().contains("Another writer is active"));
        drop(first);
        let _again = super::writer_guard(&alias).unwrap();
    }

    #[test]
    fn macos_client_names_and_unavailable_process_list() {
        use super::check_macos_processes as check;
        for process in [
            "Steam",
            "steam_osx",
            "steamwebhelper",
            "Steam Helper",
            "Steam Helper (Renderer)",
        ] {
            assert!(
                check(format!("/Applications/Steam.app/Contents/MacOS/{process}\n").as_bytes())
                    .is_err()
            );
        }
        assert!(check(b"\n").is_err());
        assert!(
            check(
                b"/usr/bin/login\n/Applications/Steam Sort Fix.app/Contents/MacOS/steam-sort-fix"
            )
            .is_ok()
        );
    }
}
