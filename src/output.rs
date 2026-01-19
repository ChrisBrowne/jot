use anyhow::{anyhow, Result};
use std::io::Write;
use std::process::{Command, Stdio};

pub fn type_text(text: &str) -> Result<()> {
    // Find ydotool socket
    let socket_paths = [
        std::env::var("YDOTOOL_SOCKET").ok(),
        Some("/tmp/.ydotool_socket".to_string()),
        Some(format!(
            "/run/user/{}/.ydotool_socket",
            users::get_current_uid()
        )),
    ];

    let socket = socket_paths
        .iter()
        .filter_map(|p| p.as_ref())
        .find(|p| std::path::Path::new(p).exists());

    let Some(socket_path) = socket else {
        return clipboard_fallback(text);
    };

    let status = Command::new("ydotool")
        .env("YDOTOOL_SOCKET", socket_path)
        .args(["type", "--key-delay", "1", "--", text])
        .status()?;

    if !status.success() {
        // Fallback to clipboard if ydotool fails
        return clipboard_fallback(text);
    }

    Ok(())
}

fn clipboard_fallback(text: &str) -> Result<()> {
    // Copy to clipboard
    let mut child = Command::new("wl-copy")
        .stdin(Stdio::piped())
        .spawn()
        .map_err(|_| anyhow!("wl-copy not found. Install with: sudo dnf install wl-clipboard"))?;

    child.stdin.as_mut().unwrap().write_all(text.as_bytes())?;
    child.wait()?;

    // Simulate Ctrl+V using ydotool key codes
    // 29 = Left Ctrl, 47 = V
    let _ = Command::new("ydotool")
        .args(["key", "29:1", "47:1", "47:0", "29:0"])
        .status();

    Ok(())
}

mod users {
    pub fn get_current_uid() -> u32 {
        unsafe { libc::getuid() }
    }
}
