use anyhow::{Context, Result, ensure};
use ed25519_dalek::SigningKey;
use quinn::Connection;
use rand::RngCore;
use serde::{Deserialize, Serialize};
use std::{fs, io::Write, path::Path};
use tempfile::NamedTempFile;

/// Compare fixed-size digests so a prefix match cannot shorten a comparison.
pub fn secret_matches(provided: &str, expected: &str) -> bool {
    use sha2::{Digest, Sha256};
    use subtle::ConstantTimeEq;
    Sha256::digest(provided)
        .ct_eq(&Sha256::digest(expected))
        .into()
}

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
        let mut seed = [0; 32];
        rand::rngs::OsRng.fill_bytes(&mut seed);
        atomic(&path, &seed, false)?;
    }
    let key = fs::read(path)?;
    Ok(SigningKey::from_bytes(
        key.as_slice()
            .try_into()
            .context("Damaged local player identity")?,
    ))
}

pub fn random_join_code() -> String {
    let mut bytes = [0; 16];
    rand::rngs::OsRng.fill_bytes(&mut bytes);
    hex::encode(bytes)
}

/// Generate a 128-bit invite once per private world. Use the same no-clobber
/// path as our identity keys so concurrent starts agree on a single secret.
pub fn private_join_code(dir: &Path) -> Result<String> {
    let path = dir.join("join-code");
    if !path.try_exists()? {
        atomic(&path, format!("{}\n", random_join_code()).as_bytes(), false)?;
    }
    let text = fs::read_to_string(path)?;
    let code = text.trim_end_matches(['\r', '\n']);
    ensure!(
        code.len() == 32 && code.bytes().all(|b| b.is_ascii_hexdigit()),
        "Invalid private join-code file. Move it aside to generate a new invite."
    );
    Ok(code.to_owned())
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
        Self::load(dir)
    }

    pub fn load(dir: &Path) -> Result<Self> {
        Ok(postcard::from_bytes(&fs::read(dir.join("host.key"))?)?)
    }
}

pub(crate) fn binding(conn: &Connection) -> Result<[u8; 32]> {
    let mut bytes = [0; 32];
    conn.export_keying_material(&mut bytes, b"rustcraft-player-login-v1", b"")
        .map_err(|_| anyhow::anyhow!("Could not bind the player proof to this connection"))?;
    Ok(bytes)
}

#[derive(Clone, Copy, Debug)]
pub struct HostChanged {
    pub address: std::net::SocketAddr,
    pub fingerprint: [u8; 32],
}
impl std::fmt::Display for HostChanged {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("The host changed. Confirm the new host with your friend before joining.")
    }
}
impl std::error::Error for HostChanged {}

pub(crate) fn remember(
    dir: &Path,
    addr: std::net::SocketAddr,
    fingerprint: &[u8; 32],
    verified: bool,
) -> Result<()> {
    let path = dir
        .join("trusted-hosts")
        .join(hex::encode(addr.to_string()));
    atomic(&path, fingerprint, verified)?;
    if fs::read(path)? != fingerprint {
        return Err(HostChanged {
            address: addr,
            fingerprint: *fingerprint,
        }
        .into());
    }
    Ok(())
}
