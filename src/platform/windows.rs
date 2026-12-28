//! Native Unicode APIs avoid localized command output and console popups.
use anyhow::{Result, ensure};
use std::{
    ffi::OsString,
    fs::OpenOptions,
    io,
    os::windows::{
        ffi::OsStringExt,
        fs::OpenOptionsExt,
        io::{AsRawHandle, FromRawHandle, OwnedHandle},
    },
    path::{Path, PathBuf},
    ptr::{null, null_mut},
};
use windows_sys::{
    Win32::{
        Foundation::{
            ERROR_ALREADY_EXISTS, ERROR_NO_MORE_FILES, GetLastError, INVALID_HANDLE_VALUE,
            SetLastError,
        },
        Storage::FileSystem::{
            BY_HANDLE_FILE_INFORMATION, FILE_FLAG_BACKUP_SEMANTICS, GetFileInformationByHandle,
        },
        System::{
            Diagnostics::ToolHelp::{
                CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW,
                TH32CS_SNAPPROCESS,
            },
            Registry::{
                HKEY, HKEY_CURRENT_USER, HKEY_LOCAL_MACHINE, RRF_RT_REG_SZ, RRF_SUBKEY_WOW6432KEY,
                RegGetValueW,
            },
            Threading::CreateMutexW,
        },
    },
    core::{PCWSTR, w},
};

fn registry_path(hive: HKEY, value: PCWSTR, flags: u32) -> Option<PathBuf> {
    let mut buf = vec![0u16; 32768];
    let mut bytes = (buf.len() * 2) as u32;
    // SAFETY: both inputs are predefined registry handles and static wide strings.
    // RegGetValueW receives the buffer capacity in bytes.
    let status = unsafe {
        RegGetValueW(
            hive,
            w!("Software\\Valve\\Steam"),
            value,
            RRF_RT_REG_SZ | flags,
            null_mut(),
            buf.as_mut_ptr().cast(),
            &mut bytes,
        )
    };
    if status != 0 {
        return None;
    }
    let end = buf.iter().position(|&v| v == 0)?;
    (end > 0).then(|| PathBuf::from(OsString::from_wide(&buf[..end])))
}
pub fn detect() -> Option<PathBuf> {
    let paths = [
        registry_path(HKEY_CURRENT_USER, w!("SteamPath"), 0),
        registry_path(HKEY_LOCAL_MACHINE, w!("InstallPath"), RRF_SUBKEY_WOW6432KEY),
        registry_path(HKEY_LOCAL_MACHINE, w!("InstallPath"), 0),
    ];
    paths
        .into_iter()
        .flatten()
        .chain(
            ["ProgramFiles(x86)", "ProgramFiles"]
                .into_iter()
                .filter_map(std::env::var_os)
                .map(|p| PathBuf::from(p).join("Steam")),
        )
        .find(|p| p.join("userdata").is_dir())
}
pub(crate) fn closed() -> Result<()> {
    // SAFETY: no pointers are passed to the snapshot constructor. OwnedHandle
    // keeps the snapshot alive through enumeration and closes it on every exit.
    let raw = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) };
    if raw == INVALID_HANDLE_VALUE {
        return Err(io::Error::last_os_error().into());
    }
    let _snapshot = unsafe { OwnedHandle::from_raw_handle(raw) };
    let mut entry = PROCESSENTRY32W {
        dwSize: std::mem::size_of::<PROCESSENTRY32W>() as u32,
        ..Default::default()
    };
    // SAFETY: the snapshot is valid and the output structure has dwSize set.
    if unsafe { Process32FirstW(raw, &mut entry) } == 0 {
        return Err(io::Error::last_os_error().into());
    }
    loop {
        let end = entry
            .szExeFile
            .iter()
            .position(|&c| c == 0)
            .unwrap_or(entry.szExeFile.len());
        let name = String::from_utf16_lossy(&entry.szExeFile[..end]);
        ensure!(
            !name.eq_ignore_ascii_case("steam.exe")
                && !name.eq_ignore_ascii_case("steamwebhelper.exe"),
            "Close Steam and Steam WebHelper first"
        );
        // SAFETY: same handle and initialized buffer as Process32FirstW.
        if unsafe { Process32NextW(raw, &mut entry) } == 0 {
            let e = io::Error::last_os_error();
            if e.raw_os_error() == Some(ERROR_NO_MORE_FILES as i32) {
                return Ok(());
            }
            return Err(e.into());
        }
    }
}

pub(crate) fn writer_guard(root: &Path) -> Result<OwnedHandle> {
    // Identify the cloudstorage directory itself. Path aliases must share
    // a lock, while different accounts and test fixtures can write in parallel.
    let dir = OpenOptions::new()
        .access_mode(0)
        .custom_flags(FILE_FLAG_BACKUP_SEMANTICS)
        .open(root)?;
    let mut info = BY_HANDLE_FILE_INFORMATION::default();
    // SAFETY: dir owns a live handle and info is a writable output buffer.
    if unsafe { GetFileInformationByHandle(dir.as_raw_handle(), &mut info) } == 0 {
        return Err(io::Error::last_os_error().into());
    }
    let name = format!(
        "Local\\SteamSortFix.Writer.v2.{:08x}.{:08x}{:08x}",
        info.dwVolumeSerialNumber, info.nFileIndexHigh, info.nFileIndexLow
    );
    let wide: Vec<u16> = name.encode_utf16().chain([0]).collect();

    // Keep the named object alive until the commit (including rollback) ends.
    // SAFETY: wide is NUL-terminated and remains valid throughout CreateMutexW.
    let (raw, status) = unsafe {
        SetLastError(0);
        let raw = CreateMutexW(null(), 0, wide.as_ptr());
        (raw, GetLastError())
    };
    if raw.is_null() {
        return Err(io::Error::from_raw_os_error(status as i32).into());
    }
    // SAFETY: CreateMutexW returned a non-null, newly owned handle.
    let guard = unsafe { OwnedHandle::from_raw_handle(raw) };
    ensure!(status != ERROR_ALREADY_EXISTS, "Another writer is active");
    Ok(guard)
}
