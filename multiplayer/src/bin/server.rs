mod admin;
use anyhow::{Context, Result, ensure};
use clap::{CommandFactory, FromArgMatches, Parser, ValueEnum, parser::ValueSource};
use rustcraft_net::host::{BrowserConfig, Config, Invitation, RunningHost, StartupPermissions};
use std::{
    io::BufRead,
    net::SocketAddr,
    path::{Path, PathBuf},
};
use tokio::sync::mpsc;

#[derive(Clone, Copy, PartialEq, ValueEnum)]
enum Access {
    Private,
    Public,
}

// An explicit "off" also works when the container image enables a listener.
#[derive(Clone, Copy)]
struct Listener(Option<SocketAddr>);

impl std::str::FromStr for Listener {
    type Err = &'static str;
    fn from_str(value: &str) -> Result<Self, Self::Err> {
        if value == "off" {
            Ok(Self(None))
        } else {
            value
                .parse()
                .map(|addr| Self(Some(addr)))
                .map_err(|_| "Expected IP:PORT or off")
        }
    }
}

fn read_secret(path: &Path) -> Result<String> {
    let text = std::fs::read_to_string(path)
        .with_context(|| format!("Reading secret file {}", path.display()))?;
    Ok(text.trim_end_matches(['\r', '\n']).to_owned())
}

fn player_key(value: &str) -> Result<[u8; 32], &'static str> {
    let mut key = [0; 32];
    hex::decode_to_slice(value.trim(), &mut key)
        .map_err(|_| "Expected the full 64-character player identity key from list")?;
    Ok(key)
}

#[derive(Parser)]
#[command(
    name = "rustcraft-server",
    version,
    about = "Host a persistent 3D multiplayer world over QUIC and optional WebSockets"
)]
struct Options {
    /// UDP address. Choose --private, --public or a code to serve remote players.
    #[arg(long, env = "RUSTCRAFT_BIND", default_value = "127.0.0.1:45210")]
    bind: SocketAddr,
    /// Browser address or off. For WSS supply both TLS files or use a TLS reverse proxy.
    #[arg(long, env = "RUSTCRAFT_WEB", num_args=0..=1, default_value="off", default_missing_value="127.0.0.1:45211")]
    web: Listener,
    /// PEM certificate chain for WSS, server certificate first.
    #[arg(long, env = "RUSTCRAFT_WEB_TLS_CERT", requires = "web_tls_key")]
    web_tls_cert: Option<PathBuf>,
    /// Matching unencrypted PEM private key for WSS.
    #[arg(long, env = "RUSTCRAFT_WEB_TLS_KEY", requires = "web_tls_cert")]
    web_tls_key: Option<PathBuf>,
    /// Additional HTTPS origins serving the game page, separated by commas.
    #[arg(
        long = "web-origin",
        env = "RUSTCRAFT_WEB_ORIGINS",
        value_delimiter = ','
    )]
    web_origins: Vec<String>,
    /// Check the local game socket against the certificate stored in --world, then exit.
    #[arg(long)]
    health_check: bool,
    #[arg(long, env = "RUSTCRAFT_NAME", default_value = "My world")]
    name: String,
    #[arg(long, env = "RUSTCRAFT_SEED", default_value = "Expedition")]
    seed: String,
    #[arg(long, env = "RUSTCRAFT_WORLD", default_value = "world")]
    world: PathBuf,
    /// Check a stopped checkpoint without play. Only upgrade writes a new root.
    #[arg(long, value_enum, conflicts_with_all = ["backup_to", "restore_from", "health_check"])]
    world_action: Option<rustcraft_net::WorldAction>,
    /// Export a stopped world into a new backup folder and exit.
    #[arg(long, conflicts_with_all = ["restore_from", "health_check"])]
    backup_to: Option<PathBuf>,
    /// Verify a backup and restore it into a new --world folder, then exit.
    #[arg(long, conflicts_with = "health_check", requires = "world")]
    restore_from: Option<PathBuf>,
    #[arg(long, env = "RUSTCRAFT_IMPORT")]
    import: Option<PathBuf>,
    #[arg(long, env = "RUSTCRAFT_CAPACITY", default_value_t = 8)]
    capacity: u32,
    /// Default access policy. The --private and --public flags take precedence.
    #[arg(long, env = "RUSTCRAFT_ACCESS", value_enum)]
    access: Option<Access>,
    /// Generate and reuse a random invite in the world's join-code file.
    #[arg(long, conflicts_with_all = ["public", "code", "code_file"])]
    private: bool,
    /// Explicitly allow remote connections without a join code.
    #[arg(long, conflicts_with_all = ["code", "code_file"])]
    public: bool,
    /// Shared invite. Prefer --private or the environment over command-line secrets.
    #[arg(long, env = "RUSTCRAFT_JOIN_CODE", hide_env_values = true)]
    code: Option<String>,
    /// Read a supplied invite from a secret file instead of an environment value.
    #[arg(long, env = "RUSTCRAFT_JOIN_CODE_FILE", conflicts_with = "code")]
    code_file: Option<PathBuf>,
    /// Override the saved whitelist mode for this process.
    #[arg(long, env = "RUSTCRAFT_WHITELIST", action=clap::ArgAction::Set)]
    whitelist: Option<bool>,
    /// Extra allowed identities, separated by commas. Use full keys from list.
    #[arg(long, env = "RUSTCRAFT_ALLOWED_KEYS", value_delimiter = ',', value_parser = player_key)]
    allowed_keys: Vec<[u8; 32]>,
    /// Extra operators, separated by commas. Use full keys from list.
    #[arg(long, env = "RUSTCRAFT_OPERATOR_KEYS", value_delimiter = ',', value_parser = player_key)]
    operator_keys: Vec<[u8; 32]>,
    /// Additional banned identities, separated by commas. Bans take priority.
    #[arg(long, env = "RUSTCRAFT_BANNED_KEYS", value_delimiter = ',', value_parser = player_key)]
    banned_keys: Vec<[u8; 32]>,
    #[arg(long, env = "RUSTCRAFT_NO_LAN")]
    no_lan: bool,
    /// Start new worlds in Creative mode.
    #[arg(long, env = "RUSTCRAFT_CREATIVE")]
    creative: bool,
    /// Generate new worlds without structure features.
    #[arg(long, env = "RUSTCRAFT_NO_STRUCTURES")]
    no_structures: bool,
    #[arg(long, env = "RUSTCRAFT_DIFFICULTY", value_parser=["peaceful","easy","normal","hard"])]
    difficulty: Option<String>,
    #[arg(long, env = "RUSTCRAFT_SPAWN_ANIMALS", action=clap::ArgAction::Set)]
    spawn_animals: Option<bool>,
    #[arg(long, env = "RUSTCRAFT_SPAWN_MONSTERS", action=clap::ArgAction::Set)]
    spawn_monsters: Option<bool>,
    /// Allow two neighboring sources to renew supported water.
    #[arg(long, env = "RUSTCRAFT_WATER_SOURCE_CONVERSION", action=clap::ArgAction::Set)]
    water_source_conversion: Option<bool>,
    /// Allow two neighboring sources to renew supported lava.
    #[arg(long, env = "RUSTCRAFT_LAVA_SOURCE_CONVERSION", action=clap::ArgAction::Set)]
    lava_source_conversion: Option<bool>,
    #[arg(long, env = "RUSTCRAFT_PVP", action=clap::ArgAction::Set)]
    pvp: Option<bool>,
    /// Allow food-based healing and Peaceful recovery.
    #[arg(long, env = "RUSTCRAFT_NATURAL_REGENERATION", action=clap::ArgAction::Set)]
    natural_regeneration: Option<bool>,
    /// Announce new public achievements in shared chat.
    #[arg(long, env = "RUSTCRAFT_SHOW_ADVANCEMENT_MESSAGES", action=clap::ArgAction::Set)]
    show_advancement_messages: Option<bool>,
    /// Let the sun move and allow sleeping to advance the world clock.
    #[arg(long, env = "RUSTCRAFT_ADVANCE_TIME", action=clap::ArgAction::Set)]
    advance_time: Option<bool>,
    /// Percentage of living players in the surface world required to skip the night.
    #[arg(long, env = "RUSTCRAFT_SLEEP_PERCENTAGE")]
    sleep_percentage: Option<u8>,
    /// UDP challenge/status endpoint or off.
    #[arg(long, env = "RUSTCRAFT_QUERY", num_args=0..=1, default_value="off", default_missing_value="127.0.0.1:25565")]
    query: Listener,
    /// Enable the loopback TCP console. Set RUSTCRAFT_RCON_PASSWORD for authentication.
    #[arg(long, env = "RUSTCRAFT_RCON", num_args=0..=1, default_value="off", default_missing_value="127.0.0.1:25575")]
    rcon: Listener,
    /// Read the RCON password from a mounted secret file.
    #[arg(long, env = "RUSTCRAFT_RCON_PASSWORD_FILE")]
    rcon_password_file: Option<PathBuf>,
}

impl Options {
    fn browser(&self) -> Result<Option<BrowserConfig>> {
        let Some(addr) = self.web.0 else {
            ensure!(
                self.web_tls_cert.is_none() && self.web_origins.is_empty(),
                "Set RUSTCRAFT_WEB or --web to use browser TLS or custom origins"
            );
            return Ok(None);
        };
        let mut web = BrowserConfig::new(addr).with_origins(self.web_origins.clone())?;
        if let (Some(cert), Some(key)) = (&self.web_tls_cert, &self.web_tls_key) {
            web = web.with_tls(cert, key)?;
        }
        Ok(Some(web))
    }

    fn join_code(&self) -> Result<(String, Invitation)> {
        let access = if self.private {
            Some(Access::Private)
        } else if self.public {
            Some(Access::Public)
        } else {
            self.access
        };
        if self.code.is_some() || self.code_file.is_some() {
            ensure!(
                access != Some(Access::Public),
                "A public server cannot also require a join code"
            );
            let code = match &self.code_file {
                Some(path) => read_secret(path)?,
                None => self.code.clone().unwrap_or_default(),
            };
            ensure!(
                !code.is_empty(),
                "Choose --private or provide a nonempty join code"
            );
            return Ok((code, Invitation::Configured));
        }
        if access == Some(Access::Private) {
            return Ok((String::new(), Invitation::WorldFile));
        }
        ensure!(
            (self.bind.ip().is_loopback() && self.web.0.is_none_or(|addr| addr.ip().is_loopback()))
                || access == Some(Access::Public),
            "Choose --private, set RUSTCRAFT_JOIN_CODE or explicitly allow open access with --public"
        );
        Ok((String::new(), Invitation::Configured))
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
// Only print the effective numeric seed and nonsecret gameplay rules.
// An explicit value equal to the default still counts as an override.
fn print_settings(host: &RunningHost, matches: &clap::ArgMatches, capacity: u32) {
    let settings = host.settings;
    let source = |key| match matches.value_source(key) {
        Some(ValueSource::EnvVariable | ValueSource::CommandLine) => "override",
        _ => "default",
    };
    let creation = |key| {
        if settings.resumed {
            "saved"
        } else if key != "creative" && matches.contains_id("import") {
            "import"
        } else {
            source(key)
        }
    };
    let rule = |key| {
        if settings.resumed && source(key) == "default" {
            "saved"
        } else {
            source(key)
        }
    };
    let rules = settings.rules;
    println!(
        "World seed={} ({}) generator={:?} ({}) mode={:?} ({}) capacity={} ({})",
        settings.seed,
        creation("seed"),
        settings.generator,
        creation("no_structures"),
        settings.mode,
        creation("creative"),
        capacity,
        source("capacity"),
    );
    println!(
        "Rules difficulty={:?} ({}) spawn_animals={} ({}) spawn_monsters={} ({}) pvp={} ({}) natural_regeneration={} ({}) advance_time={} ({}) sleep_percentage={} ({}) water_source_conversion={} ({}) lava_source_conversion={} ({}) show_advancement_messages={} ({})",
        rules.difficulty,
        rule("difficulty"),
        rules.spawn_animals,
        rule("spawn_animals"),
        rules.spawn_monsters,
        rule("spawn_monsters"),
        rules.pvp,
        rule("pvp"),
        rules.natural_regeneration,
        rule("natural_regeneration"),
        rules.advance_time,
        rule("advance_time"),
        rules.sleep_percentage,
        rule("sleep_percentage"),
        rules.water_source_conversion,
        rule("water_source_conversion"),
        rules.lava_source_conversion,
        rule("lava_source_conversion"),
        rules.show_advancement_messages,
        rule("show_advancement_messages"),
    );
}

#[tokio::main(worker_threads = 2)]
async fn main() -> Result<()> {
    let matches = Options::command().get_matches();
    let o = Options::from_arg_matches(&matches).unwrap_or_else(|e| e.exit());
    if let Some(action) = o.world_action {
        println!("{}", rustcraft_net::world_action(&o.world, action)?);
        return Ok(());
    }
    if let Some(path) = o.backup_to {
        rustcraft_net::backup_world(&o.world, &path)?;
        println!("Backup verified. Keep the backup private. It includes the server identity.");
        return Ok(());
    }
    if let Some(path) = o.restore_from {
        rustcraft_net::restore_world(&path, &o.world)?;
        println!("Restored and verified world. Start the server with this world folder.");
        return Ok(());
    }
    if o.health_check {
        return rustcraft_net::client::check_local(o.bind, &o.world).await;
    }
    ensure!(
        !o.world.join("rustcraft-backup.json").try_exists()?,
        "Restore this backup to a fresh world folder before starting a server."
    );
    let browser = o.browser()?;
    let (code, invitation) = o.join_code()?;
    let services =
        admin::Services::bind(o.query.0, o.rcon.0, o.rcon_password_file.as_deref()).await?;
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
        water_source_conversion: o.water_source_conversion,
        lava_source_conversion: o.lava_source_conversion,
        pvp: o.pvp,
        natural_regeneration: o.natural_regeneration,
        show_advancement_messages: o.show_advancement_messages,
        advance_time: o.advance_time,
        sleep_percentage: o.sleep_percentage,
    };
    let host = RunningHost::start_with_permissions(
        Config {
            bind: o.bind,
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
        browser,
        StartupPermissions {
            whitelist: o.whitelist,
            allowed: o.allowed_keys.into_iter().collect(),
            operators: o.operator_keys.into_iter().collect(),
            banned: o.banned_keys.into_iter().collect(),
        },
        invitation,
    )
    .await?;
    println!(
        "Game listening on {} · certificate {}",
        host.address,
        hex::encode(host.fingerprint)
    );
    if let Some(web) = host.web_address {
        if o.web_tls_cert.is_some() {
            println!("Browser WSS listening on {web} (TLS)");
        } else {
            println!("Browser WebSocket listening on {web}");
        }
    }
    print_settings(&host, &matches, o.capacity);
    if invitation == Invitation::WorldFile {
        println!("Private game. Read the join-code file in the world folder to invite players.");
    }
    println!("Type help for server commands. Type stop to save and shut down.");
    let result =
        tokio::select! {()=quit(&host)=>Ok(()),r=services.run(&host,&o.name,o.capacity)=>r};
    host.shutdown().await?;
    result
}
