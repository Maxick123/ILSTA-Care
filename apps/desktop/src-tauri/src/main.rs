#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[cfg(windows)]
#[link(name = "user32")]
unsafe extern "system" {
    fn MessageBoxW(
        window: *mut std::ffi::c_void,
        text: *const u16,
        title: *const u16,
        flags: u32,
    ) -> i32;
}

fn report_startup_error(message: &str) {
    eprintln!("{message}");
    #[cfg(windows)]
    {
        let text: Vec<u16> = message.encode_utf16().chain(std::iter::once(0)).collect();
        let title: Vec<u16> = "ILSTA Care"
            .encode_utf16()
            .chain(std::iter::once(0))
            .collect();
        // A startup failure can happen before the webview exists, so use a native OS dialog.
        unsafe { MessageBoxW(std::ptr::null_mut(), text.as_ptr(), title.as_ptr(), 0x10) };
    }
}

fn main() {
    if ilsta_desktop_lib::crash_reporter::maybe_watch_from_args() {
        return;
    }
    if let Err(error) = ilsta_desktop_lib::run() {
        let code = error
            .downcast_ref::<ilsta_core::CoreError>()
            .map_or("desktop_startup_failed", ilsta_core::CoreError::code);
        report_startup_error(&format!("Не удалось запустить ILSTA Care. Код: {code}"));
        std::process::exit(1);
    }
}
