//! Starts the desktop app when the user signs in, off by default.

#[cfg(any(target_os = "linux", target_os = "macos"))]
use std::path::PathBuf;

#[cfg(any(target_os = "linux", target_os = "macos"))]
use crate::config;

fn exe_string() -> Result<String, String> {
    std::env::current_exe()
        .map(|p| p.display().to_string())
        .map_err(|e| e.to_string())
}

#[cfg(target_os = "linux")]
fn desktop_file() -> PathBuf {
    config::config_dir()
        .parent()
        .map(|p| p.join("autostart"))
        .unwrap_or_else(|| PathBuf::from("."))
        .join("smidvi-desktop.desktop")
}

#[cfg(target_os = "linux")]
pub fn set(enabled: bool) -> Result<(), String> {
    let path = desktop_file();
    if !enabled {
        return match std::fs::remove_file(&path) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(format!("{}: {e}", path.display())),
        };
    }
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    let exe = exe_string()?;
    let escaped = exe.replace('\\', "\\\\").replace('"', "\\\"");
    let text = format!(
        "[Desktop Entry]\nType=Application\nName=Smidvi\nComment=Smidvi desktop app\nExec=\"{escaped}\" --minimized\nX-GNOME-Autostart-enabled=true\nTerminal=false\n"
    );
    std::fs::write(&path, text).map_err(|e| format!("{}: {e}", path.display()))
}

#[cfg(target_os = "linux")]
pub fn is_enabled() -> bool {
    desktop_file().exists()
}

#[cfg(target_os = "windows")]
fn reg(args: &[&str]) -> Result<std::process::Output, String> {
    use std::os::windows::process::CommandExt;
    std::process::Command::new("reg")
        .args(args)
        .creation_flags(0x0800_0000)
        .output()
        .map_err(|e| e.to_string())
}

#[cfg(target_os = "windows")]
pub fn set(enabled: bool) -> Result<(), String> {
    let key = "HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\Run";
    if enabled {
        let exe = exe_string()?;
        let value = format!("\"{exe}\" --minimized");
        let out = reg(&[
            "add", key, "/v", "Smidvi", "/t", "REG_SZ", "/d", &value, "/f",
        ])?;
        if out.status.success() {
            return Ok(());
        }
        return Err(String::from_utf8_lossy(&out.stderr).trim().to_string());
    }
    let query = reg(&["query", key, "/v", "Smidvi"])?;
    if !query.status.success() {
        return Ok(());
    }
    let out = reg(&["delete", key, "/v", "Smidvi", "/f"])?;
    if out.status.success() {
        Ok(())
    } else {
        Err(String::from_utf8_lossy(&out.stderr).trim().to_string())
    }
}

#[cfg(target_os = "windows")]
pub fn is_enabled() -> bool {
    let key = "HKCU\\Software\\Microsoft\\Windows\\CurrentVersion\\Run";
    reg(&["query", key, "/v", "Smidvi"]).is_ok_and(|o| o.status.success())
}

#[cfg(any(target_os = "macos", test))]
fn xml_escape(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\'', "&apos;")
}

#[cfg(any(target_os = "macos", test))]
fn launch_agent_plist(exe: &str) -> String {
    let escaped = xml_escape(exe);
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n\
<!DOCTYPE plist PUBLIC \"-//Apple//DTD PLIST 1.0//EN\" \"http://www.apple.com/DTDs/PropertyList-1.0.dtd\">\n\
<plist version=\"1.0\">\n\
<dict>\n\
  <key>Label</key>\n\
  <string>com.smidvi.desktop</string>\n\
  <key>ProgramArguments</key>\n\
  <array>\n\
    <string>{escaped}</string>\n\
    <string>--minimized</string>\n\
  </array>\n\
  <key>RunAtLoad</key>\n\
  <true/>\n\
</dict>\n\
</plist>\n"
    )
}

#[cfg(target_os = "macos")]
fn plist_file() -> PathBuf {
    config::home_dir()
        .join("Library")
        .join("LaunchAgents")
        .join("com.smidvi.desktop.plist")
}

#[cfg(target_os = "macos")]
pub fn set(enabled: bool) -> Result<(), String> {
    let path = plist_file();
    if !enabled {
        return match std::fs::remove_file(&path) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(format!("{}: {e}", path.display())),
        };
    }
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    }
    let exe = exe_string()?;
    let text = launch_agent_plist(&exe);
    std::fs::write(&path, text).map_err(|e| format!("{}: {e}", path.display()))
}

#[cfg(target_os = "macos")]
pub fn is_enabled() -> bool {
    plist_file().exists()
}

#[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
pub fn set(_enabled: bool) -> Result<(), String> {
    Err("Start with the computer is supported on Linux, macOS and Windows.".into())
}

#[cfg(not(any(target_os = "linux", target_os = "windows", target_os = "macos")))]
pub fn is_enabled() -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn macos_launch_agent_plist_escapes_xml() {
        let plist =
            launch_agent_plist("/Applications/Smidvi & Co.app/Contents/MacOS/smidvi-desktop");
        assert!(plist.contains("<string>com.smidvi.desktop</string>"));
        assert!(plist.contains("Smidvi &amp; Co.app"));
        assert!(plist.contains("<string>--minimized</string>"));
        assert!(plist.contains("<true/>"));
    }
}
