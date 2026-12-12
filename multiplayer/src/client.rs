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
struct Verifier(Option<[u8; 32]>);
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
            .0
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
        verify_tls12_signature(
            msg,
            cert,
            dss,
            &rustls::ClientConfig::builder()
                .crypto_provider()
                .signature_verification_algorithms,
        )
    }
    fn verify_tls13_signature(
        &self,
        msg: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> std::result::Result<HandshakeSignatureValid, rustls::Error> {
        verify_tls13_signature(
            msg,
            cert,
            dss,
            &rustls::ClientConfig::builder()
                .crypto_provider()
                .signature_verification_algorithms,
        )
    }
    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        rustls::ClientConfig::builder()
            .crypto_provider()
            .signature_verification_algorithms
            .supported_schemes()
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

pub struct Client {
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
    pub async fn connect_with_skin(
        target: Target,
        name: &str,
        identity_dir: &Path,
        skin: Vec<u8>,
    ) -> Result<(Self, wire::Arrival)> {
        anyhow::ensure!(
            skin.is_empty() || skin.len() == wire::SKIN_BYTES,
            "Expected a 64x64 RGBA skin"
        );
        let addr = target.address;
        let tls = rustls::ClientConfig::builder_with_protocol_versions(&[&rustls::version::TLS13])
            .dangerous()
            .with_custom_certificate_verifier(Arc::new(Verifier(target.fingerprint)))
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
        let chain = conn
            .peer_identity()
            .and_then(|a| a.downcast::<Vec<CertificateDer<'static>>>().ok())
            .context("Missing QUIC certificate")?;
        let cert = chain.first().context("Missing host certificate")?;
        if target.fingerprint.is_none() {
            identity::remember(identity_dir, addr, &Sha256::digest(cert.as_ref()))?;
        }
        let key = identity::player_key(identity_dir)?;
        let hello = Hello {
            skin,
            protocol: PROTOCOL,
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
        match welcome {
            Welcome::Ready(snapshot) => Ok((
                Self {
                    _endpoint: endpoint,
                    connection: conn,
                    send,
                    recv,
                },
                snapshot,
            )),
            Welcome::Rejected(reason) => bail!("{reason}"),
        }
    }
    pub async fn exchange(&mut self, input: Input) -> Result<Frame> {
        self.exchange_chat(input, None).await
    }
    pub async fn exchange_chat(&mut self, input: Input, chat: Option<String>) -> Result<Frame> {
        wire::send(&mut self.send, &wire::Request { input, chat }).await?;
        tokio::time::timeout(
            Duration::from_secs(8),
            wire::receive(&mut self.recv, wire::MAX_FRAME),
        )
        .await?
    }
}
impl Drop for Client {
    fn drop(&mut self) {
        self.connection.close(0u8.into(), b"left the island");
    }
}
