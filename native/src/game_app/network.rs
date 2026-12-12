use super::*;
use crate::online::Update;
use rustcraft_net::{Edit, Input};

impl Desktop {
    pub fn direct(&mut self, address: std::net::SocketAddr, probe: bool) {
        if probe {
            self.peer_probe = Some(self.root.clone());
        }
        self.menu = Menu::Multiplayer;
        self.online.direct(address);
    }
    pub(super) fn send_network_input(&mut self, walk: Vec2, jump: bool, edit: Option<bool>) {
        let edit = edit.and_then(|place| {
            rustcraft_survival::placement::target(
                &mut self.world,
                &self.player,
                self.explorer.pack.items.belt[self.player.slot],
            )
            .map(|hit| {
                if place {
                    Edit::Place(hit.destination)
                } else {
                    Edit::Mine(hit.hit.0)
                }
            })
        });
        let command = self
            .command
            .take()
            .or_else(|| self.weapon_edges.pop_front())
            .or_else(|| std::mem::take(&mut self.use_pressed).then_some(Command::Use));
        if let Some(edit) = edit {
            self.audio.pending_edit = Some((edit, Instant::now()));
        }
        self.online.input(Input {
            movement: [walk.x as i8, walk.y as i8],
            jump,
            descend: self.descend,
            sprint: self.sprint,
            yaw: self.player.yaw,
            pitch: self.player.pitch,
            slot: self.player.slot as u8,
            edit,
            command,
        });
    }
    pub(super) fn leave_network(&mut self, ctx: &egui::Context) {
        self.audio.pending_edit = None;
        self.chat = Default::default();
        self.online.leave();
        self.renderer
            .renderer
            .write()
            .callback_resources
            .get_mut::<TerrainGpu>()
            .unwrap()
            .clear();
        self.scene = Scene::default();
        self.capture(ctx, false);
    }
    pub(super) fn network_updates(&mut self, ctx: &egui::Context) {
        for update in self.online.poll() {
            match update {
                Update::Info(_) => {}
                Update::Closed(msg) => {
                    self.leave_network(ctx);
                    self.error = msg;
                    self.menu = Menu::Multiplayer;
                }
                Update::Welcome(a) => {
                    self.life = Life::default();
                    self.explorer = Explorer::default();
                    self.command = None;
                    self.weapon_edges.clear();
                    self.world = World::with_generator(a.seed, a.generator);
                    self.player = a.player;
                    self.slot = None;
                    self.scene = Scene::default();
                    self.renderer
                        .renderer
                        .write()
                        .callback_resources
                        .get_mut::<TerrainGpu>()
                        .unwrap()
                        .clear();
                    self.menu = Menu::Play;
                    self.error.clear();
                    self.dirty = false;
                    self.capture(ctx, true);
                }
                Update::Frame(f) => {
                    if self.world.generator() != f.generator {
                        self.world = World::with_generator(self.world.seed(), f.generator);
                        self.scene = Scene::default();
                        self.renderer
                            .renderer
                            .write()
                            .callback_resources
                            .get_mut::<TerrainGpu>()
                            .unwrap()
                            .clear();
                    }
                    self.chat.receive(&f.chat);
                    if !f.player.valid()
                        || f.peers.len() > rustcraft_net::MAX_PEERS
                        || f.peers.iter().any(|p| {
                            p.name.is_empty()
                                || !p.pitch.is_finite()
                                || p.skin.as_ref().is_some_and(|data| {
                                    !data.is_empty() && data.len() != rustcraft_net::SKIN_BYTES
                                })
                                || !p.yaw.is_finite()
                                || p.feet.iter().any(|v| !v.is_finite())
                        })
                    {
                        self.leave_network(ctx);
                        self.menu = Menu::Title;
                        self.error = "Invalid player update".into();
                        return;
                    }
                    if let Some(path) = &self.peer_probe
                        && !f.peers.is_empty()
                        && !path.join("joined").exists()
                    {
                        let remote = f
                            .peers
                            .iter()
                            .filter(|p| {
                                p.skin.as_ref().is_some_and(|skin| {
                                    skin.len() == rustcraft_net::SKIN_BYTES
                                        && skin != self.wardrobe.pixels.as_raw()
                                })
                            })
                            .count();
                        let _ = std::fs::write(
                            path.join("joined"),
                            format!(
                                "tick {} peers {} remote skins {remote}",
                                f.tick,
                                f.peers.len()
                            ),
                        );
                    }
                    let locked = |a: &Explorer| {
                        a.journey.ending == rustcraft_survival::encounter::Ending::Reading
                            || a.vitals.health == 0
                            || !matches!(a.station, Station::Closed)
                    };
                    if locked(&self.explorer) != locked(&f.explorer) {
                        self.capture(ctx, !locked(&f.explorer));
                    }
                    self.encounter = f.encounter;
                    self.furnishings = f.furnishings;
                    self.explorer = f.explorer;
                    self.remote_mining_cell = f.mining_cell;
                    self.life.time = f.simulation_clock;
                    self.life.set_world_time(f.clock);
                    self.life.notes = f.notes;
                    self.remote_furnace = f.furnace;
                    self.remote_chest = f.chest;
                    self.life.environment.weather = f.weather;
                    self.life.environment.lightning = f.lightning;
                    self.remote_light = f.light;
                    self.player.feet = f.player.feet;
                    self.tick = f.tick as u32;
                    for patch in f.patches {
                        let pos = ChunkPos {
                            x: patch.x,
                            z: patch.z,
                        };
                        if (i64::from(pos.x) * 16).abs() > 16_001_000
                            || (i64::from(pos.z) * 16).abs() > 16_001_000
                        {
                            continue;
                        }
                        let cells: Option<Vec<_>> = patch
                            .cells
                            .iter()
                            .map(|&(i, b)| Some((i, *Block::ALL.get(b as usize)?)))
                            .collect();
                        let sound = self.audio.pending_edit.and_then(|(edit, sent)| {
                            let (p, place) = match edit {
                                Edit::Place(p) => (p, true),
                                Edit::Mine(p) => (p, false),
                            };
                            if sent.elapsed() > std::time::Duration::from_secs(2)
                                || ChunkPos::at(p[0], p[2]) != pos
                            {
                                return None;
                            }
                            Some((p, place, self.world.get(p[0], p[1], p[2])))
                        });
                        if let Some(cells) = cells
                            && self.world.apply_edits(pos, &cells)
                        {
                            if let Some(([x, y, z], place, before)) = sound {
                                let after = self.world.get(x, y, z);
                                if before != after && (after != Block::Air) == place {
                                    self.edit_feedback([x, y, z], before, after);
                                    self.audio.pending_edit = None;
                                }
                            }
                            // Refresh this column and mesh faces touching its four neighbours.
                            self.scene.invalidate(pos.x * 16, pos.z * 16);
                            self.scene.invalidate(pos.x * 16 + 15, pos.z * 16 + 15);
                        }
                    }
                    self.renderer
                        .renderer
                        .write()
                        .callback_resources
                        .get_mut::<TerrainGpu>()
                        .unwrap()
                        .update_peers(
                            &self.renderer.device,
                            &self.renderer.queue,
                            &f.peers
                                .into_iter()
                                .chain(self.self_avatar())
                                .collect::<Vec<_>>(),
                            &f.entities,
                            (&self.encounter, &self.furnishings, self.life.time),
                            &self.world,
                        );
                }
            }
        }
    }
}
