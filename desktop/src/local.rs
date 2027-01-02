//! Starts and stops the Smidvi server on this computer and keeps the user's settings.

use std::fs::OpenOptions;
#[cfg(unix)]
use std::fs::Permissions;
use std::path::Path;
use std::process::{Child, ChildStdin, Command, Stdio};
use std::time::Duration;
#[cfg(unix)]
use std::time::Instant;

use crate::config::{self, t};
use crate::programs::{self, ProgramInfo};

pub struct LocalServer {
    pub url: String,
    pub child: Child,
    pub boxes: Option<Child>,
    pub port: u16,
    stdin: Option<ChildStdin>,
    boxes_stdin: Option<ChildStdin>,
}

/// A socket file can be left over from an earlier run, so only an answer counts.
fn answers(socket: &Path) -> bool {
    #[cfg(unix)]
    return std::os::unix::net::UnixStream::connect(socket).is_ok();
    #[cfg(not(unix))]
    return socket.exists();
}

/// Reuses the saved port when it is free, otherwise picks a free one.
pub fn choose_port(preferred: u16, network: bool) -> Result<u16, String> {
    if preferred > 0
        && let Ok(listener) = std::net::TcpListener::bind(listen(preferred, network))
    {
        drop(listener);
        return Ok(preferred);
    }
    let listener = std::net::TcpListener::bind(listen(0, network)).map_err(|e| e.to_string())?;
    listener
        .local_addr()
        .map(|a| a.port())
        .map_err(|e| e.to_string())
}

fn make_private_dir(path: &Path) -> Result<(), String> {
    std::fs::create_dir_all(path).map_err(|e| format!("{}: {e}", path.display()))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(path, Permissions::from_mode(0o700));
    }
    Ok(())
}

fn write_private(path: &Path, text: &str) -> Result<(), String> {
    if let Some(dir) = path.parent() {
        make_private_dir(dir)?;
    }
    std::fs::write(path, text).map_err(|e| format!("{}: {e}", path.display()))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = std::fs::set_permissions(path, Permissions::from_mode(0o600));
    }
    Ok(())
}

fn spawn_logged(
    bin: &Path,
    args: &[&str],
    log: &Path,
) -> Result<(Child, Option<ChildStdin>), String> {
    let file = OpenOptions::new()
        .create(true)
        .append(true)
        .open(log)
        .map_err(|e| format!("{}: {e}", log.display()))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = file.set_permissions(Permissions::from_mode(0o600));
    }
    let err = file.try_clone().map_err(|e| e.to_string())?;
    let mut cmd = Command::new(bin);
    cmd.args(args)
        .stdin(Stdio::piped())
        .stdout(Stdio::from(file))
        .stderr(Stdio::from(err))
        .env("PATH", programs::search_path())
        .env("SMIDVI_WATCH_STDIN", "1");
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        cmd.creation_flags(0x0800_0000);
    }
    let mut child = cmd.spawn().map_err(|e| format!("{}: {e}", bin.display()))?;
    let stdin = child.stdin.take();
    Ok((child, stdin))
}

fn health(port: u16) -> bool {
    let agent = ureq::AgentBuilder::new()
        .timeout(Duration::from_millis(800))
        .build();
    agent
        .get(&format!("http://127.0.0.1:{port}/health"))
        .call()
        .is_ok_and(|r| r.status() == 200)
}

fn stop_child(child: &mut Child) {
    #[cfg(unix)]
    {
        let _ = Command::new("kill")
            .args(["-TERM", &child.id().to_string()])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status();
        let start = Instant::now();
        while start.elapsed() < Duration::from_secs(3) {
            if child.try_wait().ok().flatten().is_some() {
                return;
            }
            std::thread::sleep(Duration::from_millis(50));
        }
    }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        let _ = Command::new("taskkill")
            .args(["/PID", &child.id().to_string(), "/T", "/F"])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .creation_flags(0x0800_0000)
            .status();
    }
    let _ = child.kill();
    let _ = child.wait();
}

impl LocalServer {
    pub fn stop(&mut self) {
        self.boxes_stdin.take();
        if let Some(mut boxes) = self.boxes.take() {
            stop_child(&mut boxes);
        }
        self.stdin.take();
        stop_child(&mut self.child);
    }
}

fn section_name(line: &str) -> Option<&str> {
    let text = line.trim();
    if !text.starts_with('[') {
        return None;
    }
    let name = text.trim_start_matches('[').trim_end_matches(']').trim();
    if name == "brain" {
        Some("[[brain]]")
    } else {
        Some(name)
    }
}

fn trailing_comment(line: &str) -> String {
    let mut quoted = false;
    let mut escaped = false;
    for (i, c) in line.chars().enumerate() {
        if escaped {
            escaped = false;
            continue;
        }
        if c == '\\' && quoted {
            escaped = true;
            continue;
        }
        if c == '"' {
            quoted = !quoted;
            continue;
        }
        if c == '#' && !quoted {
            let byte = line.char_indices().nth(i).map(|(b, _)| b).unwrap_or(0);
            return format!(" {}", &line[byte..]);
        }
    }
    String::new()
}

fn set_key(lines: &mut Vec<String>, section: Option<&str>, key: &str, value: &str) {
    let mut current: Option<&str> = None;
    let mut first_header = None;
    let mut section_header = None;
    for (i, line) in lines.iter().enumerate() {
        if let Some(name) = section_name(line) {
            current = Some(name);
            if first_header.is_none() {
                first_header = Some(i);
            }
            if Some(name) == section {
                section_header = Some(i);
            }
            continue;
        }
        let trimmed = line.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        if current == section
            && let Some((left, _)) = trimmed.split_once('=')
            && left.trim() == key
        {
            let comment = trailing_comment(line);
            lines[i] = format!("{key} = {value}{comment}");
            return;
        }
    }
    match section {
        Some(name) => {
            if let Some(header) = section_header {
                lines.insert(header + 1, format!("{key} = {value}"));
            } else {
                if !lines.is_empty() && !lines.last().is_some_and(|l| l.trim().is_empty()) {
                    lines.push(String::new());
                }
                lines.push(format!("[{name}]"));
                lines.push(format!("{key} = {value}"));
            }
        }
        None => {
            let at = first_header.unwrap_or(lines.len());
            lines.insert(at, format!("{key} = {value}"));
        }
    }
}

fn has_key(lines: &[String], section: &str, key: &str) -> bool {
    let mut current = None;
    lines.iter().any(|line| {
        if let Some(name) = section_name(line) {
            current = Some(name);
            return false;
        }
        current == Some(section) && line.split_once('=').is_some_and(|(k, _)| k.trim() == key)
    })
}

fn set_key_string(lines: &mut Vec<String>, section: Option<&str>, key: &str, value: &str) {
    set_key(lines, section, key, &config::toml_string(value));
}

/// Only this computer, or every device in the network.
fn listen(port: u16, network: bool) -> String {
    format!("{}:{port}", if network { "0.0.0.0" } else { "127.0.0.1" })
}

fn fresh_config(
    data: &Path,
    web: &Path,
    listen: &str,
    rights: &str,
    zone: &str,
    programs: &[ProgramInfo],
) -> String {
    let mut out = String::new();
    out.push_str(
        "# Door de Smidvi desktop-app bewaard. Eigen regels en breinen blijven staan.\n\n",
    );
    out.push_str(&format!("listen = \"{listen}\"\n"));
    out.push_str(&format!(
        "data = {}\n",
        config::toml_string(&data.display().to_string())
    ));
    out.push_str(&format!(
        "web = {}\n",
        config::toml_string(&web.display().to_string())
    ));
    out.push_str(&format!("zone = {}\n", config::toml_string(zone)));
    out.push_str("trusted_proxy = \"127.0.0.1\"\nmax_upload_mb = 64\n\n");
    out.push_str(&format!("[rights]\nmode = \"{rights}\"\n\n"));
    out.push_str("[work]\nmost = 12\nidle_minutes = 10\nsilent_minutes = 30\nhops = 6\n\n");
    if rights == "shielded" {
        out.push_str(&format!(
            "[boxes]\nimage = {}\nname_prefix = \"smidvi-box\"\nmemory_mb = 1024\ncpus = 2.0\npids = 256\ndisk_mb = 2048\nguard_ms = 2000\nsocket = {}\n\n",
            config::toml_string(&programs::box_image()),
            config::toml_string(&data.join("boxes.sock").display().to_string())
        ));
    }
    out.push_str(&programs::brains_toml(programs));
    out
}

/// Updates only the settings the desktop app owns. Comments, custom lines,
/// custom brains and user values such as idle_minutes stay as they are.
pub fn update_config_text(
    existing: Option<&str>,
    data: &Path,
    web: &Path,
    listen: &str,
    rights: &str,
    programs: &[ProgramInfo],
    zone: &str,
) -> String {
    let Some(existing) = existing.filter(|text| !text.trim().is_empty()) else {
        return fresh_config(data, web, listen, rights, zone, programs);
    };
    let mut lines: Vec<String> = existing.lines().map(str::to_string).collect();
    set_key(&mut lines, None, "listen", &format!("\"{listen}\""));
    set_key_string(&mut lines, None, "data", &data.display().to_string());
    set_key_string(&mut lines, None, "web", &web.display().to_string());
    set_key_string(&mut lines, None, "zone", zone);
    set_key(&mut lines, None, "trusted_proxy", "\"127.0.0.1\"");
    set_key(&mut lines, None, "max_upload_mb", "64");
    set_key(&mut lines, Some("rights"), "mode", &format!("\"{rights}\""));
    if rights == "shielded" {
        let image = programs::box_image();
        set_key(
            &mut lines,
            Some("boxes"),
            "image",
            &config::toml_string(&image),
        );
        // The computers of the agents are found by this name, so an existing one stays.
        if !has_key(&lines, "boxes", "name_prefix") {
            set_key(&mut lines, Some("boxes"), "name_prefix", "\"smidvi-box\"");
        }
        set_key(&mut lines, Some("boxes"), "memory_mb", "1024");
        set_key(&mut lines, Some("boxes"), "cpus", "2.0");
        set_key(&mut lines, Some("boxes"), "pids", "256");
        set_key(&mut lines, Some("boxes"), "disk_mb", "2048");
        set_key(&mut lines, Some("boxes"), "guard_ms", "2000");
        set_key_string(
            &mut lines,
            Some("boxes"),
            "socket",
            &data.join("boxes.sock").display().to_string(),
        );
    }
    let mut text = lines.join("\n");
    if !text.ends_with('\n') {
        text.push('\n');
    }
    let blocks = programs::brains_toml(programs);
    for block in blocks.split("\n\n") {
        let block = block.trim();
        if block.is_empty() {
            continue;
        }
        let id = block
            .lines()
            .find_map(|l| l.strip_prefix("id = "))
            .map(|v| v.trim().trim_matches('"').to_string());
        if let Some(id) = id
            && !text.contains(&format!("id = \"{id}\""))
        {
            if !text.ends_with("\n\n") {
                if !text.ends_with('\n') {
                    text.push('\n');
                }
                text.push('\n');
            }
            text.push_str(block);
            text.push_str("\n\n");
        }
    }
    text
}

/// The time zone of this computer, used in local smidvi.toml.
pub fn zone() -> String {
    config::system_zone()
}

/// Starts the local server and waits until it answers on 127.0.0.1.
pub fn start(
    rights: &str,
    programs: &[ProgramInfo],
    preferred_port: u16,
    network: bool,
    progress: impl Fn(&str),
) -> Result<LocalServer, String> {
    if rights != "full" && rights != "shielded" {
        return Err(t(
            "Kies volledige rechten of afgeschermd.",
            "Choose full rights or shielded.",
        )
        .into());
    }
    progress(t(
        "Smidvi start: instellingen bijwerken",
        "Starting Smidvi: updating settings",
    ));
    let data = config::data_dir();
    let files = data.join("files");
    make_private_dir(&data)?;
    make_private_dir(&files)?;
    let port = choose_port(preferred_port, network)?;
    let config_path = data.join("smidvi.toml");
    let existing = std::fs::read_to_string(&config_path).ok();
    let text = update_config_text(
        existing.as_deref(),
        &data,
        &config::web_dir(),
        &listen(port, network),
        rights,
        programs,
        &zone(),
    );
    write_private(&config_path, &text)?;
    let log = data.join("server.log");
    let bin = config::smidvi_bin();
    let mut boxes = None;
    let mut boxes_stdin = None;
    if rights == "shielded" {
        progress(t(
            "Smidvi start: afgeschermde computer starten",
            "Starting Smidvi: starting shielded service",
        ));
        let (mut child, stdin) =
            spawn_logged(&bin, &["boxes", &config_path.display().to_string()], &log)?;
        let sock = data.join("boxes.sock");
        let mut ready = false;
        for _ in 0..40 {
            if answers(&sock) {
                ready = true;
                break;
            }
            if let Ok(Some(status)) = child.try_wait() {
                return Err(format!(
                    "{} ({status}). {} {}",
                    t(
                        "De afgeschermde dienst stopte meteen",
                        "The shielded service stopped immediately"
                    ),
                    t("Zie het logboek:", "See the log:"),
                    log.display()
                ));
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        if !ready {
            let _ = child.kill();
            let _ = child.wait();
            return Err(format!(
                "{} {} {}",
                t(
                    "De afgeschermde dienst reageerde niet op tijd.",
                    "The shielded service did not become ready in time."
                ),
                t("Zie het logboek:", "See the log:"),
                log.display()
            ));
        }
        boxes = Some(child);
        boxes_stdin = stdin;
    }
    progress(t(
        "Smidvi start: server starten",
        "Starting Smidvi: starting server",
    ));
    let (child, stdin) = spawn_logged(&bin, &["serve", &config_path.display().to_string()], &log)?;
    let mut server = LocalServer {
        url: String::new(),
        child,
        boxes,
        port,
        stdin,
        boxes_stdin,
    };
    progress(t(
        "Smidvi start: wachten op antwoord",
        "Starting Smidvi: waiting for answer",
    ));
    let mut started = false;
    for _ in 0..100 {
        if health(port) {
            started = true;
            break;
        }
        if let Ok(Some(status)) = server.child.try_wait() {
            server.stop();
            return Err(format!(
                "{} {} ({})",
                t(
                    "Smidvi kon niet starten op deze computer.",
                    "Smidvi could not start on this computer."
                ),
                status,
                log.display()
            ));
        }
        std::thread::sleep(Duration::from_millis(120));
    }
    if !started {
        server.stop();
        return Err(format!(
            "{} {}",
            t(
                "Smidvi reageerde niet op tijd. Bekijk het logbestand:",
                "Smidvi did not answer in time. Check the log file:"
            ),
            log.display()
        ));
    }
    let code = std::fs::read_to_string(data.join("setup-code"))
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty() && s.chars().all(|c| c.is_ascii_alphanumeric()));
    let rights_part = format!("rights={rights}");
    server.url = match code {
        Some(code) => format!("http://127.0.0.1:{port}/#code={code}&{rights_part}"),
        None => format!("http://127.0.0.1:{port}/#{rights_part}"),
    };
    Ok(server)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn info(id: &str, found: bool) -> ProgramInfo {
        ProgramInfo {
            id: id.into(),
            name: id.into(),
            command: id.into(),
            found,
            path: if found {
                format!("/home/tester/.local/bin/{id}")
            } else {
                String::new()
            },
            hint_nl: String::new(),
            hint_en: String::new(),
            command_nl: String::new(),
            command_en: String::new(),
            copy_command: String::new(),
        }
    }

    #[test]
    fn config_keeps_user_values_comments_and_own_brains() {
        let old = "# mijn eigen opmerking\nlisten = \"127.0.0.1:1111\"\ndata = \"/old\"\nweb = \"/oldweb\"\nzone = \"Europe/Amsterdam\"\ntrusted_proxy = \"127.0.0.1\"\n\n[rights]\nmode = \"full\"\n\n[work]\nidle_minutes = 99 # eigen waarde\n\n[[brain]]\nid = \"eigen\"\nname = \"Eigen\"\ncommand = \"/opt/eigen\"\n";
        let data = Path::new("/home/tester/.local/share/smidvi");
        let web = Path::new("/usr/share/smidvi/web");
        let out = update_config_text(
            Some(old),
            data,
            web,
            &listen(4567, false),
            "shielded",
            &[info("claude", true), info("eigen", true)],
            "Europe/Berlin",
        );
        assert!(out.contains("# mijn eigen opmerking"));
        assert!(out.contains("idle_minutes = 99 # eigen waarde"));
        assert!(out.contains("id = \"eigen\""));
        assert!(out.contains("/opt/eigen"));
        assert!(out.contains("listen = \"127.0.0.1:4567\""));
        assert!(out.contains("zone = \"Europe/Berlin\""));
        assert!(out.contains("[rights]\nmode = \"shielded\""));
        assert!(out.contains("id = \"claude\""));
        assert_eq!(out.matches("id = \"claude\"").count(), 1);
        assert_eq!(out.matches("id = \"eigen\"").count(), 1);
        assert!(out.contains(&format!("image = \"{}\"", programs::box_image())));
        let again = update_config_text(
            Some(&out),
            data,
            web,
            &listen(4567, true),
            "shielded",
            &[info("claude", true)],
            "Europe/Berlin",
        );
        assert_eq!(again.matches("id = \"claude\"").count(), 1);
        assert!(again.contains("idle_minutes = 99"));
        assert!(again.contains("listen = \"0.0.0.0:4567\""));
    }

    #[test]
    fn the_saved_port_is_reused_when_free() {
        let listener = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let free = listener.local_addr().unwrap().port();
        drop(listener);
        assert_eq!(choose_port(free, false).unwrap(), free);
        let busy = std::net::TcpListener::bind("127.0.0.1:0").unwrap();
        let taken = busy.local_addr().unwrap().port();
        let next = choose_port(taken, false).unwrap();
        assert_ne!(next, taken);
        assert!(next > 0);
    }
}
