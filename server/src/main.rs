//! Smidvi: your own agents, in your own place.

mod accounts;
mod acp;
mod activity;
mod agent_library;
mod agui;
mod auth;
#[cfg(unix)]
#[path = "boxes.rs"]
mod boxes;
#[cfg(not(unix))]
#[path = "boxes_stub.rs"]
mod boxes;
mod clock;
mod config;
mod connections;
mod files;
mod http;
mod hub;
mod import;
mod limits;
mod mail;
mod members;
mod persona;
mod pool;
mod push;
mod reply;
mod run;
mod settings;
mod skills;
mod ssh;
mod storage_cleanup;
mod store;
mod tools;
mod updates;
mod vault;
mod vault_items;
mod visitor;
mod web;
mod workflows;

use smidvi_shared::RightsMode;
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::Arc;

#[cfg(unix)]
use tokio::signal::unix::{SignalKind, signal};

const HELP: &str = "smidvi serve [smidvi.toml]   runs Smidvi
smidvi check [smidvi.toml]   checks the settings and stops
smidvi import OLD.db FILES [smidvi.toml]
                           fills a new Smidvi with the data of the previous app
smidvi pack FOLDER          packs the built web app
smidvi tools                the tools of an agent, started by its brain
smidvi boxes [smidvi.toml]   the small part with Docker access for shielded computers
smidvi --help               shows this short help
";

#[tokio::main]
async fn main() -> ExitCode {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let args: Vec<&str> = args.iter().map(String::as_str).collect();
    let settings = |rest: &[&str]| PathBuf::from(rest.first().copied().unwrap_or("smidvi.toml"));
    let done = match args.as_slice() {
        ["--help"] | ["-h"] | ["help"] => {
            println!("{HELP}");
            return ExitCode::SUCCESS;
        }
        ["serve", rest @ ..] if rest.len() < 2 => serve(&settings(rest)).await,
        ["check", rest @ ..] if rest.len() < 2 => {
            config::Config::load(&settings(rest)).map(|_| println!("ok"))
        }
        ["import", old, files, rest @ ..] if rest.len() < 2 => {
            config::Config::load(&settings(rest))
                .and_then(|c| import::run(&c, Path::new(old), Path::new(files)))
                .map(|said| println!("{said}"))
        }
        ["pack", folder] => web::pack(Path::new(folder))
            .map(|(b, a)| println!("{b} bytes became {a}"))
            .map_err(|e| e.to_string()),
        ["tools"] => tools::bridge().await,
        ["boxes", rest @ ..] if rest.len() < 2 => boxes::serve(&settings(rest)).await,
        ["netguard", mode] => boxes::netguard(&[mode.to_string()]).await,
        ["boxrun", "--", rest @ ..] => {
            boxes::boxrun(&rest.iter().map(|s| s.to_string()).collect::<Vec<_>>()).await
        }
        ["boxput", name] => boxes::boxput(name).await,
        ["boxlogin", mode, service] => {
            boxes::boxlogin(&[mode.to_string(), service.to_string()]).await
        }
        ["boxssh", rest @ ..] => {
            boxes::boxssh(&rest.iter().map(|s| s.to_string()).collect::<Vec<_>>()).await
        }
        _ => Err("unknown command; use smidvi --help for the short list".into()),
    };
    match done {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            let internal = matches!(
                args.first().copied(),
                Some("boxrun" | "boxput" | "boxlogin" | "boxssh" | "netguard")
            );
            if internal {
                eprintln!("{e}");
            } else {
                eprintln!("smidvi: {e}");
            }
            ExitCode::FAILURE
        }
    }
}

async fn serve(path: &Path) -> Result<(), String> {
    let config = config::Config::load(path)?;
    let say = |what: &Path| {
        let what = what.display().to_string();
        move |e: std::io::Error| format!("{what}: {e}")
    };
    std::fs::create_dir_all(config.data.join("files")).map_err(say(&config.data))?;
    // Conversations are in here. Nobody else on this computer has to read them.
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&config.data, std::fs::Permissions::from_mode(0o700))
            .map_err(say(&config.data))?;
    }
    // One server per data folder. The lock is held by the operating system and
    // disappears by itself when this process stops or crashes.
    let lock_path = config.data.join("serve.lock");
    let mut lock_opts = std::fs::OpenOptions::new();
    lock_opts.create(true).read(true).write(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        lock_opts.mode(0o600);
    }
    let lock_file = lock_opts.open(&lock_path).map_err(say(&lock_path))?;
    if let Err(e) = fs2::FileExt::try_lock_exclusive(&lock_file) {
        return Err(format!(
            "another Smidvi server is already using this data folder; stop it first ({e})"
        ));
    }
    let web = web::Web::load(&config.web)?;
    let store = store::Store::open(&config.data.join("smidvi.db"))?;
    store
        .ensure_rights(config.rights.mode.unwrap_or(RightsMode::Shielded))
        .map_err(|e| format!("rights: {e}"))?;
    let listen = config.listen;
    let hub = Arc::new(hub::Hub::new(config, store).map_err(|e| match e {
        smidvi_shared::Fault::Other(t) => t,
        other => format!("{other:?}"),
    })?);
    workflows::recover(&hub).map_err(|e| format!("workflows: {e:?}"))?;
    accounts::recover_startup(&hub).map_err(|e| match e {
        smidvi_shared::Fault::Other(t) => t,
        other => format!("{other:?}"),
    })?;
    if auth::setup_code(&hub)?.is_some() {
        println!(
            "smidvi: use smidvi link or read setup-code in the data folder to create the owner"
        );
    }
    // Before anything new starts: finish what a stop cut off.
    run::clean(&hub, None);
    files::clean(&hub);
    tools::listen(&hub).map_err(|e| format!("tools: {e}"))?;
    hub.catch_up();
    tokio::spawn(hub.clone().keep_time());
    updates::start_if_configured(&hub);

    let (close, closing) = tokio::sync::watch::channel(false);
    let app = Arc::new(http::App::new(hub.clone(), web, closing.clone()));
    let door = tokio::net::TcpListener::bind(listen)
        .await
        .map_err(|e| format!("{listen}: {e}"))?;
    println!("smidvi: {} listens on {listen}", env!("CARGO_PKG_VERSION"));
    #[cfg(unix)]
    let mut term = signal(SignalKind::terminate()).map_err(|e| e.to_string())?;
    #[cfg(unix)]
    let mut hangup = signal(SignalKind::hangup()).map_err(|e| e.to_string())?;
    let watch_stdin = std::env::var_os("SMIDVI_WATCH_STDIN").is_some_and(|v| v != "0");
    tokio::spawn(async move {
        tokio::select! {
            _ = async {
                #[cfg(unix)]
                {
                    let _ = term.recv().await;
                }
                #[cfg(not(unix))]
                std::future::pending::<()>().await;
            } => {}
            _ = async {
                #[cfg(unix)]
                {
                    let _ = hangup.recv().await;
                }
                #[cfg(not(unix))]
                std::future::pending::<()>().await;
            } => {}
            _ = tokio::signal::ctrl_c() => {}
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
        let _ = close.send(true);
    });
    let mut stop = closing.clone();
    let server = axum::serve(
        door,
        http::routes(app).into_make_service_with_connect_info::<SocketAddr>(),
    )
    .with_graceful_shutdown(async move {
        let _ = stop.wait_for(|c| *c).await;
    });
    let mut late = closing;
    tokio::select! {
        done = server => done.map_err(|e| e.to_string())?,
        // A large download does not keep it alive.
        _ = async { let _ = late.wait_for(|c| *c).await; tokio::time::sleep(std::time::Duration::from_secs(5)).await } => {}
    }
    for m in hub.live().writing.values() {
        let _ = hub.store.keep(m);
    }
    // Stop running brains now; dropping the client closes the whole program group.
    run::reset_all(&hub);
    tokio::time::sleep(std::time::Duration::from_millis(150)).await;
    drop(lock_file);
    Ok(())
}
