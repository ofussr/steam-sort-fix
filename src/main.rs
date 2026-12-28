#![cfg_attr(all(windows, feature = "gui"), windows_subsystem = "windows")]

#[cfg(all(windows, feature = "gui"))]
fn main() {
    use windows_sys::{
        Win32::UI::WindowsAndMessaging::{MB_ICONERROR, MessageBoxW},
        core::w,
    };
    if let Err(e) =
        gui::run(std::env::args_os().nth(1).as_deref() == Some(std::ffi::OsStr::new("--demo")))
    {
        let text: Vec<u16> = format!("{e:#}").encode_utf16().chain([0]).collect();
        // SAFETY: the message and caption are NUL-terminated and live through the call.
        unsafe {
            MessageBoxW(
                std::ptr::null_mut(),
                text.as_ptr(),
                w!("Steam Sort Fix"),
                MB_ICONERROR,
            );
        }
    }
}

#[cfg(not(all(windows, feature = "gui")))]
mod console;
#[cfg(not(all(windows, feature = "gui")))]
fn main() -> anyhow::Result<()> {
    console::run()
}

#[cfg(feature = "gui")]
mod gui;
