use anyhow::{anyhow, Result};
use std::io::Write;
use std::process::{Command, Stdio};

pub fn type_text(text: &str) -> Result<()> {
    let socket_path = find_ydotool_socket();

    // Prefer clipboard paste — instant, regardless of text length.
    // Set JOT_TYPE=1 to force character-by-character typing instead.
    let force_type = std::env::var("JOT_TYPE").ok().as_deref() == Some("1");

    if !force_type {
        if let Some(ref sock) = socket_path {
            if clipboard_paste(text, sock).is_ok() {
                return Ok(());
            }
        }
    }

    // Fallback: type characters via ydotool
    let Some(sock) = socket_path else {
        return Err(anyhow!(
            "ydotool socket not found and clipboard paste unavailable"
        ));
    };

    let status = Command::new("ydotool")
        .env("YDOTOOL_SOCKET", &sock)
        .args(["type", "--key-delay", "1", "--", text])
        .status()?;

    if !status.success() {
        return Err(anyhow!("ydotool type failed"));
    }

    Ok(())
}

fn find_ydotool_socket() -> Option<String> {
    let socket_paths = [
        std::env::var("YDOTOOL_SOCKET").ok(),
        Some("/tmp/.ydotool_socket".to_string()),
        Some(format!(
            "/run/user/{}/.ydotool_socket",
            users::get_current_uid()
        )),
    ];

    socket_paths
        .into_iter()
        .flatten()
        .find(|p| std::path::Path::new(p).exists())
}

fn clipboard_paste(text: &str, socket_path: &str) -> Result<()> {
    let mut child = Command::new("wl-copy")
        .stdin(Stdio::piped())
        .spawn()
        .map_err(|_| anyhow!("wl-copy not found. Install with: sudo dnf install wl-clipboard"))?;

    child.stdin.as_mut().unwrap().write_all(text.as_bytes())?;
    child.wait()?;

    // Simulate Ctrl+Shift+V — works in terminals and most other apps.
    // 29 = Left Ctrl, 42 = Left Shift, 47 = V
    let status = Command::new("ydotool")
        .env("YDOTOOL_SOCKET", socket_path)
        .args(["key", "29:1", "42:1", "47:1", "47:0", "42:0", "29:0"])
        .status()?;

    if !status.success() {
        return Err(anyhow!("ydotool key failed"));
    }

    Ok(())
}

mod users {
    pub fn get_current_uid() -> u32 {
        unsafe { libc::getuid() }
    }
}
