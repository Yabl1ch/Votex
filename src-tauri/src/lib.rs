pub mod commands;
pub mod state;
pub mod vault;

use commands::benchmark::{run_quick_ping, run_speed_test};
use commands::server_status::{fetch_server_metrics, reboot_server, restart_service, test_connection};
use commands::ssh::{
    regenerate_server_token, restore_subscription_from_server, rotate_server_keys, run_provisioning,
};
use commands::subscription::{clear_saved_vps, get_saved_vps, regenerate_subscription_token, save_saved_vps};
use commands::updates::{get_app_build_info, open_external_url};
use state::AppState;

#[cfg(target_os = "windows")]
fn log_startup_issue(msg: &str) {
    use std::env;
    use std::fs::{self, OpenOptions};
    use std::io::Write;
    use std::path::PathBuf;

    eprintln!("[VOTEX-STARTUP] {}", msg);
    let log_dir = env::var_os("LOCALAPPDATA")
        .map(|p| PathBuf::from(p).join("Votex"))
        .unwrap_or_else(|| env::temp_dir().join("Votex"));
    if fs::create_dir_all(&log_dir).is_ok() {
        let log_path = log_dir.join("votex-startup.log");
        if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(log_path) {
            let _ = writeln!(file, "[{}] {}", chrono::Utc::now().to_rfc3339(), msg);
        }
    }
}

#[cfg(target_os = "windows")]
fn show_windows_error_dialog(title: &str, message: &str) {
    use std::os::windows::ffi::OsStrExt;
    let wide_title: Vec<u16> = std::ffi::OsStr::new(title).encode_wide().chain(Some(0)).collect();
    let wide_msg: Vec<u16> = std::ffi::OsStr::new(message).encode_wide().chain(Some(0)).collect();

    extern "system" {
        fn MessageBoxW(
            hwnd: *mut std::ffi::c_void,
            lp_text: *const u16,
            lp_caption: *const u16,
            u_type: u32,
        ) -> i32;
    }

    const MB_OK_ICONERROR: u32 = 0x00000010;
    unsafe {
        MessageBoxW(std::ptr::null_mut(), wide_msg.as_ptr(), wide_title.as_ptr(), MB_OK_ICONERROR);
    }
}

#[cfg(target_os = "windows")]
pub fn ensure_webview2_loader() {
    use std::env;
    use std::fs;
    use std::os::windows::ffi::OsStrExt;
    use std::path::PathBuf;
    use std::sync::Once;

    static INIT_LOADER: Once = Once::new();
    INIT_LOADER.call_once(|| {
        const WEBVIEW2_LOADER_BYTES: &[u8] = include_bytes!("../resources/WebView2Loader.dll");

        extern "system" {
            fn LoadLibraryW(lpLibFileName: *const u16) -> *mut std::ffi::c_void;
            fn SetDllDirectoryW(lpPathName: *const u16) -> i32;
        }

        // 1. Check or unpack WebView2Loader.dll next to the executable if writable
        if let Ok(exe_path) = env::current_exe() {
            if let Some(exe_dir) = exe_path.parent() {
                let local_dll = exe_dir.join("WebView2Loader.dll");
                let local_valid = fs::metadata(&local_dll)
                    .map(|m| m.len() == WEBVIEW2_LOADER_BYTES.len() as u64)
                    .unwrap_or(false);

                if local_valid {
                    let wide_dll: Vec<u16> = local_dll.as_os_str().encode_wide().chain(Some(0)).collect();
                    let handle = unsafe { LoadLibraryW(wide_dll.as_ptr()) };
                    if !handle.is_null() {
                        return;
                    }
                    log_startup_issue("Existing WebView2Loader.dll next to executable failed to load; attempting refresh.");
                }

                if fs::write(&local_dll, WEBVIEW2_LOADER_BYTES).is_ok() {
                    let wide_dll: Vec<u16> = local_dll.as_os_str().encode_wide().chain(Some(0)).collect();
                    let handle = unsafe { LoadLibraryW(wide_dll.as_ptr()) };
                    if !handle.is_null() {
                        return;
                    }
                }
            }
        }

        // 2. Fallback target location: %LOCALAPPDATA%\Votex or %TEMP%\Votex
        let target_dir = env::var_os("LOCALAPPDATA")
            .map(|p| PathBuf::from(p).join("Votex"))
            .unwrap_or_else(|| env::temp_dir().join("Votex"));

        let target_dll = target_dir.join("WebView2Loader.dll");
        let needs_write = match fs::metadata(&target_dll) {
            Ok(meta) => meta.len() != WEBVIEW2_LOADER_BYTES.len() as u64,
            Err(_) => true,
        };

        if needs_write {
            if let Err(e) = fs::create_dir_all(&target_dir) {
                log_startup_issue(&format!("Failed to create fallback directory {}: {}", target_dir.display(), e));
            }
            if let Err(e) = fs::write(&target_dll, WEBVIEW2_LOADER_BYTES) {
                log_startup_issue(&format!("Failed to write WebView2Loader.dll to {}: {}", target_dll.display(), e));
            }
        }

        let wide_dll: Vec<u16> = target_dll.as_os_str().encode_wide().chain(Some(0)).collect();
        let wide_dir: Vec<u16> = target_dir.as_os_str().encode_wide().chain(Some(0)).collect();

        unsafe {
            SetDllDirectoryW(wide_dir.as_ptr());
            let handle = LoadLibraryW(wide_dll.as_ptr());
            if handle.is_null() {
                log_startup_issue(&format!(
                    "LoadLibraryW failed for fallback WebView2Loader.dll at {}",
                    target_dll.display()
                ));
            }
        }
    });
}

pub fn run() {
    #[cfg(target_os = "windows")]
    ensure_webview2_loader();

    let state = match AppState::new() {
        Ok(s) => s,
        Err(e) => {
            let msg = format!("Не удалось инициализировать локальное состояние Votex: {}", e);
            #[cfg(target_os = "windows")]
            {
                log_startup_issue(&msg);
                show_windows_error_dialog("Ошибка запуска Votex", &msg);
            }
            panic!("{}", msg);
        }
    };

    if let Err(e) = tauri::Builder::default()
        .manage(state)
        .invoke_handler(tauri::generate_handler![
            run_provisioning,
            test_connection,
            fetch_server_metrics,
            get_saved_vps,
            save_saved_vps,
            clear_saved_vps,
            run_quick_ping,
            run_speed_test,
            restart_service,
            reboot_server,
            regenerate_subscription_token,
            regenerate_server_token,
            rotate_server_keys,
            restore_subscription_from_server,
            get_app_build_info,
            open_external_url
        ])
        .run(tauri::generate_context!())
    {
        let msg = format!(
            "Ошибка запуска графического интерфейса Votex (убедитесь, что установлен Microsoft Edge WebView2 Runtime): {}",
            e
        );
        #[cfg(target_os = "windows")]
        {
            log_startup_issue(&msg);
            show_windows_error_dialog("Ошибка запуска Votex", &msg);
        }
        panic!("{}", msg);
    }
}
