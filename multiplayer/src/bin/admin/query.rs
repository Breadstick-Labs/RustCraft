use anyhow::Result;
use rustcraft_net::host::RunningHost;
use std::{
    collections::HashMap,
    net::SocketAddr,
    time::{Duration, Instant},
};
use tokio::net::UdpSocket;

struct Challenge {
    token: i32,
    issued: Instant,
    last_reply: Option<Instant>,
}
fn string(out: &mut Vec<u8>, s: &str) {
    out.extend_from_slice(s.as_bytes());
    out.push(0);
}
pub async fn serve(socket: UdpSocket, host: &RunningHost, name: &str, capacity: u32) -> Result<()> {
    let mut challenges: HashMap<SocketAddr, Challenge> = HashMap::new();
    let mut buf = [0u8; 64];
    let mut purge = Instant::now();
    loop {
        let (len, peer) = socket.recv_from(&mut buf).await?;
        if !matches!(len, 7 | 11 | 15) || buf[..2] != [0xfe, 0xfd] {
            continue;
        }
        let now = Instant::now();
        if now.duration_since(purge) >= Duration::from_secs(2) {
            challenges.retain(|_, c| now.duration_since(c.issued) < Duration::from_secs(30));
            purge = now;
        }
        let mut out = Vec::with_capacity(256);
        out.push(buf[2]);
        out.extend_from_slice(&buf[3..7]);
        match (buf[2], len) {
            (9, 7) => {
                if !challenges.contains_key(&peer) && challenges.len() >= 4096 {
                    continue;
                }
                if challenges
                    .get(&peer)
                    .is_some_and(|c| now.duration_since(c.issued) < Duration::from_millis(150))
                {
                    continue;
                }
                let token = rand::random::<i32>() & 0x7fff_ffff;
                challenges.insert(
                    peer,
                    Challenge {
                        token,
                        issued: now,
                        last_reply: None,
                    },
                );
                string(&mut out, &token.to_string());
            }
            (0, 11 | 15) => {
                let token = i32::from_be_bytes(buf[7..11].try_into()?);
                let Some(c) = challenges.get_mut(&peer) else {
                    continue;
                };
                if c.token != token
                    || now.duration_since(c.issued) >= Duration::from_secs(30)
                    || c.last_reply
                        .is_some_and(|t| now.duration_since(t) < Duration::from_millis(100))
                {
                    continue;
                }
                c.last_reply = Some(now);
                let names = host.player_names().await;
                let count = names.len().to_string();
                let max = capacity.to_string();
                let ip = host.address.ip().to_string();
                if len == 11 {
                    for text in [name, "SMP", "world", &count, &max] {
                        string(&mut out, text);
                    }
                    out.extend(host.address.port().to_le_bytes());
                    string(&mut out, &ip);
                } else {
                    out.extend_from_slice(b"splitnum\0\x80\0");
                    let port = host.address.port().to_string();
                    for text in [
                        "hostname",
                        name,
                        "gametype",
                        "SMP",
                        "game_id",
                        "RUSTCRAFT",
                        "version",
                        env!("CARGO_PKG_VERSION"),
                        "plugins",
                        "",
                        "map",
                        "world",
                        "numplayers",
                        &count,
                        "maxplayers",
                        &max,
                        "hostport",
                        &port,
                        "hostip",
                        &ip,
                    ] {
                        string(&mut out, text);
                    }
                    out.extend_from_slice(b"\0\x01player_\0\0");
                    for name in names {
                        string(&mut out, &name);
                    }
                    out.push(0);
                }
            }
            _ => continue,
        }
        socket.send_to(&out, peer).await?;
    }
}
