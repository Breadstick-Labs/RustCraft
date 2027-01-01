//! A slot lends its layers to the simulation for the whole tick, then
//! takes them back for rendering and its existing snapshot writer. Only
//! empty placeholders remain in the adapter between ticks.
#[cfg(all(test, not(target_arch = "wasm32")))]
mod drafts;
mod motion;

use super::session::{LocalSession, OWNER};
use super::simulation::Tick;
use super::*;
use rustcraft_voxel::Generator;
use std::mem::swap;

pub struct Embedded {
    pub(super) local: LocalSession,
    #[cfg(not(target_arch = "wasm32"))]
    pub(super) banned: std::collections::BTreeSet<Id>,
    #[cfg(not(target_arch = "wasm32"))]
    pub(super) sharing: Option<crate::host::sharing::Sharing>,
}

/// The sole set of mutable save data. No terrain serialization, cloning
/// of worlds, or second writer on the local path.
pub struct SlotState<'a> {
    pub player: &'a mut Player,
    pub explorer: &'a mut Explorer,
    pub world: &'a mut World,
    pub life: &'a mut Life,
    pub parked: &'a mut BTreeMap<Dimension, World>,
    pub other_life: &'a mut BTreeMap<Dimension, Life>,
}

impl SlotState<'_> {
    /// Both solo loaders and live attachment must agree on the saved home.
    /// Unvisited dimensions are absent, but each visited one needs terrain and life.
    pub fn checked_home(
        active: Dimension,
        world: &World,
        parked: &BTreeMap<Dimension, World>,
        other_life: &BTreeMap<Dimension, Life>,
    ) -> Result<Generator> {
        let home = parked
            .get(&Dimension::Overworld)
            .unwrap_or(world)
            .generator();
        ensure!(
            home.is_overworld()
                && world.generator() == active.generator_for(home)
                && !parked.contains_key(&active)
                && parked.keys().eq(other_life.keys())
                && parked.iter().all(|(&dim, layer)| {
                    layer.seed() == world.seed() && layer.generator() == dim.generator_for(home)
                }),
            "Mismatched dimension in checkpoint"
        );
        Ok(home)
    }

    pub fn open(&mut self) -> Result<Embedded> {
        let home = Self::checked_home(
            self.explorer.journey.dimension,
            self.world,
            self.parked,
            self.other_life,
        )?;
        let mut sim = Simulation::new(self.world.seed(), home, self.explorer.mode)?;
        self.set_achievement_chat(&mut sim, self.life.rules.show_advancement_messages);
        self.explorer.recover_inventory_progress();
        // A local camera can preview movement before the first simulated step.
        self.explorer
            .visible_blindness(self.life.blindness(self.explorer.owner));
        // exchange() swaps saved layers into the simulation. Normalize both
        // the active and parked saves before the first world tick.
        for life in std::iter::once(&mut *self.life).chain(self.other_life.values_mut()) {
            life.rules.difficulty = life.rules.difficulty.for_mode(self.explorer.mode);
            // Earlier saves may have numbered the local owner after
            // they had already written a draft or opened a vault.
            life.restore_local_records(self.explorer.owner);
        }
        for (dim, world) in self
            .parked
            .iter()
            .map(|(&d, w)| (d, w))
            .chain([(self.explorer.journey.dimension, &*self.world)])
        {
            let layer = sim.layers.get_mut(&dim).unwrap();
            layer.revisions = world.edited_positions().map(|pos| (pos, 1)).collect();
            layer.life.rules = self.life.rules;
        }
        let mut placeholder = Explorer::default();
        placeholder.mode = self.explorer.mode;
        Ok(Embedded {
            local: LocalSession::new(sim, *self.player, placeholder)?,
            #[cfg(not(target_arch = "wasm32"))]
            banned: Default::default(),
            #[cfg(not(target_arch = "wasm32"))]
            sharing: None,
        })
    }

    // The first visitor to an unsaved dimension adopts its simulation
    // layer. Keep that layer in sync even before its terrain is parked.
    fn set_achievement_chat(&mut self, sim: &mut Simulation, show: bool) {
        for life in std::iter::once(&mut *self.life)
            .chain(self.other_life.values_mut())
            .chain(sim.layers.values_mut().map(|layer| &mut layer.life))
        {
            life.rules.show_advancement_messages = show;
        }
    }

    fn exchange(&mut self, sim: &mut Simulation, active: Dimension) {
        sim.locations.take();
        swap(self.player, &mut sim.online.get_mut(&OWNER).unwrap().player);
        swap(self.explorer, sim.explorers.get_mut(&OWNER).unwrap());
        let layer = sim.layers.get_mut(&active).unwrap();
        swap(self.world, &mut layer.world);
        swap(self.life, &mut layer.life);
        for (dim, world) in self.parked.iter_mut() {
            swap(world, &mut sim.layers.get_mut(dim).unwrap().world);
        }
        for (dim, life) in self.other_life.iter_mut() {
            swap(life, &mut sim.layers.get_mut(dim).unwrap().life);
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub fn stop_sharing(&mut self, driver: &mut Embedded) {
        if let Some(mut share) = driver.sharing.take() {
            let active = self.explorer.journey.dimension;
            let sim = &mut driver.local.simulation;
            self.exchange(sim, active);
            share.close(sim);
            self.exchange(sim, active);
        }
    }

    /// Offline owner console. Once connected, commands go through the host's
    /// permission and chat queues, even when entered at the owner's keyboard.
    pub fn private_command(
        &mut self,
        driver: &mut Embedded,
        edit: crate::commands::OwnerEdit<'_>,
    ) -> Result<String, &'static str> {
        #[cfg(not(target_arch = "wasm32"))]
        if driver.sharing.is_some() {
            return Err("Use the host console while sharing");
        }
        match edit {
            crate::commands::OwnerEdit::Advancement(change) => {
                let count = change.apply(self.explorer)?;
                if count == 0 {
                    return Err("No achievement progress changed");
                }
                Ok(format!("Achievement changes · {count}"))
            }
            crate::commands::OwnerEdit::AdvancementMessages(value) => {
                if let Some(show) = value {
                    self.set_achievement_chat(&mut driver.local.simulation, show);
                }
                Ok(crate::commands::advancement_messages(
                    self.life.rules.show_advancement_messages,
                ))
            }
            crate::commands::OwnerEdit::Time(time) => {
                self.life.set_world_time(time);
                for life in self.other_life.values_mut() {
                    life.set_world_time(time);
                }
                Ok(format!("Set world time to {time}"))
            }
            crate::commands::OwnerEdit::Creative(text) => {
                self.life
                    .owner_logic(self.world, self.explorer, self.player, text)
            }
        }
    }

    pub fn advance(&mut self, driver: &mut Embedded) -> Tick {
        // A draw may have previewed a cube for targeting and movement.
        // The owner and every LAN guest must step on committed terrain.
        self.world.preview_blocks(&[]);
        let active = self.explorer.journey.dimension;
        let sim = &mut driver.local.simulation;
        self.exchange(sim, active);
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(share) = &mut driver.sharing {
            share.prepare(sim, &driver.banned);
        }
        let tick = sim.advance_with_stream(Some(active));
        #[cfg(not(target_arch = "wasm32"))]
        if let Some(share) = &mut driver.sharing {
            share.finish(sim, &OWNER);
            // A guest can be the first to enter another dimension. Adopt its
            // live data before the next snapshot, even if the owner stays put.
            for actor in sim.explorers.values() {
                let dim = actor.journey.dimension;
                if dim != active && !self.parked.contains_key(&dim) {
                    let layer = sim.layers.get_mut(&dim).unwrap();
                    self.parked.insert(
                        dim,
                        World::with_generator(layer.world.seed(), layer.world.generator()),
                    );
                    self.other_life.insert(dim, Life::default());
                }
            }
        }
        self.exchange(sim, active);
        let dest = self.explorer.journey.dimension;
        if dest != active {
            // The simulation ran arrival and departure. Only re-index the
            // save here, including the first visit to a new dimension.
            let layer = sim.layers.get_mut(&dest).unwrap();
            let mut next = self.parked.remove(&dest).unwrap_or_else(|| {
                let mut empty = World::with_generator(layer.world.seed(), layer.world.generator());
                swap(&mut empty, &mut layer.world);
                empty
            });
            let mut life = self
                .other_life
                .remove(&dest)
                .unwrap_or_else(|| std::mem::take(&mut layer.life));
            swap(self.world, &mut next);
            swap(self.life, &mut life);
            self.parked.insert(active, next);
            self.other_life.insert(active, life);
        }
        tick
    }
}

impl Embedded {
    pub fn owner(id: Id) -> bool {
        id == OWNER
    }
    pub fn submit(&mut self, input: Input) -> Result<u64> {
        self.local.submit(input)
    }
    pub fn suspend(&mut self) {
        self.local.suspend();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rustcraft_survival::{Stack, progress::Mode};
    use rustcraft_voxel::Block;

    #[test]
    fn the_private_owner_keeps_achievement_chat_settings_on_first_visit_and_reload() -> Result<()> {
        use crate::commands::{Role, solo};
        let mut slot = SlotState {
            player: &mut Player::new(71),
            explorer: &mut Explorer::default(),
            world: &mut World::new(71),
            life: &mut Life::default(),
            parked: &mut BTreeMap::new(),
            other_life: &mut BTreeMap::new(),
        };
        slot.player.relocate([0.5, 119., 0.5]);
        slot.world.set(0, 118, 0, Block::Stone);
        slot.world.set(0, 119, 0, Block::EndPortal);
        let mut driver = slot.open()?;
        for (set, show) in [(true, false), (false, false), (true, true)] {
            let query = "/gamerule show_advancement_messages";
            if !set {
                driver = slot.open()?;
                assert!(
                    !driver.local.simulation.layers[&Dimension::Nether]
                        .life
                        .rules
                        .show_advancement_messages
                );
            }
            let edit = set.then(|| format!("{query} {show}"));
            for line in edit.iter().map(String::as_str).chain([query]) {
                let reply = solo(line, Role::SoloCheats, |edit| {
                    slot.private_command(&mut driver, edit)
                        .map_err(anyhow::Error::msg)
                })?;
                assert_eq!(reply, format!("show_advancement_messages = {show}"));
            }
            slot.advance(&mut driver);
            assert_eq!(slot.explorer.journey.dimension, Dimension::End);
            assert!(slot.other_life.contains_key(&Dimension::Overworld));
            assert_eq!(slot.life.rules.show_advancement_messages, show);
            assert!(
                slot.other_life
                    .values()
                    .all(|l| l.rules.show_advancement_messages == show)
            );
        }
        Ok(())
    }

    #[test]
    fn saved_profiles_follow_the_original_home_even_when_away() -> Result<()> {
        use Dimension::{End, Nether, Overworld};
        use rustcraft_voxel::Generator as G;

        for (home, nether, end) in [
            (G::Launch, G::Nether, G::End),
            (G::Cages, G::CagesNether, G::NaturalEnd),
            (G::Tall, G::TallNether, G::TallEnd),
            (G::CopperVeins, G::NetherOres, G::FurnishedEnd),
            (
                G::CopperVeinsWilderness,
                G::NetherOresWilderness,
                G::TallEnd,
            ),
            (G::Trials, G::NetherOres, G::FurnishedEnd),
            (G::Watersheds, G::RegionalNether, G::RegionalEnd),
            (
                G::WatershedsWilderness,
                G::RegionalNetherWilderness,
                G::RegionalEndWilderness,
            ),
            (
                G::Void,
                G::RegionalNetherWilderness,
                G::RegionalEndWilderness,
            ),
        ] {
            for active in [Overworld, Nether, End] {
                let mut layers = BTreeMap::from([
                    (Overworld, World::with_generator(71, home)),
                    (Nether, World::with_generator(71, nether)),
                    (End, World::with_generator(71, end)),
                ]);
                let mut slot = SlotState {
                    player: &mut Player::new(71),
                    explorer: &mut Explorer::default(),
                    world: &mut layers.remove(&active).unwrap(),
                    life: &mut Life::default(),
                    other_life: &mut layers.keys().map(|&dim| (dim, Life::default())).collect(),
                    parked: &mut layers,
                };
                slot.explorer.journey.dimension = active;
                let driver = slot.open()?;
                assert_eq!(
                    driver.local.simulation.layers[&Overworld].world.generator(),
                    home
                );
                let wrong = if nether == G::NetherOres {
                    G::NetherOresWilderness
                } else {
                    G::NetherOres
                };
                if active == Nether {
                    *slot.world = World::with_generator(71, wrong);
                } else {
                    slot.parked.insert(Nether, World::with_generator(71, wrong));
                }
                assert!(slot.open().is_err(), "{home:?} with {active:?} active");
            }
        }
        Ok(())
    }

    #[test]
    fn hardcore_slots_lock_all_dimensions_to_hard_and_keep_other_rules() -> Result<()> {
        use rustcraft_survival::Difficulty;
        for (mode, expected) in [
            (Mode::Hardcore, Difficulty::Hard),
            (Mode::Survival, Difficulty::Easy),
            (Mode::Creative, Difficulty::Easy),
        ] {
            let mut slot = SlotState {
                player: &mut Player::new(71),
                explorer: &mut Explorer::default(),
                world: &mut World::with_generator(71, Generator::CURRENT),
                life: &mut Life::default(),
                parked: &mut BTreeMap::new(),
                other_life: &mut BTreeMap::new(),
            };
            slot.explorer.mode = mode;
            slot.life.rules.difficulty = Difficulty::Easy;
            slot.life.rules.spawn_animals = false;
            let nether = Dimension::Nether;
            slot.parked.insert(
                nether,
                World::with_generator(71, nether.generator_for(Generator::CURRENT)),
            );
            let mut parked = Life::default();
            parked.rules = slot.life.rules;
            slot.other_life.insert(nether, parked);
            let mut driver = slot.open()?;
            assert_eq!(slot.life.rules.difficulty, expected);
            assert_eq!(slot.other_life[&nether].rules.difficulty, expected);
            assert!(!slot.life.rules.spawn_animals);
            slot.advance(&mut driver);
            assert_eq!(slot.life.rules.difficulty, expected);
            assert_eq!(slot.other_life[&nether].rules.difficulty, expected);
            let sim = &mut driver.local.simulation;
            sim.configure(crate::realm::session::RuleOptions {
                difficulty: Some(Difficulty::Peaceful),
                ..Default::default()
            });
            let configured = if mode == Mode::Hardcore {
                Difficulty::Hard
            } else {
                Difficulty::Peaceful
            };
            assert!(
                sim.layers
                    .values()
                    .all(|layer| layer.life.rules.difficulty == configured)
            );
        }
        Ok(())
    }

    #[test]
    fn incomplete_or_mixed_layers_cannot_attach() {
        use Dimension::{End, Nether, Overworld};
        let mut slot = SlotState {
            player: &mut Player::new(71),
            explorer: &mut Explorer::default(),
            world: &mut World::with_generator(71, Generator::FurnishedEnd),
            life: &mut Life::default(),
            parked: &mut BTreeMap::new(),
            other_life: &mut BTreeMap::new(),
        };
        slot.explorer.journey.dimension = End;
        assert!(slot.open().is_err());
        slot.parked
            .insert(Overworld, World::with_generator(71, Generator::Trials));
        assert!(slot.open().is_err());
        slot.other_life.insert(Overworld, Life::default());
        assert!(slot.open().is_ok());
        *slot.world = World::with_generator(71, Generator::TallEnd);
        assert!(slot.open().is_err());
        *slot.world = World::with_generator(71, Generator::FurnishedEnd);
        slot.other_life.insert(Nether, Life::default());
        assert!(slot.open().is_err());
        slot.parked
            .insert(Nether, World::with_generator(72, Generator::NetherOres));
        assert!(slot.open().is_err());
        slot.parked
            .insert(Nether, World::with_generator(71, Generator::NetherOres));
        assert!(slot.open().is_ok());
        slot.parked
            .insert(End, World::with_generator(71, Generator::FurnishedEnd));
        slot.other_life.insert(End, Life::default());
        assert!(slot.open().is_err());
    }

    #[test]
    fn loaded_slot_and_host_match_through_reversals_taps_actions_and_death() -> Result<()> {
        for mode in [Mode::Creative, Mode::Survival, Mode::Hardcore] {
            let mut host = Simulation::new(71, Generator::CURRENT, mode)?;
            let id = [4; 32];
            let (arrival, _) = host.join(id, "Owner".into(), 1)?;
            let mut player = arrival.player;
            let mut explorer = host.explorers[&id].clone();
            let mut world = World::with_generator(71, Generator::CURRENT);
            let mut life = Life::default();
            let mut parked = BTreeMap::new();
            let mut other = BTreeMap::new();
            let mut slot = SlotState {
                player: &mut player,
                explorer: &mut explorer,
                world: &mut world,
                life: &mut life,
                parked: &mut parked,
                other_life: &mut other,
            };
            let mut driver = slot.open()?;
            let fringe = ChunkPos { x: 12, z: -12 };
            slot.world.get(192, 72, -192);
            for t in 0..25 {
                let mut sample = Input {
                    movement: match t {
                        0..=4 => [0, 1],
                        5..=8 => [0, -1],
                        _ => [0, 0],
                    },
                    command: match t {
                        10 => Some(Command::Inventory),
                        11 => Some(Command::CreativeAssign(0, 2)),
                        12 => Some(Command::Close),
                        21 => Some(Command::Respawn),
                        _ => None,
                    },
                    jump: t == 2,
                    ..Default::default()
                };
                if t == 20 {
                    host.explorers.get_mut(&id).unwrap().vitals.health = 0;
                    slot.explorer.vitals.health = 0;
                }
                for _ in 0..if t == 2 { 2 } else { 1 } {
                    host.input(&id, sample)?;
                    driver.submit(sample)?;
                    sample = Input::default();
                }
                let before = postcard::to_allocvec(&*slot.explorer)?;
                let predicted = driver.preview_feet(slot.world, *slot.player, slot.explorer);
                assert_eq!(
                    predicted,
                    driver.preview_feet(slot.world, *slot.player, slot.explorer)
                );
                assert_eq!(before, postcard::to_allocvec(&*slot.explorer)?);
                host.step();
                let tick = slot.advance(&mut driver);
                if t < 10 {
                    assert_eq!(predicted, Some(slot.player.feet));
                }
                if t == 20 {
                    assert!(predicted.is_none());
                }
                assert_eq!(tick.tick, host.tick);
                let peer = &host.explorers[&id];
                assert_eq!(host.online[&id].player.feet, slot.player.feet);
                assert_eq!(peer.vitals.health, slot.explorer.vitals.health);
                assert_eq!(
                    postcard::to_allocvec(&peer.pack)?,
                    postcard::to_allocvec(&slot.explorer.pack)?
                );
                assert_eq!(host.layers[&Dimension::Overworld].life.time, slot.life.time);
                assert!(slot.parked.is_empty());
                assert!(slot.world.loaded_positions().any(|p| p == fringe));
            }
        }
        Ok(())
    }

    #[test]
    fn private_preview_is_removed_before_actions_and_releases_advance_in_order() -> Result<()> {
        let mut world = World::new(79);
        let mut player = Player::new(79);
        player.relocate([8.5, 119., 8.5]);
        player.yaw = 0.;
        let cell = [8, 120, 5];
        for z in 4..=8 {
            world.set(8, 118, z, Block::Stone);
            for y in 119..=121 {
                world.set(8, y, z, Block::Air);
            }
        }
        world.set(8, 120, 4, Block::Stone);
        let mut actor = Explorer::default();
        actor.pack.items.belt[0] = Some(Stack {
            id: 3,
            meta: 0,
            count: 2,
        });
        let mut slot = SlotState {
            player: &mut player,
            explorer: &mut actor,
            world: &mut world,
            life: &mut Life::default(),
            parked: &mut BTreeMap::new(),
            other_life: &mut BTreeMap::new(),
        };
        let mut driver = slot.open()?;
        let press = Input {
            edit: Some(Edit::Place(cell)),
            command: Some(Command::Use),
            ..Default::default()
        };
        let first = driver.submit(press)?;
        let second = driver.submit(press)?;
        slot.world.preview_blocks(&[(cell, Block::Dirt)]);
        assert_eq!(slot.world.loaded_block(cell), Some(Block::Dirt));
        assert_eq!(slot.world.block_state(cell).effective(), Block::Air);
        let placed = slot.advance(&mut driver);
        assert_eq!(placed.effects.owner_resolution.through, first);
        let accepted = placed.effects.owner_placement.unwrap();
        assert_eq!((accepted.sequence, accepted.cell), (first, cell));
        assert_eq!(slot.world.block_state(cell), Block::Dirt);
        let refused = slot.advance(&mut driver);
        assert_eq!(refused.effects.owner_resolution.through, second);
        assert_eq!(refused.effects.owner_placement, None);
        assert_eq!(slot.world.get(8, 120, 6), Block::Air);
        assert_eq!(slot.explorer.pack.items.belt[0], Some(Stack::one(3)));

        let hit = Input {
            edit: Some(Edit::Mine(cell)),
            command: Some(Command::Attack),
            ..Default::default()
        };
        // All four edges arrive in the same draw. Neither release may
        // disappear, even though the second attack hits the same cube.
        let edges = [hit, Input::default(), hit, Input::default()];
        for edge in edges {
            driver.submit(edge)?;
        }
        for (i, edge) in edges.iter().enumerate() {
            let tick = slot.advance(&mut driver);
            assert_eq!(tick.effects.owner_resolution.through, second + 1 + i as u64);
            assert_eq!(slot.explorer.mining_cell(), edge.edit.map(|_| cell));
        }
        assert_eq!(slot.world.get(8, 120, 5), Block::Dirt);
        Ok(())
    }

    #[test]
    fn portal_parks_the_actual_owner_world_without_respawning_the_owner() -> Result<()> {
        let mut world = World::new(79);
        let mut player = Player::at_spawn(&mut world);
        player.relocate([0.5, 119., 0.5]);
        world.set(0, 118, 0, Block::Stone);
        world.set(0, 119, 0, Block::EndPortal);
        let mut actor = Explorer::default();
        actor.owner = 827;
        actor.pack.items.belt[5] = Some(Stack::one(264));
        let mut slot = SlotState {
            player: &mut player,
            explorer: &mut actor,
            world: &mut world,
            life: &mut Life::default(),
            parked: &mut BTreeMap::new(),
            other_life: &mut BTreeMap::new(),
        };
        let mut driver = slot.open()?;
        let tick = slot.advance(&mut driver);
        assert_eq!(tick.players[0].dimension, Dimension::End);
        assert_eq!(slot.explorer.owner, 827);
        assert_eq!(slot.explorer.pack.items.belt[5], Some(Stack::one(264)));
        assert_eq!(
            slot.parked
                .get_mut(&Dimension::Overworld)
                .unwrap()
                .get(0, 119, 0),
            Block::EndPortal
        );
        assert_eq!(slot.other_life[&Dimension::Overworld].time, 1);
        assert_eq!(slot.life.time, 0);
        slot.advance(&mut driver);
        assert_eq!(slot.life.time, 1);
        assert_eq!(slot.other_life[&Dimension::Overworld].time, 1);
        Ok(())
    }
}
