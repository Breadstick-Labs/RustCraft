//! Activate new tree colonies locally. A loaded empty nest is an explicit
//! record so visiting the column again cannot conjure another colony.
use super::*;
use crate::environment::{Weather, mix};

fn roll(seed: u64, p: Cell) -> u64 {
    mix(seed
        ^ (p[0] as u64).rotate_left(11)
        ^ (p[1] as u64).rotate_left(28)
        ^ (p[2] as u64).rotate_left(49))
}

impl Home {
    pub(super) fn seeded(p: Cell, seed: u64) -> Self {
        let random = roll(seed, p);
        let mut home = Self::empty(236);
        for i in 0..2 + (random & 1) {
            home.residents.push(Resident {
                age: 0,
                young: false,
                growth: None,
                wither_ticks: None,
                fed_ticks: None,
                health: 10,
                nectar: false,
                flower: None,
                cooldown: 0,
                effects: Default::default(),
                // Generated residents may already have spent time inside.
                remaining: REST - (mix(random.wrapping_add(i)) % 599) as u16,
            });
        }
        home
    }
}

impl Life {
    pub(in crate::life) fn nest_removals(&mut self, world: &World) {
        for p in std::mem::take(&mut self.environment.burned_homes) {
            self.release_lost_home(world, p, false);
        }
        for p in std::mem::take(&mut self.environment.grown_nests) {
            if world.edited_block(p) == Some(Block::BeeNestSouth) {
                self.apiary
                    .homes
                    .entry(p)
                    .or_insert_with(|| Home::seeded(p, world.seed()));
            }
        }
    }

    /// Resolve the original occupants even when the nest burns or is lost
    /// immediately after generation, before normal activation. Existing
    /// records, including empty homes, take precedence over the seed.
    pub(in crate::life) fn release_lost_home(&mut self, world: &World, p: Cell, wild: bool) {
        let pending = self.environment.grown_nests.remove(&p);
        if wild || pending {
            self.apiary
                .homes
                .entry(p)
                .or_insert_with(|| Home::seeded(p, world.seed()));
        }
        self.abandon_home(p);
    }

    pub(in crate::life) fn register_home(&mut self, world: &World, p: Cell, block: Block) {
        let wild = block == Block::BeeNestSouth && world.edited_block(p).is_none();
        self.register_colony(world, p, block, wild);
    }

    pub(in crate::life) fn register_colony(
        &mut self,
        world: &World,
        p: Cell,
        block: Block,
        wild: bool,
    ) {
        if self.environment.burned_homes.remove(&p) {
            self.release_lost_home(world, p, false);
        }
        let grown = self.environment.grown_nests.remove(&p);
        self.apiary.homes.entry(p).or_insert_with(|| {
            if block.launch_id() == 236 && (grown || wild) {
                Home::seeded(p, world.seed())
            } else {
                Home::empty(block.launch_id())
            }
        });
    }

    pub(in crate::life) fn abandon_home(&mut self, p: Cell) {
        if let Some(home) = self.apiary.homes.remove(&p) {
            self.evacuate(p, home.residents);
        }
    }

    pub(super) fn evacuate(&mut self, p: Cell, residents: Vec<Resident>) {
        for (i, r) in residents.into_iter().enumerate() {
            let mut feet = center(p);
            feet[0] += (i as f32 - 1.) * 0.18;
            feet[1] -= 0.25;
            self.release_bee(feet, r, None);
        }
    }

    fn awaken_colonies(&mut self, w: &World, players: &[Point]) {
        if !w.generator().has_apiaries() || players.is_empty() {
            return;
        }
        for (pos, column) in w.loaded_columns() {
            for p in column.bee_nests(pos) {
                if !self.apiary.homes.contains_key(&p)
                    && w.edited_block(p).is_none()
                    && w.loaded_block(p) == Some(Block::BeeNestSouth)
                    && players
                        .iter()
                        .any(|&feet| dist(center(p), feet) <= 64. * 64.)
                {
                    self.register_home(w, p, Block::BeeNestSouth);
                }
            }
        }
    }

    pub(in crate::life) fn bees_shelter(&self, w: &World) -> bool {
        w.generator().is_overworld() && (self.night() || self.environment.weather != Weather::Clear)
    }

    pub(in crate::life) fn tick_homes(&mut self, w: &mut World, players: &[Point]) {
        if players.is_empty() {
            return;
        }
        if self.time == 1 || self.time.is_multiple_of(20) {
            self.awaken_colonies(w, players);
        }
        // Both clients and hosts evaluate the same sparse visual sources.
        // A second visitor must not duplicate the sound for a single hit.
        let mut landed = BTreeSet::new();
        for &feet in players {
            for drop in w.honey_drops(feet, self.time) {
                if let Some(p) = drop.impact
                    && landed.insert(p)
                {
                    self.machines.apiary(
                        self.time,
                        p,
                        rustcraft_voxel::machines::ApiarySound::Drip,
                    );
                }
            }
        }
        if self.apiary.homes.is_empty() {
            return;
        }
        let shelter = self.bees_shelter(w);
        let mut active = BTreeSet::new();
        for &feet in players {
            let x = cell(feet)[0];
            let from = [x.saturating_sub(65), i32::MIN, i32::MIN];
            let to = [x.saturating_add(65), i32::MAX, i32::MAX];
            for (&p, h) in self.apiary.homes.range(from..=to) {
                if !h.residents.is_empty() && dist(center(p), feet) <= 64. * 64. {
                    active.insert(p);
                }
            }
        }
        for p in active {
            let Some(block) = w.loaded_block(p) else {
                continue;
            };
            if block.launch_id() != self.apiary.homes[&p].id {
                self.abandon_home(p);
                continue;
            }
            let home = self.apiary.homes.get_mut(&p).unwrap();
            if mix(roll(w.seed(), p) ^ self.time.rotate_left(29)).is_multiple_of(200) {
                self.machines
                    .apiary(self.time, p, rustcraft_voxel::machines::ApiarySound::Work);
            }
            for r in &mut home.residents {
                r.remaining = r.remaining.saturating_sub(1);
                r.cooldown = r.cooldown.saturating_sub(1);
                if r.growing() {
                    r.age = r.age.saturating_add(1);
                    if r.age >= Creature::Bee.growth_ticks() {
                        r.young = false;
                        r.growth = None;
                    }
                }
            }
            if !shelter && home.residents.iter().any(|r| r.remaining == 0) {
                self.open_exit(w, p, block);
            }
        }
    }

    fn open_exit(&mut self, w: &mut World, p: Cell, block: Block) {
        let face = block.hive_face().unwrap();
        let front = std::array::from_fn(|i| p[i] + face[i]);
        if w.loaded_block(front).is_none() {
            return;
        }
        // Check the doorway against the same starting occupants. Siblings
        // leaving together must not block each other or multiply the yield.
        let mut exits = Vec::new();
        for (i, r) in self.apiary.homes[&p].residents.iter().enumerate() {
            if r.remaining == 0 {
                let feet = r.exit_feet(front);
                if self.bee_exit_open(w, feet, r.young) {
                    exits.push((i, feet));
                }
            }
        }
        let draw = mix(roll(w.seed(), p) ^ self.time.rotate_left(9));
        let mut delivered = false;
        for (prior, (i, feet)) in exits.into_iter().enumerate() {
            let home = self.apiary.homes.get_mut(&p).unwrap();
            let mut r = home.residents.remove(i - prior);
            if r.flower.is_none() && !draw.rotate_left(41).is_multiple_of(10) {
                r.flower = home.flower;
            }
            delivered |= r.nectar;
            r.nectar = false;
            if r.growing() {
                // The live wildlife pass also runs this tick.
                r.age -= 1;
            }
            self.release_bee(feet, r, Some(p));
            self.machines
                .apiary(self.time, p, rustcraft_voxel::machines::ApiarySound::Exit);
        }
        if delivered && let Some(level @ 0..=4) = block.honey() {
            let extra = 1 + u8::from(draw.is_multiple_of(100));
            self.change(w, p, block.with_honey((level + extra).min(5)).unwrap());
        }
    }
}
