//! The list of installed apps and games, and how to open one.
//!
//! On Windows the list comes from PowerShell's `Get-StartApps`: everything in
//! Start → All apps (desktop apps, Store apps, game shortcuts), each with an
//! AppID that `shell:AppsFolder\<AppID>` can open. The list is saved to disk so
//! the next start is instant, then refreshed in the background.

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct App {
    pub name: String,
    pub id: String,
}

/// %APPDATA%\Nultron (created if missing).
pub fn data_dir() -> PathBuf {
    let dir = dirs::data_dir().unwrap_or_else(std::env::temp_dir).join("Nultron");
    let _ = std::fs::create_dir_all(&dir);
    dir
}

fn cache_path() -> PathBuf {
    data_dir().join("apps.json")
}

/// The list saved last time (empty on the very first run).
pub fn load_cached() -> Vec<App> {
    std::fs::read_to_string(cache_path())
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

/// Ask Windows for the current list, save it, and return it. Slow (~1 s): run off the UI thread.
pub fn scan() -> Vec<App> {
    let mut apps = scan_system();
    apps.retain(|a| !a.name.trim().is_empty() && !is_noise(&a.name));
    apps.sort_by(|a, b| a.name.to_lowercase().cmp(&b.name.to_lowercase()));
    apps.dedup_by(|a, b| a.name.eq_ignore_ascii_case(&b.name));
    if !apps.is_empty() {
        if let Ok(json) = serde_json::to_string(&apps) {
            let _ = std::fs::write(cache_path(), json);
        }
    }
    apps
}

/// Uninstallers, readmes and help links clutter the list.
fn is_noise(name: &str) -> bool {
    let n = name.to_lowercase();
    ["uninstall", "readme", "release notes", "documentation", "help and support"]
        .iter()
        .any(|w| n.contains(w))
}

#[cfg(windows)]
fn scan_system() -> Vec<App> {
    use std::os::windows::process::CommandExt;
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;

    #[derive(Deserialize)]
    struct Raw {
        #[serde(rename = "Name")]
        name: String,
        #[serde(rename = "AppID")]
        app_id: String,
    }

    // UTF-8 output so Arabic app names survive.
    let script = "[Console]::OutputEncoding=[Text.Encoding]::UTF8; Get-StartApps | Select-Object Name,AppID | ConvertTo-Json -Compress";
    let Ok(out) = std::process::Command::new("powershell")
        .args(["-NoProfile", "-NonInteractive", "-Command", script])
        .creation_flags(CREATE_NO_WINDOW)
        .output()
    else {
        return Vec::new();
    };
    let text = String::from_utf8_lossy(&out.stdout);
    let text = text.trim().trim_start_matches('\u{feff}');
    // One app comes back as an object, several as an array.
    let raws: Vec<Raw> = serde_json::from_str(text)
        .or_else(|_| serde_json::from_str::<Raw>(text).map(|r| vec![r]))
        .unwrap_or_default();
    raws.into_iter().map(|r| App { name: r.name, id: r.app_id }).collect()
}

/// Not Windows: a fixed demo list, only so the window can be developed and tested.
#[cfg(not(windows))]
fn scan_system() -> Vec<App> {
    [
        "Visual Studio Code", "Google Chrome", "Discord", "Steam", "Obsidian", "Spotify",
        "File Explorer", "Calculator", "Settings", "Notepad", "Minecraft Launcher",
        "Windows Terminal", "Microsoft Word", "Microsoft Excel", "Task Manager", "Paint",
    ]
    .iter()
    .map(|n| App { name: n.to_string(), id: n.to_string() })
    .collect()
}

/// Open an app by its AppID.
#[cfg(windows)]
pub fn launch(app: &App) {
    use windows_sys::Win32::UI::Shell::ShellExecuteW;
    use windows_sys::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

    fn wide(s: &str) -> Vec<u16> {
        s.encode_utf16().chain(std::iter::once(0)).collect()
    }
    let target = wide(&format!("shell:AppsFolder\\{}", app.id));
    let verb = wide("open");
    unsafe {
        ShellExecuteW(
            std::ptr::null_mut(),
            verb.as_ptr(),
            target.as_ptr(),
            std::ptr::null(),
            std::ptr::null(),
            SW_SHOWNORMAL,
        );
    }
}

#[cfg(not(windows))]
pub fn launch(app: &App) {
    println!("(demo) would open: {}", app.name);
}
