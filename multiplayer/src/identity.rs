use anyhow::{Context, Result, ensure};
use ed25519_dalek::SigningKey;
use quinn::Connection;
use rand::RngCore;
use serde::{Deserialize, Serialize};
use std::{fs, io::Write, path::Path};
use tempfile::NamedTempFile;

pub(crate) fn atomic(path: &Path, data: &[u8], replace: bool) -> Result<()> {
    let dir = path.parent().context("Missing data directory")?;
    fs::create_dir_all(dir)?;
    let mut file = NamedTempFile::new_in(dir)?;
    file.write_all(data)?;
    file.as_file().sync_all()?;
    if replace {
        file.persist(path)?;
    } else if let Err(e) = file.persist_noclobber(path)
        && e.error.kind() != std::io::ErrorKind::AlreadyExists
    {
        return Err(e.into());
    }
    #[cfg(unix)]
    fs::File::open(dir)?.sync_all()?;
    Ok(())
}

pub fn player_key(dir: &Path) -> Result<SigningKey> {
    let path = dir.join("player.key");
    if !path.try_exists()? {
        let key = SigningKey::generate(&mut rand::rngs::OsRng);
        atomic(&path, key.as_bytes(), false)?;
    }
    let key = fs::read(path)?;
    Ok(SigningKey::from_bytes(
        key.as_slice()
            .try_into()
            .context("Damaged local player identity")?,
    ))
}

#[derive(Serialize, Deserialize)]
pub(crate) struct HostKey {
    pub secret: [u8; 32],
    pub cert: Vec<u8>,
    pub key: Vec<u8>,
}

impl HostKey {
    pub fn open(dir: &Path) -> Result<Self> {
        let path = dir.join("host.key");
        if !path.try_exists()? {
            let rcgen::CertifiedKey { cert, key_pair } =
                rcgen::generate_simple_self_signed(vec!["island.local".to_owned()])?;
            let mut secret = [0; 32];
            rand::rngs::OsRng.fill_bytes(&mut secret);
            atomic(
                &path,
                &postcard::to_allocvec(&Self {
                    secret,
                    cert: cert.der().to_vec(),
                    key: key_pair.serialize_der(),
                })?,
                false,
            )?;
        }
        Ok(postcard::from_bytes(&fs::read(path)?)?)
    }
}

pub(crate) fn binding(conn: &Connection) -> Result<[u8; 32]> {
    let mut bytes = [0; 32];
    conn.export_keying_material(&mut bytes, b"faultglass-player-login-v1", b"")
        .map_err(|_| anyhow::anyhow!("Could not bind the player proof to this connection"))?;
    Ok(bytes)
}

pub(crate) fn remember(dir: &Path, addr: std::net::SocketAddr, fingerprint: &[u8]) -> Result<()> {
    let path = dir
        .join("trusted-hosts")
        .join(hex::encode(addr.to_string()));
    atomic(&path, fingerprint, false)?;
    ensure!(
        fs::read(path)? == fingerprint,
        "Host certificate changed. Verify the host identity before removing its saved pin."
    );
    Ok(())
}
