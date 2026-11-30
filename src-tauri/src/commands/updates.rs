use serde::Serialize;
use sha2::{Digest, Sha256};
use std::fs::File;
use std::io::Read;

#[derive(Debug, Clone, Serialize)]
pub struct AppBuildInfo {
    pub version: String,
    pub exe_sha256: Option<String>,
}

pub fn is_allowed_external_url(url: &str) -> bool {
    let trimmed = url.trim();
    if !trimmed.starts_with("https://github.com/Yabl1ch/Votex") {
        return false;
    }
    // Disallow whitespace, quotes, or shell metacharacters
    !trimmed.chars().any(|c| {
        c.is_control()
            || c.is_whitespace()
            || matches!(c, '"' | '\'' | '<' | '>' | '&' | '|' | ';' | '`' | '$')
    })
}

fn compute_current_exe_sha256() -> Option<String> {
    let exe_path = std::env::current_exe().ok()?;
    let mut file = File::open(exe_path).ok()?;
    let mut hasher = Sha256::new();
    let mut buffer = [0u8; 65536];
    loop {
        match file.read(&mut buffer) {
            Ok(0) => break,
            Ok(n) => hasher.update(&buffer[..n]),
            Err(_) => return None,
        }
    }
    let digest = hasher.finalize();
    Some(digest.iter().map(|b| format!("{:02x}", b)).collect())
}

#[tauri::command]
pub async fn get_app_build_info() -> AppBuildInfo {
    let exe_sha256 = tokio::task::spawn_blocking(compute_current_exe_sha256)
        .await
        .ok()
        .flatten();

    AppBuildInfo {
        version: env!("CARGO_PKG_VERSION").to_string(),
        exe_sha256,
    }
}

#[tauri::command]
pub async fn open_external_url(url: String) -> Result<(), String> {
    let trimmed = url.trim().to_string();
    if !is_allowed_external_url(&trimmed) {
        return Err("Недопустимый внешний URL. Разрешены только ссылки репозитория Votex на GitHub.".to_string());
    }

    #[cfg(target_os = "windows")]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x08000000;
        std::process::Command::new("rundll32.exe")
            .args(["url.dll,FileProtocolHandler", &trimmed])
            .creation_flags(CREATE_NO_WINDOW)
            .spawn()
            .map_err(|e| format!("Не удалось открыть ссылку в браузере Windows: {}", e))?;
        return Ok(());
    }

    #[cfg(target_os = "macos")]
    {
        std::process::Command::new("open")
            .arg(&trimmed)
            .spawn()
            .map_err(|e| format!("Не удалось открыть ссылку в браузере: {}", e))?;
        return Ok(());
    }

    #[cfg(all(unix, not(target_os = "macos")))]
    {
        std::process::Command::new("xdg-open")
            .arg(&trimmed)
            .spawn()
            .map_err(|e| format!("Не удалось открыть ссылку в браузере: {}", e))?;
        return Ok(());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_allowed_external_urls() {
        assert!(is_allowed_external_url(
            "https://github.com/Yabl1ch/Votex/releases/latest/download/votex.exe"
        ));
        assert!(is_allowed_external_url(
            "https://github.com/Yabl1ch/Votex/releases/tag/v1.0.1"
        ));
        assert!(is_allowed_external_url("https://github.com/Yabl1ch/Votex"));

        assert!(!is_allowed_external_url("https://evil.example.com/votex.exe"));
        assert!(!is_allowed_external_url("http://github.com/Yabl1ch/Votex"));
        assert!(!is_allowed_external_url("https://github.com/Yabl1ch/Votex & calc.exe"));
        assert!(!is_allowed_external_url("javascript:alert(1)"));
    }

    #[tokio::test]
    async fn test_get_app_build_info() {
        let info = get_app_build_info().await;
        assert!(!info.version.is_empty());
        assert!(info.exe_sha256.is_some());
        assert_eq!(info.exe_sha256.unwrap().len(), 64);
    }
}
