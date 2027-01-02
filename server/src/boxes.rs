//! `smidvi boxes`: the small separate part that talks to Docker and keeps one shielded
//! computer for each agent. It accepts only fixed commands for boxes it made itself.

use std::collections::BTreeMap;
use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::Arc;
use std::time::Duration;

use base64::Engine;
use serde::{Deserialize, Serialize};
use serde_json::Value;
use smidvi_shared::{Computer, RightsMode};
use tokio::io::{
    AsyncBufRead, AsyncBufReadExt, AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt, BufReader,
};
use tokio::net::{UnixListener, UnixStream};
use tokio::process::{Child, Command};
use tokio::sync::mpsc;
use tokio::task::AbortHandle;
use tokio::time::timeout;

use crate::config::{Boxes as BoxesConfig, Config};
use crate::hub::{Hub, RIGHTS_BAD};
use crate::reply::random;

/// Where the tools socket is mounted in every shielded computer.
pub const TOOLS_DIR: &str = "/run/smidvi";
/// The inside path of the tools socket.
pub const TOOLS_SOCKET: &str = "/run/smidvi/tools.sock";
/// Where box images keep the Smidvi program, used for the agent tools inside.
pub const SMIDVI_IN_BOX: &str = "/usr/local/bin/smidvi";
/// The home and work folder inside a shielded computer.
pub const BOX_HOME: &str = "/home/agent";
pub const BOX_WORK: &str = "/home/agent/work";

const FRAME_STDIN: u8 = 0;
const FRAME_STDOUT: u8 = 1;
const FRAME_STDERR: u8 = 2;
const FRAME_DONE: u8 = 3;
const FRAME_ANSWER: u8 = 4;
const FRAME_MOST: u32 = 20 << 20;

#[derive(Serialize, Deserialize)]
#[serde(tag = "cmd", rename_all = "snake_case")]
#[allow(dead_code)]
enum Req {
    Ping,
    ImageId,
    Status {
        agent: String,
    },
    Create {
        agent: String,
    },
    Start {
        agent: String,
        network: bool,
    },
    Offline {
        agent: String,
        restart: bool,
    },
    Stop {
        agent: String,
    },
    Restart {
        agent: String,
        network: bool,
    },
    Remove {
        agent: String,
    },
    Exec {
        agent: String,
        command: String,
        args: Vec<String>,
        env: Vec<(String, String)>,
    },
    PutFile {
        agent: String,
        name: String,
    },
    PutLogin {
        agent: String,
        service: String,
        files: BTreeMap<String, String>,
    },
    GetLogin {
        agent: String,
        service: String,
    },
    ClearLogin {
        agent: String,
        service: String,
    },
    PutSsh {
        agent: String,
        files: BTreeMap<String, String>,
    },
    SshTest {
        agent: String,
        alias: String,
    },
}

#[derive(Serialize, Deserialize, Default)]
struct Resp {
    ok: bool,
    #[serde(default)]
    error: String,
    #[serde(default)]
    status: Option<BoxState>,
    #[serde(default)]
    data: Option<String>,
}

#[derive(Serialize, Deserialize, Default, Clone)]
struct BoxState {
    exists: bool,
    running: bool,
    used_bytes: u64,
    limit_bytes: u64,
}

impl Resp {
    fn done(status: Option<BoxState>) -> Resp {
        Resp {
            ok: true,
            error: String::new(),
            status,
            data: None,
        }
    }

    fn done_data(data: String) -> Resp {
        Resp {
            ok: true,
            error: String::new(),
            status: None,
            data: Some(data),
        }
    }

    fn bad(error: impl Into<String>) -> Resp {
        Resp {
            ok: false,
            error: error.into(),
            status: None,
            data: None,
        }
    }
}

/// An id that becomes part of a container, volume and network name.
fn check_agent(agent: &str) -> Result<(), String> {
    if agent.is_empty()
        || agent.len() > 60
        || agent.starts_with('-')
        || !agent
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
    {
        return Err("the agent id is not valid for a computer".into());
    }
    Ok(())
}

fn check_file_name(name: &str) -> Result<(), String> {
    if name.is_empty()
        || name.len() > 160
        || name.starts_with('.')
        || !name
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "._-".contains(c))
    {
        return Err("the file name is not valid for a computer".into());
    }
    Ok(())
}

// The side of the web server

async fn read_line<R: AsyncBufRead + Unpin>(r: &mut R) -> Result<Option<String>, String> {
    let mut line = String::new();
    let n = timeout(Duration::from_secs(30), r.read_line(&mut line))
        .await
        .map_err(|_| "the boxes part did not answer in time".to_string())?
        .map_err(|e| e.to_string())?;
    Ok((n > 0).then_some(line))
}

async fn call(config: &Config, req: &Req) -> Result<Resp, String> {
    let path = config.boxes_socket();
    let stream = timeout(Duration::from_secs(10), UnixStream::connect(&path))
        .await
        .map_err(|_| "the shielded computer is not available; start smidvi boxes".to_string())?
        .map_err(|_| "the shielded computer is not available; start smidvi boxes".to_string())?;
    let (read, mut write) = stream.into_split();
    let mut read = BufReader::new(read);
    let mut line = serde_json::to_string(req).map_err(|e| e.to_string())?;
    line.push('\n');
    timeout(Duration::from_secs(10), write.write_all(line.as_bytes()))
        .await
        .map_err(|_| "the boxes part did not answer in time".to_string())?
        .map_err(|e| e.to_string())?;
    let answer = timeout(Duration::from_secs(60), read_line(&mut read))
        .await
        .map_err(|_| "the boxes part did not answer in time".to_string())?
        .map_err(|e| e.to_string())?
        .ok_or_else(|| "the boxes part closed the connection".to_string())?;
    let resp: Resp = serde_json::from_str(&answer).map_err(|e| e.to_string())?;
    if resp.ok { Ok(resp) } else { Err(resp.error) }
}

async fn status(config: &Config, agent: &str) -> Result<BoxState, String> {
    let resp = call(
        config,
        &Req::Status {
            agent: agent.into(),
        },
    )
    .await?;
    Ok(resp.status.unwrap_or_default())
}

pub async fn pause(config: &Config, agent: &str) -> Result<(), String> {
    let reply = call(
        config,
        &Req::Stop {
            agent: agent.into(),
        },
    )
    .await?;
    if reply.status.is_none_or(|s| s.running) {
        return Err("Could not stop the workspace.".into());
    }
    Ok(())
}

async fn create_start(
    config: &Config,
    agent: &str,
    network: bool,
    offline: bool,
) -> Result<(), String> {
    call(
        config,
        &Req::Create {
            agent: agent.into(),
        },
    )
    .await?;
    call(
        config,
        &if offline {
            Req::Offline {
                agent: agent.into(),
                restart: false,
            }
        } else {
            Req::Start {
                agent: agent.into(),
                network,
            }
        },
    )
    .await?;
    Ok(())
}

/// Makes sure the computer exists and runs, with the right network setting.
pub async fn prepare(hub: &Hub, agent: &str, network: bool, offline: bool) -> Result<(), String> {
    create_start(&hub.config, agent, network, offline).await
}

pub async fn restart(
    config: &Config,
    agent: &str,
    network: bool,
    offline: bool,
) -> Result<(), String> {
    call(
        config,
        &if offline {
            Req::Offline {
                agent: agent.into(),
                restart: true,
            }
        } else {
            Req::Restart {
                agent: agent.into(),
                network,
            }
        },
    )
    .await?;
    Ok(())
}

/// The Docker image id that the boxes part will use for new computers.
pub async fn image_id(config: &Config) -> Result<String, String> {
    let resp = call(config, &Req::ImageId).await?;
    Ok(resp.data.unwrap_or_default())
}

/// Runs one SSH connection test inside the agent's own computer.
pub async fn ssh_test(config: &Config, agent: &str, alias: &str) -> Result<(), String> {
    call(
        config,
        &Req::SshTest {
            agent: agent.into(),
            alias: alias.into(),
        },
    )
    .await?;
    Ok(())
}

pub async fn remove(config: &Config, agent: &str) -> Result<(), String> {
    call(
        config,
        &Req::Remove {
            agent: agent.into(),
        },
    )
    .await?;
    Ok(())
}

pub async fn put_login(
    config: &Config,
    agent: &str,
    service: &str,
    files: &BTreeMap<String, String>,
) -> Result<(), String> {
    call(
        config,
        &Req::PutLogin {
            agent: agent.into(),
            service: service.into(),
            files: files.clone(),
        },
    )
    .await?;
    Ok(())
}

pub async fn put_ssh(
    config: &Config,
    agent: &str,
    files: &BTreeMap<String, String>,
) -> Result<(), String> {
    call(
        config,
        &Req::PutSsh {
            agent: agent.into(),
            files: files.clone(),
        },
    )
    .await?;
    Ok(())
}

pub async fn clear_login(config: &Config, agent: &str, service: &str) -> Result<(), String> {
    call(
        config,
        &Req::ClearLogin {
            agent: agent.into(),
            service: service.into(),
        },
    )
    .await?;
    Ok(())
}

pub async fn get_login(
    config: &Config,
    agent: &str,
    service: &str,
) -> Result<BTreeMap<String, String>, String> {
    let resp = call(
        config,
        &Req::GetLogin {
            agent: agent.into(),
            service: service.into(),
        },
    )
    .await?;
    let data = resp.data.unwrap_or_else(|| "{}".into());
    serde_json::from_str(&data).map_err(|e| format!("bad login answer: {e}"))
}

pub struct ExecChannels {
    pub input: mpsc::Sender<Vec<u8>>,
    pub out: ChannelRead,
    pub err: ChannelRead,
}

pub struct ExecGuard {
    tasks: Vec<AbortHandle>,
}

impl Drop for ExecGuard {
    fn drop(&mut self) {
        for task in &self.tasks {
            task.abort();
        }
    }
}

/// A reader over pieces that come from a task, with the same backpressure.
pub struct ChannelRead {
    rx: mpsc::Receiver<Vec<u8>>,
    left: Vec<u8>,
    at: usize,
}

impl AsyncRead for ChannelRead {
    fn poll_read(
        mut self: std::pin::Pin<&mut Self>,
        cx: &mut std::task::Context<'_>,
        buf: &mut tokio::io::ReadBuf<'_>,
    ) -> std::task::Poll<std::io::Result<()>> {
        loop {
            if self.at < self.left.len() {
                let take = (self.left.len() - self.at).min(buf.remaining());
                buf.put_slice(&self.left[self.at..self.at + take]);
                self.at += take;
                return std::task::Poll::Ready(Ok(()));
            }
            match self.rx.poll_recv(cx) {
                std::task::Poll::Ready(Some(piece)) => {
                    self.left = piece;
                    self.at = 0;
                }
                std::task::Poll::Ready(None) => return std::task::Poll::Ready(Ok(())),
                std::task::Poll::Pending => return std::task::Poll::Pending,
            }
        }
    }
}

fn channel_read() -> (mpsc::Sender<Vec<u8>>, ChannelRead) {
    let (tx, rx) = mpsc::channel(64);
    (
        tx,
        ChannelRead {
            rx,
            left: Vec::new(),
            at: 0,
        },
    )
}

async fn write_frame<W: AsyncWrite + Unpin>(
    w: &mut W,
    kind: u8,
    data: &[u8],
) -> std::io::Result<()> {
    let mut head = [0u8; 5];
    head[0] = kind;
    head[1..].copy_from_slice(&(data.len() as u32).to_be_bytes());
    w.write_all(&head).await?;
    w.write_all(data).await?;
    w.flush().await
}

async fn read_frame<R: AsyncRead + Unpin>(r: &mut R) -> std::io::Result<Option<(u8, Vec<u8>)>> {
    let mut head = [0u8; 5];
    match r.read_exact(&mut head).await {
        Ok(_) => {}
        Err(e) if e.kind() == std::io::ErrorKind::UnexpectedEof => return Ok(None),
        Err(e) => return Err(e),
    }
    let len = u32::from_be_bytes([head[1], head[2], head[3], head[4]]);
    if len > FRAME_MOST {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidData,
            "frame too large",
        ));
    }
    let mut data = vec![0u8; len as usize];
    r.read_exact(&mut data).await?;
    Ok(Some((head[0], data)))
}

/// Starts the brain inside its computer. The stream carries the same ACP lines as a
/// local process, so the rest of Smidvi does not know the difference.
pub async fn exec(
    config: &Config,
    agent: &str,
    command: &str,
    args: &[String],
    env: &[(String, String)],
) -> Result<(ExecChannels, ExecGuard), String> {
    let path = config.boxes_socket();
    let stream = timeout(Duration::from_secs(10), UnixStream::connect(&path))
        .await
        .map_err(|_| "the shielded computer is not available; start smidvi boxes".to_string())?
        .map_err(|_| "the shielded computer is not available; start smidvi boxes".to_string())?;
    let req = Req::Exec {
        agent: agent.into(),
        command: command.into(),
        args: args.to_vec(),
        env: env.to_vec(),
    };
    let mut reader = BufReader::new(stream);
    let mut line = serde_json::to_string(&req).map_err(|e| e.to_string())?;
    line.push('\n');
    reader
        .get_mut()
        .write_all(line.as_bytes())
        .await
        .map_err(|e| e.to_string())?;
    let answer = read_line(&mut reader)
        .await?
        .ok_or_else(|| "the boxes part closed the connection".to_string())?;
    let resp: Resp = serde_json::from_str(&answer).map_err(|e| e.to_string())?;
    if !resp.ok {
        return Err(resp.error);
    }
    let stream = reader.into_inner();
    let (read_half, write_half) = stream.into_split();
    let (out_tx, out) = channel_read();
    let (err_tx, err) = channel_read();
    let (input, mut input_rx) = mpsc::channel::<Vec<u8>>(64);
    let read_task = tokio::spawn(async move {
        let mut read_half = read_half;
        loop {
            match read_frame(&mut read_half).await {
                Ok(Some((FRAME_STDOUT, data))) => {
                    if out_tx.send(data).await.is_err() {
                        break;
                    }
                }
                Ok(Some((FRAME_STDERR, data))) => {
                    if err_tx.send(data).await.is_err() {
                        break;
                    }
                }
                Ok(Some((FRAME_DONE, _))) | Ok(None) | Err(_) => break,
                Ok(Some(_)) => {}
            }
        }
    });
    let write_task = tokio::spawn(async move {
        let mut write_half = write_half;
        while let Some(data) = input_rx.recv().await {
            if write_frame(&mut write_half, FRAME_STDIN, &data)
                .await
                .is_err()
            {
                return;
            }
        }
        let _ = write_frame(&mut write_half, FRAME_DONE, &[]).await;
        let _ = write_half.shutdown().await;
    });
    Ok((
        ExecChannels { input, out, err },
        ExecGuard {
            tasks: vec![read_task.abort_handle(), write_task.abort_handle()],
        },
    ))
}

/// Copies a file from the shared files of Smidvi into the inbox of one computer.
pub async fn put_file(
    config: &Config,
    agent: &str,
    name: &str,
    from: &mut tokio::fs::File,
) -> Result<(), String> {
    let path = config.boxes_socket();
    let stream = timeout(Duration::from_secs(10), UnixStream::connect(&path))
        .await
        .map_err(|_| "the shielded computer is not available; start smidvi boxes".to_string())?
        .map_err(|_| "the shielded computer is not available; start smidvi boxes".to_string())?;
    let req = Req::PutFile {
        agent: agent.into(),
        name: name.into(),
    };
    let mut reader = BufReader::new(stream);
    let mut line = serde_json::to_string(&req).map_err(|e| e.to_string())?;
    line.push('\n');
    reader
        .get_mut()
        .write_all(line.as_bytes())
        .await
        .map_err(|e| e.to_string())?;
    let answer = read_line(&mut reader)
        .await?
        .ok_or_else(|| "the boxes part closed the connection".to_string())?;
    let resp: Resp = serde_json::from_str(&answer).map_err(|e| e.to_string())?;
    if !resp.ok {
        return Err(resp.error);
    }
    let stream = reader.into_inner();
    let (mut read_half, mut write_half) = stream.into_split();
    let mut buf = vec![0u8; 64 << 10];
    loop {
        let n = from
            .read(&mut buf)
            .await
            .map_err(|e| format!("the file could not be read: {e}"))?;
        if n == 0 {
            break;
        }
        write_frame(&mut write_half, FRAME_STDIN, &buf[..n])
            .await
            .map_err(|e| e.to_string())?;
    }
    write_frame(&mut write_half, FRAME_DONE, &[])
        .await
        .map_err(|e| e.to_string())?;
    let end = read_frame(&mut read_half)
        .await
        .map_err(|e| e.to_string())?
        .ok_or_else(|| "the boxes part gave no answer".to_string())?;
    if end.0 != FRAME_ANSWER {
        return Err("the boxes part gave no answer".into());
    }
    let resp: Resp = serde_json::from_slice(&end.1).map_err(|e| e.to_string())?;
    if resp.ok { Ok(()) } else { Err(resp.error) }
}

/// The status shown in the app for one agent. In full mode there is no box.
pub async fn computer(hub: &Hub, agent: &str) -> Computer {
    let mode = match hub.rights_of(agent) {
        Ok(m) => m,
        Err(_) => {
            return Computer {
                mode: RightsMode::Shielded,
                problem: format!("#rights {RIGHTS_BAD}"),
                ..Default::default()
            };
        }
    };
    if mode == RightsMode::Full {
        return Computer {
            mode,
            ..Default::default()
        };
    }
    match status(&hub.config, agent).await {
        Ok(s) => Computer {
            mode,
            exists: s.exists,
            running: s.running,
            used_bytes: s.used_bytes,
            limit_bytes: s.limit_bytes,
            problem: String::new(),
        },
        Err(e) => Computer {
            mode,
            problem: format!("#box {e}"),
            ..Default::default()
        },
    }
}

// The daemon side

struct Boxes {
    config: Config,
    b: BoxesConfig,
    instance: String,
    state: PathBuf,
}

impl Boxes {
    fn container(&self, agent: &str) -> String {
        format!("{}-{}-{}", self.b.name_prefix, self.instance, agent)
    }

    fn volume(&self, agent: &str) -> String {
        format!("{}-home", self.container(agent))
    }

    fn closed_net(&self, agent: &str) -> String {
        format!("{}-net", self.container(agent))
    }

    fn labels(&self) -> Vec<String> {
        vec![
            "--label".into(),
            "smidvi.box=1".into(),
            "--label".into(),
            format!("smidvi.instance={}", self.instance),
        ]
    }

    /// Made by this program.
    fn ours(&self, labels: &Value) -> bool {
        labels["smidvi.box"] == "1" && labels["smidvi.instance"] == self.instance
    }

    async fn docker(&self, args: &[String]) -> Result<String, String> {
        let out = Command::new("docker")
            .args(args)
            .stdin(Stdio::null())
            .output()
            .await
            .map_err(|e| format!("docker is not available: {e}"))?;
        if out.status.success() {
            Ok(String::from_utf8_lossy(&out.stdout).trim().to_string())
        } else {
            let err = String::from_utf8_lossy(&out.stderr).trim().to_string();
            Err(if err.is_empty() {
                format!("docker failed: {}", out.status)
            } else {
                err
            })
        }
    }

    async fn inspect(&self, agent: &str) -> Result<Option<Value>, String> {
        let out = Command::new("docker")
            .args(["inspect", &self.container(agent)])
            .stdin(Stdio::null())
            .output()
            .await
            .map_err(|e| format!("docker is not available: {e}"))?;
        if !out.status.success() {
            let err = String::from_utf8_lossy(&out.stderr);
            if err.to_lowercase().contains("no such") {
                return Ok(None);
            }
            return Err(err.trim().to_string());
        }
        let list: Value = serde_json::from_slice(&out.stdout).map_err(|e| e.to_string())?;
        let one = list.get(0).cloned().ok_or("docker gave no details")?;
        let labels = &one["Config"]["Labels"];
        if !self.ours(labels) {
            return Err("a container with this name is not from this boxes".into());
        }
        Ok(Some(one))
    }

    async fn check_volume(&self, name: &str) -> Result<bool, String> {
        let out = Command::new("docker")
            .args(["volume", "inspect", name])
            .stdin(Stdio::null())
            .output()
            .await
            .map_err(|e| format!("docker is not available: {e}"))?;
        if !out.status.success() {
            return Ok(false);
        }
        let list: Value = serde_json::from_slice(&out.stdout).map_err(|e| e.to_string())?;
        let labels = &list[0]["Labels"];
        if !self.ours(labels) {
            return Err("a volume with this name is not from this boxes".into());
        }
        Ok(true)
    }

    async fn ensure_volume(&self, agent: &str) -> Result<(), String> {
        let name = self.volume(agent);
        if self.check_volume(&name).await? {
            return Ok(());
        }
        let mut args = vec!["volume".into(), "create".into()];
        args.extend(self.labels());
        args.push("--label".into());
        args.push(format!("smidvi.agent={agent}"));
        args.push(name);
        self.docker(&args).await.map(drop)
    }

    async fn check_net(&self, name: &str) -> Result<bool, String> {
        let out = Command::new("docker")
            .args(["network", "inspect", name])
            .stdin(Stdio::null())
            .output()
            .await
            .map_err(|e| format!("docker is not available: {e}"))?;
        if !out.status.success() {
            return Ok(false);
        }
        let list: Value = serde_json::from_slice(&out.stdout).map_err(|e| e.to_string())?;
        let labels = &list[0]["Labels"];
        if !self.ours(labels) {
            return Err("a network with this name is not from this boxes".into());
        }
        Ok(true)
    }

    async fn ensure_net(&self, name: &str) -> Result<(), String> {
        if self.check_net(name).await? {
            return Ok(());
        }
        let mut args = vec![
            "network".into(),
            "create".into(),
            "--driver".into(),
            "bridge".into(),
        ];
        args.extend(self.labels());
        args.push("--opt".into());
        args.push("com.docker.network.bridge.enable_icc=false".into());
        args.push(name.into());
        self.docker(&args).await.map(drop)
    }

    async fn image_ready(&self) -> Result<String, String> {
        self.docker(&[
            "image".into(),
            "inspect".into(),
            "--format".into(),
            "{{.Id}}".into(),
            self.b.image.clone(),
        ])
        .await
        .map(|s| s.trim().to_string())
        .map_err(|_| format!("the computer image {} is not installed", self.b.image))
    }

    fn tool_mount(&self) -> String {
        match &self.b.tools_volume {
            Some(vol) => format!("type=volume,source={vol},destination={TOOLS_DIR},readonly"),
            None => format!(
                "type=bind,source={},destination={TOOLS_DIR},readonly",
                self.config.data.join("run").display()
            ),
        }
    }

    fn networks_of(one: &Value) -> Vec<String> {
        one["NetworkSettings"]["Networks"]
            .as_object()
            .map(|m| m.keys().cloned().collect())
            .unwrap_or_default()
    }

    async fn create(&self, agent: &str) -> Result<BoxState, String> {
        check_agent(agent)?;
        let wanted_image = self.image_ready().await?;
        self.ensure_volume(agent).await?;
        let net = self.closed_net(agent);
        self.ensure_net(&net).await?;
        let name = self.container(agent);
        let mut existing = self.inspect(agent).await?;
        if let Some(one) = &existing {
            let cur = Self::networks_of(one);
            let image = one["Image"].as_str().unwrap_or("");
            if cur != [net.clone()] || image != wanted_image {
                // Keep the home volume, but move to the configured network and image.
                self.docker(&["rm".into(), "-f".into(), name.clone()])
                    .await?;
                existing = None;
            }
        }
        if existing.is_none() {
            let mut args: Vec<String> = vec!["create".into(), "--name".into(), name.clone()];
            args.extend(self.labels());
            args.extend([
                "--label".into(),
                format!("smidvi.agent={agent}"),
                "--user".into(),
                "agent".into(),
                "--workdir".into(),
                BOX_WORK.into(),
                "--memory".into(),
                format!("{}m", self.b.memory_mb),
                "--memory-swap".into(),
                format!("{}m", self.b.memory_mb),
                "--cpus".into(),
                format!("{}", self.b.cpus),
                "--pids-limit".into(),
                format!("{}", self.b.pids),
                "--cap-drop".into(),
                "ALL".into(),
            ]);
            for cap in [
                "CHOWN",
                "DAC_OVERRIDE",
                "FOWNER",
                "FSETID",
                "KILL",
                "SETGID",
                "SETUID",
                "SETPCAP",
                "NET_BIND_SERVICE",
                "SYS_CHROOT",
                "AUDIT_WRITE",
                "SETFCAP",
            ] {
                args.push("--cap-add".into());
                args.push(cap.into());
            }
            args.extend([
                "--tmpfs".into(),
                "/tmp:rw,nosuid,nodev,size=64m,mode=1777".into(),
                "--restart".into(),
                "no".into(),
                "--stop-timeout".into(),
                "5".into(),
                "--mount".into(),
                format!(
                    "type=volume,source={},destination={BOX_HOME}",
                    self.volume(agent)
                ),
                "--mount".into(),
                self.tool_mount(),
                "--network".into(),
                net,
                "--entrypoint".into(),
                "/bin/sleep".into(),
                self.b.image.clone(),
                "infinity".into(),
            ]);
            self.docker(&args).await?;
        }
        self.brief(agent).await
    }

    async fn apply_guard(&self, agent: &str, open: bool, offline: bool) -> Result<(), String> {
        let name = self.container(agent);
        self.docker(&[
            "run".into(),
            "--rm".into(),
            "--user".into(),
            "0:0".into(),
            "--network".into(),
            format!("container:{name}"),
            "--cap-drop".into(),
            "ALL".into(),
            "--cap-add".into(),
            "NET_ADMIN".into(),
            "--memory".into(),
            "64m".into(),
            "--pids-limit".into(),
            "32".into(),
            "--entrypoint".into(),
            SMIDVI_IN_BOX.into(),
            self.b.image.clone(),
            "netguard".into(),
            if offline {
                "offline".into()
            } else if open {
                "open".into()
            } else {
                "closed".into()
            },
        ])
        .await
        .map(drop)
        .map_err(|e| format!("the network rules could not be set: {e}"))
    }

    fn clean_file(&self, agent: &str) -> PathBuf {
        self.state.join("clean-logins").join(format!("{agent}.txt"))
    }

    fn pending_clean(&self, agent: &str) -> Vec<String> {
        std::fs::read_to_string(self.clean_file(agent))
            .unwrap_or_default()
            .lines()
            .map(str::trim)
            .filter(|s| allowed_service(s))
            .map(str::to_string)
            .collect()
    }

    fn add_pending_clean(&self, agent: &str, service: &str) -> Result<(), String> {
        let dir = self.state.join("clean-logins");
        std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
        let _ = std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o700));
        let mut list = self.pending_clean(agent);
        if !list.iter().any(|s| s == service) {
            list.push(service.to_string());
        }
        let path = self.clean_file(agent);
        let mut file = std::fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .mode(0o600)
            .open(&path)
            .map_err(|e| e.to_string())?;
        use std::io::Write;
        file.write_all(list.join("\n").as_bytes())
            .map_err(|e| e.to_string())
    }

    fn drop_pending_clean(&self, agent: &str) -> Result<(), String> {
        match std::fs::remove_file(self.clean_file(agent)) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(e.to_string()),
        }
    }

    async fn exec_boxlogin_clear(&self, agent: &str, service: &str) -> Result<(), String> {
        self.docker(&[
            "exec".into(),
            "--user".into(),
            "agent".into(),
            self.container(agent),
            SMIDVI_IN_BOX.into(),
            "boxlogin".into(),
            "clear".into(),
            service.into(),
        ])
        .await
        .map(drop)
    }

    async fn clear_login(&self, agent: &str, service: &str) -> Result<(), String> {
        check_agent(agent)?;
        if !allowed_service(service) {
            return Err("unknown AI service".into());
        }
        let Some(one) = self.inspect(agent).await? else {
            return Ok(());
        };
        if one["State"]["Running"].as_bool() == Some(true) {
            self.exec_boxlogin_clear(agent, service).await?;
            self.drop_pending_clean(agent)?;
        } else {
            self.add_pending_clean(agent, service)?;
        }
        Ok(())
    }

    async fn apply_pending_clean(&self, agent: &str) -> Result<(), String> {
        let list = self.pending_clean(agent);
        if list.is_empty() {
            return Ok(());
        }
        for service in list {
            self.exec_boxlogin_clear(agent, &service).await?;
        }
        self.drop_pending_clean(agent)
    }

    async fn start(&self, agent: &str, network: bool, offline: bool) -> Result<BoxState, String> {
        check_agent(agent)?;
        let one = self
            .inspect(agent)
            .await?
            .ok_or("its computer was not made yet")?;
        let running = one["State"]["Running"].as_bool().unwrap_or(false);
        if !running {
            self.docker(&["start".into(), self.container(agent)])
                .await?;
        }
        if let Err(e) = self.apply_pending_clean(agent).await {
            let _ = self.docker(&["kill".into(), self.container(agent)]).await;
            return Err(e);
        }
        if let Err(e) = self.apply_guard(agent, network, offline).await {
            let _ = self.docker(&["kill".into(), self.container(agent)]).await;
            return Err(e);
        }
        let state = match self.status(agent).await {
            Ok(s) => s,
            Err(e) => {
                let _ = self.docker(&["kill".into(), self.container(agent)]).await;
                return Err(e);
            }
        };
        if state.used_bytes > state.limit_bytes {
            let _ = self.docker(&["kill".into(), self.container(agent)]).await;
            return Err("the computer is full".into());
        }
        Ok(state)
    }

    async fn stop(&self, agent: &str) -> Result<BoxState, String> {
        check_agent(agent)?;
        if self.inspect(agent).await?.is_some() {
            let _ = self
                .docker(&[
                    "stop".into(),
                    "-t".into(),
                    "5".into(),
                    self.container(agent),
                ])
                .await;
        }
        self.brief(agent).await
    }

    async fn restart(&self, agent: &str, network: bool, offline: bool) -> Result<BoxState, String> {
        self.create(agent).await?;
        if self.inspect(agent).await?.is_some() {
            self.docker(&["restart".into(), self.container(agent)])
                .await?;
        }
        self.start(agent, network, offline).await
    }

    async fn remove(&self, agent: &str) -> Result<BoxState, String> {
        check_agent(agent)?;
        let _ = self.drop_pending_clean(agent);
        let name = self.container(agent);
        if self.inspect(agent).await?.is_some() {
            self.docker(&["rm".into(), "-f".into(), name.clone()])
                .await?;
        }
        let vol = self.volume(agent);
        if self.check_volume(&vol).await? {
            let mut last = String::new();
            for attempt in 0..8 {
                self.drop_measuring(Some(agent)).await;
                match self
                    .docker(&["volume".into(), "rm".into(), vol.clone()])
                    .await
                {
                    Ok(_) => {
                        last.clear();
                        break;
                    }
                    Err(e) => last = e,
                }
                if attempt < 7 {
                    tokio::time::sleep(Duration::from_millis(120)).await;
                }
            }
            if !last.is_empty() {
                return Err(last);
            }
        }
        let net = self.closed_net(agent);
        if self.check_net(&net).await? {
            let _ = self.docker(&["network".into(), "rm".into(), net]).await;
        }
        self.brief(agent).await
    }

    /// Removes measuring containers that stayed behind when this program stopped halfway.
    /// Such a container keeps the home volume in use, so it could not be deleted.
    async fn drop_measuring(&self, agent: Option<&str>) {
        let label = match agent {
            Some(agent) => format!("label=smidvi.measure={agent}"),
            None => "label=smidvi.measure".into(),
        };
        let Ok(ids) = self
            .docker(&[
                "ps".into(),
                "-aq".into(),
                "--filter".into(),
                label,
                "--filter".into(),
                format!("label=smidvi.instance={}", self.instance),
            ])
            .await
        else {
            return;
        };
        for id in ids.split_whitespace() {
            let _ = self.docker(&["rm".into(), "-f".into(), id.into()]).await;
        }
    }

    async fn usage(&self, agent: &str, _one: &Value) -> Result<u64, String> {
        // Measure from outside with the fixed image. The agent cannot replace this du.
        let out = self
            .docker(&[
                "run".into(),
                "--rm".into(),
                "--label".into(),
                format!("smidvi.measure={agent}"),
                "--label".into(),
                format!("smidvi.instance={}", self.instance),
                "--network".into(),
                "none".into(),
                "--cap-drop".into(),
                "ALL".into(),
                "--cap-add".into(),
                "DAC_OVERRIDE".into(),
                "--user".into(),
                "0:0".into(),
                "--entrypoint".into(),
                "/usr/bin/du".into(),
                "--mount".into(),
                format!(
                    "type=volume,source={},destination={BOX_HOME},readonly",
                    self.volume(agent)
                ),
                self.b.image.clone(),
                "-sb".into(),
                BOX_HOME.into(),
            ])
            .await
            .map_err(|e| format!("the space of the computer could not be measured: {e}"))?;
        let volume = out
            .split_whitespace()
            .next()
            .and_then(|s| s.parse::<u64>().ok())
            .ok_or("the space of the computer could not be measured")?;
        let out = Command::new("docker")
            .args([
                "inspect",
                "--size",
                "--format",
                "{{.SizeRw}}",
                &self.container(agent),
            ])
            .stdin(Stdio::null())
            .output()
            .await
            .map_err(|e| format!("docker is not available: {e}"))?;
        if !out.status.success() {
            return Err("the space of the computer could not be measured".into());
        }
        let root = String::from_utf8_lossy(&out.stdout)
            .trim()
            .parse::<u64>()
            .map_err(|_| "the space of the computer could not be measured".to_string())?;
        Ok(volume.saturating_add(root))
    }

    async fn brief(&self, agent: &str) -> Result<BoxState, String> {
        check_agent(agent)?;
        let limit_bytes = self.b.disk_mb << 20;
        let Some(one) = self.inspect(agent).await? else {
            return Ok(BoxState {
                exists: false,
                running: false,
                used_bytes: 0,
                limit_bytes,
            });
        };
        Ok(BoxState {
            exists: true,
            running: one["State"]["Running"].as_bool().unwrap_or(false),
            used_bytes: 0,
            limit_bytes,
        })
    }

    async fn status(&self, agent: &str) -> Result<BoxState, String> {
        check_agent(agent)?;
        let limit_bytes = self.b.disk_mb << 20;
        let Some(one) = self.inspect(agent).await? else {
            return Ok(BoxState {
                exists: false,
                running: false,
                used_bytes: 0,
                limit_bytes,
            });
        };
        let running = one["State"]["Running"].as_bool().unwrap_or(false);
        let used_bytes = self.usage(agent, &one).await?;
        Ok(BoxState {
            exists: true,
            running,
            used_bytes,
            limit_bytes,
        })
    }

    async fn env_file(&self, env: &[(String, String)]) -> Result<PathBuf, String> {
        let mut text = String::new();
        for (k, v) in env {
            if k.is_empty()
                || !k.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')
                || v.contains(['\n', '\r'])
            {
                return Err("an environment value cannot go into a computer".into());
            }
            text.push_str(&format!("{k}={v}\n"));
        }
        let path = self.state.join(format!("env-{}", random(8)));
        let mut file = std::fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&path)
            .map_err(|e| e.to_string())?;
        use std::io::Write;
        file.write_all(text.as_bytes())
            .and_then(|_| file.flush())
            .map_err(|e| e.to_string())?;
        Ok(path)
    }

    async fn exec(
        &self,
        agent: &str,
        command: &str,
        args: &[String],
        env: &[(String, String)],
    ) -> Result<(Child, PathBuf), String> {
        check_agent(agent)?;
        if command.is_empty() {
            return Err("the program to start is empty".into());
        }
        let one = self
            .inspect(agent)
            .await?
            .ok_or("its computer was not made yet")?;
        if one["State"]["Running"].as_bool() != Some(true) {
            return Err("its computer is not running".into());
        }
        let state = self.status(agent).await?;
        if state.used_bytes > state.limit_bytes {
            let _ = self.docker(&["kill".into(), self.container(agent)]).await;
            return Err("the computer is full".into());
        }
        let env_path = self.env_file(env).await?;
        let mut cmd = Command::new("docker");
        cmd.arg("exec")
            .arg("-i")
            .arg("--env-file")
            .arg(&env_path)
            .arg("-w")
            .arg(BOX_WORK)
            .arg(self.container(agent))
            .arg(SMIDVI_IN_BOX)
            .arg("boxrun")
            .arg("--")
            .arg(command)
            .args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true);
        let child = match cmd.spawn() {
            Ok(child) => child,
            Err(e) => {
                let _ = tokio::fs::remove_file(&env_path).await;
                return Err(format!("docker is not available: {e}"));
            }
        };
        Ok((child, env_path))
    }

    async fn put_file(&self, agent: &str, name: &str, stream: UnixStream) -> Result<(), String> {
        check_agent(agent)?;
        check_file_name(name)?;
        let one = self
            .inspect(agent)
            .await?
            .ok_or("its computer was not made yet")?;
        if one["State"]["Running"].as_bool() != Some(true) {
            return Err("its computer is not running".into());
        }
        let mut cmd = Command::new("docker");
        cmd.arg("exec")
            .arg("-i")
            .arg("--user")
            .arg("agent")
            .arg("-w")
            .arg(BOX_WORK)
            .arg(self.container(agent))
            .arg(SMIDVI_IN_BOX)
            .arg("boxput")
            .arg(name)
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .kill_on_drop(true);
        let mut child = cmd
            .spawn()
            .map_err(|e| format!("docker is not available: {e}"))?;
        let mut stdin = child.stdin.take().expect("piped");
        let mut stream = stream;
        let mut ok = true;
        loop {
            match read_frame(&mut stream).await {
                Ok(Some((FRAME_STDIN, data))) => {
                    if stdin.write_all(&data).await.is_err() {
                        ok = false;
                        break;
                    }
                }
                Ok(Some((FRAME_DONE, _))) | Ok(None) => break,
                Err(_) => {
                    ok = false;
                    break;
                }
                Ok(Some(_)) => {}
            }
        }
        let _ = stdin.shutdown().await;
        drop(stdin);
        let out = child.wait_with_output().await.map_err(|e| e.to_string())?;
        let resp = if ok && out.status.success() {
            Resp::done(None)
        } else {
            let why = String::from_utf8_lossy(&out.stderr).trim().to_string();
            Resp::bad(if why.is_empty() {
                "the file could not be put in the computer".into()
            } else {
                why
            })
        };
        write_frame(
            &mut stream,
            FRAME_ANSWER,
            &serde_json::to_vec(&resp).unwrap_or_default(),
        )
        .await
        .map_err(|e| e.to_string())?;
        if resp.ok { Ok(()) } else { Err(resp.error) }
    }
}

/// The service and, after an @, the account of a login folder.
fn split_slot(slot: &str) -> (&str, Option<&str>) {
    match slot.split_once('@') {
        Some((service, account)) => (service, Some(account)),
        None => (slot, None),
    }
}

/// Where the login of one slot is in a box.
pub fn login_root(slot: &str) -> PathBuf {
    let home = PathBuf::from(BOX_HOME);
    match split_slot(slot).1 {
        Some(_) => home.join(".smidvi-accounts").join(slot),
        None => home,
    }
}

fn allowed_service(slot: &str) -> bool {
    let (service, account) = split_slot(slot);
    if account.is_some_and(|a| {
        a.is_empty() || a.len() > 64 || !a.bytes().all(|b| b.is_ascii_alphanumeric())
    }) {
        return false;
    }
    matches!(
        service,
        "claude" | "codex" | "antigravity" | "opencode" | "qwen" | "qwen_token_plan"
    )
}

impl Boxes {
    async fn put_login(
        &self,
        agent: &str,
        service: &str,
        files: &BTreeMap<String, String>,
    ) -> Result<(), String> {
        check_agent(agent)?;
        if !allowed_service(service) {
            return Err("unknown AI service".into());
        }
        let one = self
            .inspect(agent)
            .await?
            .ok_or("its computer was not made yet")?;
        if one["State"]["Running"].as_bool() != Some(true) {
            return Err("its computer is not running".into());
        }
        let payload = serde_json::to_vec(files).map_err(|e| e.to_string())?;
        let mut child = Command::new("docker")
            .arg("exec")
            .arg("-i")
            .arg("--user")
            .arg("agent")
            .arg(self.container(agent))
            .arg(SMIDVI_IN_BOX)
            .arg("boxlogin")
            .arg("put")
            .arg(service)
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .kill_on_drop(true)
            .spawn()
            .map_err(|e| format!("docker is not available: {e}"))?;
        if let Some(mut stdin) = child.stdin.take() {
            let _ = stdin.write_all(&payload).await;
            let _ = stdin.shutdown().await;
        }
        let out = child.wait_with_output().await.map_err(|e| e.to_string())?;
        if out.status.success() {
            Ok(())
        } else {
            let why = String::from_utf8_lossy(&out.stderr).trim().to_string();
            Err(if why.is_empty() {
                "the login could not be put in the computer".into()
            } else {
                why
            })
        }
    }

    async fn put_ssh(&self, agent: &str, files: &BTreeMap<String, String>) -> Result<(), String> {
        check_agent(agent)?;
        let one = self
            .inspect(agent)
            .await?
            .ok_or("its computer was not made yet")?;
        if one["State"]["Running"].as_bool() != Some(true) {
            return Err("its computer is not running".into());
        }
        let payload = serde_json::to_vec(files).map_err(|e| e.to_string())?;
        let mut child = Command::new("docker")
            .arg("exec")
            .arg("-i")
            .arg("--user")
            .arg("agent")
            .arg(self.container(agent))
            .arg(SMIDVI_IN_BOX)
            .arg("boxssh")
            .arg("put")
            .stdin(Stdio::piped())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .kill_on_drop(true)
            .spawn()
            .map_err(|e| format!("docker is not available: {e}"))?;
        if let Some(mut stdin) = child.stdin.take() {
            let _ = stdin.write_all(&payload).await;
            let _ = stdin.shutdown().await;
        }
        let out = child.wait_with_output().await.map_err(|e| e.to_string())?;
        if out.status.success() {
            Ok(())
        } else {
            let why = String::from_utf8_lossy(&out.stderr).trim().to_string();
            Err(if why.is_empty() {
                "the SSH files could not be put in the computer".into()
            } else {
                why
            })
        }
    }

    async fn ssh_test(&self, agent: &str, alias: &str) -> Result<(), String> {
        check_agent(agent)?;
        if alias.is_empty()
            || alias.len() > 60
            || !alias
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
        {
            return Err("the SSH alias is not valid".into());
        }
        self.docker(&[
            "exec".into(),
            "--user".into(),
            "agent".into(),
            self.container(agent),
            SMIDVI_IN_BOX.into(),
            "boxssh".into(),
            "test".into(),
            alias.into(),
        ])
        .await
        .map(drop)
    }

    async fn get_login(&self, agent: &str, service: &str) -> Result<String, String> {
        check_agent(agent)?;
        if !allowed_service(service) {
            return Err("unknown AI service".into());
        }
        let one = self
            .inspect(agent)
            .await?
            .ok_or("its computer was not made yet")?;
        if one["State"]["Running"].as_bool() != Some(true) {
            return Err("its computer is not running".into());
        }
        self.docker(&[
            "exec".into(),
            "--user".into(),
            "agent".into(),
            self.container(agent),
            SMIDVI_IN_BOX.into(),
            "boxlogin".into(),
            "get".into(),
            service.into(),
        ])
        .await
    }
}

async fn handle(boxes: Arc<Boxes>, stream: UnixStream) {
    let mut reader = BufReader::new(stream);
    let mut line = String::new();
    if reader.read_line(&mut line).await.is_err() {
        return;
    }
    let req: Req = match serde_json::from_str(&line) {
        Ok(r) => r,
        Err(_) => return,
    };
    let mut stream = reader.into_inner();
    match req {
        Req::Ping => {
            let _ = write_resp(&mut stream, Resp::done(None)).await;
        }
        Req::ImageId => {
            let resp = match boxes.image_ready().await {
                Ok(id) => Resp::done_data(id),
                Err(e) => Resp::bad(e),
            };
            let _ = write_resp(&mut stream, resp).await;
        }
        Req::Status { agent } => {
            let resp = match boxes.status(&agent).await {
                Ok(s) => Resp::done(Some(s)),
                Err(e) => Resp::bad(e),
            };
            let _ = write_resp(&mut stream, resp).await;
        }
        Req::Create { agent } => {
            let resp = match boxes.create(&agent).await {
                Ok(s) => Resp::done(Some(s)),
                Err(e) => Resp::bad(e),
            };
            let _ = write_resp(&mut stream, resp).await;
        }
        Req::Offline { agent, restart } => {
            let answer = if restart {
                boxes.restart(&agent, false, true).await
            } else {
                boxes.start(&agent, false, true).await
            };
            let resp = match answer {
                Ok(s) => Resp::done(Some(s)),
                Err(e) => Resp::bad(e),
            };
            let _ = write_resp(&mut stream, resp).await;
        }
        Req::Start { agent, network } => {
            let resp = match boxes.start(&agent, network, false).await {
                Ok(s) => Resp::done(Some(s)),
                Err(e) => Resp::bad(e),
            };
            let _ = write_resp(&mut stream, resp).await;
        }
        Req::Stop { agent } => {
            let resp = match boxes.stop(&agent).await {
                Ok(s) => Resp::done(Some(s)),
                Err(e) => Resp::bad(e),
            };
            let _ = write_resp(&mut stream, resp).await;
        }
        Req::Restart { agent, network } => {
            let resp = match boxes.restart(&agent, network, false).await {
                Ok(s) => Resp::done(Some(s)),
                Err(e) => Resp::bad(e),
            };
            let _ = write_resp(&mut stream, resp).await;
        }
        Req::Remove { agent } => {
            let resp = match boxes.remove(&agent).await {
                Ok(s) => Resp::done(Some(s)),
                Err(e) => Resp::bad(e),
            };
            let _ = write_resp(&mut stream, resp).await;
        }
        Req::Exec {
            agent,
            command,
            args,
            env,
        } => match boxes.exec(&agent, &command, &args, &env).await {
            Ok((child, env_path)) => {
                if write_resp(&mut stream, Resp::done(None)).await.is_ok() {
                    proxy(child, stream).await;
                }
                let _ = tokio::fs::remove_file(&env_path).await;
            }
            Err(e) => {
                let _ = write_resp(&mut stream, Resp::bad(e)).await;
            }
        },
        Req::PutFile { agent, name } => {
            if check_agent(&agent).is_err() || check_file_name(&name).is_err() {
                let _ = write_resp(&mut stream, Resp::bad("bad file request")).await;
                return;
            }
            if write_resp(&mut stream, Resp::done(None)).await.is_ok() {
                let _ = boxes.put_file(&agent, &name, stream).await;
            }
        }
        Req::PutLogin {
            agent,
            service,
            files,
        } => {
            let resp = match boxes.put_login(&agent, &service, &files).await {
                Ok(()) => Resp::done(None),
                Err(e) => Resp::bad(e),
            };
            let _ = write_resp(&mut stream, resp).await;
        }
        Req::GetLogin { agent, service } => {
            let resp = match boxes.get_login(&agent, &service).await {
                Ok(data) => Resp::done_data(data),
                Err(e) => Resp::bad(e),
            };
            let _ = write_resp(&mut stream, resp).await;
        }
        Req::ClearLogin { agent, service } => {
            let resp = match boxes.clear_login(&agent, &service).await {
                Ok(()) => Resp::done(None),
                Err(e) => Resp::bad(e),
            };
            let _ = write_resp(&mut stream, resp).await;
        }
        Req::PutSsh { agent, files } => {
            let resp = match boxes.put_ssh(&agent, &files).await {
                Ok(()) => Resp::done(None),
                Err(e) => Resp::bad(e),
            };
            let _ = write_resp(&mut stream, resp).await;
        }
        Req::SshTest { agent, alias } => {
            let resp = match boxes.ssh_test(&agent, &alias).await {
                Ok(()) => Resp::done(None),
                Err(e) => Resp::bad(e),
            };
            let _ = write_resp(&mut stream, resp).await;
        }
    }
}

async fn write_resp(stream: &mut UnixStream, resp: Resp) -> std::io::Result<()> {
    let mut line = serde_json::to_string(&resp).unwrap_or_else(|_| "{\"ok\":false}".into());
    line.push('\n');
    stream.write_all(line.as_bytes()).await?;
    stream.flush().await
}

/// Relays one program in a box between the web server and `docker exec`.
async fn proxy(mut child: Child, stream: UnixStream) {
    let mut stdin = child.stdin.take().expect("piped");
    let stdout = child.stdout.take().expect("piped");
    let stderr = child.stderr.take().expect("piped");
    let (read_half, mut write_half) = stream.into_split();
    let (tx, mut rx) = mpsc::channel::<(u8, Vec<u8>)>(128);
    let writer = tokio::spawn(async move {
        while let Some((kind, data)) = rx.recv().await {
            if write_frame(&mut write_half, kind, &data).await.is_err() {
                break;
            }
        }
    });
    let out_tx = tx.clone();
    let out_task = tokio::spawn(async move {
        let mut stdout = stdout;
        let mut buf = vec![0u8; 32 << 10];
        loop {
            match stdout.read(&mut buf).await {
                Ok(0) | Err(_) => break,
                Ok(n) => {
                    if out_tx
                        .send((FRAME_STDOUT, buf[..n].to_vec()))
                        .await
                        .is_err()
                    {
                        break;
                    }
                }
            }
        }
    });
    let err_tx = tx.clone();
    let err_task = tokio::spawn(async move {
        let mut stderr = stderr;
        let mut buf = vec![0u8; 32 << 10];
        loop {
            match stderr.read(&mut buf).await {
                Ok(0) | Err(_) => break,
                Ok(n) => {
                    if err_tx
                        .send((FRAME_STDERR, buf[..n].to_vec()))
                        .await
                        .is_err()
                    {
                        break;
                    }
                }
            }
        }
    });
    let (eof_tx, mut eof_rx) = mpsc::channel::<()>(1);
    let reader = tokio::spawn(async move {
        let mut read_half = read_half;
        loop {
            match read_frame(&mut read_half).await {
                Ok(Some((FRAME_STDIN, data))) => {
                    if stdin.write_all(&data).await.is_err() {
                        break;
                    }
                }
                Ok(Some((FRAME_DONE, _))) | Ok(None) | Err(_) => break,
                Ok(Some(_)) => {}
            }
        }
        drop(stdin);
        let _ = eof_tx.send(()).await;
    });
    let raw_pid = child
        .id()
        .and_then(|p| rustix::process::Pid::from_raw(p as i32));
    let wait = child.wait();
    tokio::pin!(wait);
    let mut closed_first = false;
    tokio::select! {
        _ = &mut wait => {}
        _ = eof_rx.recv() => closed_first = true,
    }
    if closed_first && timeout(Duration::from_secs(4), &mut wait).await.is_err() {
        if let Some(pid) = raw_pid {
            let _ = rustix::process::kill_process(pid, rustix::process::Signal::KILL);
        }
        let _ = timeout(Duration::from_secs(2), &mut wait).await;
    }
    reader.abort();
    let _ = reader.await;
    let _ = timeout(Duration::from_secs(3), out_task).await;
    let _ = timeout(Duration::from_secs(3), err_task).await;
    let _ = tx.send((FRAME_DONE, Vec::new())).await;
    drop(tx);
    let _ = timeout(Duration::from_secs(3), writer).await;
}

async fn guard(boxes: Arc<Boxes>) {
    let wait = Duration::from_millis(boxes.b.guard_ms);
    loop {
        tokio::time::sleep(wait).await;
        let names = match boxes
            .docker(&[
                "ps".into(),
                "--filter".into(),
                "label=smidvi.box=1".into(),
                "--filter".into(),
                format!("label=smidvi.instance={}", boxes.instance),
                "--format".into(),
                "{{.Label \"smidvi.agent\"}}".into(),
            ])
            .await
        {
            Ok(s) => s,
            Err(_) => continue,
        };
        for agent in names.lines().map(str::trim).filter(|a| !a.is_empty()) {
            if check_agent(agent).is_err() {
                continue;
            }
            if let Ok(Some(one)) = boxes.inspect(agent).await {
                if one["State"]["Running"].as_bool() != Some(true) {
                    continue;
                }
                match boxes.usage(agent, &one).await {
                    Ok(used) if used > boxes.b.disk_mb << 20 => {
                        eprintln!("smidvi: boxes: {agent} is full; its computer stops");
                        let _ = boxes.docker(&["kill".into(), boxes.container(agent)]).await;
                    }
                    Ok(_) => {}
                    Err(e) => {
                        eprintln!("smidvi: boxes: {agent}: {e}; its computer stops");
                        let _ = boxes.docker(&["kill".into(), boxes.container(agent)]).await;
                    }
                }
            }
        }
    }
}

pub async fn serve(path: &Path) -> Result<(), String> {
    let text = std::fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut config = Config::parse(&text).map_err(|e| format!("{}: {e}", path.display()))?;
    if let Ok(volume) = std::env::var("SMIDVI_TOOLS_VOLUME")
        && !volume.trim().is_empty()
    {
        let volume = volume.trim().to_string();
        if !volume
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || "_.-".contains(c))
        {
            return Err("SMIDVI_TOOLS_VOLUME is one Docker volume name".into());
        }
        config.boxes.tools_volume = Some(volume);
    }
    let socket = config.boxes_socket();
    let state = socket
        .parent()
        .map(Path::to_path_buf)
        .unwrap_or_else(|| PathBuf::from("."));
    std::fs::create_dir_all(&state).map_err(|e| format!("{}: {e}", state.display()))?;
    let _ = std::fs::set_permissions(&state, std::fs::Permissions::from_mode(0o700));
    clean_env_files(&state);
    let id_path = state.join("instance");
    let instance = match std::fs::read_to_string(&id_path) {
        Ok(s) if !s.trim().is_empty() => s.trim().to_string(),
        _ => {
            let id = random(4);
            std::fs::write(&id_path, &id).map_err(|e| format!("{}: {e}", id_path.display()))?;
            id
        }
    };
    if !instance
        .chars()
        .all(|c| c.is_ascii_alphanumeric() || c == '-')
    {
        return Err("the boxes instance file is not valid".into());
    }
    let _ = std::fs::remove_file(&socket);
    let door = UnixListener::bind(&socket).map_err(|e| format!("{}: {e}", socket.display()))?;
    let _ = std::fs::set_permissions(&socket, std::fs::Permissions::from_mode(0o600));
    let boxes = Arc::new(Boxes {
        b: config.boxes.clone(),
        config,
        instance,
        state,
    });
    println!("smidvi: boxes listens on {}", socket.display());
    boxes.drop_measuring(None).await;
    tokio::spawn(guard(boxes.clone()));
    let watch_stdin = std::env::var_os("SMIDVI_WATCH_STDIN").is_some_and(|v| v != "0");
    tokio::select! {
        _ = async {
            loop {
                match door.accept().await {
                    Ok((stream, _)) => {
                        let boxes = boxes.clone();
                        tokio::spawn(async move { handle(boxes, stream).await });
                    }
                    Err(_) => tokio::time::sleep(Duration::from_millis(100)).await,
                }
            }
        } => {}
        _ = async {
            if watch_stdin {
                let mut buf = [0u8; 64];
                let mut stdin = tokio::io::stdin();
                loop {
                    match tokio::io::AsyncReadExt::read(&mut stdin, &mut buf).await {
                        Ok(0) | Err(_) => break,
                        Ok(_) => {}
                    }
                }
            } else {
                std::future::pending::<()>().await;
            }
        } => {}
    }
    let _ = std::fs::remove_file(&socket);
    Ok(())
}

fn clean_env_files(state: &Path) -> u64 {
    let mut removed = 0;
    if let Ok(list) = std::fs::read_dir(state) {
        for entry in list.flatten() {
            let name = entry.file_name();
            if name.to_string_lossy().starts_with("env-")
                && entry.path().is_file()
                && std::fs::remove_file(entry.path()).is_ok()
            {
                removed += 1;
            }
        }
    }
    removed
}

fn firewall_bin(name: &str) -> String {
    for p in [format!("/usr/sbin/{name}"), format!("/sbin/{name}")] {
        if Path::new(&p).exists() {
            return p;
        }
    }
    name.to_string()
}

async fn firewall(bin: &str, rules: &[&[&str]]) -> Result<(), String> {
    for rule in rules {
        let out = Command::new(bin)
            .args(*rule)
            .stdin(Stdio::null())
            .output()
            .await
            .map_err(|e| format!("{bin}: {e}"))?;
        if !out.status.success() {
            let why = String::from_utf8_lossy(&out.stderr).trim().to_string();
            return Err(format!("{bin} {} failed: {why}", rule.join(" ")));
        }
    }
    Ok(())
}

/// Sets the firewall inside the network namespace of one computer. Runs as root in a
/// short helper container that has only NET_ADMIN and shares the network of the box.
pub async fn netguard(args: &[String]) -> Result<(), String> {
    let mode = args.first().map(String::as_str).unwrap_or("");
    for (binary, local, private) in [
        (
            "iptables",
            "127.0.0.1/32",
            &[
                "10.0.0.0/8",
                "172.16.0.0/12",
                "192.168.0.0/16",
                "100.64.0.0/10",
                "169.254.0.0/16",
                "224.0.0.0/4",
                "255.255.255.255/32",
            ][..],
        ),
        (
            "ip6tables",
            "::1/128",
            &["fc00::/7", "fe80::/10", "ff00::/8"][..],
        ),
    ] {
        // Keep the output policy closed throughout rule replacement. Offline
        // still needs localhost for ACP, but not Docker's DNS forwarder.
        let mut rules = vec![vec!["-P", "OUTPUT", "DROP"], vec!["-F", "OUTPUT"]];
        match mode {
            "offline" => rules.push(vec![
                "-A", "OUTPUT", "-o", "lo", "-d", local, "-j", "ACCEPT",
            ]),
            "closed" => {
                rules.push(vec!["-A", "OUTPUT", "-o", "lo", "-j", "ACCEPT"]);
                for addr in private {
                    rules.push(vec!["-A", "OUTPUT", "-d", addr, "-j", "REJECT"]);
                }
                rules.push(vec!["-A", "OUTPUT", "-j", "ACCEPT"]);
            }
            "open" => rules.push(vec!["-P", "OUTPUT", "ACCEPT"]),
            _ => return Err("netguard needs open, closed or offline".into()),
        }
        let refs: Vec<_> = rules.iter().map(Vec::as_slice).collect();
        firewall(&firewall_bin(binary), &refs).await?;
    }
    Ok(())
}

// Inside a shielded computer

/// Runs the brain command inside the box and stops its whole process group when its
/// input closes, so that closing the stream from Smidvi really stops it.
pub async fn boxrun(args: &[String]) -> Result<(), String> {
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    if args.is_empty() {
        return Err("boxrun needs a program".into());
    }
    let mut cmd = Command::new(args[0]);
    cmd.args(&args[1..])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .process_group(0)
        .kill_on_drop(true);
    let mut child = cmd.spawn().map_err(|e| format!("{}: {e}", args[0]))?;
    let raw_pid = child.id();
    let mut stdin = child.stdin.take().expect("piped");
    let stdout = child.stdout.take().expect("piped");
    let stderr = child.stderr.take().expect("piped");
    let out_task = tokio::spawn(async move {
        let mut stdout = stdout;
        let mut out = tokio::io::stdout();
        let _ = tokio::io::copy(&mut stdout, &mut out).await;
        let _ = out.flush().await;
    });
    let err_task = tokio::spawn(async move {
        let mut stderr = stderr;
        let mut err = tokio::io::stderr();
        let _ = tokio::io::copy(&mut stderr, &mut err).await;
        let _ = err.flush().await;
    });
    // A plain thread reads stdin, so that a stopped program can end this process
    // without waiting for a blocking read of its own.
    let (send_input, mut input) = mpsc::channel::<Vec<u8>>(16);
    std::thread::spawn(move || {
        use std::io::Read;
        let mut source = std::io::stdin();
        let mut buf = vec![0u8; 16 << 10];
        loop {
            match source.read(&mut buf) {
                Ok(0) | Err(_) => {
                    let _ = send_input.blocking_send(Vec::new());
                    break;
                }
                Ok(n) => {
                    if send_input.blocking_send(buf[..n].to_vec()).is_err() {
                        break;
                    }
                }
            }
        }
    });
    loop {
        tokio::select! {
            _ = child.wait() => break,
            got = input.recv() => match got {
                Some(chunk) if !chunk.is_empty() => {
                    if stdin.write_all(&chunk).await.is_err()
                        || stdin.flush().await.is_err()
                    {
                        break;
                    }
                }
                _ => break,
            }
        }
    }
    if let Some(pid) = raw_pid.and_then(|p| rustix::process::Pid::from_raw(p as i32)) {
        let _ = rustix::process::kill_process_group(pid, rustix::process::Signal::KILL);
    }
    drop(stdin);
    let _ = timeout(Duration::from_secs(2), out_task).await;
    let _ = timeout(Duration::from_secs(2), err_task).await;
    Ok(())
}

/// Receives one file into the inbox of the box. Only a plain name is allowed.
pub async fn boxput(name: &str) -> Result<(), String> {
    check_file_name(name)?;
    let inbox = PathBuf::from(BOX_WORK).join("inbox");
    std::fs::create_dir_all(&inbox).map_err(|e| format!("{}: {e}", inbox.display()))?;
    let path = inbox.join(name);
    let mut file = tokio::fs::File::create(&path)
        .await
        .map_err(|e| format!("{}: {e}", path.display()))?;
    let mut input = tokio::io::stdin();
    tokio::io::copy(&mut input, &mut file)
        .await
        .map_err(|e| e.to_string())?;
    file.flush().await.map_err(|e| e.to_string())?;
    Ok(())
}

fn login_target(slot: &str, key: &str) -> Result<PathBuf, String> {
    let service = split_slot(slot).0;
    let ok = match service {
        "claude" => key == ".credentials.json",
        "codex" => key == "auth.json",
        "opencode" => key == "auth.json" || key == "auth-export.json",
        "qwen" | "qwen_token_plan" => key == ".qwen/settings.json",
        "antigravity" => {
            (key.starts_with(".gemini/")
                || key.starts_with(".config/antigravity/")
                || key.starts_with(".local/share/antigravity/"))
                && key != ".gemini/antigravity-cli/settings.json"
                && key != ".gemini/antigravity-cli/hooks.json"
                && !key
                    .split('/')
                    .any(|p| p.is_empty() || p == "." || p == "..")
                && key
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || "._-/".contains(c))
        }
        _ => false,
    };
    if !ok {
        return Err("a login file with a name that is not allowed".into());
    }
    let path = match service {
        "claude" => PathBuf::from(".claude").join(key),
        "codex" => PathBuf::from(".codex").join(key),
        "opencode" => PathBuf::from(".local/share/opencode").join(key),
        _ => PathBuf::from(key),
    };
    Ok(login_root(slot).join(path))
}

fn clear_login_files(slot: &str) -> Result<(), String> {
    let (service, account) = split_slot(slot);
    if account.is_some() {
        return match std::fs::remove_dir_all(login_root(slot)) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.to_string()),
            _ => Ok(()),
        };
    }
    // The plain name of a service clears the folders of its single accounts too.
    let more = format!("{service}@");
    let folders = PathBuf::from(BOX_HOME).join(".smidvi-accounts");
    for entry in std::fs::read_dir(folders).into_iter().flatten().flatten() {
        if entry.file_name().to_string_lossy().starts_with(&more) {
            std::fs::remove_dir_all(entry.path()).map_err(|e| e.to_string())?;
        }
    }
    let remove = |key: &str| -> Result<(), String> {
        let path = login_target(service, key)?;
        match std::fs::remove_file(&path) {
            Ok(()) => Ok(()),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
            Err(e) => Err(format!("{}: {e}", path.display())),
        }
    };
    match service {
        "claude" => remove(".credentials.json")?,
        "codex" => remove("auth.json")?,
        "opencode" => {
            remove("auth.json")?;
            remove("auth-export.json")?;
        }
        "qwen" | "qwen_token_plan" => remove(".qwen/settings.json")?,
        "antigravity" => {
            for root in [
                PathBuf::from(BOX_HOME).join(".gemini"),
                PathBuf::from(BOX_HOME).join(".config/antigravity"),
                PathBuf::from(BOX_HOME).join(".local/share/antigravity"),
            ] {
                let mut stack = vec![(root, 0usize)];
                while let Some((dir, depth)) = stack.pop() {
                    if depth > 5 {
                        continue;
                    }
                    let Ok(list) = std::fs::read_dir(&dir) else {
                        continue;
                    };
                    for entry in list.flatten() {
                        let path = entry.path();
                        if path.is_dir() {
                            let name = entry.file_name().to_string_lossy().to_string();
                            if !matches!(name.as_str(), "cache" | "conversations" | "logs") {
                                stack.push((path, depth + 1));
                            }
                        } else if let Ok(rel) = path.strip_prefix(BOX_HOME) {
                            let key = rel.to_string_lossy().replace('\\', "/");
                            let lower = key.to_lowercase();
                            if key == ".gemini/antigravity-cli/settings.json"
                                || key == ".gemini/antigravity-cli/hooks.json"
                            {
                                continue;
                            }
                            if ["auth", "cred", "oauth", "token", "keyring"]
                                .iter()
                                .any(|word| lower.contains(word))
                            {
                                let _ = std::fs::remove_file(&path);
                            }
                        }
                    }
                }
            }
        }
        _ => {}
    }
    Ok(())
}

/// Receives the SSH key and config of one agent into its own home.
pub async fn boxssh(args: &[String]) -> Result<(), String> {
    if args.first().map(String::as_str) == Some("test") {
        let alias = args.get(1).map(String::as_str).unwrap_or("");
        if alias.is_empty()
            || alias.len() > 60
            || !alias
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
        {
            return Err("boxssh test alias".into());
        }
        let out = Command::new("ssh")
            .args([
                "-o",
                "BatchMode=yes",
                "-o",
                "IdentitiesOnly=yes",
                "-o",
                "StrictHostKeyChecking=yes",
                "-o",
                "ConnectTimeout=8",
                alias,
                "true",
            ])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::piped())
            .output()
            .await
            .map_err(|e| format!("ssh is not available: {e}"))?;
        if out.status.success() {
            return Ok(());
        }
        let why = String::from_utf8_lossy(&out.stderr);
        let why = why
            .lines()
            .rev()
            .find(|l| !l.trim().is_empty())
            .unwrap_or("the SSH server refused the connection")
            .trim();
        return Err(why.to_string());
    }
    if args.first().map(String::as_str) != Some("put") {
        return Err("boxssh put|test".into());
    }
    let mut input = String::new();
    tokio::io::AsyncReadExt::read_to_string(&mut tokio::io::stdin(), &mut input)
        .await
        .map_err(|e| e.to_string())?;
    let files: BTreeMap<String, String> =
        serde_json::from_str(&input).map_err(|_| "the SSH data is not valid")?;
    if files.len() > 4 {
        return Err("too many SSH files".into());
    }
    let dir = PathBuf::from(BOX_HOME).join(".ssh");
    std::fs::create_dir_all(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    let _ = std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o700));
    for (name, content) in files {
        if !matches!(
            name.as_str(),
            "id_ed25519" | "id_ed25519.pub" | "config" | "known_hosts"
        ) {
            return Err("an SSH file with a name that is not allowed".into());
        }
        if content.len() > (64 << 10) {
            return Err("an SSH file is too large".into());
        }
        let path = dir.join(&name);
        let mut file = std::fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .mode(0o600)
            .open(&path)
            .map_err(|e| format!("{}: {e}", path.display()))?;
        use std::io::Write;
        file.write_all(content.as_bytes())
            .and_then(|_| file.flush())
            .map_err(|e| e.to_string())?;
    }
    Ok(())
}

/// Reads or writes only the login files of one service inside a computer.
pub async fn boxlogin(args: &[String]) -> Result<(), String> {
    let (mode, slot) = (
        args.first().map(String::as_str).unwrap_or(""),
        args.get(1).map(String::as_str).unwrap_or(""),
    );
    if !matches!(mode, "put" | "get" | "clear") || !allowed_service(slot) {
        return Err("boxlogin put|get|clear service".into());
    }
    if mode == "clear" {
        return clear_login_files(slot);
    }
    if mode == "put" {
        let mut input = String::new();
        tokio::io::AsyncReadExt::read_to_string(&mut tokio::io::stdin(), &mut input)
            .await
            .map_err(|e| e.to_string())?;
        let files: BTreeMap<String, String> =
            serde_json::from_str(&input).map_err(|_| "the login data is not valid")?;
        if files.len() > 16 {
            return Err("too many login files".into());
        }
        for (key, b64) in files {
            let path = login_target(slot, &key)?;
            let bytes = base64::engine::general_purpose::STANDARD
                .decode(&b64)
                .map_err(|_| "the login data is not valid")?;
            if bytes.len() > (256 << 10) {
                return Err("a login file is too large".into());
            }
            if let Some(dir) = path.parent() {
                std::fs::create_dir_all(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
            }
            let mut file = std::fs::OpenOptions::new()
                .write(true)
                .create(true)
                .truncate(true)
                .mode(0o600)
                .open(&path)
                .map_err(|e| format!("{}: {e}", path.display()))?;
            use std::io::Write;
            file.write_all(&bytes)
                .and_then(|_| file.flush())
                .map_err(|e| e.to_string())?;
        }
        return Ok(());
    }
    let mut out = BTreeMap::new();
    let mut read = |key: &str| -> Result<(), String> {
        let path = login_target(slot, key)?;
        if let Ok(bytes) = std::fs::read(&path)
            && bytes.len() <= (256 << 10)
        {
            out.insert(
                key.to_string(),
                base64::engine::general_purpose::STANDARD.encode(bytes),
            );
        }
        Ok(())
    };
    let home = login_root(slot);
    match split_slot(slot).0 {
        "claude" => read(".credentials.json")?,
        "codex" => read("auth.json")?,
        "opencode" => {
            read("auth.json")?;
            read("auth-export.json")?;
        }
        "qwen" | "qwen_token_plan" => read(".qwen/settings.json")?,
        "antigravity" => {
            for root in [
                home.join(".gemini"),
                home.join(".config/antigravity"),
                home.join(".local/share/antigravity"),
            ] {
                let mut stack = vec![(root, 0usize)];
                while let Some((dir, depth)) = stack.pop() {
                    if depth > 5 {
                        continue;
                    }
                    let Ok(list) = std::fs::read_dir(&dir) else {
                        continue;
                    };
                    for entry in list.flatten() {
                        let path = entry.path();
                        if path.is_dir() {
                            let name = entry.file_name().to_string_lossy().to_string();
                            if !matches!(name.as_str(), "cache" | "conversations" | "logs") {
                                stack.push((path, depth + 1));
                            }
                        } else if let Ok(rel) = path.strip_prefix(&home) {
                            let key = rel.to_string_lossy().replace('\\', "/");
                            let lower = key.to_lowercase();
                            if key == ".gemini/antigravity-cli/settings.json"
                                || key == ".gemini/antigravity-cli/hooks.json"
                            {
                                continue;
                            }
                            if ["auth", "cred", "oauth", "token", "keyring"]
                                .iter()
                                .any(|word| lower.contains(word))
                            {
                                let _ = read(&key);
                            }
                        }
                    }
                }
            }
        }
        _ => {}
    }
    println!(
        "{}",
        serde_json::to_string(&out).map_err(|e| e.to_string())?
    );
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn the_env_file_is_private_at_once_and_old_files_are_cleaned() {
        let dir = std::env::temp_dir().join(format!("smidvi-boxes-{}", random(6)));
        std::fs::create_dir_all(&dir).unwrap();
        let text = format!(
            "listen='127.0.0.1:1'\ndata='{}'\nweb='/w'\nzone='Europe/Amsterdam'\ntrusted_proxy='127.0.0.1'\n[boxes]\nsocket='{}'\n",
            dir.display(),
            dir.join("boxes.sock").display()
        );
        let config = Config::parse(&text).unwrap();
        let boxes = Boxes {
            b: config.boxes.clone(),
            config,
            instance: "test".into(),
            state: dir.clone(),
        };
        let path = boxes.env_file(&[("A".into(), "one".into())]).await.unwrap();
        let mode = std::fs::metadata(&path).unwrap().permissions().mode() & 0o777;
        assert_eq!(mode, 0o600);
        std::fs::write(dir.join("env-old"), "OLD").unwrap();
        assert_eq!(clean_env_files(&dir), 2);
        assert!(!path.exists() && !dir.join("env-old").exists());
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn names_are_checked_before_they_become_paths_or_containers() {
        assert!(check_agent("a1b2c3d4").is_ok());
        assert!(check_agent("probe-claude").is_ok());
        assert!(check_agent("../etc").is_err());
        assert!(check_agent("-bad").is_err());
        assert!(check_agent("").is_err());
        assert!(check_file_name("abcd1234-file.txt").is_ok());
        assert!(check_file_name("../x").is_err());
        assert!(check_file_name(".hidden").is_err());
    }
}
