//! A browser listener never inherits a wildcard desktop bind.
use anyhow::{Context, Result};
use eframe::egui;
use std::net::{Ipv4Addr, SocketAddr};

#[derive(Default, Clone, Copy, PartialEq, Eq)]
enum Access {
    #[default]
    Off,
    Local,
    Lan,
}

#[derive(Default)]
pub(super) struct Browser {
    access: Access,
    address: Option<Ipv4Addr>,
}

impl Browser {
    pub(super) fn listener(&self) -> Result<Option<SocketAddr>> {
        let ip = match self.access {
            Access::Off => return Ok(None),
            Access::Local => Ipv4Addr::LOCALHOST,
            Access::Lan => self
                .address
                .filter(Ipv4Addr::is_private)
                .context("Connect to a private IPv4 network and refresh the browser IP.")?,
        };
        Ok(Some(SocketAddr::from((ip, 45211))))
    }

    pub(super) fn panel(&mut self, ui: &mut egui::Ui) {
        ui.horizontal_wrapped(|ui| {
            ui.label("Browser players");
            ui.radio_value(&mut self.access, Access::Off, "Off");
            ui.radio_value(&mut self.access, Access::Local, "This computer");
            if ui
                .radio_value(&mut self.access, Access::Lan, "Trusted LAN")
                .changed()
            {
                self.address = rustcraft_net::host::sharing::lan_ipv4();
            }
        });
        match self.access {
            Access::Off => return,
            Access::Local => {
                ui.small("Join here at ws://127.0.0.1:45211. Other devices using the published site need a secure WebSocket proxy (wss://).");
            }
            Access::Lan => {
                ui.small("Unencrypted. Only use a trusted network. Keep TCP port 45211 off the internet.");
                ui.horizontal_wrapped(|ui| {
                    if let Ok(Some(address)) = self.listener() {
                        ui.label(address.to_string());
                        if ui.button("Copy address").clicked() {
                            ui.ctx().copy_text(address.to_string());
                        }
                    } else {
                        ui.label("No private IPv4 address found.");
                    }
                    if ui.button("Refresh IP").clicked() {
                        self.address = rustcraft_net::host::sharing::lan_ipv4();
                    }
                });
                ui.small("Each guest runs scripts/lan-browser.py on their computer and opens its local link. The published site needs wss:// for remote play.");
            }
        }
        ui.hyperlink_to("Browser setup guide", "https://github.com/Breadstick-Labs/RustCraft/blob/main/docs/server.md#join-from-the-browser");
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn browser_listener_requires_an_explicit_private_lan_choice() {
        let mut browser = Browser::default();
        assert_eq!(browser.listener().unwrap(), None);
        browser.access = Access::Local;
        assert_eq!(
            browser.listener().unwrap(),
            Some("127.0.0.1:45211".parse().unwrap())
        );
        browser.access = Access::Lan;
        assert!(browser.listener().is_err());
        for invalid in [
            "0.0.0.0",
            "127.0.0.1",
            "169.254.0.1",
            "172.15.0.1",
            "172.32.0.1",
            "100.64.0.1",
            "8.8.8.8",
        ] {
            browser.address = Some(invalid.parse().unwrap());
            assert!(browser.listener().is_err(), "{invalid}");
        }
        for ip in ["10.1.2.3", "172.16.0.1", "172.31.255.1", "192.168.1.25"] {
            browser.address = Some(ip.parse().unwrap());
            assert_eq!(
                browser.listener().unwrap(),
                Some(format!("{ip}:45211").parse().unwrap())
            );
        }
        browser.access = Access::Off;
        assert_eq!(browser.listener().unwrap(), None);
    }
}
