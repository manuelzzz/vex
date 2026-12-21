use std::process::Command;

/// Sends a native OS desktop notification (used when a background agent waits for input).
pub fn send_native_notification(title: &str, body: &str) -> Result<(), String> {
    #[cfg(target_os = "macos")]
    {
        let esc = |s: &str| s.replace('\\', "\\\\").replace('"', "\\\"");
        let script = format!(
            "display notification \"{}\" with title \"{}\"",
            esc(body),
            esc(title)
        );
        let _ = Command::new("osascript").args(["-e", &script]).output();
    }

    #[cfg(target_os = "linux")]
    {
        let _ = Command::new("notify-send").args([title, body]).output();
    }

    #[cfg(target_os = "windows")]
    {
        let _ = (title, body);
    }

    Ok(())
}
