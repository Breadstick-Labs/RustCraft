use crate::{
    identity,
    wire::{self, Frame, Hello, Input, PROTOCOL, Welcome},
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

pub async fn directory_join(url: &str, id: String, code: String, dir: &Path) -> Result<Target> {
    use rustcraft_discovery::{connect, pb};
    let key = identity::player_key(dir)?;
    let mut directory = connect(url).await.map_err(anyhow::Error::from_boxed)?;
    let a = directory
        .join(pb::JoinRequest {
            host_id: id,
            join_code: code,
            identity: key.verifying_key().to_bytes().to_vec(),
            protocol: PROTOCOL,
        })
        .await?
        .into_inner();
    ensure!(
        a.fingerprint == Sha256::digest(&a.certificate).as_slice(),
        "Invalid directory certificate"
    );
    Ok(Target {
        address: a.endpoint.parse()?,
        fingerprint: Some(
            a.fingerprint
                .try_into()
                .map_err(|_| anyhow::anyhow!("Invalid directory fingerprint"))?,
        ),
        ticket: a.ticket,
        code: String::new(),
    })
}

async fn handshake(
    addr: SocketAddr,
    fingerprint: Option<[u8; 32]>,
) -> Result<(quinn::Endpoint, quinn::Connection)> {
    // Match Quinn, rcgen and tonic's explicit TLS backend on all desktop builds.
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
    .await??;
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
    protocol: u32,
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
        Self::open(target, "Legacy", identity_dir, Vec::new(), "", protocol).await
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
        let mut protocol = wire::TRIAL_COMPACT_PROTOCOL;
        let (client, welcome) = loop {
            let attempt = Self::open(
                target.clone(),
                name,
                identity_dir,
                skin.clone(),
                fingerprint,
                protocol,
            )
            .await?;
            if attempt.1.protocol_rejected()
                && let Some(previous) = wire::previous_protocol(protocol)
            {
                protocol = previous;
                continue;
            }
            break attempt;
        };
        match welcome {
            Welcome::Ready(snapshot) => Ok((client, snapshot)),
            Welcome::Rejected(reason) => bail!("{reason}"),
            Welcome::Agent => bail!("Expected graphical player session"),
        }
    }

    async fn open(
        target: Target,
        name: &str,
        identity_dir: &Path,
        skin: Vec<u8>,
        fingerprint: &str,
        protocol: u32,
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
                &Sha256::digest(cert.as_ref()),
                supplied.is_some(),
            )?;
        }
        let key = identity::player_key(identity_dir)?;
        let hello = Hello {
            skin,
            protocol,
            name: name.trim().into(),
            key: key.verifying_key().to_bytes(),
            signature: key.sign(&identity::binding(&conn)?).to_bytes().to_vec(),
            ticket: target.ticket,
            code: target.code,
        };
        let (mut send, mut recv) = conn.open_bi().await?;
        wire::send(&mut send, &hello).await?;
        let welcome = tokio::time::timeout(
            Duration::from_secs(8),
            wire::receive::<Welcome>(&mut recv, wire::MAX_FRAME),
        )
        .await??;
        Ok((
            Self {
                protocol,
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
    /// Ordered graphical play. Each input has exactly one matching reply.
    pub fn split(&mut self) -> (Requests<'_>, Frames<'_>) {
        (
            Requests(&mut self.send, &self.connection),
            Frames(&mut self.recv, self.protocol),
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

pub struct Frames<'a>(&'a mut quinn::RecvStream, u32);
impl Frames<'_> {
    /// Finish each length-prefixed read before beginning the next one.
    pub async fn receive(&mut self) -> Result<Frame> {
        let frames = wire::compact::FrameProtocol::new(self.1, true);
        let frame = tokio::time::timeout(Duration::from_secs(8), async {
            if wire::supports_trials(frames.version) {
                Frame::with_trials(
                    wire::read_packet(self.0, wire::MAX_FRAME, frames.compact).await?,
                )
                .context("Invalid trial view")
            } else if wire::supports_blocks(frames.version) {
                Frame::with_blocks(
                    wire::read_packet(self.0, wire::MAX_FRAME, frames.compact).await?,
                )
                .context("Invalid block view")
            } else if wire::supports_chests(frames.version) {
                Frame::with_chests(
                    wire::read_packet(self.0, wire::MAX_FRAME, frames.compact).await?,
                )
                .context("Invalid chest view")
            } else if wire::supports_glow_ink(self.1) {
                Frame::with_glow_ink(wire::receive(self.0, wire::MAX_FRAME).await?)
                    .context("Invalid sign glow")
            } else if wire::supports_inscriptions(self.1) {
                Frame::with_inscriptions(wire::receive(self.0, wire::MAX_FRAME).await?)
                    .context("Invalid sign text")
            } else if wire::supports_stands(self.1) {
                Frame::with_stand(wire::receive(self.0, wire::MAX_FRAME).await?)
                    .context("Invalid brewing stand")
            } else if wire::supports_elixirs(self.1) {
                Frame::with_elixirs(wire::receive(self.0, wire::MAX_FRAME).await?)
                    .context("Invalid potion effects")
            } else if wire::supports_quarry(self.1) {
                Frame::with_quarry(wire::receive(self.0, wire::MAX_FRAME).await?)
                    .context("Invalid quarry world view")
            } else if matches!(self.1, wire::FISH_PROTOCOL | wire::TIMBER_PROTOCOL) {
                Frame::with_fish(wire::receive(self.0, wire::MAX_FRAME).await?)
                    .context("Invalid fish world view")
            } else if wire::supports_horses(self.1) {
                Frame::with_horses(wire::receive(self.0, wire::MAX_FRAME).await?)
                    .context("Invalid horse world view")
            } else if wire::supports_emeralds(self.1) {
                Frame::with_emeralds(wire::receive(self.0, wire::MAX_FRAME).await?)
                    .context("Invalid emerald world view")
            } else if self.1 == wire::VILLAGE_PROTOCOL {
                Frame::with_village(wire::receive(self.0, wire::MAX_FRAME).await?)
                    .context("Invalid village view")
            } else if self.1 == wire::SCENE_PROTOCOL {
                Ok(Frame::with_scene(
                    wire::receive(self.0, wire::MAX_FRAME).await?,
                ))
            } else if self.1 == wire::COLLECTION_PROTOCOL {
                Ok(Frame::with_collections(
                    wire::receive(self.0, wire::MAX_FRAME).await?,
                ))
            } else {
                wire::receive(self.0, wire::MAX_FRAME).await
            }
        })
        .await??;
        Ok(frame.with_protocol(frames.version))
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
