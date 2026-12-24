//! The browser URL parser supplies the canonical scheme and hostname.
use anyhow::{Result, bail, ensure};
use std::net::Ipv4Addr;

pub(super) fn local_page(scheme: &str, host: &str) -> bool {
    scheme == "http:" && matches!(host, "localhost" | "127.0.0.1" | "[::1]")
}

pub(super) fn check(
    scheme: &str,
    host: &str,
    port: &str,
    local: bool,
    preset: Option<&str>,
) -> Result<()> {
    match (scheme, host) {
        ("wss:", _) | ("ws:", "localhost" | "127.0.0.1") => {}
        // Never resolve a hostname to decide whether plaintext is safe.
        ("ws:", ip) if ip.parse::<Ipv4Addr>().is_ok_and(|ip| ip.is_private()) => {
            // URL.port omits the default WS port. The launcher always
            // includes a port in both its preset and its connect-src rule.
            let port = if port.is_empty() { "80" } else { port };
            ensure!(port != "0", "Enter the server's TCP web port.");
            ensure!(
                local,
                "Use wss:// here. For a trusted LAN, follow docs/server.md in the source ZIP to run scripts/lan-browser.py for {ip}:{port}. Open its local link."
            );
            if let Some(preset) = preset {
                ensure!(
                    preset == format!("ws://{ip}:{port}"),
                    "This launcher is set for a different LAN server. Restart scripts/lan-browser.py with {ip}:{port} and open the new link."
                );
            }
        }
        _ => bail!("Use wss://, or ws:// with localhost or a private LAN IPv4 address."),
    }
    Ok(())
}

// Browsers can report the same opaque failure for TLS, network and
// permission errors. Suggest checks without attributing a cause.
pub(super) fn open_failure(url: &str) -> &'static str {
    if url.starts_with("wss:") {
        "WSS connection failed. Check the hostname, trusted TLS certificate, TCP port and WebSocket upgrade."
    } else {
        "WS connection failed. Check the TCP web port, firewall and this site's local network permission. 127.0.0.1 means this computer."
    }
}
