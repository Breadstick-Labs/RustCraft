//! Pause menu controls belong to the local owner. A network request can
//! never reach these methods, including requests from the owner's profile.
use super::{Desktop, Menu, primary, theme::action};
use anyhow::{Context, Result, ensure};
use eframe::egui;
use rustcraft_survival::progress::Mode;
use std::net::{Ipv4Addr, SocketAddr};

pub(super) struct Invite {
    interface: String,
    port: u16,
    capacity: u32,
}

impl Default for Invite {
    fn default() -> Self {
        Self {
            interface: String::new(),
            port: 45210,
            capacity: 4,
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
        ensure!(
            self.explorer.mode != Mode::Hardcore,
            "Hardcore is singleplayer only"
        );
        if !self.finish_save() {
            anyhow::bail!("{}", self.error);
        }
        let slot = self.slot.as_mut().context("Open a local world first")?;
        if slot.info.sharing.is_none() {
            ensure!(
                std::env::var_os("RUSTCRAFT_DISABLE_SHARE_UPGRADES").is_none(),
                "New sharing upgrades are disabled"
            );
        }
        // Opting in from an ordinary paused world is reversible until the
        // listener starts. Failure drops only a temporary session, leaving
        // the running slot and any existing driver intact.
        let mut pending = if self.embedded.is_none() {
            Some(slot.attach(
                &mut self.world,
                &mut self.life,
                &mut self.player,
                &mut self.explorer,
            )?)
        } else {
            None
        };
        self.update_slot();
        let slot = self.slot.as_mut().unwrap();
        let driver = self.embedded.as_mut().or(pending.as_mut()).unwrap();
        if slot.info.sharing.is_none() {
            slot.upgrade(&self.world, driver.tick())?;
        } else {
            slot.save(&self.world)?;
        }
        let identity = self
            .root
            .join("world-identities")
            .join(&slot.info.sharing.as_ref().unwrap().host_id);
        let _guard = self.online.runtime().enter();
        driver.start_sharing(&identity, bind, capacity, self.online.skin.clone())?;
        self.chat.clear();
        if let Some(driver) = pending {
            self.embedded = Some(driver);
            self.previous_feet = None;
        }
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
        self.preview_feet = None;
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
            if self.embedded.is_none() {
                ui.label("Starting sharing enables the integrated server preview for this session. After stopping, you keep playing privately in the same world.");
            }
            let config = self.invite.as_mut().unwrap();
            ui.label("Private IPv4 address of this computer");
            ui.add(egui::TextEdit::singleline(&mut config.interface).hint_text("192.168.1.25"));
            ui.horizontal(|ui| {
                ui.label("UDP port");
                ui.add(egui::DragValue::new(&mut config.port).range(1..=65535));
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
            ui.label("Guests can build, break blocks and use containers. Only you can manage the invitation. Anyone with the code and address can ask to join.");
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
                self.error = format!("Could not share this world. {error:#}");
            }
            if action(ui, "Cancel") {
                self.invite = None;
                self.error.clear();
            }
            return;
        }
        if !self.sharing() {
            if (self.embedded.is_some()
                || std::env::var_os("RUSTCRAFT_INTEGRATED_SERVER").is_none())
                && self.slot.is_some()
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
        ui.horizontal_wrapped(|ui| {
            ui.monospace(invite.address.to_string());
            if ui.button("Copy address").clicked() {
                ctx.copy_text(invite.address.to_string());
            }
            if ui.button("Copy code").clicked() {
                ctx.copy_text(invite.code.clone());
            }
        });
        let pin = hex::encode(invite.fingerprint);
        ui.collapsing("View private code and fingerprint", |ui| {
            ui.monospace(&invite.code);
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
        if action(ui, "Generate new code") {
            driver.rotate_invite();
        }
        if action(ui, "Stop sharing") {
            self.detach_guests();
            self.save();
        }
    }
}
