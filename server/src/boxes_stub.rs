//! Stubs for systems without Unix sockets: shielded mode needs Docker and is Unix only
//! for now, while full mode keeps working everywhere.

use std::path::Path;

use smidvi_shared::{Computer, RightsMode};

use crate::config::Config;
use crate::hub::{Hub, RIGHTS_BAD};

pub const TOOLS_DIR: &str = "/run/smidvi";
pub const TOOLS_SOCKET: &str = "/run/smidvi/tools.sock";
pub const SMIDVI_IN_BOX: &str = "/usr/local/bin/smidvi";
pub const BOX_HOME: &str = "/home/agent";
pub const BOX_WORK: &str = "/home/agent/work";

pub fn login_root(_slot: &str) -> std::path::PathBuf {
    std::path::PathBuf::from(BOX_HOME)
}

const NO: &str = "shielded computers need Docker and are not available on this system";

pub struct ExecChannels {
    pub input: tokio::sync::mpsc::Sender<Vec<u8>>,
    pub out: ChannelRead,
    pub err: ChannelRead,
}

pub struct ExecGuard;

pub struct ChannelRead;

impl tokio::io::AsyncRead for ChannelRead {
    fn poll_read(
        self: std::pin::Pin<&mut Self>,
        _cx: &mut std::task::Context<'_>,
        _buf: &mut tokio::io::ReadBuf<'_>,
    ) -> std::task::Poll<std::io::Result<()>> {
        std::task::Poll::Ready(Ok(()))
    }
}

pub async fn pause(_config: &Config, _agent: &str) -> Result<(), String> {
    Err(NO.into())
}
pub async fn prepare(
    _hub: &Hub,
    _agent: &str,
    _network: bool,
    _offline: bool,
) -> Result<(), String> {
    Err(NO.into())
}

pub async fn restart(
    _config: &Config,
    _agent: &str,
    _network: bool,
    _offline: bool,
) -> Result<(), String> {
    Err(NO.into())
}

pub async fn remove(_config: &Config, _agent: &str) -> Result<(), String> {
    Err(NO.into())
}

pub async fn image_id(_config: &Config) -> Result<String, String> {
    Err(NO.into())
}

pub async fn ssh_test(_config: &Config, _agent: &str, _alias: &str) -> Result<(), String> {
    Err(NO.into())
}

pub async fn exec(
    _config: &Config,
    _agent: &str,
    _command: &str,
    _args: &[String],
    _env: &[(String, String)],
) -> Result<(ExecChannels, ExecGuard), String> {
    Err(NO.into())
}

pub async fn put_file(
    _config: &Config,
    _agent: &str,
    _name: &str,
    _from: &mut tokio::fs::File,
) -> Result<(), String> {
    Err(NO.into())
}

pub async fn computer(hub: &Hub, _agent: &str) -> Computer {
    let mode = match hub.rights() {
        Ok(m) => m,
        Err(_) => {
            return Computer {
                mode: RightsMode::Shielded,
                problem: format!("#rights {RIGHTS_BAD}"),
                ..Default::default()
            };
        }
    };
    Computer {
        mode,
        problem: format!("#box {NO}"),
        ..Default::default()
    }
}

pub async fn serve(_path: &Path) -> Result<(), String> {
    Err(NO.into())
}

pub async fn netguard(_args: &[String]) -> Result<(), String> {
    Err(NO.into())
}

pub async fn boxrun(_args: &[String]) -> Result<(), String> {
    Err(NO.into())
}

pub async fn boxput(_name: &str) -> Result<(), String> {
    Err(NO.into())
}

pub async fn boxlogin(_args: &[String]) -> Result<(), String> {
    Err(NO.into())
}

pub async fn boxssh(_args: &[String]) -> Result<(), String> {
    Err(NO.into())
}

pub async fn clear_login(_config: &Config, _agent: &str, _service: &str) -> Result<(), String> {
    Err(NO.into())
}

pub async fn put_ssh(
    _config: &Config,
    _agent: &str,
    _files: &std::collections::BTreeMap<String, String>,
) -> Result<(), String> {
    Err(NO.into())
}

pub async fn put_login(
    _config: &Config,
    _agent: &str,
    _service: &str,
    _files: &std::collections::BTreeMap<String, String>,
) -> Result<(), String> {
    Err(NO.into())
}

pub async fn get_login(
    _config: &Config,
    _agent: &str,
    _service: &str,
) -> Result<std::collections::BTreeMap<String, String>, String> {
    Err(NO.into())
}

pub fn rights_hint() -> RightsMode {
    RightsMode::Shielded
}
