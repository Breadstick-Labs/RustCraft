//! Drive a directory, a dedicated host and two independently authenticated client processes.
use anyhow::{Context, Result, ensure};
use rustcraft::{
    crew::Member,
    expedition::{Expedition, WIDTH},
};
use rustcraft_net::{
    Edit, Input, PROTOCOL,
    client::{Client, Target, directory_join},
};
use serde::{Deserialize, Serialize};
use std::{
    env,
    io::{BufRead, BufReader, Write},
    net::{SocketAddr, UdpSocket},
    path::{Path, PathBuf},
    process::{Child, ChildStdin, Command, Stdio},
    sync::mpsc,
    time::{Duration, Instant},
};

#[derive(Serialize, Deserialize, Debug)]
struct Observation {
    tick: u32,
    x: i32,
    y: i32,
    total: u32,
    cell: u8,
    peers: usize,
}
fn observe(g: &Expedition, peers: usize, x: i32, y: i32) -> Observation {
    let p = g.explorer();
    Observation {
        tick: g.tick(),
        x: (p.x * 16.) as i32,
        y: (p.y * 16.) as i32,
        total: p.inventory.iter().sum(),
        cell: g.materials()[y as usize * WIDTH + x as usize],
        peers,
    }
}

/// This test is the child process entry point and is launched twice by the cluster test.
#[test]
fn client_process() -> Result<()> {
    let Ok(player) = env::var("RC_TEST_PLAYER") else {
        return Ok(());
    };
    tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()?
        .block_on(async {
            let dir = PathBuf::from(env::var("RC_TEST_ROOT")?).join(&player);
            let target = if let Ok(id) = env::var("RC_TEST_LISTING") {
                directory_join(&env::var("RC_TEST_DIRECTORY")?, id, String::new(), &dir).await?
            } else {
                Target::direct(env::var("RC_TEST_ADDRESS")?.parse()?, String::new())
            };
            let (mut client, snapshot) = Client::connect(target, &player, &dir).await?;
            let mut world = Expedition::restore(&snapshot).map_err(anyhow::Error::msg)?;
            report(&observe(&world, 0, 0, 0))?;
            for line in std::io::stdin().lock().lines() {
                let line = line?;
                if line == "quit" {
                    break;
                }
                let args: Vec<_> = line.split_ascii_whitespace().collect();
                let x = args[1].parse::<i32>()?;
                let y = args[2].parse::<i32>()?;
                let mut input = Input::default();
                match args[0] {
                    "mine" => input.edit = Some(Edit::Mine(x, y)),
                    "place" => {
                        input.select = world
                            .explorer()
                            .inventory
                            .iter()
                            .position(|&n| n > 0)
                            .map(|i| i as u8);
                        input.edit = Some(Edit::Place(x, y));
                    }
                    "walk" => input.walk = 1,
                    "idle" => {}
                    _ => anyhow::bail!("Unknown probe command"),
                }
                let f = client.exchange(input).await?;
                world
                    .apply_frame(
                        f.tick,
                        Member::restore(&f.record).context("Invalid player")?,
                        &f.changes,
                    )
                    .map_err(anyhow::Error::msg)?;
                report(&observe(&world, f.peers.len(), x, y))?;
            }
            Ok(())
        })
}
fn report(o: &Observation) -> Result<()> {
    println!("OBS {}", hex::encode(postcard::to_allocvec(o)?));
    std::io::stdout().flush()?;
    Ok(())
}

struct Process {
    child: Child,
    input: ChildStdin,
    lines: mpsc::Receiver<String>,
}
impl Process {
    fn start(mut c: Command) -> Result<Self> {
        let mut child = c
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit())
            .spawn()?;
        let input = child.stdin.take().unwrap();
        let out = child.stdout.take().unwrap();
        let (tx, lines) = mpsc::channel();
        std::thread::spawn(move || {
            for line in BufReader::new(out).lines().map_while(std::io::Result::ok) {
                if tx.send(line).is_err() {
                    break;
                }
            }
        });
        Ok(Self {
            child,
            input,
            lines,
        })
    }
    fn line(&self, marker: &str) -> Result<String> {
        let deadline = Instant::now() + Duration::from_secs(15);
        loop {
            let line = self
                .lines
                .recv_timeout(deadline.saturating_duration_since(Instant::now()))
                .with_context(|| format!("Waiting for {marker}"))?;
            if let Some((_, s)) = line.split_once(marker) {
                return Ok(s.to_owned());
            }
        }
    }
    fn command(&mut self, line: &str) -> Result<()> {
        writeln!(self.input, "{line}")?;
        self.input.flush()?;
        Ok(())
    }
    fn obs(&self) -> Result<Observation> {
        Ok(postcard::from_bytes(&hex::decode(self.line("OBS ")?)?)?)
    }
    fn send(&mut self, op: &str, x: i32, y: i32) -> Result<Observation> {
        self.command(&format!("{op} {x} {y}"))?;
        self.obs()
    }
    fn stop(&mut self, word: &str) -> Result<()> {
        self.command(word)?;
        let until = Instant::now() + Duration::from_secs(10);
        while Instant::now() < until {
            if let Some(status) = self.child.try_wait()? {
                ensure!(status.success(), "Child failed: {status}");
                return Ok(());
            }
            std::thread::sleep(Duration::from_millis(25));
        }
        anyhow::bail!("Child did not shut down")
    }
}
impl Drop for Process {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

fn client(
    name: &str,
    dir: &Path,
    addr: SocketAddr,
    listing: Option<(&str, &str)>,
) -> Result<(Process, Observation)> {
    let mut command = Command::new(env::current_exe()?);
    command
        .args(["--exact", "client_process", "--nocapture"])
        .env("RC_TEST_PLAYER", name)
        .env("RC_TEST_ADDRESS", addr.to_string())
        .env("RC_TEST_ROOT", dir);
    if let Some((id, url)) = listing {
        command
            .env("RC_TEST_LISTING", id)
            .env("RC_TEST_DIRECTORY", url);
    }
    let p = Process::start(command)?;
    let initial = p.obs()?;
    Ok((p, initial))
}
fn directory(path: &Path, addr: &str) -> Result<(Process, String)> {
    let mut c = Command::new(path);
    c.args(["--bind", addr]);
    let p = Process::start(c)?;
    let actual = p.line("Directory listening on ")?;
    Ok((p, actual))
}
fn server(dir: &Path, addr: SocketAddr, url: &str) -> Result<Process> {
    let mut c = Command::new(env!("CARGO_BIN_EXE_rustcraft-server"));
    c.args([
        "--bind",
        &addr.to_string(),
        "--advertise",
        &addr.to_string(),
        "--directory",
        url,
        "--world",
    ])
    .arg(dir.join("world"))
    .args(["--seed", "Multiplayer island", "--no-lan"]);
    let p = Process::start(c)?;
    p.line("Game listening on ")?;
    Ok(p)
}
fn listing(rt: &tokio::runtime::Runtime, url: &str) -> Result<String> {
    rt.block_on(async {
        let deadline = tokio::time::Instant::now() + Duration::from_secs(30);
        let mut last = String::from("directory has no matching host");
        // The new process can bind its socket before the service or its first lease is ready.
        // Retry discovery transport only. Game actions below are always single attempts.
        loop {
            let poll = async {
                let mut directory = rustcraft_discovery::connect(url).await?;
                let reply = directory
                    .list(rustcraft_discovery::pb::ListRequest { protocol: PROTOCOL })
                    .await?;
                Ok::<_, rustcraft_discovery::Error>(reply.into_inner().hosts.into_iter().next())
            };
            match tokio::time::timeout_at(deadline, poll).await {
                Ok(Ok(Some(host))) => return Ok(host.id),
                Ok(Ok(None)) => last = "directory has no matching host".into(),
                Ok(Err(error)) => last = error.to_string(),
                Err(_) => anyhow::bail!(
                    "Directory listing deadline reached for {url}. Last response: {last}"
                ),
            }
            if tokio::time::Instant::now() >= deadline {
                anyhow::bail!("Host did not register with {url}: {last}");
            }
            tokio::time::sleep(Duration::from_millis(200)).await;
        }
    })
}
#[test]
fn two_players_continue_through_directory_outage_and_host_restart() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let dir = tmp.path();
    let rt = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()?;
    let profile = Path::new(env!("CARGO_BIN_EXE_rustcraft-server"))
        .parent()
        .unwrap();
    let bin = profile.join(format!("rustcraft-directory{}", env::consts::EXE_SUFFIX));
    if !bin.is_file() {
        let profile_name = profile.file_name().unwrap().to_string_lossy();
        ensure!(
            Command::new(env!("CARGO"))
                .args([
                    "build",
                    "--locked",
                    "-p",
                    "rustcraft-discovery",
                    "--profile",
                    if profile_name == "debug" {
                        "dev"
                    } else {
                        &profile_name
                    }
                ])
                .status()?
                .success(),
            "Directory build failed"
        );
    }
    let (directory_process, dir_addr) = directory(&bin, "127.0.0.1:0")?;
    let url = format!("http://{dir_addr}");
    let addr = UdpSocket::bind("127.0.0.1:0")?.local_addr()?;
    let mut host = server(dir, addr, &url)?;
    let id = listing(&rt, &url)?;
    let (mut a, initial) = client("Ada", dir, addr, Some((&id, &url)))?;
    let (mut b, _) = client("Bram", dir, addr, None)?;
    drop(directory_process);
    let x = initial.x / 16 + 5;
    let y = initial.y / 16 + 6;
    let before = a.send("idle", x, y)?;
    ensure!(
        before.peers == 1 && before.cell != 0,
        "Both clients see shared terrain"
    );
    a.command(&format!("mine {x} {y}"))?;
    b.command(&format!("mine {x} {y}"))?;
    let ao = a.obs()?;
    let bo = b.obs()?;
    ensure!(
        (1..=9).contains(&(ao.total + bo.total)) && (ao.total == 0 || bo.total == 0),
        "Both miners received the same cells: {ao:?} {bo:?}"
    );
    let (builder, other, had) = if ao.total > 0 {
        (&mut a, &mut b, ao.total)
    } else {
        (&mut b, &mut a, bo.total)
    };
    let air = y - 5;
    for _ in 0..5 {
        builder.send("idle", x, air)?;
    }
    let built = builder.send("place", x, air)?;
    ensure!(
        built.total + 1 == had && built.cell != 0,
        "Authoritative placement failed: {built:?}"
    );
    for _ in 0..15 {
        other.send("idle", x, air)?;
    }
    let settled = builder.send("idle", x, air)?;
    ensure!(
        settled.cell == 0 && other.send("idle", x, air)?.cell == 0,
        "Unsupported block did not fall for both clients"
    );
    for _ in 0..12 {
        a.send("walk", x, y)?;
    }
    for _ in 0..12 {
        a.send("idle", x, y)?;
    }
    let last_a = a.send("idle", x, y)?;
    ensure!(
        last_a.x != initial.x,
        "Movement must be observable before testing reconnect"
    );
    let last_b = b.send("idle", x, y)?;
    a.stop("quit")?;
    b.stop("quit")?;
    let (directory2, _) = directory(&bin, &dir_addr)?;
    ensure!(
        listing(&rt, &url)? == id,
        "Host identity changed on directory recovery"
    );
    host.stop("stop")?;
    let mut restored = server(dir, addr, &url)?;
    let (mut a, ra) = client("Ada", dir, addr, None)?;
    let (mut b, rb) = client("Bram", dir, addr, None)?;
    ensure!((ra.x, ra.y, ra.total) == (last_a.x, last_a.y, last_a.total));
    ensure!((rb.x, rb.y, rb.total) == (last_b.x, last_b.y, last_b.total));
    ensure!(ra.tick >= last_a.tick && rb.tick >= last_b.tick && a.send("idle", x, air)?.cell == 0);
    a.stop("quit")?;
    b.stop("quit")?;
    restored.stop("stop")?;
    drop(directory2);
    Ok(())
}
