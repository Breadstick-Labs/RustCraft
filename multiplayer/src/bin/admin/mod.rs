mod query;
mod rcon;

use anyhow::{Context, Result, ensure};
use rustcraft_net::host::RunningHost;
use std::{net::SocketAddr, path::Path};
use tokio::net::{TcpListener, UdpSocket};

/// Both listeners are opt-in; gameplay identity keys and join codes remain private.
pub struct Services {
    query: Option<UdpSocket>,
    rcon: Option<(TcpListener, String)>,
}
impl Services {
    pub async fn bind(
        query: Option<SocketAddr>,
        rcon: Option<SocketAddr>,
        password_file: Option<&Path>,
    ) -> Result<Self> {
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
                ensure!(
                    address.ip().is_loopback(),
                    "RCON sends credentials in plaintext. Bind to loopback and use an SSH tunnel."
                );
                let secret = if let Some(file) = password_file {
                    ensure!(
                        std::env::var_os("RUSTCRAFT_RCON_PASSWORD").is_none(),
                        "Choose a single source for the RCON password"
                    );
                    super::read_secret(file)?
                } else {
                    std::env::var("RUSTCRAFT_RCON_PASSWORD")
                        .context("Set RUSTCRAFT_RCON_PASSWORD or RUSTCRAFT_RCON_PASSWORD_FILE to enable RCON")?
                };
                ensure!(
                    (12..=1024).contains(&secret.len()) && !secret.contains('\0'),
                    "RCON requires a password of 12 to 1024 bytes"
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
