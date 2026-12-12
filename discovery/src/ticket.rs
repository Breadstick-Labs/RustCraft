use hmac::{Hmac, Mac};
use sha2::{Digest, Sha256};
use std::{
    collections::HashMap,
    time::{SystemTime, UNIX_EPOCH},
};
use uuid::Uuid;

const LIFETIME: u64 = 20;
const BODY: usize = 8 + 16 + 32;
type Signature = Hmac<Sha256>;

/// Scope a directory's ticket authority to one registration. Neither the
/// world's persistent master secret nor a new invite goes to an old directory.
pub fn registration_secret(master: &[u8; 32], url: &str, code: &str) -> [u8; 32] {
    let mut mac = Signature::new_from_slice(master).expect("HMAC accepts keys of any size");
    mac.update(b"discovery/registration/v1");
    mac.update(&(url.len() as u64).to_le_bytes());
    mac.update(url.as_bytes());
    mac.update(code.as_bytes());
    mac.finalize().into_bytes().into()
}

pub fn host_id(secret: &[u8]) -> String {
    let mut hash = Sha256::new();
    hash.update(b"discovery/host/v1");
    hash.update(secret);
    hex::encode(hash.finalize())
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

fn signer(secret: &[u8]) -> Signature {
    let mut mac = Signature::new_from_slice(secret).expect("HMAC accepts keys of any size");
    mac.update(b"discovery/join/v1");
    mac
}

pub(crate) fn issue(secret: &[u8], identity: &[u8]) -> Vec<u8> {
    issue_at(secret, identity, now())
}

fn issue_at(secret: &[u8], identity: &[u8], time: u64) -> Vec<u8> {
    let mut bytes = Vec::with_capacity(BODY + 32);
    bytes.extend((time + LIFETIME).to_le_bytes());
    bytes.extend(Uuid::new_v4().as_bytes());
    bytes.extend(identity);
    let mut mac = signer(secret);
    mac.update(&bytes);
    bytes.extend(mac.finalize().into_bytes());
    bytes
}

/// A host shares one replay cache across every admission worker.
#[derive(Default)]
pub struct Tickets {
    used: HashMap<[u8; 16], u64>,
}

impl Tickets {
    pub fn consume(
        &mut self,
        secret: &[u8],
        identity: &[u8],
        ticket: &[u8],
    ) -> Result<(), &'static str> {
        self.consume_at(secret, identity, ticket, now())
    }

    fn consume_at(
        &mut self,
        secret: &[u8],
        identity: &[u8],
        ticket: &[u8],
        time: u64,
    ) -> Result<(), &'static str> {
        if secret.len() != 32 || identity.len() != 32 || ticket.len() != BODY + 32 {
            return Err("Invalid ticket");
        }
        let mut mac = signer(secret);
        mac.update(&ticket[..BODY]);
        mac.verify_slice(&ticket[BODY..])
            .map_err(|_| "Invalid ticket")?;
        let expires = u64::from_le_bytes(ticket[..8].try_into().unwrap());
        if expires <= time
            || expires > time.saturating_add(LIFETIME + 2)
            || ticket[24..BODY] != *identity
        {
            return Err("Expired or mismatched ticket");
        }
        let nonce = ticket[8..24].try_into().unwrap();
        self.used.retain(|_, until| *until > time);
        if self.used.len() >= 16384 || self.used.insert(nonce, expires).is_some() {
            return Err("Ticket already used or admission busy");
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn changing_directory_or_invite_revokes_old_ticket_authority() {
        let key = [17; 32];
        let player = [8; 32];
        let first = registration_secret(&key, "https://one.test", "old-invite");
        assert_ne!(first, key);
        assert_eq!(
            first,
            registration_secret(&key, "https://one.test", "old-invite")
        );
        let ticket = issue(&first, &player);
        for next in [
            registration_secret(&key, "https://two.test", "old-invite"),
            registration_secret(&key, "https://one.test", "new-invite"),
        ] {
            assert!(Tickets::default().consume(&next, &player, &ticket).is_err());
        }
    }
    #[test]
    fn tickets_expire_and_bind_a_single_admission_to_one_host_and_player() {
        let key = [1; 32];
        let player = [8; 32];
        let ticket = issue_at(&key, &player, 60);
        let mut cache = Tickets::default();
        assert!(cache.consume_at(&[3; 32], &player, &ticket, 61).is_err());
        assert!(cache.consume_at(&key, &[4; 32], &ticket, 61).is_err());
        assert!(cache.consume_at(&key, &player, &ticket, 80).is_err());
        assert!(cache.consume_at(&key, &player, &ticket, 61).is_ok());
        assert!(cache.consume_at(&key, &player, &ticket, 61).is_err());
    }
}
