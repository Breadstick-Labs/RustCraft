mod query;
mod rcon;

use anyhow::{Context, Result, ensure};
use rustcraft_net::host::RunningHost;
use std::net::SocketAddr;
use tokio::net::{TcpListener, UdpSocket};

/// Both listeners are opt-in; gameplay identity keys and join codes remain private.
pub struct Services {
    query: Option<UdpSocket>,
    rcon: Option<(TcpListener, String)>,
}
impl Services {
    pub async fn bind(query: Option<SocketAddr>, rcon: Option<SocketAddr>) -> Result<Self> {
        let query = match query {
            Some(address) => Some(
                UdpSocket::bind(address)
                    .await
                    .context("Binding query listener")?,
            ),
            None => None,
        };
        let rcon = match rcon {
            Some(address) => {
                let secret = std::env::var("RUSTCRAFT_RCON_PASSWORD")
                    .context("Set RUSTCRAFT_RCON_PASSWORD to enable RCON")?;
                ensure!(
                    !secret.is_empty() && secret.len() <= 1024 && !secret.contains('\0'),
                    "RCON requires a nonempty password of up to 1024 bytes"
                );
                Some((
                    TcpListener::bind(address)
                        .await
                        .context("Binding RCON listener")?,
                    secret,
                ))
            }
            None => None,
        };
        Ok(Self { query, rcon })
    }
    pub async fn run(self, host: &RunningHost, name: &str, capacity: u32) -> Result<()> {
        let query = async {
            if let Some(socket) = self.query {
                println!("Query listening on {}", socket.local_addr()?);
                query::serve(socket, host, name, capacity).await
            } else {
                std::future::pending().await
            }
        };
        let rcon = async {
            if let Some((listener, password)) = self.rcon {
                println!("RCON listening on {}", listener.local_addr()?);
                rcon::serve(listener, host, password).await
            } else {
                std::future::pending().await
            }
        };
        tokio::select! { r=query=>r,r=rcon=>r }
    }
}
