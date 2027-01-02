//! Safe in-app updates for the Smidvi desktop app.
//!
//! The updater downloads the release package and SHA256SUMS over HTTPS, verifies the
//! checksum itself before anything is installed, then hands the verified package to
//! the normal installer and starts Smidvi again. The existing user data is untouched.

use std::fs::{self, File, OpenOptions};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use tauri::AppHandle;

const RELEASE_URL: &str = "https://api.github.com/repos/Muirvik/smidvi/releases/latest";
const MAX_MANIFEST: u64 = 512 * 1024;
const MAX_SUMS: u64 = 64 * 1024;
const MAX_PACKAGE: u64 = 512 * 1024 * 1024;

/// The state that the desktop shell pushes to the Updates page.
#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct UpdateSnapshot {
    pub phase: String,
    pub version: String,
    pub percent: Option<u8>,
    pub detail: String,
}

pub fn snapshot(
    phase: &str,
    version: impl Into<String>,
    percent: Option<u8>,
    detail: impl Into<String>,
) -> UpdateSnapshot {
    UpdateSnapshot {
        phase: phase.into(),
        version: version.into(),
        percent,
        detail: detail.into(),
    }
}

/// Which installation method this copy of the app can update safely by itself.
/// An empty value means the app shows the release page instead of starting an install.
pub fn self_update_kind() -> &'static str {
    #[cfg(windows)]
    {
        "windows"
    }
    #[cfg(target_os = "linux")]
    {
        if arch_eligible() { "arch" } else { "" }
    }
    #[cfg(target_os = "macos")]
    {
        if macos_app_bundle().is_some() {
            if cfg!(target_arch = "aarch64") {
                "macos-arm64"
            } else {
                "macos-x64"
            }
        } else {
            ""
        }
    }
    #[cfg(not(any(windows, target_os = "linux", target_os = "macos")))]
    {
        ""
    }
}

#[cfg(any(target_os = "macos", test))]
fn bundle_from_exe(exe: &Path) -> Option<PathBuf> {
    let macos = exe.parent()?;
    if macos.file_name()?.to_str()? != "MacOS" {
        return None;
    }
    let contents = macos.parent()?;
    if contents.file_name()?.to_str()? != "Contents" {
        return None;
    }
    let app = contents.parent()?;
    let name = app.file_name()?.to_str()?;
    if !name.ends_with(".app") {
        return None;
    }
    if app.starts_with("/Volumes/") {
        return None;
    }
    Some(app.to_path_buf())
}

#[cfg(target_os = "macos")]
fn macos_app_bundle() -> Option<PathBuf> {
    let exe = std::env::current_exe().ok()?;
    let app = bundle_from_exe(&exe)?;
    let parent = app.parent()?;
    let probe = parent.join(format!(".smidvi-write-check-{}", std::process::id()));
    let writable = OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(&probe)
        .is_ok();
    if writable {
        let _ = fs::remove_file(&probe);
        Some(app)
    } else {
        None
    }
}

#[cfg(target_os = "linux")]
fn arch_eligible() -> bool {
    let Ok(exe) = std::env::current_exe() else {
        return false;
    };
    let installed = std::fs::canonicalize("/usr/bin/smidvi-desktop")
        .ok()
        .is_some_and(|p| p == exe);
    installed
        && Path::new("/usr/share/smidvi/web/index.html").is_file()
        && in_path("pacman")
        && in_path("pkexec")
}

#[cfg(target_os = "linux")]
fn in_path(name: &str) -> bool {
    std::env::var_os("PATH").is_some_and(|paths| {
        std::env::split_paths(&paths).any(|dir| {
            let p = dir.join(name);
            p.is_file()
        })
    })
}

/// Four numbers plus a release revision: `0.3.1-r2` and `0.3.1-linux.2` come after `0.3.1`.
fn version_parts(text: &str) -> Vec<u64> {
    let raw = text.trim().trim_start_matches('v');
    let raw = raw.split('+').next().unwrap_or("");
    let (main, extra) = raw.split_once('-').unwrap_or((raw, ""));
    let mut parts: Vec<u64> = main
        .split('.')
        .take(4)
        .map(|p| p.parse::<u64>().unwrap_or(0))
        .collect();
    parts.resize(4, 0);
    parts.push(revision(extra));
    parts
}

fn revision(extra: &str) -> u64 {
    let digits: String = extra
        .chars()
        .rev()
        .take_while(char::is_ascii_digit)
        .collect::<Vec<_>>()
        .into_iter()
        .rev()
        .collect();
    digits.parse().unwrap_or(0)
}

pub fn compare(latest: &str, current: &str) -> bool {
    let latest = latest.trim().trim_start_matches('v');
    if latest.is_empty() || !latest.chars().next().is_some_and(|c| c.is_ascii_digit()) {
        return false;
    }
    version_parts(latest) > version_parts(current)
}

fn safe_url(raw: &str) -> Result<String, String> {
    let url = url::Url::parse(raw).map_err(|_| "update address is not valid".to_string())?;
    if !url.username().is_empty() || url.password().is_some() {
        return Err("update address must not contain credentials".into());
    }
    let host = url.host_str().ok_or("update address has no host")?;
    match url.scheme() {
        "https" => {}
        "http" if host == "127.0.0.1" || host == "localhost" => {}
        _ => return Err("update address must be https".into()),
    }
    if raw.contains(char::is_control) {
        return Err("update address is not valid".into());
    }
    Ok(url.to_string())
}

fn update_source() -> String {
    std::env::var("SMIDVI_DESKTOP_UPDATE_URL")
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
        .unwrap_or_else(|| RELEASE_URL.into())
}

/// A fresh private folder for this one update. Never reuse a fixed path in /tmp.
fn create_private_dir() -> Result<PathBuf, String> {
    let base = std::env::temp_dir();
    let pid = std::process::id();
    for attempt in 0..32u32 {
        let nanos = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos())
            .unwrap_or(0);
        let dir = base.join(format!("smidvi-update-{pid}-{nanos:x}-{attempt}"));
        let created = {
            #[cfg(unix)]
            {
                use std::os::unix::fs::DirBuilderExt;
                fs::DirBuilder::new().mode(0o700).create(&dir)
            }
            #[cfg(not(unix))]
            {
                fs::create_dir(&dir)
            }
        };
        match created {
            Ok(()) => {
                let meta = fs::symlink_metadata(&dir)
                    .map_err(|e| format!("update folder could not be checked: {e}"))?;
                if meta.file_type().is_symlink() || !meta.is_dir() {
                    let _ = fs::remove_dir_all(&dir);
                    return Err("update folder is not a private directory".into());
                }
                #[cfg(unix)]
                {
                    use std::os::unix::fs::PermissionsExt;
                    if let Err(e) = fs::set_permissions(&dir, fs::Permissions::from_mode(0o700)) {
                        let _ = fs::remove_dir_all(&dir);
                        return Err(format!("update folder could not be secured: {e}"));
                    }
                    let mode = fs::symlink_metadata(&dir)
                        .map(|m| m.permissions().mode() & 0o777)
                        .unwrap_or(0);
                    if mode != 0o700 {
                        let _ = fs::remove_dir_all(&dir);
                        return Err("update folder permissions are not private".into());
                    }
                }
                return Ok(dir);
            }
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(format!("could not create update folder: {e}")),
        }
    }
    Err("could not create a unique update folder".into())
}

fn write_private_file(path: &Path, content: &str, mode: u32) -> Result<(), String> {
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(mode);
    }
    let mut file = options
        .open(path)
        .map_err(|e| format!("{}: {e}", path.display()))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        file.set_permissions(fs::Permissions::from_mode(mode))
            .map_err(|e| format!("update file could not be secured: {e}"))?;
    }
    #[cfg(not(unix))]
    let _ = mode;
    file.write_all(content.as_bytes())
        .map_err(|e| format!("{}: {e}", path.display()))?;
    file.flush().map_err(|e| format!("{}: {e}", path.display()))
}

struct Asset {
    name: String,
    url: String,
    size: Option<u64>,
}

struct Release {
    tag: String,
    assets: Vec<Asset>,
}

fn valid_asset_name(name: &str) -> bool {
    !name.is_empty()
        && name.len() <= 160
        && !name.contains("..")
        && name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | '_' | '+'))
}

fn parse_release(body: &[u8]) -> Result<Release, String> {
    let value: serde_json::Value = serde_json::from_slice(body)
        .map_err(|_| "update server returned invalid JSON".to_string())?;
    let tag = value["tag_name"]
        .as_str()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or("update response has no version")?
        .trim_start_matches('v')
        .to_string();
    if tag.len() > 60
        || !tag.chars().next().is_some_and(|c| c.is_ascii_digit())
        || tag.chars().any(char::is_control)
    {
        return Err("update version is not valid".into());
    }
    let mut assets = Vec::new();
    if let Some(list) = value["assets"].as_array() {
        for item in list {
            let name = item["name"].as_str().unwrap_or("").trim();
            let url = item["browser_download_url"].as_str().unwrap_or("").trim();
            if !valid_asset_name(name) || url.is_empty() {
                continue;
            }
            assets.push(Asset {
                name: name.to_string(),
                url: url.to_string(),
                size: item["size"].as_u64(),
            });
        }
    }
    Ok(Release { tag, assets })
}

fn pick_asset<'a>(release: &'a Release, kind: &str) -> Result<(&'a Asset, &'a Asset), String> {
    let sums = release
        .assets
        .iter()
        .find(|a| a.name == "SHA256SUMS")
        .ok_or("release has no SHA256SUMS")?;
    let exact: Vec<&Asset> = release
        .assets
        .iter()
        .filter(|a| match kind {
            "windows" => a.name == format!("SmidviSetup-{}.exe", release.tag),
            "arch" => {
                a.name
                    .starts_with(&format!("smidvi-desktop-{}-", release.tag))
                    && a.name.ends_with(".pkg.tar.zst")
            }
            "macos-arm64" => a.name == format!("Smidvi-{}-arm64.dmg", release.tag),
            "macos-x64" => a.name == format!("Smidvi-{}-x64.dmg", release.tag),
            _ => false,
        })
        .collect();
    match exact.len() {
        1 => Ok((exact[0], sums)),
        0 => Err(format!(
            "release {} has no package for this platform",
            release.tag
        )),
        _ => Err("release has more than one package for this platform".into()),
    }
}

fn http_agent(api: bool) -> Result<ureq::Agent, String> {
    let connector = ureq::native_tls::TlsConnector::new()
        .map_err(|e| format!("could not prepare secure connection: {e}"))?;
    let builder = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(8))
        .timeout_read(Duration::from_secs(30))
        .timeout_write(Duration::from_secs(15))
        .redirects(0)
        .tls_connector(std::sync::Arc::new(connector));
    Ok(if api {
        builder.timeout(Duration::from_secs(20)).build()
    } else {
        builder.build()
    })
}

fn open_url(
    agent: &ureq::Agent,
    raw: &str,
    accept: &str,
    what: &str,
) -> Result<ureq::Response, String> {
    let mut current = safe_url(raw)?;
    for hop in 0..=5 {
        let response = agent
            .get(&current)
            .set("Accept", accept)
            .set(
                "User-Agent",
                concat!("smidvi-desktop/", env!("CARGO_PKG_VERSION")),
            )
            .call()
            .map_err(|e| format!("{what} failed: {e}"))?;
        let status = response.status();
        if (300..400).contains(&status) {
            if hop == 5 {
                return Err(format!("{what} has too many redirects"));
            }
            let location = response
                .header("location")
                .ok_or_else(|| format!("{what} redirect has no location"))?;
            let base =
                url::Url::parse(&current).map_err(|_| format!("{what} address is not valid"))?;
            let next = base
                .join(location)
                .map_err(|_| format!("{what} redirect is not valid"))?;
            current = safe_url(next.as_str())
                .map_err(|_| format!("{what} redirected to an unsafe address"))?;
            continue;
        }
        if !(200..300).contains(&status) {
            return Err(format!("{what} server answered {status}"));
        }
        return Ok(response);
    }
    Err(format!("{what} has too many redirects"))
}

fn read_capped(reader: impl Read, max: u64) -> Result<Vec<u8>, String> {
    let mut data = Vec::new();
    reader
        .take(max + 1)
        .read_to_end(&mut data)
        .map_err(|e| format!("could not read update response: {e}"))?;
    if data.len() as u64 > max {
        return Err("update response is too large".into());
    }
    Ok(data)
}

fn fetch_release(source: &str) -> Result<Release, String> {
    let agent = http_agent(true)?;
    let response = open_url(
        &agent,
        source,
        "application/vnd.github+json",
        "update check",
    )?;
    let body = read_capped(response.into_reader(), MAX_MANIFEST)?;
    parse_release(&body)
}

fn download(
    url: &str,
    path: &Path,
    max: u64,
    progress: &mut dyn FnMut(u64, Option<u64>),
) -> Result<u64, String> {
    let agent = http_agent(false)?;
    let response = open_url(&agent, url, "application/octet-stream", "download")?;
    let total = response
        .header("content-length")
        .and_then(|v| v.trim().parse::<u64>().ok());
    if total.is_some_and(|t| t > max) {
        return Err("download is too large".into());
    }
    let part = path.with_extension("part");
    let mut options = OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.mode(0o600);
    }
    let mut file = options
        .open(&part)
        .map_err(|e| format!("{}: {e}", part.display()))?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        if let Err(e) = file.set_permissions(fs::Permissions::from_mode(0o600)) {
            drop(file);
            let _ = fs::remove_file(&part);
            return Err(format!("could not secure download: {e}"));
        }
    }
    let mut reader = response.into_reader();
    let mut buf = [0u8; 64 * 1024];
    let mut got = 0u64;
    loop {
        let n = match reader.read(&mut buf) {
            Ok(0) => break,
            Ok(n) => n,
            Err(e) => {
                drop(file);
                let _ = fs::remove_file(&part);
                return Err(format!("download failed: {e}"));
            }
        };
        got += n as u64;
        if got > max {
            drop(file);
            let _ = fs::remove_file(&part);
            return Err("download is too large".into());
        }
        if let Err(e) = file.write_all(&buf[..n]) {
            drop(file);
            let _ = fs::remove_file(&part);
            return Err(format!("could not save download: {e}"));
        }
        progress(got, total);
    }
    if let Err(e) = file.flush() {
        drop(file);
        let _ = fs::remove_file(&part);
        return Err(format!("could not save download: {e}"));
    }
    drop(file);
    if let Err(e) = fs::rename(&part, path) {
        let _ = fs::remove_file(&part);
        return Err(format!("{}: {e}", path.display()));
    }
    Ok(got)
}

pub fn sha256_file(path: &Path) -> Result<String, String> {
    let mut file = File::open(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut hasher = Sha256::new();
    let mut buf = [0u8; 64 * 1024];
    loop {
        let n = file.read(&mut buf).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
    }
    Ok(hex::encode(hasher.finalize()))
}

pub fn expected_hash(sums: &str, name: &str) -> Result<String, String> {
    for line in sums.lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let mut parts = line.split_whitespace();
        let Some(hash) = parts.next() else { continue };
        let Some(file) = parts.next() else { continue };
        let file = file.trim_start_matches('*');
        if file == name && hash.len() == 64 && hash.chars().all(|c| c.is_ascii_hexdigit()) {
            return Ok(hash.to_ascii_lowercase());
        }
    }
    Err(format!("checksum for {name} is missing"))
}

pub struct Prepared {
    pub version: String,
    pub package: PathBuf,
    pub dir: PathBuf,
}

impl Prepared {
    fn cleanup(&self) {
        let _ = fs::remove_dir_all(&self.dir);
    }
}

/// Checks the release, downloads the right package and verifies its SHA-256 checksum.
/// Nothing is executed here.
pub fn prepare<F>(source: &str, kind: &str, emit: F) -> Result<Option<Prepared>, String>
where
    F: FnMut(UpdateSnapshot),
{
    let dir = create_private_dir()?;
    match prepare_with_dir_for(source, kind, env!("CARGO_PKG_VERSION"), &dir, emit) {
        Ok(Some(prepared)) => Ok(Some(prepared)),
        Ok(None) => {
            let _ = fs::remove_dir_all(&dir);
            Ok(None)
        }
        Err(err) => {
            let _ = fs::remove_dir_all(&dir);
            Err(err)
        }
    }
}

#[cfg(test)]
fn prepare_with_dir<F>(
    source: &str,
    kind: &str,
    dir: &Path,
    emit: F,
) -> Result<Option<Prepared>, String>
where
    F: FnMut(UpdateSnapshot),
{
    prepare_with_dir_for(source, kind, env!("CARGO_PKG_VERSION"), dir, emit)
}

fn prepare_with_dir_for<F>(
    source: &str,
    kind: &str,
    current: &str,
    dir: &Path,
    mut emit: F,
) -> Result<Option<Prepared>, String>
where
    F: FnMut(UpdateSnapshot),
{
    emit(snapshot("checking", "", None, ""));
    let release = fetch_release(source)?;
    let latest = release.tag.clone();
    if !compare(&latest, current) {
        emit(snapshot("uptodate", &latest, None, ""));
        return Ok(None);
    }
    // Publish the actual target before requesting checksums or package bytes.
    emit(snapshot("checking", &latest, None, ""));
    let (package, sums) = pick_asset(&release, kind)?;
    let sums_path = dir.join("SHA256SUMS");
    download(&sums.url, &sums_path, MAX_SUMS, &mut |_, _| {})?;
    let sums_text = fs::read_to_string(&sums_path).map_err(|e| format!("checksum file: {e}"))?;
    let expected = expected_hash(&sums_text, &package.name)?;

    let package_path = dir.join(&package.name);
    if package_path.exists() {
        return Err("download target already exists".into());
    }
    emit(snapshot("downloading", &latest, Some(0), &package.name));
    let mut last_percent = u8::MAX;
    let total = package.size;
    download(
        &package.url,
        &package_path,
        MAX_PACKAGE,
        &mut |got, http_total| {
            let total = http_total.or(total).filter(|t| *t > 0);
            if let Some(total) = total {
                let percent = ((got.saturating_mul(100) / total).min(99)) as u8;
                if percent != last_percent {
                    last_percent = percent;
                    emit(snapshot(
                        "downloading",
                        &latest,
                        Some(percent),
                        &package.name,
                    ));
                }
            }
        },
    )?;

    emit(snapshot("verifying", &latest, None, &package.name));
    let actual = sha256_file(&package_path)?;
    if !actual.eq_ignore_ascii_case(&expected) {
        let _ = fs::remove_file(&package_path);
        return Err("the downloaded file did not match SHA256SUMS".into());
    }
    Ok(Some(Prepared {
        version: latest,
        package: package_path,
        dir: dir.to_path_buf(),
    }))
}

#[cfg(windows)]
fn ps_quote(path: &Path) -> String {
    format!("'{}'", path.to_string_lossy().replace('\'', "''"))
}

#[cfg(windows)]
fn powershell() -> PathBuf {
    for base in [std::env::var_os("SystemRoot"), std::env::var_os("WINDIR")] {
        if let Some(base) = base {
            let path = PathBuf::from(base)
                .join("System32")
                .join("WindowsPowerShell")
                .join("v1.0")
                .join("powershell.exe");
            if path.is_file() {
                return path;
            }
        }
    }
    PathBuf::from("powershell.exe")
}

#[cfg(windows)]
fn install_windows(
    prepared: &Prepared,
    emit: &mut dyn FnMut(UpdateSnapshot),
) -> Result<(), String> {
    use std::os::windows::process::CommandExt;
    let dir = &prepared.dir;
    let script_path = dir.join("smidvi-update.ps1");
    let log_path = dir.join("update.log");
    let restart = std::env::current_exe().map_err(|e| format!("current executable: {e}"))?;
    let pid = std::process::id();
    let script = format!(
        "$ErrorActionPreference = 'Stop'\r\n\
$log = {log}\r\n\
$install = $true\r\n\
try {{\r\n\
  $p = Get-Process -Id {pid} -ErrorAction SilentlyContinue\r\n\
  if ($p) {{\r\n\
    if (-not $p.WaitForExit(60000)) {{\r\n\
      \"Smidvi did not exit within 60 seconds; installer skipped.\" | Add-Content -LiteralPath $log\r\n\
      $install = $false\r\n\
    }}\r\n\
  }}\r\n\
  if ($install) {{\r\n\
    Start-Sleep -Milliseconds 700\r\n\
    $r = Start-Process -FilePath {installer} -ArgumentList '/S' -Wait -PassThru\r\n\
    \"installer exit $($r.ExitCode)\" | Add-Content -LiteralPath $log\r\n\
  }}\r\n\
}} catch {{ $_ | Out-String | Add-Content -LiteralPath $log }}\r\n\
try {{ Start-Process -FilePath {restart} }} catch {{ $_ | Out-String | Add-Content -LiteralPath $log }}\r\n\
Remove-Item -LiteralPath {installer} -Force -ErrorAction SilentlyContinue\r\n\
Remove-Item -LiteralPath $MyInvocation.MyCommand.Path -Force -ErrorAction SilentlyContinue\r\n",
        log = ps_quote(&log_path),
        installer = ps_quote(&prepared.package),
        restart = ps_quote(&restart),
    );
    write_private_file(&script_path, &script, 0o600)?;
    emit(snapshot(
        "installing",
        &prepared.version,
        None,
        prepared.package.to_string_lossy().to_string(),
    ));
    Command::new(powershell())
        .args([
            "-NoProfile",
            "-WindowStyle",
            "Hidden",
            "-ExecutionPolicy",
            "Bypass",
            "-File",
        ])
        .arg(&script_path)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .creation_flags(0x0800_0000 | 0x0000_0200)
        .spawn()
        .map_err(|e| format!("could not start the installer: {e}"))?;
    Ok(())
}

#[cfg(any(target_os = "linux", target_os = "macos"))]
fn sh_quote(text: &str) -> String {
    format!("'{}'", text.replace('\'', "'\\''"))
}

#[cfg(target_os = "linux")]
fn install_arch(prepared: &Prepared, emit: &mut dyn FnMut(UpdateSnapshot)) -> Result<(), String> {
    let dir = &prepared.dir;
    let script_path = dir.join("smidvi-update.sh");
    let log_path = dir.join("update.log");
    let pkg = prepared.package.to_string_lossy();
    let pid = std::process::id();
    let script = format!(
        "#!/bin/sh\n\
log={log}\n\
pkg={pkg}\n\
i=0\n\
while kill -0 {pid} 2>/dev/null; do\n\
  i=$((i + 1))\n\
  if [ \"$i\" -ge 300 ]; then\n\
    echo \"Smidvi did not exit within 60 seconds; installer skipped.\" >>\"$log\"\n\
    exit 1\n\
  fi\n\
  sleep 0.2\n\
done\n\
sleep 0.5\n\
pkexec pacman -U --noconfirm \"$pkg\" >>\"$log\" 2>&1\n\
rc=$?\n\
echo \"pacman exit $rc\" >>\"$log\"\n\
if [ \"$rc\" -eq 0 ]; then rm -f \"$pkg\"; fi\n\
if [ -x /usr/bin/smidvi-desktop ]; then\n\
  nohup /usr/bin/smidvi-desktop >/dev/null 2>&1 &\n\
else\n\
  nohup smidvi-desktop >/dev/null 2>&1 &\n\
fi\n\
rm -f {script}\n\
exit \"$rc\"\n",
        log = sh_quote(&log_path.to_string_lossy()),
        pkg = sh_quote(&pkg),
        pid = pid,
        script = sh_quote(&script_path.to_string_lossy()),
    );
    write_private_file(&script_path, &script, 0o700)?;
    emit(snapshot(
        "installing",
        &prepared.version,
        None,
        prepared.package.to_string_lossy().to_string(),
    ));
    Command::new("/bin/sh")
        .arg(&script_path)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("could not start the installer: {e}"))?;
    Ok(())
}

#[cfg(target_os = "macos")]
fn install_macos(prepared: &Prepared, emit: &mut dyn FnMut(UpdateSnapshot)) -> Result<(), String> {
    let app_bundle = macos_app_bundle()
        .ok_or_else(|| "automatic updates require an installed Smidvi.app".to_string())?;
    let dir = &prepared.dir;
    let script_path = dir.join("smidvi-update.sh");
    let log_path = dir.join("update.log");
    let mount_path = dir.join("mnt");
    let pkg = prepared.package.to_string_lossy();
    let app_str = app_bundle.to_string_lossy();
    let backup_str = format!("{app_str}.old");
    let pid = std::process::id();
    let script = format!(
        "#!/bin/sh\n\
log={log}\n\
pkg={pkg}\n\
mnt={mnt}\n\
app={app}\n\
bak={bak}\n\
i=0\n\
while kill -0 {pid} 2>/dev/null; do\n\
  i=$((i + 1))\n\
  if [ \"$i\" -ge 300 ]; then\n\
    echo \"Smidvi did not exit within 60 seconds; installer skipped.\" >>\"$log\"\n\
    exit 1\n\
  fi\n\
  sleep 0.2\n\
done\n\
sleep 0.5\n\
mkdir -p \"$mnt\"\n\
rc=1\n\
if /usr/bin/hdiutil attach -nobrowse -readonly -mountpoint \"$mnt\" \"$pkg\" >>\"$log\" 2>&1; then\n\
  if [ -d \"$mnt/Smidvi.app\" ]; then\n\
    rm -rf \"$bak\"\n\
    if mv \"$app\" \"$bak\" >>\"$log\" 2>&1; then\n\
      if /usr/bin/ditto \"$mnt/Smidvi.app\" \"$app\" >>\"$log\" 2>&1; then\n\
        rm -rf \"$bak\"\n\
        rc=0\n\
      else\n\
        rm -rf \"$app\"\n\
        mv \"$bak\" \"$app\" >>\"$log\" 2>&1\n\
      fi\n\
    fi\n\
  else\n\
    echo \"Smidvi.app missing in disk image\" >>\"$log\"\n\
  fi\n\
  /usr/bin/hdiutil detach \"$mnt\" -quiet >>\"$log\" 2>&1 || true\n\
fi\n\
echo \"macos update exit $rc\" >>\"$log\"\n\
if [ \"$rc\" -eq 0 ]; then rm -f \"$pkg\"; fi\n\
/usr/bin/open -a \"$app\" >>\"$log\" 2>&1 || true\n\
rm -f {script}\n\
exit \"$rc\"\n",
        log = sh_quote(&log_path.to_string_lossy()),
        pkg = sh_quote(&pkg),
        mnt = sh_quote(&mount_path.to_string_lossy()),
        app = sh_quote(&app_str),
        bak = sh_quote(&backup_str),
        pid = pid,
        script = sh_quote(&script_path.to_string_lossy()),
    );
    write_private_file(&script_path, &script, 0o700)?;
    emit(snapshot(
        "installing",
        &prepared.version,
        None,
        prepared.package.to_string_lossy().to_string(),
    ));
    Command::new("/bin/sh")
        .arg(&script_path)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|e| format!("could not start the installer: {e}"))?;
    Ok(())
}

fn install(
    app: &AppHandle,
    kind: &str,
    prepared: &Prepared,
    emit: &mut dyn FnMut(UpdateSnapshot),
) -> Result<(), String> {
    let _ = app;
    #[cfg(windows)]
    if kind == "windows" {
        return install_windows(prepared, emit);
    }
    #[cfg(target_os = "linux")]
    if kind == "arch" {
        return install_arch(prepared, emit);
    }
    #[cfg(target_os = "macos")]
    if matches!(kind, "macos-arm64" | "macos-x64") {
        return install_macos(prepared, emit);
    }
    Err("automatic updates are not available for this installation".into())
}

pub fn run<F>(app: &AppHandle, kind: &str, mut emit: F) -> Result<(), String>
where
    F: FnMut(UpdateSnapshot),
{
    if kind.is_empty() {
        return Err("automatic updates are not available for this installation".into());
    }
    let source = update_source();
    let prepared = prepare(&source, kind, &mut emit)?;
    let Some(prepared) = prepared else {
        return Ok(());
    };
    if let Err(err) = install(app, kind, &prepared, &mut emit) {
        prepared.cleanup();
        return Err(err);
    }
    emit(snapshot("restarting", &prepared.version, None, ""));
    std::thread::sleep(Duration::from_millis(1500));
    crate::quit_app(app);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use std::net::TcpListener;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicUsize, Ordering};

    #[test]
    fn versions_compare_and_revisions_count() {
        assert!(compare("0.4.0", "0.3.2"));
        assert!(compare("v0.3.10", "0.3.9"));
        assert!(compare("v0.3.1-r2", "0.3.1"));
        assert!(compare("0.3.1-linux.2", "0.3.1-linux.1"));
        assert!(compare("0.3.2", "0.3.1-r9"));
        assert!(!compare("0.3.1-r2", "0.3.1-r2"));
        assert!(!compare("0.3.1", "0.3.1-r2"));
        assert!(!compare("0.3.1-beta", "0.3.1"));
        assert!(!compare("", "0.3.2"));
        assert!(!compare("nonsense", "0.3.2"));
    }

    #[test]
    fn urls_are_strict() {
        assert!(safe_url(RELEASE_URL).is_ok());
        assert!(safe_url("http://127.0.0.1:8080/latest.json").is_ok());
        assert!(safe_url("http://example.com/latest.json").is_err());
        assert!(safe_url("https://user:pw@example.com/latest.json").is_err());
        assert!(safe_url("file:///etc/passwd").is_err());
    }

    #[test]
    fn checksum_list_is_parsed_strictly() {
        let a = "aabbccdd".repeat(8);
        let b = "eeff0011".repeat(8);
        let sums =
            format!("{a}  SmidviSetup-0.3.2.exe\n{b} *smidvi-desktop-0.3.2-1-x86_64.pkg.tar.zst\n");
        assert_eq!(expected_hash(&sums, "SmidviSetup-0.3.2.exe").unwrap(), a);
        assert_eq!(
            expected_hash(&sums, "smidvi-desktop-0.3.2-1-x86_64.pkg.tar.zst").unwrap(),
            b
        );
        assert!(expected_hash(&sums, "other.exe").is_err());
        assert!(expected_hash("zzzz  file\n", "file").is_err());
    }

    #[test]
    fn releases_pick_the_right_package_per_platform() {
        let body = br#"{
            "tag_name":"v0.3.2",
            "assets":[
                {"name":"SmidviSetup-0.3.2.exe","browser_download_url":"https://github.com/Muirvik/smidvi/releases/download/v0.3.2/SmidviSetup-0.3.2.exe","size":10},
                {"name":"smidvi-desktop-0.3.2-1-x86_64.pkg.tar.zst","browser_download_url":"https://github.com/Muirvik/smidvi/releases/download/v0.3.2/smidvi-desktop-0.3.2-1-x86_64.pkg.tar.zst","size":12},
                {"name":"Smidvi-0.3.2-arm64.dmg","browser_download_url":"https://github.com/Muirvik/smidvi/releases/download/v0.3.2/Smidvi-0.3.2-arm64.dmg","size":14},
                {"name":"SHA256SUMS","browser_download_url":"https://github.com/Muirvik/smidvi/releases/download/v0.3.2/SHA256SUMS","size":2}
            ]
        }"#;
        let release = parse_release(body).unwrap();
        let (win, sums) = pick_asset(&release, "windows").unwrap();
        assert_eq!(win.name, "SmidviSetup-0.3.2.exe");
        assert_eq!(sums.name, "SHA256SUMS");
        let (arch, _) = pick_asset(&release, "arch").unwrap();
        assert_eq!(arch.name, "smidvi-desktop-0.3.2-1-x86_64.pkg.tar.zst");
        let (mac, _) = pick_asset(&release, "macos-arm64").unwrap();
        assert_eq!(mac.name, "Smidvi-0.3.2-arm64.dmg");
        assert!(pick_asset(&release, "macos-x64").is_err());
        assert_eq!(
            bundle_from_exe(Path::new(
                "/Applications/Smidvi.app/Contents/MacOS/smidvi-desktop"
            )),
            Some(PathBuf::from("/Applications/Smidvi.app"))
        );
        assert_eq!(
            bundle_from_exe(Path::new(
                "/Volumes/Smidvi/Smidvi.app/Contents/MacOS/smidvi-desktop"
            )),
            None
        );
        assert!(parse_release(br#"{"tag_name":"x/y","assets":[]}"#).is_err());
        let wrong = parse_release(
            br#"{"tag_name":"v0.3.4","assets":[
                {"name":"SmidviSetup-0.3.2.exe","browser_download_url":"https://github.com/Muirvik/smidvi/releases/download/v0.3.4/SmidviSetup-0.3.2.exe","size":10},
                {"name":"SHA256SUMS","browser_download_url":"https://github.com/Muirvik/smidvi/releases/download/v0.3.4/SHA256SUMS","size":2}
            ]}"#,
        )
        .unwrap();
        assert!(pick_asset(&wrong, "windows").is_err());
    }

    #[test]
    fn downloads_and_verifies_against_a_local_mirror() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let package = b"pretend update package bytes".to_vec();
        let hash = {
            let mut h = Sha256::new();
            h.update(&package);
            hex::encode(h.finalize())
        };
        let name = "SmidviSetup-9.9.9.exe";
        let sums_text = format!("{hash}  {name}\n");
        let manifest = format!(
            r#"{{"tag_name":"v9.9.9","assets":[
                {{"name":"{name}","browser_download_url":"http://127.0.0.1:{port}/{name}","size":{size}}},
                {{"name":"SHA256SUMS","browser_download_url":"http://127.0.0.1:{port}/SHA256SUMS","size":{ssize}}}
            ]}}"#,
            size = package.len(),
            ssize = sums_text.len()
        );
        let expected = Arc::new(AtomicUsize::new(0));
        let seen = expected.clone();
        let package_clone = package.clone();
        let sums_clone = sums_text.clone();
        let manifest_clone = manifest.clone();
        let server = std::thread::spawn(move || {
            for _ in 0..3 {
                let (mut stream, _) = listener.accept().unwrap();
                let mut req = [0u8; 2048];
                let n = stream.read(&mut req).unwrap_or(0);
                let text = String::from_utf8_lossy(&req[..n]);
                let path = text
                    .lines()
                    .next()
                    .unwrap_or("")
                    .split_whitespace()
                    .nth(1)
                    .unwrap_or("");
                let (body, ctype): (&[u8], &str) = match path {
                    "/latest.json" => (manifest_clone.as_bytes(), "application/json"),
                    "/SHA256SUMS" => (sums_clone.as_bytes(), "text/plain"),
                    p if p == format!("/{name}") => (&package_clone, "application/octet-stream"),
                    _ => (b"not found", "text/plain"),
                };
                seen.fetch_add(1, Ordering::SeqCst);
                let head = format!(
                    "HTTP/1.1 200 OK\r\nContent-Type: {ctype}\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
                    body.len()
                );
                let _ = stream.write_all(head.as_bytes());
                let _ = stream.write_all(body);
                let _ = stream.flush();
            }
        });
        let dir = std::env::temp_dir().join(format!("smidvi-updater-test-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir(&dir).unwrap();
        let mut phases = Vec::new();
        let prepared = prepare_with_dir(
            &format!("http://127.0.0.1:{port}/latest.json"),
            "windows",
            &dir,
            &mut |snap: UpdateSnapshot| {
                if phases.len() == 1 {
                    assert_eq!(snap.phase, "checking");
                    assert_eq!(snap.version, "9.9.9");
                }
                phases.push(snap.phase);
            },
        )
        .unwrap()
        .unwrap();
        server.join().unwrap();
        assert_eq!(prepared.version, "9.9.9");
        assert!(prepared.package.ends_with(name));
        assert_eq!(sha256_file(&prepared.package).unwrap(), hash);
        assert!(phases.contains(&"verifying".to_string()));
        assert!(phases.contains(&"downloading".to_string()));
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn private_update_folder_is_unique_and_private() {
        let a = create_private_dir().unwrap();
        let b = create_private_dir().unwrap();
        assert_ne!(a, b);
        let meta = fs::symlink_metadata(&a).unwrap();
        assert!(meta.is_dir() && !meta.file_type().is_symlink());
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(meta.permissions().mode() & 0o777, 0o700);
        }
        let file = a.join("script.sh");
        write_private_file(&file, "#!/bin/sh\nexit 0\n", 0o700).unwrap();
        assert!(write_private_file(&file, "overwrite", 0o700).is_err());
        let _ = fs::remove_dir_all(&a);
        let _ = fs::remove_dir_all(&b);
    }

    #[test]
    fn redirects_are_validated_per_hop() {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let server = std::thread::spawn(move || {
            let (mut stream, _) = listener.accept().unwrap();
            let mut req = [0u8; 2048];
            let _ = stream.read(&mut req);
            let response =
                "HTTP/1.1 302 Found\r\nLocation: http://example.com/evil\r\nContent-Length: 0\r\nConnection: close\r\n\r\n"
                    .to_string();
            let _ = stream.write_all(response.as_bytes());
        });
        let dir = create_private_dir().unwrap();
        let target = dir.join("file.bin");
        let err = download(
            &format!("http://127.0.0.1:{port}/start"),
            &target,
            100,
            &mut |_, _| {},
        )
        .unwrap_err();
        server.join().unwrap();
        assert!(err.contains("unsafe address"), "{err}");
        assert!(!target.exists());
        let _ = fs::remove_dir_all(&dir);

        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let server = std::thread::spawn(move || {
            for _ in 0..2 {
                let (mut stream, _) = listener.accept().unwrap();
                let mut req = [0u8; 2048];
                let n = stream.read(&mut req).unwrap_or(0);
                let text = String::from_utf8_lossy(&req[..n]);
                let path = text
                    .lines()
                    .next()
                    .unwrap_or("")
                    .split_whitespace()
                    .nth(1)
                    .unwrap_or("");
                let (head, body): (String, &[u8]) = if path == "/start" {
                    (
                        "HTTP/1.1 302 Found\r\nLocation: /file\r\nContent-Length: 0\r\nConnection: close\r\n\r\n".into(),
                        b"",
                    )
                } else {
                    (
                        "HTTP/1.1 200 OK\r\nContent-Length: 5\r\nConnection: close\r\n\r\n"
                            .to_string(),
                        b"hello",
                    )
                };
                let _ = stream.write_all(head.as_bytes());
                let _ = stream.write_all(body);
            }
        });
        let dir = create_private_dir().unwrap();
        let target = dir.join("file.bin");
        download(
            &format!("http://127.0.0.1:{port}/start"),
            &target,
            100,
            &mut |_, _| {},
        )
        .unwrap();
        server.join().unwrap();
        assert_eq!(fs::read(&target).unwrap(), b"hello");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    #[ignore = "network test against GitHub release assets"]
    fn https_github_asset_download_and_checksum() {
        let dir = create_private_dir().unwrap();
        let base = "https://github.com/Muirvik/smidvi/releases/download/v0.3.1-r2/";
        let sums = dir.join("SHA256SUMS");
        download(
            &format!("{base}SHA256SUMS"),
            &sums,
            MAX_SUMS,
            &mut |_, _| {},
        )
        .unwrap();
        let text = fs::read_to_string(&sums).unwrap();
        let name = "SmidviSetup-0.3.1.exe";
        let expected = expected_hash(&text, name).unwrap();
        let package = dir.join(name);
        download(
            &format!("{base}{name}"),
            &package,
            MAX_PACKAGE,
            &mut |_, _| {},
        )
        .unwrap();
        assert_eq!(sha256_file(&package).unwrap(), expected);
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    #[ignore = "network test against GitHub latest release v0.3.2 or newer"]
    fn https_github_latest_prepare() {
        for kind in ["windows", "arch"] {
            let dir = create_private_dir().unwrap();
            let prepared = prepare_with_dir_for(
                RELEASE_URL,
                kind,
                "0.3.1",
                &dir,
                &mut |_snap: UpdateSnapshot| {},
            )
            .unwrap()
            .unwrap();
            assert!(compare(&prepared.version, "0.3.1"));
            assert!(prepared.package.is_file());
            prepared.cleanup();
        }
    }
}
