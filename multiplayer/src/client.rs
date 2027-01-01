use crate::{
    identity,
    wire::{self, Frame, Hello, Input, Welcome},
};
use anyhow::{Context, Result, bail, ensure};
use ed25519_dalek::Signer;
use rustls::{
    DigitallySignedStruct, SignatureScheme,
    client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier},
    crypto::{verify_tls12_signature, verify_tls13_signature},
    pki_types::{CertificateDer, ServerName, UnixTime},
};
use sha2::{Digest, Sha256};
use std::{net::SocketAddr, path::Path, sync::Arc, time::Duration};

#[derive(Clone)]
pub struct Target {
    pub address: SocketAddr,
    pub fingerprint: Option<[u8; 32]>,
    pub ticket: Vec<u8>,
    pub code: String,
}
impl Target {
    pub fn direct(address: SocketAddr, code: String) -> Self {
        Self {
            address,
            fingerprint: None,
            ticket: vec![],
            code,
        }
    }
}

/// Check an advertised pin when present. Direct first contacts pin the negotiated certificate
/// locally before the player sends any credentials. Rustls verifies proof of key possession.
#[derive(Debug)]
struct Verifier {
    fingerprint: Option<[u8; 32]>,
    algorithms: rustls::crypto::WebPkiSupportedAlgorithms,
}
impl ServerCertVerifier for Verifier {
    fn verify_server_cert(
        &self,
        der: &CertificateDer<'_>,
        _: &[CertificateDer<'_>],
        _: &ServerName<'_>,
        _: &[u8],
        _: UnixTime,
    ) -> std::result::Result<ServerCertVerified, rustls::Error> {
        if self
            .fingerprint
            .is_some_and(|pin| pin != <[u8; 32]>::from(Sha256::digest(der.as_ref())))
        {
            return Err(rustls::Error::General(
                "Host certificate fingerprint mismatch".into(),
            ));
        }
        Ok(ServerCertVerified::assertion())
    }
    fn verify_tls12_signature(
        &self,
        msg: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> std::result::Result<HandshakeSignatureValid, rustls::Error> {
        verify_tls12_signature(msg, cert, dss, &self.algorithms)
    }
    fn verify_tls13_signature(
        &self,
        msg: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> std::result::Result<HandshakeSignatureValid, rustls::Error> {
        verify_tls13_signature(msg, cert, dss, &self.algorithms)
    }
    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.algorithms.supported_schemes()
    }
}

fn connection_timeout(addr: SocketAddr) -> String {
    let lan = match addr.ip() {
        std::net::IpAddr::V4(ip) => ip.is_private() || ip.is_link_local(),
        std::net::IpAddr::V6(ip) => ip.is_unique_local() || ip.is_unicast_link_local(),
    };
    if lan {
        format!(
            "No reply from {addr}. Check that both devices are on the same network and the world is open to LAN. On a Windows host, allow RustCraft through Windows Firewall on Private networks."
        )
    } else {
        format!(
            "No reply from {addr}. Check the game address and ask the host if the server is running."
        )
    }
}

#[test]
fn lan_timeout_guidance() {
    let message = connection_timeout("192.168.0.2:45210".parse().unwrap());
    assert!(message.contains("Private networks"));
    assert!(!connection_timeout("203.0.113.2:45210".parse().unwrap()).contains("Windows"));
}

#[tokio::test]
async fn silent_listener_reports_no_reply() {
    let silent = std::net::UdpSocket::bind("127.0.0.1:0").unwrap();
    let result = handshake(silent.local_addr().unwrap(), None).await;
    let Err(error) = result else {
        panic!("silent listener accepted a connection")
    };
    assert!(error.to_string().starts_with("No reply from"), "{error}");
}

async fn handshake(
    addr: SocketAddr,
    fingerprint: Option<[u8; 32]>,
) -> Result<(quinn::Endpoint, quinn::Connection)> {
    // Match Quinn and rcgen's explicit TLS backend on all desktop builds.
    #[expect(
        deprecated,
        reason = "The workspace uses ring, which lacks post-quantum groups"
    )]
    let provider = rustls::crypto::ring::default_provider();
    let verifier = Verifier {
        fingerprint,
        algorithms: provider.signature_verification_algorithms,
    };
    let tls = rustls::ClientConfig::builder_with_provider(Arc::new(provider))
        .with_protocol_versions(&[&rustls::version::TLS13])?
        .dangerous()
        .with_custom_certificate_verifier(Arc::new(verifier))
        .with_no_client_auth();
    let config = quinn::ClientConfig::new(Arc::new(
        quinn::crypto::rustls::QuicClientConfig::try_from(tls)?,
    ));
    let mut endpoint = quinn::Endpoint::client(
        if addr.is_ipv6() {
            "[::]:0"
        } else {
            "0.0.0.0:0"
        }
        .parse()?,
    )?;
    endpoint.set_default_client_config(config);
    let conn = tokio::time::timeout(
        Duration::from_secs(5),
        endpoint.connect(addr, "island.local")?,
    )
    .await
    .with_context(|| connection_timeout(addr))??;
    Ok((endpoint, conn))
}

/// Read-only container readiness probe. Verify the world's real QUIC listener
/// without consuming a player slot, accessing the invite or publishing status.
pub async fn check_local(mut addr: SocketAddr, world: &Path) -> Result<()> {
    if addr.ip().is_unspecified() {
        addr.set_ip(if addr.is_ipv6() {
            std::net::Ipv6Addr::LOCALHOST.into()
        } else {
            std::net::Ipv4Addr::LOCALHOST.into()
        });
    }
    ensure!(addr.ip().is_loopback(), "Check a local loopback address");
    let key = identity::HostKey::load(world)?;
    let (endpoint, conn) = handshake(addr, Some(Sha256::digest(key.cert).into())).await?;
    conn.close(0u8.into(), b"ready");
    endpoint.wait_idle().await;
    Ok(())
}

pub struct Client {
    compact: bool,
    _endpoint: quinn::Endpoint,
    connection: quinn::Connection,
    send: quinn::SendStream,
    recv: quinn::RecvStream,
}
impl Client {
    pub async fn connect(
        target: Target,
        name: &str,
        identity_dir: &Path,
    ) -> Result<(Self, wire::Arrival)> {
        Self::connect_with_skin(target, name, identity_dir, Vec::new()).await
    }
    #[cfg(test)]
    pub(crate) async fn connect_version(
        target: Target,
        identity_dir: &Path,
        protocol: u32,
    ) -> Result<(Self, Welcome)> {
        Self::connect_registry(
            target,
            identity_dir,
            protocol,
            rustcraft_survival::wire_fingerprint().to_vec(),
        )
        .await
    }

    #[cfg(test)]
    pub(crate) async fn connect_registry(
        target: Target,
        identity_dir: &Path,
        protocol: u32,
        registry: Vec<u8>,
    ) -> Result<(Self, Welcome)> {
        Self::open(
            target,
            "Legacy",
            identity_dir,
            Vec::new(),
            "",
            protocol,
            registry,
        )
        .await
    }

    pub async fn connect_with_skin(
        target: Target,
        name: &str,
        identity_dir: &Path,
        skin: Vec<u8>,
    ) -> Result<(Self, wire::Arrival)> {
        Self::connect_checked(target, name, identity_dir, skin, "").await
    }

    /// An operator-supplied direct fingerprint is verified during TLS. Only a
    /// successful handshake with that exact key may supersede an older local pin.
    pub async fn connect_checked(
        target: Target,
        name: &str,
        identity_dir: &Path,
        skin: Vec<u8>,
        fingerprint: &str,
    ) -> Result<(Self, wire::Arrival)> {
        let (client, welcome) = Self::open(
            target,
            name,
            identity_dir,
            skin,
            fingerprint,
            wire::COMPACT_PROTOCOL,
            rustcraft_survival::wire_fingerprint().to_vec(),
        )
        .await?;
        Ok((client, welcome.into_arrival()?))
    }

    async fn open(
        target: Target,
        name: &str,
        identity_dir: &Path,
        skin: Vec<u8>,
        fingerprint: &str,
        protocol: u32,
        registry: Vec<u8>,
    ) -> Result<(Self, Welcome)> {
        anyhow::ensure!(
            skin.is_empty() || skin.len() == wire::SKIN_BYTES,
            "Expected a 64x64 RGBA skin"
        );
        let supplied = match fingerprint.trim() {
            "" => None,
            text => {
                ensure!(
                    target.fingerprint.is_none() && target.ticket.is_empty(),
                    "Use manual certificates with direct connections only"
                );
                let mut pin = [0; 32];
                hex::decode_to_slice(text, &mut pin)
                    .context("Enter the 64 hex characters from the server certificate line")?;
                Some(pin)
            }
        };
        let addr = target.address;
        let (endpoint, conn) = handshake(addr, target.fingerprint.or(supplied)).await?;
        let chain = conn
            .peer_identity()
            .and_then(|a| a.downcast::<Vec<CertificateDer<'static>>>().ok())
            .context("Missing QUIC certificate")?;
        let cert = chain.first().context("Missing host certificate")?;
        if target.fingerprint.is_none() {
            identity::remember(
                identity_dir,
                addr,
                &Sha256::digest(cert.as_ref()).into(),
                supplied.is_some(),
            )?;
        }
        ensure!(
            target.ticket.is_empty(),
            "Join directly using the game address."
        );
        let key = identity::player_key(identity_dir)?;
        let hello = Hello {
            skin,
            protocol,
            name: name.trim().into(),
            key: key.verifying_key().to_bytes(),
            signature: key.sign(&identity::binding(&conn)?).to_bytes().to_vec(),
            registry,
            code: target.code,
        };
        let (mut send, mut recv) = conn.open_bi().await?;
        wire::send(&mut send, &hello).await?;
        let welcome = tokio::time::timeout(
            Duration::from_secs(8),
            wire::receive::<Welcome>(&mut recv, wire::MAX_FRAME),
        )
        .await.context("The host answered but did not finish joining. Wait for the world to load and try again.")??;
        Ok((
            Self {
                compact: protocol == wire::COMPACT_PROTOCOL,
                _endpoint: endpoint,
                connection: conn,
                send,
                recv,
            },
            welcome,
        ))
    }
    pub async fn exchange(&mut self, input: Input) -> Result<Frame> {
        self.exchange_chat(input, None).await
    }
    pub async fn exchange_chat(&mut self, input: Input, chat: Option<String>) -> Result<Frame> {
        let (mut requests, mut frames) = self.split();
        requests.send(input, chat).await?;
        frames.receive().await
    }
    /// Ordered graphical play. Retire the oldest `frame.acknowledged` requests
    /// together on each reply, up to `MAX_ACKNOWLEDGED` in flight.
    pub fn split(&mut self) -> (Requests<'_>, Frames<'_>) {
        (
            Requests(&mut self.send, &self.connection),
            Frames(&mut self.recv, self.compact),
        )
    }
}

pub struct Requests<'a>(&'a mut quinn::SendStream, &'a quinn::Connection);
impl Requests<'_> {
    /// Transport latency excludes time spent waiting for simulation ticks.
    pub fn rtt(&self) -> Duration {
        self.1.rtt()
    }

    pub async fn send(&mut self, input: Input, chat: Option<String>) -> Result<()> {
        wire::send(self.0, &wire::Request { input, chat }).await
    }
}

pub struct Frames<'a>(&'a mut quinn::RecvStream, bool);
impl Frames<'_> {
    /// Finish each length-prefixed read before beginning the next one.
    pub async fn receive(&mut self) -> Result<Frame> {
        let packet = tokio::time::timeout(
            Duration::from_secs(8),
            wire::read_packet(self.0, wire::MAX_FRAME, self.1),
        )
        .await
        .context("Lost contact with the host. Check your network and rejoin.")??;
        Frame::from_scene(packet).context("Invalid world view")
    }
}
/// Text-only session. This handshake never receives an Arrival or a Frame.
pub struct AgentClient(Client);

impl AgentClient {
    pub async fn connect(target: Target, name: &str, identity_dir: &Path) -> Result<Self> {
        Self::connect_checked(target, name, identity_dir, "").await
    }

    /// Check a direct host fingerprint before sending the player's invite.
    pub async fn connect_checked(
        target: Target,
        name: &str,
        identity_dir: &Path,
        fingerprint: &str,
    ) -> Result<Self> {
        let (client, welcome) = Client::open(
            target,
            name,
            identity_dir,
            vec![],
            fingerprint,
            wire::AGENT_PROTOCOL,
            rustcraft_survival::wire_fingerprint().to_vec(),
        )
        .await?;
        if let Welcome::Rejected(reason) = welcome {
            bail!("{reason}");
        }
        ensure!(
            matches!(welcome, Welcome::Agent),
            "Expected text player session"
        );
        Ok(Self(client))
    }

    /// None is a heartbeat. An invalid action returns a recoverable JSON error.
    pub async fn exchange(&mut self, action: Option<&crate::agent::Action>) -> Result<String> {
        wire::send(&mut self.0.send, &action).await?;
        tokio::time::timeout(
            Duration::from_secs(20),
            wire::receive(&mut self.0.recv, wire::MAX_FRAME),
        )
        .await?
    }
}
impl Drop for Client {
    fn drop(&mut self) {
        self.connection.close(0u8.into(), b"left the island");
    }
}
