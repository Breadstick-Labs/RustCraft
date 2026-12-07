use anyhow::{Result, ensure};
use quinn::{RecvStream, SendStream};
use serde::{Deserialize, Serialize, de::DeserializeOwned};
use tokio::io::AsyncReadExt;

pub const PROTOCOL: u32 = 2;
pub const MAX_FRAME: usize = 2_000_000;

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub enum Edit {
    Mine(i32, i32),
    Place(i32, i32),
}

#[derive(Default, Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Input {
    pub walk: i8,
    pub swim: i8,
    pub jump: bool,
    pub select: Option<u8>,
    pub edit: Option<Edit>,
}

#[derive(Serialize, Deserialize)]
pub struct Hello {
    pub protocol: u32,
    pub name: String,
    pub key: [u8; 32],
    pub signature: Vec<u8>,
    pub ticket: Vec<u8>,
    pub code: String,
}

#[derive(Serialize, Deserialize)]
pub enum Welcome {
    Ready(Vec<u8>),
    Rejected(String),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Peer {
    pub name: String,
    pub x: f32,
    pub y: f32,
}

#[derive(Serialize, Deserialize)]
pub struct Frame {
    pub tick: u32,
    pub record: Vec<u8>,
    pub peers: Vec<Peer>,
    pub changes: Vec<(u32, u8, u8)>,
}

pub async fn send<T: Serialize>(s: &mut SendStream, v: &T) -> Result<()> {
    let data = postcard::to_allocvec(v)?;
    ensure!(data.len() <= MAX_FRAME, "Frame too large");
    s.write_all(&(data.len() as u32).to_be_bytes()).await?;
    s.write_all(&data).await?;
    Ok(())
}
pub async fn receive<T: DeserializeOwned>(r: &mut RecvStream, limit: usize) -> Result<T> {
    let len = r.read_u32().await? as usize;
    ensure!(len <= limit, "Frame too large");
    let mut data = vec![0; len];
    r.read_exact(&mut data).await?;
    Ok(postcard::from_bytes(&data)?)
}
