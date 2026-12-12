//! One headless player per stdio connection. No renderer, local control listener or operator API.
#[path = "agent/mcp.rs"]
mod mcp;

use anyhow::{Context, Result, ensure};
use clap::Parser;
use rustcraft_net::{
    agent::{self, Action},
    client::{AgentClient, Target},
    host::{Config, RunningHost},
    identity::random_join_code,
};
use serde_json::{Value, json};
use std::{
    fs::{self, File},
    io::{self, BufRead, Read, Write},
    net::SocketAddr,
    path::PathBuf,
    time::Duration,
};
use tokio::sync::mpsc;

#[derive(Parser)]
#[command(
    version,
    about = "Play RustCraft via JSON lines or MCP. Send {} to look. Without --join, play a private local Survival world."
)]
struct Options {
    /// Multiplayer host. Reads a private join code from RUSTCRAFT_JOIN_CODE.
    #[arg(long)]
    join: Option<SocketAddr>,
    /// Verify the server's 64-character hex certificate fingerprint before sending the invite.
    #[arg(long, requires = "join")]
    fingerprint: Option<String>,
    /// Player name and default profile selector.
    #[arg(long, default_value = "Agent")]
    name: String,
    /// Persistent identity and solo world directory (defaults to app data by name).
    #[arg(long, conflicts_with = "temporary")]
    profile: Option<PathBuf>,
    /// Discard the fresh identity and solo world when this session ends.
    #[arg(long)]
    temporary: bool,
    /// Serve the play tool over MCP stdio instead of plain JSON lines.
    #[arg(long)]
    mcp: bool,
    /// Print controls and JSON schema without connecting.
    #[arg(long)]
    describe: bool,
}

struct Session {
    client: AgentClient,
    host: Option<RunningHost>,
    _lock: File,
    _temporary: Option<tempfile::TempDir>,
}

impl Session {
    async fn start(opts: &Options) -> Result<Self> {
        let name = opts.name.trim();
        ensure!(
            !name.is_empty() && name.len() <= 48 && !name.chars().any(char::is_control),
            "Use a player name of 1 to 48 bytes"
        );
        if let Some(pin) = &opts.fingerprint {
            ensure!(!pin.trim().is_empty(), "Enter a server fingerprint");
        }
        let temporary = opts.temporary.then(tempfile::tempdir).transpose()?;
        let root = if let Some(tmp) = &temporary {
            tmp.path().to_owned()
        } else if let Some(path) = &opts.profile {
            path.clone()
        } else {
            std::env::var_os("RUSTCRAFT_DATA_DIR")
                .filter(|dir| !dir.is_empty())
                .map(PathBuf::from)
                .or_else(|| {
                    directories::ProjectDirs::from("org", "Breadstick Labs", "RustCraft")
                        .map(|dirs| dirs.data_local_dir().to_owned())
                })
                .context("Use --profile to specify a directory")?
                .join("agents")
                .join(hex::encode(name))
        };
        fs::create_dir_all(&root)?;
        let lock = File::options()
            .write(true)
            .create(true)
            .truncate(false)
            .open(root.join("session.lock"))?;
        fs2::FileExt::try_lock_exclusive(&lock)
            .context("Profile in use. Choose another --name or --profile")?;
        let (target, host) = if let Some(addr) = opts.join {
            (
                Target::direct(
                    addr,
                    std::env::var("RUSTCRAFT_JOIN_CODE").unwrap_or_default(),
                ),
                None,
            )
        } else {
            let code = random_join_code();
            let host = RunningHost::start(Config {
                bind: "127.0.0.1:0".parse()?,
                advertised: None,
                directory: None,
                name: "Solo".into(),
                seed: rand::random::<u64>().to_string(),
                folder: root.join("world"),
                import: None,
                capacity: 1,
                code: code.clone(),
                lan: false,
            })
            .await?;
            let mut target = Target::direct(host.address, code);
            target.fingerprint = Some(host.fingerprint);
            (target, Some(host))
        };
        let client = AgentClient::connect_checked(
            target,
            name,
            &root.join("network"),
            opts.fingerprint.as_deref().unwrap_or_default(),
        )
        .await?;
        Ok(Self {
            client,
            host,
            _lock: lock,
            _temporary: temporary,
        })
    }
}

fn lines() -> mpsc::Receiver<Vec<u8>> {
    let (tx, rx) = mpsc::channel(1);
    // A dedicated reader lets us keep the connection alive and shut down on
    // disconnect without waiting on an uncancellable async stdin read.
    std::thread::spawn(move || {
        let mut stdin = io::stdin().lock();
        loop {
            let mut line = Vec::new();
            match stdin.by_ref().take(8193).read_until(b'\n', &mut line) {
                Ok(0) | Err(_) => break,
                Ok(_)
                    if line.len() > 8192
                        && !line.ends_with(b"\n")
                        && stdin.skip_until(b'\n').is_err() =>
                {
                    break;
                }
                _ => {}
            }
            if tx.blocking_send(line).is_err() {
                break;
            }
        }
    });
    rx
}

async fn run(opts: &Options, session: &mut Option<Session>) -> Result<()> {
    let mut stdin = lines();
    let mut mcp = mcp::Protocol::default();
    // MCP pings and notifications are local. They must not postpone the
    // heartbeat to the game host while the player is deciding what to do.
    let mut heartbeat = tokio::time::interval(Duration::from_secs(3));
    heartbeat.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    loop {
        let line = tokio::select! {
            line = stdin.recv() => match line { Some(line) => line, None => break },
            _ = heartbeat.tick(), if session.is_some() => {
                if let Some(s) = session {
                    s.client.exchange(None).await?;
                }
                continue;
            }
        };
        let parsed = if line.len() > 8192 {
            Err("Input exceeds 8192 bytes".into())
        } else {
            serde_json::from_slice::<Value>(&line).map_err(|e| e.to_string())
        };
        let request = if opts.mcp {
            mcp.request(parsed)
        } else {
            match parsed {
                Ok(v) => mcp::Request::Play(Value::Null, v),
                Err(e) => mcp::Request::Reply(json!({"error":e})),
            }
        };
        let reply = match request {
            mcp::Request::Notification => continue,
            mcp::Request::Reply(reply) => reply,
            mcp::Request::Play(id, args) => {
                let result = async {
                    ensure!(args.is_object(), "Expected a JSON object");
                    let action: Action = serde_json::from_value(args)?;
                    action.validate()?;
                    if session.is_none() {
                        *session = Some(Session::start(opts).await?);
                    }
                    let s = session.as_mut().unwrap();
                    let data = s.client.exchange(Some(&action)).await?;
                    heartbeat.reset();
                    anyhow::Ok(serde_json::from_str::<Value>(&data)?)
                }
                .await
                .unwrap_or_else(|e| json!({"error":format!("{e:#}")}));
                if opts.mcp {
                    mcp::tool_result(id, result)
                } else {
                    result
                }
            }
        };
        writeln!(io::stdout(), "{reply}")?;
        io::stdout().flush()?;
    }
    Ok(())
}

#[tokio::main(flavor = "current_thread")]
async fn main() -> Result<()> {
    let opts = Options::parse();
    if opts.describe {
        println!(
            "{}",
            json!({"instructions":agent::GUIDE,"inputSchema":agent::schema()})
        );
        return Ok(());
    }
    let mut session = None;
    let result = tokio::select! {
        result = run(&opts, &mut session) => result,
        signal = tokio::signal::ctrl_c() => signal.map_err(Into::into),
    };
    if let Some(s) = session {
        drop(s.client);
        if let Some(host) = s.host {
            host.shutdown().await?;
        }
    }
    result
}
