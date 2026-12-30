//! Pause menu controls belong to the local owner. A network request can
//! never reach these methods, including requests from the owner's profile.
use super::{Desktop, Menu, primary, theme::action};
use crate::online::{LAN_PORT, firewall_help, share_address};
use anyhow::{Context, Result, ensure};
use eframe::egui;
use rustcraft_net::host::sharing::{host_check, lan_ipv4};
use rustcraft_survival::progress::Mode;
use std::net::{Ipv4Addr, SocketAddr};

pub(super) struct Invite {
    interface: String,
    port: u16,
    capacity: u32,
    require_code: bool,
}

impl Default for Invite {
    fn default() -> Self {
        Self {
            interface: lan_ipv4().map(|ip| ip.to_string()).unwrap_or_default(),
            port: LAN_PORT,
            capacity: 4,
            require_code: false,
        }
    }
}

impl Desktop {
    pub(super) fn sharing(&self) -> bool {
        self.embedded
            .as_ref()
            .is_some_and(|driver| driver.sharing().is_some())
    }

    fn start_sharing(&mut self) -> Result<()> {
        let config = self
            .invite
            .as_ref()
            .context("Confirm the invitation first")?;
        let ip = config
            .interface
            .trim()
            .parse::<Ipv4Addr>()
            .context("Enter the private IPv4 address of this computer")?;
        ensure!(
            ip.is_private() || ip.is_loopback(),
            "Choose a private IPv4 address"
        );
        let bind = SocketAddr::from((ip, config.port));
        let capacity = config.capacity;
        let require_code = config.require_code;
        ensure!(
            self.explorer.mode != Mode::Hardcore,
            "Hardcore is singleplayer only"
        );
        if !self.finish_save() {
            anyhow::bail!("Save the world successfully before sharing.");
        }
        let slot = self.slot.as_mut().context("Open a local world first")?;
        if slot.info.sharing.is_none() {
            ensure!(
                std::env::var_os("RUSTCRAFT_DISABLE_SHARE_UPGRADES").is_none(),
                "New sharing upgrades are disabled"
            );
        }
        self.update_slot();
        let slot = self.slot.as_mut().unwrap();
        let driver = self.embedded.as_mut().context("No active local session")?;
        if slot.info.sharing.is_none() {
            slot.upgrade(&self.world, driver.tick())
                .context("Could not prepare a backup and guest saves. Check available storage.")?;
        } else {
            slot.save(&self.world)
                .context("Could not save the world. Check available storage.")?;
        }
        let identity = self
            .root
            .join("world-identities")
            .join(&slot.info.sharing.as_ref().unwrap().host_id);
        let _guard = self.online.runtime().enter();
        driver
            .start_lan_sharing(
                &identity,
                bind,
                capacity,
                self.online.skin.clone(),
                require_code,
            )
            .context(
                "Could not start the LAN listener. Check the network address and try another port.",
            )?;
        self.chat.clear();
        self.invite = None;
        self.error.clear();
        self.last = web_time::Instant::now();
        Ok(())
    }

    pub(super) fn detach_guests(&mut self) {
        self.invite = None;
        if !self.sharing() {
            return;
        }
        let driver = self.embedded.as_mut().unwrap();
        self.slot
            .as_mut()
            .unwrap()
            .state(
                &mut self.world,
                &mut self.life,
                &mut self.player,
                &mut self.explorer,
            )
            .stop_sharing(driver);
        self.chat.clear();
        self.saves.dirty = true;
    }

    pub(super) fn sharing_frame(&mut self, ctx: &egui::Context, dt: f32) {
        let Some(server) = self.embedded.as_ref().and_then(|d| d.sharing()) else {
            return;
        };
        if server.stopped() {
            self.detach_guests();
            self.pause(ctx);
            self.error = "Sharing stopped because the network interface became unavailable.".into();
            self.save();
        } else if self.menu == Menu::Paused {
            self.neutral_ticks(ctx, dt);
        }
    }

    pub(super) fn neutral_ticks(&mut self, ctx: &egui::Context, dt: f32) {
        // pause() or chat released held input. Never sample UI clicks.
        self.preview_player = None;
        for _ in 0..super::embedded::ticks(&mut self.elapsed, dt) {
            self.embedded_tick(ctx);
        }
        if self.saves.due() {
            self.save();
        }
    }

    pub(super) fn invitation_menu(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        if self.invite.is_some() {
            super::heading(ui, "Invite to LAN");
            let config = self.invite.as_mut().unwrap();
            ui.label("Desktop players only. For browser access, use Host Game.");
            let missing = config.interface.trim().is_empty();
            if missing {
                ui.label("No private address detected. Connect to a LAN or enter this computer’s private IPv4 address.");
            } else if let Ok(ip) = config.interface.trim().parse::<Ipv4Addr>() {
                ui.label(format!(
                    "LAN address  {}",
                    share_address((ip, config.port).into())
                ));
            }
            firewall_help(ui);
            egui::CollapsingHeader::new("Advanced network settings")
                .default_open(missing)
                .show(ui, |ui| {
                    ui.label("Private IPv4 address of this computer");
                    ui.add(
                        egui::TextEdit::singleline(&mut config.interface).hint_text("192.168.1.25"),
                    );
                    ui.horizontal(|ui| {
                        ui.label("UDP port");
                        ui.add(egui::DragValue::new(&mut config.port).range(1..=65535));
                    });
                });
            ui.horizontal(|ui| {
                ui.label("Players including you");
                ui.add(
                    egui::DragValue::new(&mut config.capacity)
                        .range(2..=rustcraft_net::MAX_PLAYERS),
                );
            });
            let rules = self.life.rules;
            ui.label(format!(
                "{:?} · {:?} · PvP {} · Sleep {}%",
                self.explorer.mode,
                rules.difficulty,
                if rules.pvp { "on" } else { "off" },
                rules.sleep_percentage
            ));
            ui.horizontal_wrapped(|ui| {
                ui.radio_value(&mut config.require_code, true, "Require join code");
                ui.radio_value(&mut config.require_code, false, "No code");
            });
            if config.require_code {
                ui.label("Share the address and code only with invited players.");
            } else {
                ui.strong("Anyone who can reach this address can join. Use only on a trusted LAN.");
            }
            ui.label("Guests can build, break blocks and use containers. Only you can manage the invitation.");
            ui.strong("The world keeps running while menus are open.");
            if self
                .slot
                .as_ref()
                .is_some_and(|slot| slot.info.sharing.is_none())
            {
                ui.label("First use creates and checks a separate “before sharing” backup. This world then needs a version that supports guest saves, even after sharing stops.");
            }
            if primary(ui, "Start sharing")
                && let Err(error) = self.start_sharing()
            {
                eprintln!("LAN invitation failed: {error:#}");
                self.error = format!("Could not share this world. {error}");
            }
            if action(ui, "Cancel") {
                self.invite = None;
                self.error.clear();
            }
            return;
        }
        if !self.sharing() {
            if self.slot.is_some()
                && self.explorer.mode != Mode::Hardcore
                && action(ui, "Invite to LAN")
            {
                self.invite = Some(Invite::default());
            }
            return;
        }
        let driver = self.embedded.as_mut().unwrap();
        let server = driver.sharing().unwrap();
        let invite = server.invitation();
        ui.strong(format!(
            "Sharing on LAN · World running · {}/{}",
            server.guests().count() + 1,
            invite.capacity
        ));
        let require_code = !invite.code.is_empty();
        ui.monospace(format!("Host check  {}", host_check(&invite.fingerprint)));
        ui.horizontal_wrapped(|ui| {
            firewall_help(ui);
            ui.monospace(share_address(invite.address));
            if ui.button("Copy address").clicked() {
                ctx.copy_text(share_address(invite.address));
            }
            if require_code {
                if ui.button("Copy code").clicked() {
                    ctx.copy_text(invite.code.clone());
                }
            } else {
                ui.strong("No code required");
            }
        });
        let pin = hex::encode(invite.fingerprint);
        let details = if require_code {
            "View private code and fingerprint"
        } else {
            "View fingerprint"
        };
        ui.collapsing(details, |ui| {
            if require_code {
                ui.monospace(&invite.code);
            }
            ui.label("Certificate SHA-256");
            ui.monospace(&pin);
            if ui.button("Copy fingerprint").clicked() {
                ctx.copy_text(pin.clone());
            }
        });
        let mut remove = None;
        egui::ScrollArea::vertical()
            .id_salt("guest-roster")
            .max_height(130.)
            .show(ui, |ui| {
                for (key, name) in server.guests() {
                    ui.horizontal_wrapped(|ui| {
                        ui.label(format!("{name} · {}", hex::encode(&key[28..])))
                            .on_hover_text(hex::encode(key));
                        if ui.button("Kick").clicked() {
                            remove = Some((key, false));
                        }
                        if ui.button("Ban").clicked() {
                            remove = Some((key, true));
                        }
                    });
                }
                super::pad_ui::scroll(ui);
            });
        if let Some((key, ban)) = remove {
            driver.remove_guest(key, ban);
        }
        if require_code && action(ui, "Generate new code") {
            driver.rotate_invite();
            self.feedback = Some((
                web_time::Instant::now(),
                "New code ready. The previous code has expired.".into(),
            ));
        }
        if action(ui, "Stop sharing") {
            self.detach_guests();
            self.save();
        }
    }
}

#[test]
fn new_lan_invitations_need_no_code_and_never_suggest_a_public_address() {
    let invitation = Invite::default();
    assert!(!invitation.require_code);
    assert!(
        invitation.interface.is_empty()
            || invitation
                .interface
                .parse::<Ipv4Addr>()
                .unwrap()
                .is_private()
    );
}
