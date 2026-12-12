mod admin;
use anyhow::{Result, ensure};
use clap::Parser;
use rustcraft_net::host::{Config, RunningHost};
use std::{io::BufRead, net::SocketAddr, path::PathBuf};
use tokio::sync::mpsc;

#[derive(Parser)]
#[command(
    name = "rustcraft-server",
    version,
    about = "Host a persistent 3D multiplayer world over QUIC"
)]
struct Options {
    /// UDP address. Choose --private, --public or a code to serve remote players.
    #[arg(long, default_value = "127.0.0.1:45210")]
    bind: SocketAddr,
    /// Optional browser WebSocket listener. Use a TLS reverse proxy for remote play.
    #[arg(long, num_args=0..=1, default_missing_value="127.0.0.1:45211")]
    web: Option<SocketAddr>,
    /// Check the local game socket against the certificate stored in --world, then exit.
    #[arg(long)]
    health_check: bool,
    #[arg(long)]
    advertise: Option<SocketAddr>,
    #[arg(long, env = "RUSTCRAFT_DIRECTORY")]
    directory: Option<String>,
    #[arg(long, default_value = "My world")]
    name: String,
    #[arg(long, default_value = "Expedition")]
    seed: String,
    #[arg(long, default_value = "world")]
    world: PathBuf,
    #[arg(long)]
    import: Option<PathBuf>,
    #[arg(long, default_value_t = 8)]
    capacity: u32,
    /// Generate and reuse a random invite in the world's join-code file.
    #[arg(long, conflicts_with_all = ["public", "code"])]
    private: bool,
    /// Explicitly allow remote connections without a join code.
    #[arg(long, conflicts_with = "code")]
    public: bool,
    /// Shared invite. Prefer --private or the environment over command-line secrets.
    #[arg(long, env = "RUSTCRAFT_JOIN_CODE", hide_env_values = true)]
    code: Option<String>,
    #[arg(long)]
    no_lan: bool,
    /// Start new worlds in Creative mode.
    #[arg(long)]
    creative: bool,
    /// Generate new worlds without structure features.
    #[arg(long)]
    no_structures: bool,
    #[arg(long,value_parser=["peaceful","easy","normal","hard"])]
    difficulty: Option<String>,
    #[arg(long,action=clap::ArgAction::Set)]
    spawn_animals: Option<bool>,
    #[arg(long,action=clap::ArgAction::Set)]
    spawn_monsters: Option<bool>,
    #[arg(long,action=clap::ArgAction::Set)]
    pvp: Option<bool>,
    /// Enable the UDP challenge/status endpoint, optionally at ADDRESS:PORT.
    #[arg(long, num_args=0..=1,default_missing_value="127.0.0.1:25565")]
    query: Option<SocketAddr>,
    /// Enable the loopback TCP console. Set RUSTCRAFT_RCON_PASSWORD for authentication.
    #[arg(long,num_args=0..=1,default_missing_value="127.0.0.1:25575")]
    rcon: Option<SocketAddr>,
}

impl Options {
    fn join_code(&self) -> Result<String> {
        if self.private {
            return rustcraft_net::identity::private_join_code(&self.world);
        }
        let code = self.code.as_deref().unwrap_or_default();
        ensure!(
            (self.bind.ip().is_loopback() && self.web.is_none_or(|addr| addr.ip().is_loopback()))
                || self.public
                || !code.is_empty(),
            "Choose --private, set RUSTCRAFT_JOIN_CODE or explicitly allow open access with --public"
        );
        Ok(code.to_owned())
    }
}
async fn quit(host: &RunningHost) {
    let (tx, mut rx) = mpsc::channel::<String>(16);
    std::thread::spawn(move || {
        for line in std::io::stdin().lock().lines().map_while(Result::ok) {
            if tx.blocking_send(line).is_err() {
                break;
            }
        }
    });
    let console = async {
        loop {
            tokio::select! {
                Some(line) = rx.recv() => match host.console(&line).await {
                    Ok(reply) if !reply.is_empty() => println!("{reply}"),
                    Ok(_) => {},
                    Err(e) => eprintln!("{e}"),
                },
                _ = tokio::time::sleep(std::time::Duration::from_millis(200)) => {
                    if host.finished() { break; }
                }
            }
        }
    };
    #[cfg(unix)]
    let terminate = async {
        let mut sig = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
            .expect("install SIGTERM handler");
        sig.recv().await;
    };
    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();
    tokio::select! {_=console=>{},_=tokio::signal::ctrl_c()=>{},_=terminate=>{}}
}
#[tokio::main(worker_threads = 2)]
async fn main() -> Result<()> {
    let o = Options::parse();
    if o.health_check {
        return rustcraft_net::client::check_local(o.bind, &o.world).await;
    }
    let code = o.join_code()?;
    let services = admin::Services::bind(o.query, o.rcon).await?;
    let mode = if o.creative {
        rustcraft_survival::progress::Mode::Creative
    } else {
        rustcraft_survival::progress::Mode::Survival
    };
    use rustcraft_survival::Difficulty;
    let rules = rustcraft_net::host::RuleOptions {
        difficulty: o.difficulty.as_deref().map(|d| match d {
            "peaceful" => Difficulty::Peaceful,
            "easy" => Difficulty::Easy,
            "hard" => Difficulty::Hard,
            _ => Difficulty::Normal,
        }),
        spawn_animals: o.spawn_animals,
        spawn_monsters: o.spawn_monsters,
        pvp: o.pvp,
    };
    let host = RunningHost::start_with_web(
        Config {
            bind: o.bind,
            advertised: o.advertise,
            directory: o.directory,
            name: o.name.clone(),
            seed: o.seed,
            folder: o.world,
            import: o.import,

            capacity: o.capacity,
            code,
            lan: !o.no_lan && !o.bind.ip().is_loopback(),
        },
        mode,
        !o.no_structures,
        rules,
        o.web,
    )
    .await?;
    println!(
        "Game listening on {} · certificate {}",
        host.address,
        hex::encode(host.fingerprint)
    );
    if let Some(web) = host.web_address {
        println!("Browser WebSocket listening on {web}");
    }
    if o.private {
        println!("Private game. Read the join-code file in the world folder to invite players.");
    }
    println!("Type help for server commands. Type stop to save and shut down.");
    let result =
        tokio::select! {()=quit(&host)=>Ok(()),r=services.run(&host,&o.name,o.capacity)=>r};
    host.shutdown().await?;
    result
}
