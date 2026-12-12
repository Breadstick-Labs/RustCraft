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
    fn start(bin: &Path, folder: &Path, count: usize) -> Result<(Self, SocketAddr, [u8; 32])> {
        let mut server = Self(
            Command::new(bin)
                .args([
                    "--no-lan",
                    "--bind",
                    "127.0.0.1:0",
                    "--capacity",
                    &count.to_string(),
                    "--world",
                ])
                .arg(folder)
                .env_remove("RUSTCRAFT_DIRECTORY")
                .env_remove("RUSTCRAFT_JOIN_CODE")
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .spawn()?,
        );
        let out = server.0.stdout.take().context("missing server output")?;
        let (tx, rx) = mpsc::channel();
        thread::spawn(move || {
            for line in BufReader::new(out).lines().map_while(Result::ok) {
                if line.starts_with("Game listening on ") {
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
        Ok((server, address, pin))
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
    let bin = executable()?;
    let count = setting("RUSTCRAFT_STRESS_CLIENTS", 8, 2..=32);
    let root = tempfile::tempdir()?;
    let folder = root.path().join("host");
    let mut realm =
        Realm::open_with_rules(&folder, &SEED.to_string(), None, Mode::Creative, false)?;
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

    let mut responses = Vec::new();
    let mut remaining = Vec::new();
    let mut pins = Vec::new();
    for ticks in [82, build.ticks as u64 - 82] {
        let (server, address, pin) = Server::start(&bin, &folder, count)?;
        pins.push(pin);
        let clients = connect(root.path(), count, address, pin).await?;
        let start = clients[0].1.tick;
        let observers = play(clients, start, ticks, None).await?;
        server.stop()?;
        let saved = Realm::open(&folder, "ignored", None)?;
        ensure!(saved.offline.len() == count);
        let world = &saved.layers[&Dimension::Overworld].world;
        for o in observers {
            o.verify(world, Scenario::Chain);
            responses.extend(o.exchanges);
        }
        remaining.push(
            world
                .edited_positions()
                .flat_map(|p| world.column_edits(p))
                .filter(|&(_, b)| b == Block::Tnt)
                .count(),
        );
    }
    assert_eq!(pins[0], pins[1]);
    assert!(
        (1..build.work.tnt - 1).contains(&remaining[0]),
        "restart missed the cascade"
    );
    assert_eq!(remaining[1], 0);
    let exchange = timing(&mut responses);
    let smooth = exchange.p99_ms <= 75. && exchange.max_ms <= 150.;
    let result = serde_json::json!({
        "scenario":"Dedicated","clients":count,"seed":SEED,"scale":build.scale,
        "exchange":exchange,"smooth":smooth,"tnt":build.work.tnt,"remaining_tnt":remaining,
    });
    println!("STRESS {result}");
    if setting("RUSTCRAFT_STRESS_STRICT", 0, 0..=1) == 1 {
        ensure!(smooth, "missed dedicated client performance target");
    }
    Ok(())
}
