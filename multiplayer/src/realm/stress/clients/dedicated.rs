//! Exercise the uninstrumented server executable and restart in the gap
//! between the initiating explosion and its first chained fuses.
use super::*;
use std::{
    io::{BufRead, BufReader, Write},
    path::PathBuf,
    process::{Child, Command, Stdio},
    sync::mpsc,
    thread,
};

fn executable() -> Result<PathBuf> {
    let profile = std::env::var("RUSTCRAFT_STRESS_PROFILE").unwrap_or_else(|_| "desktop".into());
    let output = Command::new(env!("CARGO"))
        .args([
            "build",
            "--locked",
            "--profile",
            &profile,
            "-p",
            "rustcraft-net",
            "--bin",
            "rustcraft-server",
            "--message-format=json-render-diagnostics",
        ])
        .stderr(Stdio::inherit())
        .output()?;
    ensure!(output.status.success(), "dedicated server build failed");
    for line in output.stdout.as_slice().lines() {
        let message: serde_json::Value = serde_json::from_str(&line?)?;
        if let Some(path) = message["executable"].as_str() {
            return Ok(path.into());
        }
    }
    anyhow::bail!("missing server executable")
}

struct Server(Child);
impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

impl Server {
    fn start(bin: &Path, folder: &Path, players: Players) -> Result<(Self, Listeners)> {
        let mut command = Command::new(bin);
        if players.web != 0 {
            command.args(["--web", "127.0.0.1:0"]);
        }
        let mut server = Self(
            command
                .args([
                    "--no-lan",
                    "--bind",
                    "127.0.0.1:0",
                    "--capacity",
                    &players.total.to_string(),
                    "--world",
                ])
                .arg(folder)
                .env_remove("RUSTCRAFT_JOIN_CODE")
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .spawn()?,
        );
        let out = server.0.stdout.take().context("missing server output")?;
        let (tx, rx) = mpsc::channel();
        thread::spawn(move || {
            for line in BufReader::new(out).lines().map_while(Result::ok) {
                if line.starts_with("Game listening on ")
                    || line.starts_with("Browser WebSocket listening on ")
                {
                    let _ = tx.send(line);
                }
            }
        });
        let line = rx.recv_timeout(Duration::from_secs(15))?;
        let mut fields = line.split_whitespace();
        let address: SocketAddr = fields.nth(3).context("missing server address")?.parse()?;
        ensure!(address.ip().is_loopback());
        let mut pin = [0; 32];
        hex::decode_to_slice(fields.next_back().context("missing pin")?, &mut pin)?;
        let web = if players.web != 0 {
            let line = rx.recv_timeout(Duration::from_secs(15))?;
            let addr: SocketAddr = line
                .strip_prefix("Browser WebSocket listening on ")
                .context("missing web address")?
                .parse()?;
            ensure!(addr.ip().is_loopback());
            Some(addr)
        } else {
            None
        };
        Ok((
            server,
            Listeners {
                address,
                fingerprint: pin,
                web,
            },
        ))
    }

    fn stop(mut self) -> Result<()> {
        writeln!(self.0.stdin.take().context("missing console")?, "stop")?;
        let deadline = Instant::now() + Duration::from_secs(15);
        while self.0.try_wait()?.is_none() {
            ensure!(Instant::now() < deadline, "server shutdown timed out");
            thread::sleep(Duration::from_millis(20));
        }
        ensure!(self.0.wait()?.success(), "server crashed");
        Ok(())
    }
}

#[tokio::test(flavor = "multi_thread", worker_threads = 4)]
#[ignore = "two real server processes and a full set of reconnecting players"]
async fn restart_chain() -> Result<()> {
    use sha2::{Digest, Sha256};

    let bin = executable()?;
    let players = Players::settings();
    let count = players.total;
    let root = tempfile::tempdir()?;
    let folder = root.path().join("host");
    let mut realm = open_trial(root.path())?;
    // This fixture writes the first checkpoint without starting a listener.
    // Give it the same persistent identity as a new dedicated world.
    let host = crate::identity::HostKey::open(&folder)?;
    let expected: [u8; 32] = Sha256::digest(&host.cert).into();
    for i in 0..count {
        let id = crate::identity::player_key(&root.path().join(i.to_string()))?
            .verifying_key()
            .to_bytes();
        realm.join(id, format!("Builder{i}"), count as u32)?;
    }
    realm.install(fixture(Scenario::Chain));
    let build = realm.trial.take().unwrap().build;
    realm.checkpoint().write()?;
    drop(realm);

    let mut responses = Responses::default();
    let mut remaining = Vec::new();
    for ticks in [82, build.ticks as u64 - 82] {
        let (server, listeners) = Server::start(&bin, &folder, players)?;
        assert_eq!(listeners.fingerprint, expected);
        let clients = connect(root.path(), players, listeners).await?;
        let start = clients[0].1.tick;
        let observers = play(clients, start, ticks, None).await?;
        server.stop()?;
        let saved = Realm::open(&folder, "ignored", None)?;
        ensure!(saved.offline.len() == count);
        let world = &saved.layers[&Dimension::Overworld].world;
        for o in observers {
            o.verify(world, Scenario::Chain);
            responses.collect(&o);
        }
        remaining.push(
            world
                .edited_positions()
                .flat_map(|p| world.column_edits(p))
                .filter(|&(_, b)| b == Block::Tnt)
                .count(),
        );
    }
    assert!(
        (1..build.work.tnt - 1).contains(&remaining[0]),
        "restart missed the cascade"
    );
    assert_eq!(remaining[1], 0);
    let (exchange, smooth) = responses.report();
    let result = serde_json::json!({
        "scenario":"Dedicated","clients":count,"web_clients":players.web,"seed":SEED,"scale":build.scale,
        "exchange":exchange,"smooth":smooth,"tnt":build.work.tnt,"remaining_tnt":remaining,
    });
    println!("STRESS {result}");
    if setting("RUSTCRAFT_STRESS_STRICT", 0, 0..=1) == 1 {
        ensure!(smooth, "missed dedicated client performance target");
    }
    Ok(())
}
