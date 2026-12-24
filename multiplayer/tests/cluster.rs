//! Drive a dedicated host and two independent client processes over direct loopback connections.
use anyhow::{Context, Result, ensure};
use rustcraft_net::{
    Edit, Input,
    client::{Client, Target},
};
use rustcraft_voxel::{Block, ChunkPos, World};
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
    tick: u64,
    x: i32,
    y: i32,
    cell: u16,
    peers: usize,
    dirt: u8,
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
            let target = Target::direct(env::var("RC_TEST_ADDRESS")?.parse()?, String::new());
            let (mut client, arrival) = Client::connect(target, &player, &dir).await?;
            let mut world = World::new(arrival.seed);
            let mut p = arrival.player;
            report(&Observation {
                tick: arrival.tick,
                x: (p.feet[0] * 100.) as i32,
                y: (p.feet[1] * 100.) as i32,
                cell: 0,
                peers: 0,
                dirt: 0,
            })?;
            for line in std::io::stdin().lock().lines() {
                let line = line?;
                if line == "quit" {
                    break;
                }
                let args: Vec<_> = line.split_whitespace().collect();
                let x = args[1].parse::<i32>()?;
                let y = args[2].parse::<i32>()?;
                let aim = glam::Vec3::new(
                    x as f32 + 0.5,
                    y as f32 + if args[0] == "place" { -0.5 } else { 0.5 },
                    0.5,
                ) - p.eye();
                let mut i = Input {
                    yaw: aim.x.atan2(-aim.z),
                    pitch: aim.y.atan2(aim.x.hypot(aim.z)),
                    ..Default::default()
                };
                match args[0] {
                    "place" => i.edit = Some(Edit::Place([x, y, 0])),
                    "mine" => i.edit = Some(Edit::Mine([x, y, 0])),
                    "walk" => {
                        i.yaw = std::f32::consts::FRAC_PI_2;
                        i.jump = p.feet[0] < 2.7;
                        i.movement = [0, 1]
                    }
                    "idle" => {}
                    _ => anyhow::bail!("Unknown probe command"),
                }
                let frame = client.exchange(i).await?;
                p = frame.player;
                for patch in &frame.patches {
                    let cells: Vec<_> = patch
                        .cells
                        .iter()
                        .map(|&(idx, b)| (idx, Block::ALL[b as usize]))
                        .collect();
                    world.apply_edits(
                        ChunkPos {
                            x: patch.x,
                            z: patch.z,
                        },
                        &cells,
                    );
                }
                report(&Observation {
                    tick: frame.tick,
                    x: (p.feet[0] * 100.) as i32,
                    y: (p.feet[1] * 100.) as i32,
                    cell: world.get(x, y, 0).state_id(),
                    peers: frame.peers.len(),
                    dirt: frame
                        .explorer
                        .pack
                        .items
                        .belt
                        .iter()
                        .flatten()
                        .filter(|s| s.id == 3)
                        .map(|s| s.count)
                        .sum(),
                })?;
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

fn client(name: &str, dir: &Path, addr: SocketAddr) -> Result<(Process, Observation)> {
    let mut command = Command::new(env::current_exe()?);
    command
        .args(["--exact", "client_process", "--nocapture"])
        .env("RC_TEST_PLAYER", name)
        .env("RC_TEST_ADDRESS", addr.to_string())
        .env("RC_TEST_ROOT", dir);
    let p = Process::start(command)?;
    let initial = p.obs()?;
    Ok((p, initial))
}
fn server(dir: &Path, addr: SocketAddr) -> Result<Process> {
    let mut c = Command::new(env!("CARGO_BIN_EXE_rustcraft-server"));
    c.args(["--bind", &addr.to_string(), "--world"])
        .arg(dir.join("world"))
        .arg("--import")
        .arg(dir.join("course.rcvox"));
    let p = Process::start(c)?;
    p.line("Game listening on ")?;
    Ok(p)
}

#[test]
fn two_direct_players_continue_through_host_restart() -> Result<()> {
    let tmp = tempfile::tempdir()?;
    let dir = tmp.path();
    // Start with fresh, independent profiles. Reuse each one after restart
    // so both clients must recognize the host and recover their own player.
    for name in ["Ada", "Bram"] {
        std::fs::create_dir(dir.join(name))?;
    }
    let addr = UdpSocket::bind("127.0.0.1:0")?.local_addr()?;
    let seed = 200;
    let mut fixture = World::new(seed);
    let y = rustcraft_voxel::spawn(seed)[1];
    for x in -2..25 {
        for z in -1..=1 {
            fixture.set(x, y - 1, z, Block::Grass);
            for h in y..y + 4 {
                fixture.set(x, h, z, Block::Air);
            }
        }
    }
    fixture.set(1, y, 0, Block::Dirt);
    fixture.save(&dir.join("course.rcvox"))?;
    let mut host = server(dir, addr)?;
    let (mut a, initial) = client("Ada", dir, addr)?;
    let (mut b, _) = client("Bram", dir, addr)?;
    let x = 1;
    ensure!(a.send("idle", x, y)?.peers == 1);
    ensure!(
        b.send("place", 2, y)?.cell == Block::Air.state_id(),
        "empty inventory placed a block"
    );
    for _ in 0..30 {
        a.command(&format!("mine {x} {y}"))?;
        b.command(&format!("mine {x} {y}"))?;
        let first = a.obs()?;
        let second = b.obs()?;
        if first.cell == 0 && second.cell == 0 {
            break;
        }
    }
    let mut first = 0;
    let mut second = 0;
    for _ in 0..25 {
        first = a.send("idle", x, y)?.dirt;
        second = b.send("idle", x, y)?.dirt;
        if first + second > 0 {
            break;
        }
    }
    ensure!(
        first + second == 1,
        "a contested drop must reach exactly one pack"
    );
    let winner = if first > 0 { &mut a } else { &mut b };
    ensure!(winner.send("place", x, y)?.cell == Block::Dirt.state_id());
    a.send("walk", x, y)?;
    // Jump the single obstruction and cross the chunk seam.
    for _ in 0..98 {
        a.send("walk", x, y)?;
    }
    ensure!(a.send("idle", x, y)?.x >= 1600);
    let last_a = a.send("idle", x, y)?;
    ensure!(
        last_a.x != initial.x,
        "Movement must be observable before testing reconnect"
    );
    let last_b = b.send("idle", x, y)?;
    a.stop("quit")?;
    b.stop("quit")?;
    host.stop("stop")?;
    let mut restored = server(dir, addr)?;
    let (mut a, ra) = client("Ada", dir, addr)?;
    let (mut b, rb) = client("Bram", dir, addr)?;
    ensure!(b.send("idle", x, y)?.peers == 1);
    ensure!((ra.x, ra.y) == (last_a.x, last_a.y));
    ensure!((rb.x, rb.y) == (last_b.x, last_b.y));
    ensure!(
        ra.tick >= last_a.tick
            && rb.tick >= last_b.tick
            && a.send("idle", x, y)?.cell == Block::Dirt.state_id()
    );
    a.stop("quit")?;
    b.stop("quit")?;
    restored.stop("stop")?;
    Ok(())
}
