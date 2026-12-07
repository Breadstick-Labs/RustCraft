use anyhow::{Context, Result};
use std::{
    io::{BufRead, BufReader, Read, Write},
    net::{SocketAddr, TcpStream, UdpSocket},
    process::{Child, Command, Stdio},
    sync::mpsc,
    time::Duration,
};

struct Server(Child);
impl Drop for Server {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}
fn rcon(socket: &mut TcpStream, id: i32, kind: i32, body: &str) -> Result<(i32, i32, String)> {
    let mut frame = Vec::new();
    for n in [10 + body.len() as i32, id, kind] {
        frame.extend(n.to_le_bytes());
    }
    frame.extend_from_slice(body.as_bytes());
    frame.extend([0, 0]);
    socket.write_all(&frame)?;
    let mut header = [0; 4];
    socket.read_exact(&mut header)?;
    let len = i32::from_le_bytes(header);
    anyhow::ensure!((10..=4096).contains(&len));
    let mut payload = vec![0; len as usize];
    socket.read_exact(&mut payload)?;
    Ok((
        i32::from_le_bytes(payload[..4].try_into()?),
        i32::from_le_bytes(payload[4..8].try_into()?),
        String::from_utf8(payload[8..payload.len() - 2].to_vec())?,
    ))
}
#[test]
fn packaged_server_reports_status_and_authenticates_network_console() -> Result<()> {
    let world = tempfile::tempdir()?;
    let secret = format!("test-{:016x}", rand::random::<u64>());
    let mut child = Server(
        Command::new(env!("CARGO_BIN_EXE_rustcraft-server"))
            .args([
                "--bind",
                "127.0.0.1:0",
                "--query",
                "127.0.0.1:0",
                "--rcon",
                "127.0.0.1:0",
                "--no-lan",
                "--name",
                "Test garden",
                "--world",
            ])
            .arg(world.path())
            .env("RUSTCRAFT_RCON_PASSWORD", &secret)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .spawn()?,
    );
    let output = child.0.stdout.take().context("server output")?;
    let (send, lines) = mpsc::channel();
    std::thread::spawn(move || {
        for line in BufReader::new(output).lines().map_while(Result::ok) {
            if send.send(line).is_err() {
                break;
            }
        }
    });
    let (mut query, mut remote, mut game) = (None, None, None);
    while query.is_none() || remote.is_none() || game.is_none() {
        let line = lines.recv_timeout(Duration::from_secs(10))?;
        assert!(!line.contains(&secret));
        if let Some(v) = line.strip_prefix("Query listening on ") {
            query = Some(v.parse::<SocketAddr>()?);
        }
        if let Some(v) = line.strip_prefix("RCON listening on ") {
            remote = Some(v.parse::<SocketAddr>()?);
        }
        if let Some(v) = line.strip_prefix("Game listening on ") {
            game = Some(
                v.split_whitespace()
                    .next()
                    .context("port")?
                    .parse::<SocketAddr>()?,
            );
        }
    }
    let udp = UdpSocket::bind("127.0.0.1:0")?;
    udp.set_read_timeout(Some(Duration::from_secs(3)))?;
    udp.connect(query.unwrap())?;
    let mut packet = vec![0xfe, 0xfd, 9, 1, 2, 3, 4];
    let mut answer = [0u8; 4096];
    udp.send(&packet)?;
    let n = udp.recv(&mut answer)?;
    assert_eq!(&answer[..5], &[9, 1, 2, 3, 4]);
    let challenge = std::str::from_utf8(&answer[5..n - 1])?.parse::<i32>()?;
    packet[2] = 0;
    packet.extend(challenge.to_be_bytes());
    udp.send(&packet)?;
    let n = udp.recv(&mut answer)?;
    assert!(answer[..n].starts_with(b"\0\x01\x02\x03\x04Test garden\0SMP\0world\0"));
    let game_port = game.unwrap().port().to_le_bytes();
    assert!(answer[..n].windows(2).any(|w| w == game_port));
    std::thread::sleep(Duration::from_millis(125));
    packet.extend([0; 4]);
    udp.send(&packet)?;
    let n = udp.recv(&mut answer)?;
    assert!(
        answer[..n]
            .windows(b"numplayers\x000\0".len())
            .any(|w| w == b"numplayers\x000\0")
    );
    let open = || -> Result<TcpStream> {
        let s = TcpStream::connect(remote.unwrap())?;
        s.set_read_timeout(Some(Duration::from_secs(4)))?;
        Ok(s)
    };
    assert_eq!(
        rcon(&mut open()?, 1, 3, "incorrect")?,
        (-1, 2, String::new())
    );
    let mut authenticated = open()?;
    assert_eq!(
        rcon(&mut authenticated, 2, 3, &secret)?,
        (2, 2, String::new())
    );
    assert!(
        rcon(&mut authenticated, 3, 2, "help")?
            .2
            .contains("save-all")
    );
    assert!(
        rcon(&mut authenticated, 4, 2, "time set night")?
            .2
            .contains("13000")
    );
    assert!(
        rcon(&mut authenticated, 5, 2, "stop")?
            .2
            .contains("Stopping")
    );
    let end = std::time::Instant::now() + Duration::from_secs(12);
    while child.0.try_wait()?.is_none() {
        anyhow::ensure!(std::time::Instant::now() < end, "server shutdown timed out");
        std::thread::sleep(Duration::from_millis(20));
    }
    assert!(world.path().join("level.rcnet").exists());
    Ok(())
}
