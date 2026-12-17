//! The browser URL parser supplies the canonical scheme and hostname.
use anyhow::{Result, bail, ensure};
use std::net::Ipv4Addr;

pub(super) fn local_page(scheme: &str, host: &str) -> bool {
    scheme == "http:" && matches!(host, "localhost" | "127.0.0.1" | "[::1]")
}

pub(super) fn check(scheme: &str, host: &str, local: bool) -> Result<()> {
    match (scheme, host) {
        ("wss:", _) | ("ws:", "localhost" | "127.0.0.1") => {}
        // Never resolve a hostname to decide whether plaintext is safe.
        ("ws:", ip) if ip.parse::<Ipv4Addr>().is_ok_and(|ip| ip.is_private()) => {
            ensure!(
                local,
                "For LAN ws://, start scripts/lan-browser.py on this computer and open the local link. Otherwise use wss://."
            );
        }
        _ => bail!("Use wss://, or ws:// with localhost or a private LAN IPv4 address."),
    }
    Ok(())
}
