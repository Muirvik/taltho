//! Finds AI programs already installed on this computer and explains what to do when one is missing.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

use serde::Serialize;

use crate::config;

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProgramInfo {
    pub id: String,
    pub name: String,
    pub command: String,
    pub found: bool,
    pub path: String,
    pub hint_nl: String,
    pub hint_en: String,
    pub command_nl: String,
    pub command_en: String,
    pub copy_command: String,
}

struct Spec {
    id: &'static str,
    name: &'static str,
    command: &'static str,
    hint_nl: &'static str,
    hint_en: &'static str,
    command_nl: &'static str,
    command_en: &'static str,
    copy_command: &'static str,
}

const SPECS: &[Spec] = &[
    Spec {
        id: "claude",
        name: "Claude",
        command: "claude-agent-acp",
        hint_nl: "De officiele Claude Agent ACP 0.120.1. Meld je daarna aan met claude auth login.",
        hint_en: "The official Claude Agent ACP 0.120.1. Then sign in with claude auth login.",
        command_nl: "Pak de officiele Linux-versie uit in ~/.local/bin.",
        command_en: "Unpack the official Linux build into ~/.local/bin.",
        copy_command: "curl -fsSL -o /tmp/claude-agent-acp.tar.gz https://github.com/agentclientprotocol/claude-agent-acp/releases/download/v0.120.1/claude-agent-acp-linux-x64.tar.gz && tar -xzf /tmp/claude-agent-acp.tar.gz -C ~/.local/bin",
    },
    Spec {
        id: "codex",
        name: "Codex",
        command: "codex-acp",
        hint_nl: "Codex en de ACP-adapter via npm.",
        hint_en: "Codex and its ACP adapter through npm.",
        command_nl: "Installeer met npm:",
        command_en: "Install with npm:",
        copy_command: "npm install -g @agentclientprotocol/codex-acp@2.18.0 @openai/codex@0.180.0",
    },
    Spec {
        id: "antigravity",
        name: "Antigravity",
        command: "antigravity",
        hint_nl: "De officiele Antigravity CLI 1.6.2.",
        hint_en: "The official Antigravity CLI 1.6.2.",
        command_nl: "Pak de officiele Linux-versie uit in ~/.local/bin.",
        command_en: "Unpack the official Linux build into ~/.local/bin.",
        copy_command: "curl -fsSL -o /tmp/antigravity.tar.gz https://storage.googleapis.com/antigravity-public/antigravity-cli/1.6.2-5702762789470208/linux-x64/cli_linux_x64.tar.gz && tar -xzf /tmp/antigravity.tar.gz -C ~/.local/bin",
    },
    Spec {
        id: "opencode",
        name: "OpenCode",
        command: "opencode",
        hint_nl: "De officiele OpenCode 2.6.7.",
        hint_en: "The official OpenCode 2.6.7.",
        command_nl: "Pak de officiele Linux-versie uit in ~/.local/bin.",
        command_en: "Unpack the official Linux build into ~/.local/bin.",
        copy_command: "curl -fsSL -o /tmp/opencode.tar.gz https://github.com/anomalyco/opencode/releases/download/v2.6.7/opencode-linux-x64.tar.gz && tar -xzf /tmp/opencode.tar.gz -C ~/.local/bin",
    },
    Spec {
        id: "qwen",
        name: "Qwen",
        command: "qwen",
        hint_nl: "Qwen Code 0.33.1 via npm (voor Qwen).",
        hint_en: "Qwen Code 0.33.1 through npm (for Qwen).",
        command_nl: "Installeer met npm:",
        command_en: "Install with npm:",
        copy_command: "npm install -g @qwen-code/qwen-code@0.33.1",
    },
];

// Windows instructions: the official Windows builds and npm commands, all in PowerShell.
const WINDOWS_SPECS: &[Spec] = &[
    Spec {
        id: "claude",
        name: "Claude",
        command: "claude-agent-acp",
        hint_nl: "De officiele Claude Agent ACP 0.120.1. Meld je daarna aan met claude auth login.",
        hint_en: "The official Claude Agent ACP 0.120.1. Then sign in with claude auth login.",
        command_nl: "Open PowerShell en pak de officiele Windows-versie uit in %USERPROFILE%\\.local\\bin:",
        command_en: "Open PowerShell and unpack the official Windows build into %USERPROFILE%\\.local\\bin:",
        copy_command: "New-Item -ItemType Directory -Force \"$env:USERPROFILE\\.local\\bin\"|Out-Null; Invoke-WebRequest https://github.com/agentclientprotocol/claude-agent-acp/releases/download/v0.120.1/claude-agent-acp-windows-x64.zip -OutFile \"$env:TEMP\\claude-agent-acp.zip\"; Expand-Archive \"$env:TEMP\\claude-agent-acp.zip\" \"$env:USERPROFILE\\.local\\bin\" -Force; if ([Environment]::GetEnvironmentVariable('Path','User') -notlike \"*$env:USERPROFILE\\.local\\bin*\") { [Environment]::SetEnvironmentVariable('Path',\"$env:USERPROFILE\\.local\\bin;\"+[Environment]::GetEnvironmentVariable('Path','User'),'User') }",
    },
    Spec {
        id: "codex",
        name: "Codex",
        command: "codex-acp",
        hint_nl: "Codex, de Codex CLI en de ACP-adapter via npm. Eerst Node.js 22 LTS (officiele zip), daarna npm.",
        hint_en: "Codex, the Codex CLI and its ACP adapter through npm. First Node.js 22 LTS (official zip), then npm.",
        command_nl: "Open PowerShell en installeer eerst Node in je eigen map en daarna de npm-packages:",
        command_en: "Open PowerShell, install Node in your own folder first and then the npm packages:",
        copy_command: "$n=\"$env:LOCALAPPDATA\\Programs\\node\"; New-Item -ItemType Directory -Force $n|Out-Null; Invoke-WebRequest https://nodejs.org/dist/v22.12.0/node-v22.12.0-win-x64.zip -OutFile \"$env:TEMP\\node.zip\"; Expand-Archive \"$env:TEMP\\node.zip\" \"$env:TEMP\\node\" -Force; Copy-Item \"$env:TEMP\\node\\node-v22.12.0-win-x64\\*\" $n -Recurse -Force; [Environment]::SetEnvironmentVariable('Path',\"$n;$env:APPDATA\\npm;\"+[Environment]::GetEnvironmentVariable('Path','User'),'User'); $env:Path=\"$n;$env:APPDATA\\npm;$env:Path\"; npm install -g @agentclientprotocol/codex-acp@2.18.0 @openai/codex@0.180.0",
    },
    Spec {
        id: "antigravity",
        name: "Antigravity",
        command: "antigravity",
        hint_nl: "Voor Antigravity CLI 1.6.2 is hier geen officiele Windows-build; gebruik Linux of WSL.",
        hint_en: "There is no official Windows build for Antigravity CLI 1.6.2 here; use Linux or WSL.",
        command_nl: "Antigravity CLI is op Windows niet meegeleverd; sla dit programma over of gebruik WSL.",
        command_en: "Antigravity CLI is not provided for Windows; skip this program or use WSL.",
        copy_command: "wsl --install",
    },
    Spec {
        id: "opencode",
        name: "OpenCode",
        command: "opencode",
        hint_nl: "De officiele OpenCode 2.6.7 Windows-versie.",
        hint_en: "The official OpenCode 2.6.7 Windows build.",
        command_nl: "Open PowerShell en pak de officiele Windows-versie uit in %USERPROFILE%\\.local\\bin:",
        command_en: "Open PowerShell and unpack the official Windows build into %USERPROFILE%\\.local\\bin:",
        copy_command: "New-Item -ItemType Directory -Force \"$env:USERPROFILE\\.local\\bin\"|Out-Null; Invoke-WebRequest https://github.com/anomalyco/opencode/releases/download/v2.6.7/opencode-windows-x64.zip -OutFile \"$env:TEMP\\opencode.zip\"; Expand-Archive \"$env:TEMP\\opencode.zip\" \"$env:USERPROFILE\\.local\\bin\" -Force; if ([Environment]::GetEnvironmentVariable('Path','User') -notlike \"*$env:USERPROFILE\\.local\\bin*\") { [Environment]::SetEnvironmentVariable('Path',\"$env:USERPROFILE\\.local\\bin;\"+[Environment]::GetEnvironmentVariable('Path','User'),'User') }",
    },
    Spec {
        id: "qwen",
        name: "Qwen",
        command: "qwen",
        hint_nl: "Qwen Code 0.33.1 via npm (voor Qwen). Eerst Node.js 22 LTS (officiele zip), daarna npm.",
        hint_en: "Qwen Code 0.33.1 through npm (for Qwen). First Node.js 22 LTS (official zip), then npm.",
        command_nl: "Open PowerShell en installeer eerst Node in je eigen map en daarna de npm-package:",
        command_en: "Open PowerShell, install Node in your own folder first and then the npm package:",
        copy_command: "$n=\"$env:LOCALAPPDATA\\Programs\\node\"; New-Item -ItemType Directory -Force $n|Out-Null; Invoke-WebRequest https://nodejs.org/dist/v22.12.0/node-v22.12.0-win-x64.zip -OutFile \"$env:TEMP\\node.zip\"; Expand-Archive \"$env:TEMP\\node.zip\" \"$env:TEMP\\node\" -Force; Copy-Item \"$env:TEMP\\node\\node-v22.12.0-win-x64\\*\" $n -Recurse -Force; [Environment]::SetEnvironmentVariable('Path',\"$n;$env:APPDATA\\npm;\"+[Environment]::GetEnvironmentVariable('Path','User'),'User'); $env:Path=\"$n;$env:APPDATA\\npm;$env:Path\"; npm install -g @qwen-code/qwen-code@0.33.1",
    },
];

// macOS instructions: official Apple Silicon / macOS builds and npm commands.
const MACOS_SPECS: &[Spec] = &[
    Spec {
        id: "claude",
        name: "Claude",
        command: "claude-agent-acp",
        hint_nl: "De officiele Claude Agent ACP 0.120.1. Meld je daarna aan met claude auth login.",
        hint_en: "The official Claude Agent ACP 0.120.1. Then sign in with claude auth login.",
        command_nl: "Pak de officiele macOS-versie (Apple Silicon) uit in ~/.local/bin:",
        command_en: "Unpack the official macOS build (Apple Silicon) into ~/.local/bin:",
        copy_command: "mkdir -p ~/.local/bin && curl -fsSL -o /tmp/claude-agent-acp.zip https://github.com/agentclientprotocol/claude-agent-acp/releases/download/v0.120.1/claude-agent-acp-darwin-arm64.zip && unzip -o /tmp/claude-agent-acp.zip -d ~/.local/bin",
    },
    Spec {
        id: "codex",
        name: "Codex",
        command: "codex-acp",
        hint_nl: "Codex en de ACP-adapter via npm.",
        hint_en: "Codex and its ACP adapter through npm.",
        command_nl: "Installeer met npm:",
        command_en: "Install with npm:",
        copy_command: "npm install -g @agentclientprotocol/codex-acp@2.18.0 @openai/codex@0.180.0",
    },
    Spec {
        id: "antigravity",
        name: "Antigravity",
        command: "antigravity",
        hint_nl: "De Antigravity CLI 1.6.2 (indien al op je Mac geinstalleerd).",
        hint_en: "The Antigravity CLI 1.6.2 (if already installed on your Mac).",
        command_nl: "Installeer de Antigravity CLI via je eigen pakketbron en zorg dat antigravity in PATH staat.",
        command_en: "Install the Antigravity CLI from its official package source and make sure antigravity is in PATH.",
        copy_command: "which antigravity",
    },
    Spec {
        id: "opencode",
        name: "OpenCode",
        command: "opencode",
        hint_nl: "De officiele OpenCode 2.6.7 macOS-versie.",
        hint_en: "The official OpenCode 2.6.7 macOS build.",
        command_nl: "Pak de officiele macOS-versie (Apple Silicon) uit in ~/.local/bin:",
        command_en: "Unpack the official macOS build (Apple Silicon) into ~/.local/bin:",
        copy_command: "mkdir -p ~/.local/bin && curl -fsSL -o /tmp/opencode.zip https://github.com/anomalyco/opencode/releases/download/v2.6.7/opencode-darwin-arm64.zip && unzip -o /tmp/opencode.zip -d ~/.local/bin",
    },
    Spec {
        id: "qwen",
        name: "Qwen",
        command: "qwen",
        hint_nl: "Qwen Code 0.33.1 via npm (voor Qwen).",
        hint_en: "Qwen Code 0.33.1 through npm (for Qwen).",
        command_nl: "Installeer met npm:",
        command_en: "Install with npm:",
        copy_command: "npm install -g @qwen-code/qwen-code@0.33.1",
    },
];

/// Looks in the usual places where user-installed AI programs and node live.
pub fn search_dirs() -> Vec<PathBuf> {
    let out = std::env::var_os("PATH").unwrap_or_default();
    path_dirs(
        &out,
        &config::home_dir(),
        config::appdata_dir().as_deref(),
        config::localappdata_dir().as_deref(),
    )
}

fn windows_user_dirs(
    home: &Path,
    appdata: Option<&Path>,
    localappdata: Option<&Path>,
) -> Vec<PathBuf> {
    let mut dirs = Vec::new();
    if let Some(appdata) = appdata {
        dirs.push(appdata.join("npm"));
        dirs.push(appdata.join("nvm"));
    }
    if let Some(local) = localappdata {
        dirs.push(local.join("Programs"));
        dirs.push(local.join("Programs").join("node"));
        dirs.push(local.join("pnpm"));
        dirs.push(local.join("Yarn").join("bin"));
        dirs.push(local.join("Microsoft").join("WinGet").join("Links"));
    }
    dirs.push(home.join(".local").join("bin"));
    dirs.push(home.join(".bun").join("bin"));
    dirs.push(home.join(".cargo").join("bin"));
    dirs.push(home.join(".volta").join("bin"));
    dirs.push(home.join("scoop").join("shims"));
    dirs
}

pub fn path_dirs(
    raw_path: &std::ffi::OsStr,
    home: &Path,
    appdata: Option<&Path>,
    localappdata: Option<&Path>,
) -> Vec<PathBuf> {
    let mut dirs: Vec<PathBuf> = std::env::split_paths(raw_path).collect();
    if cfg!(windows) {
        dirs.extend(windows_user_dirs(home, appdata, localappdata));
    } else {
        dirs.push(home.join(".local").join("bin"));
        dirs.push(home.join(".npm-global").join("bin"));
        dirs.push(home.join(".npm").join("bin"));
        dirs.push(home.join(".volta").join("bin"));
        dirs.push(home.join(".local").join("bin"));
        dirs.push(home.join(".bun").join("bin"));
        dirs.push(home.join(".cargo").join("bin"));
        dirs.push(home.join(".local").join("share").join("pnpm"));
        dirs.push(home.join(".local").join("share").join("mise").join("shims"));
        dirs.push(
            home.join(".local")
                .join("share")
                .join("fnm")
                .join("aliases")
                .join("default")
                .join("bin"),
        );
        dirs.push(
            home.join(".fnm")
                .join("aliases")
                .join("default")
                .join("bin"),
        );
        for base in [
            home.join(".nvm").join("versions").join("node"),
            home.join(".local")
                .join("share")
                .join("fnm")
                .join("node-versions"),
            home.join(".fnm").join("node-versions"),
        ] {
            if let Ok(entries) = std::fs::read_dir(&base) {
                let mut versions: Vec<PathBuf> = entries.flatten().map(|e| e.path()).collect();
                versions.sort();
                for version in versions.into_iter().rev() {
                    dirs.push(version.join("installation").join("bin"));
                    dirs.push(version.join("bin"));
                }
            }
        }
        dirs.push(PathBuf::from("/usr/local/bin"));
        dirs.push(PathBuf::from("/opt/homebrew/bin"));
    }
    let mut clean: Vec<PathBuf> = Vec::new();
    for dir in dirs {
        if !dir.as_os_str().is_empty() && !clean.contains(&dir) {
            clean.push(dir);
        }
    }
    clean
}

/// PATH with the user's program folders added, for the server and its AI programs.
pub fn search_path() -> OsString {
    std::env::join_paths(search_dirs())
        .unwrap_or_else(|_| std::env::var_os("PATH").unwrap_or_default())
}

fn executable(path: &Path) -> bool {
    if !path.is_file() {
        return false;
    }
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        path.metadata()
            .is_ok_and(|m| m.permissions().mode() & 0o111 != 0)
    }
    #[cfg(not(unix))]
    {
        true
    }
}

/// Looks for a command in PATH, including the usual Windows extensions.
pub fn which(command: &str) -> Option<PathBuf> {
    let names: Vec<String> = if cfg!(windows) {
        ["exe", "cmd", "bat"]
            .into_iter()
            .map(|e| format!("{command}.{e}"))
            .collect()
    } else {
        vec![command.to_string()]
    };
    for dir in search_dirs() {
        for name in &names {
            let candidate = dir.join(name);
            if executable(&candidate) {
                return Some(candidate);
            }
        }
    }
    None
}

/// The six brains that live inside the shielded computer image, under their own names.
pub fn box_programs() -> Vec<ProgramInfo> {
    SPECS
        .iter()
        .map(|spec| ProgramInfo {
            id: spec.id.into(),
            name: spec.name.into(),
            command: spec.command.into(),
            found: true,
            path: spec.command.into(),
            hint_nl: spec.hint_nl.into(),
            hint_en: spec.hint_en.into(),
            command_nl: spec.command_nl.into(),
            command_en: spec.command_en.into(),
            copy_command: spec.copy_command.into(),
        })
        .collect()
}

/// All six AI choices with whether their program is present and how to get it.
pub fn detect() -> Vec<ProgramInfo> {
    let specs = if cfg!(windows) {
        WINDOWS_SPECS
    } else if cfg!(target_os = "macos") {
        MACOS_SPECS
    } else {
        SPECS
    };
    specs
        .iter()
        .map(|spec| {
            let found = which(spec.command);
            ProgramInfo {
                id: spec.id.into(),
                name: spec.name.into(),
                command: spec.command.into(),
                found: found.is_some(),
                path: found
                    .as_ref()
                    .map(|p| p.display().to_string())
                    .unwrap_or_default(),
                hint_nl: spec.hint_nl.into(),
                hint_en: spec.hint_en.into(),
                command_nl: spec.command_nl.into(),
                command_en: spec.command_en.into(),
                copy_command: spec.copy_command.into(),
            }
        })
        .collect()
}

fn path_for<'a>(programs: &'a [ProgramInfo], id: &str, fallback: &'a str) -> &'a str {
    programs
        .iter()
        .find(|p| p.id == id && p.found && !p.path.is_empty())
        .map(|p| p.path.as_str())
        .unwrap_or(fallback)
}

/// Builds the [[brain]] blocks for all programs that were found.
pub fn brains_toml(programs: &[ProgramInfo]) -> String {
    let has = |id: &str| programs.iter().any(|p| p.id == id && p.found);
    let mut out = String::new();
    let mut add = |id: &str, name: &str, command: &str, args: &[&str]| {
        out.push_str("[[brain]]\n");
        out.push_str(&format!("id = {}\n", config::toml_string(id)));
        out.push_str(&format!("name = {}\n", config::toml_string(name)));
        out.push_str(&format!("command = {}\n", config::toml_string(command)));
        if !args.is_empty() {
            let joined: Vec<String> = args.iter().map(|a| config::toml_string(a)).collect();
            out.push_str(&format!("args = [{}]\n", joined.join(", ")));
        }
        out.push('\n');
    };
    if has("claude") {
        add(
            "claude",
            "Claude",
            path_for(programs, "claude", "claude-agent-acp"),
            &[],
        );
    }
    if has("codex") {
        add(
            "codex",
            "Codex",
            path_for(programs, "codex", "codex-acp"),
            &[],
        );
    }
    if has("antigravity") {
        add(
            "antigravity",
            "Antigravity",
            path_for(programs, "antigravity", "antigravity"),
            &["acp"],
        );
    }
    if has("opencode") {
        add(
            "opencode",
            "OpenCode",
            path_for(programs, "opencode", "opencode"),
            &["acp"],
        );
    }
    if has("qwen") {
        add(
            "qwen",
            "Qwen",
            path_for(programs, "qwen", "qwen"),
            &["--acp"],
        );
    }
    out
}

#[derive(Clone, Debug, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct DockerStatus {
    pub available: bool,
    pub image: bool,
    pub detail: String,
    pub explanation_nl: String,
    pub explanation_en: String,
}

impl DockerStatus {
    pub fn explanation(self) -> String {
        if config::dutch() {
            return self.explanation_nl;
        }
        config::translate_message(&self.explanation_en)
            .map(str::to_owned)
            .unwrap_or(self.explanation_en)
    }
}

#[cfg(not(any(windows, target_os = "macos")))]
pub fn docker_command(args: &[&str]) -> Result<String, String> {
    let out = std::process::Command::new("docker")
        .args(args)
        .stdin(std::process::Stdio::null())
        .output()
        .map_err(|e| {
            if e.kind() == std::io::ErrorKind::NotFound {
                config::t("Docker is niet gevonden.", "Docker was not found.").to_string()
            } else {
                e.to_string()
            }
        })?;
    if out.status.success() {
        Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
    } else {
        let why = String::from_utf8_lossy(&out.stderr).trim().to_string();
        Err(if why.is_empty() {
            config::t("Docker werkt niet.", "Docker is not working.").to_string()
        } else {
            why.lines().next().unwrap_or("").to_string()
        })
    }
}

pub fn version() -> &'static str {
    env!("CARGO_PKG_VERSION")
}

pub fn box_image() -> String {
    format!("smidvi-box:{}", version())
}

/// Checks Docker and the box image; shielded mode needs both.
pub fn docker_status() -> DockerStatus {
    let mut status = DockerStatus {
        available: false,
        image: false,
        detail: String::new(),
        explanation_nl: String::new(),
        explanation_en: String::new(),
    };
    #[cfg(windows)]
    {
        status.detail = "Docker Desktop".into();
        status.explanation_nl = "Afgeschermd draaien op Windows is nog niet getest met Docker Desktop en staat daarom uit. Gebruik volledige rechten, of draai Smidvi in Docker op een Linux-computer.".into();
        status.explanation_en = "Shielded mode on Windows has not been tested with Docker Desktop, so it is turned off. Use full rights, or run Smidvi in Docker on a Linux computer.".into();
    }
    #[cfg(target_os = "macos")]
    {
        status.detail = "Docker Desktop".into();
        status.explanation_nl = "Afgeschermd draaien op macOS is nog niet getest met Docker Desktop en staat daarom uit. Gebruik volledige rechten, of draai Smidvi in Docker op een Linux-computer.".into();
        status.explanation_en = "Shielded mode on macOS has not been tested with Docker Desktop, so it is turned off. Use full rights, or run Smidvi in Docker on a Linux computer.".into();
    }
    #[cfg(not(any(windows, target_os = "macos")))]
    match docker_command(&["info", "--format", "{{.ServerVersion}}"]) {
        Ok(version) => {
            status.available = true;
            status.detail = version;
            match docker_command(&["image", "inspect", &box_image()]) {
                Ok(_) => status.image = true,
                Err(why) => {
                    status.detail = why.clone();
                    status.explanation_nl = format!(
                        "Docker werkt, maar het afgeschermde computerimage {} ontbreekt. Kies Afgeschermd klaarzetten om het te bouwen.",
                        box_image()
                    );
                    status.explanation_en = format!(
                        "Docker works, but the shielded computer image {} is missing. Choose Prepare shielded mode to build it.",
                        box_image()
                    );
                }
            }
        }
        Err(why) => {
            status.detail = why;
            status.explanation_nl = "Docker is niet gevonden of de Docker-dienst draait niet. Installeer Docker (bijvoorbeeld sudo pacman -S docker) en start de dienst. Kies anders volledige rechten.".into();
            status.explanation_en = "Docker was not found or its service is not running. Install Docker (for example sudo pacman -S docker) and start the service. Otherwise choose full rights.".into();
        }
    }
    status
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn windows_installation_help_uses_windows_commands() {
        let find = |id: &str| WINDOWS_SPECS.iter().find(|s| s.id == id).unwrap();
        for id in ["claude", "opencode"] {
            let c = find(id).copy_command;
            assert!(c.contains("Expand-Archive") && c.contains("windows-x64.zip"));
            assert!(c.contains(".local\\bin"));
            assert!(!c.contains("/tmp"));
            assert!(!c.contains("tar -xzf"));
        }
        for id in ["codex", "qwen"] {
            let spec = find(id);
            assert!(spec.copy_command.contains("node-v22.12.0-win-x64.zip"));
            assert!(spec.copy_command.contains("npm install -g"));
            assert!(spec.hint_en.contains("Node.js 22 LTS"));
        }
        assert!(
            find("antigravity")
                .hint_en
                .contains("no official Windows build")
        );
    }

    #[test]
    fn macos_installation_help_uses_macos_commands() {
        let find = |id: &str| MACOS_SPECS.iter().find(|s| s.id == id).unwrap();
        assert!(find("claude").copy_command.contains("darwin-arm64.zip"));
        assert!(find("opencode").copy_command.contains("darwin-arm64.zip"));
        assert!(find("codex").copy_command.contains("npm install -g"));
        assert!(find("qwen").copy_command.contains("npm install -g"));
    }

    #[test]
    fn user_program_folders_are_in_the_search_path() {
        let home = Path::new("/home/tester");
        let dirs = path_dirs(std::ffi::OsStr::new("/usr/bin"), home, None, None);
        let win = windows_user_dirs(
            home,
            Some(Path::new("/home/tester/.config")),
            Some(Path::new("/home/tester/.local/share")),
        );
        assert!(win.contains(&PathBuf::from("/home/tester/.local/share/Programs/node")));
        assert!(win.contains(&PathBuf::from("/home/tester/.config/npm")));
        assert!(dirs.contains(&PathBuf::from("/usr/bin")));
        assert!(dirs.contains(&PathBuf::from("/home/tester/.local/bin")));
        assert!(dirs.contains(&PathBuf::from("/home/tester/.volta/bin")));
        assert!(dirs.contains(&PathBuf::from("/home/tester/.cargo/bin")));
        assert!(dirs.contains(&PathBuf::from("/home/tester/.bun/bin")));
        assert!(dirs.contains(&PathBuf::from("/home/tester/.npm-global/bin")));
        assert!(!box_image().is_empty());
        assert!(box_image().ends_with(env!("CARGO_PKG_VERSION")));
    }
}
