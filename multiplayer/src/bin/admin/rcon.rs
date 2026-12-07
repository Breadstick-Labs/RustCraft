use anyhow::{Result, ensure};
use rustcraft_net::host::{HostConsole, RunningHost};
use std::{
    collections::HashMap,
    net::IpAddr,
    sync::Arc,
    time::{Duration, Instant},
};
use tokio::{
    io::{AsyncReadExt, AsyncWriteExt},
    net::{TcpListener, TcpStream},
    task::JoinSet,
    time::timeout,
};

const DEADLINE: Duration = Duration::from_secs(25);

/// Return the request ID, type and nul-terminated UTF-8 body. Reject input lengths
/// before allocation and consume a whole frame under one deadline.
async fn read(socket: &mut TcpStream) -> Result<(i32, i32, String)> {
    let len = socket.read_i32_le().await?;
    ensure!((10..=4096).contains(&len), "Invalid RCON length");
    let mut body = vec![0; len as usize];
    socket.read_exact(&mut body).await?;
    let n = body.len();
    ensure!(
        body[n - 2..] == [0, 0] && !body[8..n - 2].contains(&0),
        "Invalid RCON terminator"
    );
    Ok((
        i32::from_le_bytes(body[..4].try_into()?),
        i32::from_le_bytes(body[4..8].try_into()?),
        String::from_utf8(body[8..n - 2].to_vec())?,
    ))
}
async fn write(socket: &mut TcpStream, id: i32, kind: i32, body: &str) -> Result<()> {
    let mut bytes = Vec::with_capacity(body.len() + 14);
    bytes.extend(((body.len() + 10) as i32).to_le_bytes());
    bytes.extend(id.to_le_bytes());
    bytes.extend(kind.to_le_bytes());
    bytes.extend_from_slice(body.as_bytes());
    bytes.extend_from_slice(&[0, 0]);
    timeout(DEADLINE, socket.write_all(&bytes)).await??;
    Ok(())
}
async fn session(mut socket: TcpStream, password: &str, host: &HostConsole) -> Result<()> {
    use sha2::{Digest, Sha256};
    let (id, kind, provided) = timeout(Duration::from_secs(5), read(&mut socket)).await??;
    let expected = Sha256::digest(password.as_bytes());
    let actual = Sha256::digest(provided.as_bytes());
    let mismatch = expected
        .iter()
        .zip(actual.iter())
        .fold(0u8, |b, (&a, &c)| b | (a ^ c));
    if id == -1 || kind != 3 || mismatch != 0 {
        write(&mut socket, -1, 2, "").await?;
        return Ok(());
    }
    write(&mut socket, id, 2, "").await?;
    let mut interval = Instant::now();
    let mut count = 0;
    loop {
        let (id, kind, command) = timeout(DEADLINE, read(&mut socket)).await??;
        if interval.elapsed() >= Duration::from_secs(1) {
            interval = Instant::now();
            count = 0;
        }
        count += 1;
        ensure!(count <= 16, "Command rate limit");
        ensure!(id != -1 && kind == 2, "Expected RCON command");
        let reply = host
            .command(&command)
            .await
            .unwrap_or_else(|err| err.to_string());
        if reply.is_empty() {
            write(&mut socket, id, 0, "").await?;
        }
        let mut remaining = reply.as_str();
        while !remaining.is_empty() {
            let mut end = remaining.len().min(4086);
            while !remaining.is_char_boundary(end) {
                end -= 1;
            }
            write(&mut socket, id, 0, &remaining[..end]).await?;
            remaining = &remaining[end..];
        }
    }
}
pub async fn serve(listener: TcpListener, host: &RunningHost, password: String) -> Result<()> {
    let mut sessions = JoinSet::new();
    let password = Arc::<str>::from(password);
    let mut attempts: HashMap<IpAddr, (Instant, u8)> = HashMap::new();
    loop {
        tokio::select! {
            accept=listener.accept()=>{
                let (socket,addr)=accept?;
                if sessions.len()>=8 { continue; }
                attempts.retain(|_,(since,_)|since.elapsed()<Duration::from_secs(30));
                if attempts.len()>=1024 && !attempts.contains_key(&addr.ip()){continue;}
                let window=attempts.entry(addr.ip()).or_insert((Instant::now(),0));
                if window.1>=12 {continue;}
                window.1+=1;
                let secret=password.clone();let console=host.console_handle();
                sessions.spawn(async move {let _=session(socket,&secret,&console).await;});
            }
            Some(_)=sessions.join_next(), if !sessions.is_empty()=>{}
        }
    }
}
