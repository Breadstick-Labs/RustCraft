use super::*;
use crate::{environment::mix, inventory::WHITE_DYE};

mod buckets;
mod carry;
pub(super) use carry::POPPY;
pub use carry::Swallowed;
mod harvest;

pub(super) const TAMED_WOLF_HEALTH: u16 = 40;

/// Inspect live bodies only on a solid growth attempt. Loose drops, projectiles
/// and offline players do not reserve space. A scripted Use can precede a tick.
#[derive(Clone, Copy, Default)]
pub(crate) struct FarmOccupants<'a> {
    pub players: &'a [Point],
    pub entities: &'a [Entity],
    pub user: Option<Point>,
}

impl FarmOccupants<'_> {
    pub fn blocks(self, p: Cell, b: Block) -> bool {
        self.blocks_plan(&[(p, b)])
    }

    // Traverse the entity list once per tree, regardless of crown size.
    pub fn blocks_plan(self, plan: &[(Cell, Block)]) -> bool {
        self.intersects(|feet, body| {
            plan.iter().any(|&(p, b)| {
                (feet[0] - p[0] as f32).abs() <= 2.
                    && (feet[2] - p[2] as f32).abs() <= 2.
                    && body.intersects(feet, p, b)
            })
        })
    }

    pub fn intersects(
        self,
        intersects: impl Fn(Point, rustcraft_voxel::machines::PressureBody) -> bool,
    ) -> bool {
        use rustcraft_voxel::machines::PressureBody;
        self.players
            .iter()
            .copied()
            .chain(self.user)
            .any(|feet| intersects(feet, PressureBody::Player))
            || self.entities.iter().any(|e| {
                e.health > 0
                    && matches!(e.body, Body::Creature(_) | Body::Young(_))
                    && intersects(e.at, e.pressure_body())
            })
    }
}

impl Creature {
    pub(super) fn growth_ticks(self) -> u32 {
        if self == Creature::Sniffer {
            48000
        } else {
            DAY as u32
        }
    }

    /// Foods for the default variant. Use the whole stack for a live hand.
    pub fn accepts_food(self, id: u16) -> bool {
        self.accepts_food_stack(Stack::one(id))
    }

    /// Dietary matches do not guarantee a transaction. Health, age, ownership
    /// and breeding cooldown belong to the individual in the world.
    pub fn accepts_food_stack(self, item: Stack) -> bool {
        let id = item.id;
        use Creature::*;
        match self {
            Armadillo => id == 375,
            Camel => id == 81,
            CamelHusk => id == 586,
            Fox => matches!(id, 199 | crate::orchard::SWEET_BERRIES),
            Cat | Ocelot => matches!(id, 349 | crate::fish::RAW_SALMON),
            Nautilus | ZombieNautilus => {
                Dolphin.accepts_food_stack(item)
                    || matches!(id, crate::fish::REEF_BUCKET..=crate::fish::PUFFER_BUCKET)
            }
            Dolphin => matches!(
                id,
                349 | 350
                    | crate::fish::RAW_SALMON
                    | crate::fish::COOKED_SALMON
                    | crate::fish::REEF
                    | crate::fish::PUFFER
            ),
            Panda => id == 203,
            Rabbit => matches!(
                id,
                37 | crate::alchemy::CARROT | crate::alchemy::GOLDEN_CARROT
            ),
            Hoglin => id == 158 && item.meta == 0,
            Strider => id == 158 && item.meta == 1,
            Frog => id == 341,
            Axolotl => id == crate::fish::REEF_BUCKET,
            Turtle => id == 4282,
            Sniffer => id == crate::orchard::TORCHFLOWER_SEEDS,
            HappyGhast => id == 332,
            kind if kind.horse_mount() => horses::food(kind, id),
            Bee => wildlife::bees::food(item),
            // Sunreed is also a pasture crop in RustCraft.
            Sheep => matches!(id, 296 | 124),
            Chicken | Parrot => matches!(
                id,
                295 | 361
                    | 362
                    | crate::orchard::BEETROOT_SEEDS
                    | crate::orchard::PITCHER_POD
                    | crate::orchard::TORCHFLOWER_SEEDS
            ),
            Pig => matches!(
                id,
                crate::alchemy::CARROT | crate::orchard::POTATO | crate::orchard::BEETROOT
            ),
            Cow | Mooshroom | Goat => id == 296,
            Wolf => wolf_healing(id).is_some(),
            _ => false,
        }
    }
}

fn wolf_healing(id: u16) -> Option<u16> {
    // Meat and fish each restore one heart per food point. The player-only
    // poison and hunger rolls are never applied to the animal.
    Some(match id {
        319 | 320 | 349 | 350 | 363..=367 | 411..=413 | 423 | 424 | 515..=518 => {
            2 * u16::from(food::nutrition(id)?.0)
        }
        _ => return None,
    })
}

impl Life {
    /// Return the container left after a successful pour or source pickup.
    /// Hands and powered dispensers must agree on what can be collected.
    pub(super) fn use_bucket(&mut self, w: &mut World, p: Cell, id: u16) -> Option<u16> {
        self.bucket_change(w, p, id, false)
    }

    fn bucket_change(&mut self, w: &mut World, p: Cell, id: u16, creative: bool) -> Option<u16> {
        if !w.contains_y(p[1]) {
            return None;
        }
        let old = at(w, p);
        if old.launch_id() == 4389 && !creative {
            return None;
        }
        let (next, result) = match id {
            325 if old == Block::PowderSnow => (Block::Air, 652),
            652 if matches!(old, Block::Air | Block::SnowLayer) => (Block::PowderSnow, 325),
            652 if old.is_water() => return Some(325),
            325 if old.is_waterlogged() && !old.requires_water() => {
                (old.with_waterlogged(false), 326)
            }
            325 if old.is_water_source() => (Block::Air, 326),
            325 if old == Block::Lava => (Block::Air, 327),
            326 if old == Block::Air
                || old.is_fluid()
                || crate::environment::washable(old)
                || (old.can_waterlog() && !old.is_waterlogged()) =>
            {
                if w.generator().is_nether() {
                    return Some(325);
                }
                let filled = if old.can_waterlog() {
                    old.with_waterlogged(true)
                } else {
                    Block::Water
                };
                (filled, 325)
            }
            327 if crate::environment::admits_lava(old) || old.is_fluid() => (Block::Lava, 325),
            _ => return None,
        };
        self.change(w, p, next).then_some(result)
    }

    fn recoat(&mut self, w: &mut World, p: Cell, old: Block, next: Block) -> bool {
        if matches!(old.launch_id(), 228 | 241) {
            self.environment.recoat(w, self.time, p, old, next)
        } else {
            self.change(w, p, next)
        }
    }

    /// Apply wax without disturbing a rod's mount, water or circuit timer.
    pub(super) fn wax_copper(&mut self, w: &mut World, p: Cell, block: Block) -> bool {
        let Some(mut finish) = block.patina().filter(|f| !f.waxed) else {
            return false;
        };
        finish.waxed = true;
        block
            .with_patina(finish)
            .is_some_and(|new| self.recoat(w, p, block, new))
    }

    pub(super) fn farm_use(
        &mut self,
        w: &mut World,
        a: &mut Explorer,
        aim: Aim,
        (h, p): (Cell, Cell),
        id: u16,
        out: &mut Outcome,
    ) -> bool {
        let soil = at(w, h);
        let kind = crate::equipment(id).kind;
        if soil.bee_home() && id == 374 {
            let survival = a.mode != crate::progress::Mode::Creative;
            let honey = Stack::one(620);
            if soil.honey() != Some(5)
                || !a.held(aim.slot).is_some_and(|s| s.valid() && s.meta == 0)
            {
                return true;
            }
            // As at a water source, keep Creative glass and only create
            // one sample. A full bag must not consume a ready home.
            let sample = if survival {
                None
            } else {
                let mut items = a.pack.items.clone();
                if items
                    .belt
                    .iter()
                    .chain(&items.bag)
                    .flatten()
                    .any(|s| s.id == 620)
                    || items.insert(honey).is_some()
                {
                    return true;
                }
                Some(items)
            };
            if self.take_honey(w, h, survival.then_some(a.owner)).is_some() {
                if super::apiary::smoked(w, h) {
                    a.achieve(crate::progress::Goal::HoneyHarvest);
                }
                if let Some(items) = sample {
                    a.pack.items = items;
                } else {
                    self.exchange_bottle(a, aim, honey);
                }
                a.journal.use_item(id);
                a.interaction.last_sound = Some((self.time, ActionSound::DrawWater));
                out.changed = Some(h);
            }
            return true;
        }
        if soil == Block::Pumpkin && kind == crate::EquipmentKind::Shears {
            if !a.held(aim.slot).is_some_and(Stack::valid) {
                return true;
            }
            // A side cut follows the face that was hit. A vertical cut
            // faces the player just like placing a carved pumpkin.
            let look = if p[1] == h[1] && h != p {
                std::array::from_fn(|i| (h[i] - p[i]) as f32)
            } else {
                aim.direction
            };
            let carved = Block::CarvedPumpkin.facing(look);
            if self.change(w, h, carved) {
                let d = [[0., 0., -1.], [1., 0., 0.], [0., 0., 1.], [-1., 0., 0.]]
                    [usize::from(carved.plant_turn().unwrap())];
                let at = center(h);
                self.drop_stack(
                    std::array::from_fn(|i| at[i] + 0.65 * d[i]),
                    Stack {
                        count: 4,
                        ..Stack::one(361)
                    },
                );
                if a.mode != crate::progress::Mode::Creative {
                    crate::use_tool(a.held_mut(aim.slot), self.time);
                }
                a.journal.use_item(id);
                out.changed = Some(h);
                self.construct_golem(w, h, false);
            }
            return true;
        }
        if soil.bee_home() && kind == crate::EquipmentKind::Shears {
            let survival = a.mode != crate::progress::Mode::Creative;
            if self.shear_home(w, h, survival.then_some(a.owner)) {
                if survival {
                    crate::use_tool(a.held_mut(aim.slot), self.time);
                }
                a.journal.use_item(id);
                out.changed = Some(h);
            }
            return true;
        }
        if let Some(age @ 2..=3) = soil.sweet_berry_age()
            && (age == 3
                || !a
                    .held(aim.slot)
                    .is_some_and(|s| s.id == 351 && s.meta == 15))
            && self.change(w, h, Block::sweet_berry_bush(1))
        {
            let roll = crate::mining::HarvestRoll::new(w.seed(), self.time, h);
            self.drop_stack(center(h), roll.berries(age, 0));
            out.field_action = Some(FieldAction::PickBerries);
            out.changed = Some(h);
            return true;
        }
        if soil.berries() && self.change(w, h, Block::cave_vine(soil.cave_age(), false)) {
            self.drop_stack(center(h), Stack::one(199));
            out.field_action = Some(FieldAction::PickBerries);
            out.changed = Some(h);
            return true;
        }
        if kind == crate::EquipmentKind::Shears
            && (matches!(soil.kelp_age(), Some(0..=24)) && self.change(w, h, Block::kelp(25))
                || matches!(soil.vine_age(), Some(0..=24))
                    && self.change(w, h, Block::vine_segment(soil.nether_vine(), Some(25)))
                || matches!(soil.cave_age(), Some(0..=24))
                    && self.change(w, h, Block::cave_vine(Some(25), false)))
        {
            if a.mode != crate::progress::Mode::Creative {
                crate::use_tool(a.held_mut(aim.slot), self.time)
            }
            a.journal.use_item(id);
            if soil.cave_age().is_some() || soil.kelp_age().is_some() {
                out.field_action = Some(FieldAction::ClipVine);
            }
            out.changed = Some(h);
            return true;
        }
        if id == 603 && soil.patina().is_some() {
            if self.wax_copper(w, h, soil) {
                a.achieve(crate::progress::Goal::WaxOn);
                if a.mode != crate::progress::Mode::Creative {
                    consume(a.held_mut(aim.slot));
                }
                a.journal.use_item(id);
                out.changed = Some(h);
                out.field_action = Some(FieldAction::Wax);
            }
            return true;
        }
        if kind == crate::EquipmentKind::Axe
            && let Some(mut finish) = soil.patina()
        {
            let action = if finish.waxed {
                finish.waxed = false;
                FieldAction::RemoveWax
            } else if finish.stage > 0 {
                finish.stage -= 1;
                FieldAction::Scrape
            } else {
                return false;
            };
            if let Some(bare) = soil.with_patina(finish)
                && self.recoat(w, h, soil, bare)
            {
                if matches!(action, FieldAction::RemoveWax) {
                    a.achieve(crate::progress::Goal::WaxOff);
                }
                if soil
                    .copper_bulb()
                    .is_some_and(|bulb| bulb.lit && bulb.finish % 4 > 0)
                {
                    a.achieve(crate::progress::Goal::ScrapeBulb);
                }
                if a.mode != crate::progress::Mode::Creative {
                    crate::use_tool(a.held_mut(aim.slot), self.time);
                }
                a.journal.use_item(id);
                out.field_action = Some(action);
                out.changed = Some(h);
                return true;
            }
        }
        if kind == crate::EquipmentKind::Axe
            && let Some(bare) = soil.stripped()
            && self.change(w, h, bare)
        {
            if a.mode != crate::progress::Mode::Creative {
                crate::use_tool(a.held_mut(aim.slot), self.time);
            }
            a.journal.use_item(id);
            out.field_action = Some(FieldAction::Strip);
            out.changed = Some(h);
            return true;
        }
        let above = [h[0], h[1] + 1, h[2]];
        let exposed =
            |w: &mut World| p[1] >= h[1] && above[1] < w.max_y() && at(w, above) == Block::Air;
        let transform = match (kind, soil) {
            (crate::EquipmentKind::Hoe, Block::Grass | Block::Dirt | Block::DirtPath)
                if exposed(w) =>
            {
                Some(Block::Farmland)
            }
            (crate::EquipmentKind::Hoe, Block::CoarseDirt) if exposed(w) => Some(Block::Dirt),
            (crate::EquipmentKind::Hoe, Block::RootedDirt) => Some(Block::Dirt),
            (
                crate::EquipmentKind::Shovel,
                Block::Grass
                | Block::Dirt
                | Block::CoarseDirt
                | Block::Mycelium
                | Block::Podzol
                | Block::RootedDirt,
            ) if exposed(w) => Some(Block::DirtPath),
            _ => None,
        };
        if let Some(soil_after) = transform
            && self.change(w, h, soil_after)
        {
            if soil == Block::RootedDirt && soil_after == Block::Dirt {
                self.drop_stack(center(p), Stack::one(195));
            }
            out.field_action = Some(if soil_after == Block::DirtPath {
                FieldAction::Flatten
            } else {
                FieldAction::Till
            });
            if a.mode != crate::progress::Mode::Creative {
                crate::use_tool(a.held_mut(aim.slot), self.time);
            }
            a.journal.use_item(id);
            out.changed = Some(h);
            return true;
        }
        let occupants = FarmOccupants {
            players: &self.growth_players,
            entities: &self.entities,
            user: Some(aim.feet),
        };
        if id == 351
            && a.held(aim.slot).is_some_and(|s| s.meta == 15 && s.valid())
            && (self.environment.feed_near(w, self.time, h, occupants)
                || self.environment.grow_tree(w, self.time, h, soil, occupants)
                || self.environment.feed_water(w, self.time, p, Some(h))
                || (p == above
                    && !soil.is_aquatic_plant()
                    && self.environment.seed_seagrass(w, self.time, p)))
        {
            consume(a.held_mut(aim.slot));
            a.journal.use_item(id);
            out.changed = Some(h);
            self.release_detached(w);
            out.field_action = Some(FieldAction::Grow);
            return true;
        }
        if id == 523 {
            if aim.can_place
                && let Some(held) = a.held(aim.slot)
                && let Some(result) = self.release_sulfur_cube(w, p, held)
            {
                if a.mode != crate::progress::Mode::Creative || held.is_named_pond() {
                    *a.held_mut(aim.slot) = Some(Stack::one(result));
                }
                a.journal.use_item(id);
                self.machines
                    .vibrate_from(w, p, self.time, 13, Some(a.owner));
                out.changed = Some(p);
            }
            return true;
        }
        if (crate::fish::REEF_BUCKET..=crate::fish::PUFFER_BUCKET).contains(&id)
            || matches!(id, 524 | 525)
        {
            let destination = if soil == Block::Water { h } else { p };
            if aim.can_place
                && let Some(held) = a.held(aim.slot)
                && let Some(result) = (if matches!(id, 524 | 525) {
                    self.release_pond(w, destination, held)
                } else {
                    self.release_fish(w, destination, held)
                })
            {
                if a.mode != crate::progress::Mode::Creative || held.is_named_pond() {
                    *a.held_mut(aim.slot) = Some(Stack::one(result));
                }
                a.journal.use_item(id);
                out.changed = Some(destination);
                if !w.generator().is_nether() {
                    a.interaction.tell(Feedback::PouredWater, self.time);
                }
            }
            return true;
        }
        if matches!(id, 325..=327 | 652)
            && !a
                .held(aim.slot)
                .is_some_and(|s| s.id == id && s.meta == 0 && s.valid())
        {
            return true;
        }
        if let Some(bucket_at) = crate::placement::bucket_target(id, soil, (h, p))
            && let Some(result) =
                self.bucket_change(w, bucket_at, id, a.mode == crate::progress::Mode::Creative)
        {
            self.machines.vibrate_from(
                w,
                bucket_at,
                self.time,
                if id == 325 { 12 } else { 13 },
                Some(a.owner),
            );
            if id == 325 {
                self.fill_container(a, aim.slot, aim.feet, Stack::one(result));
            } else {
                *a.held_mut(aim.slot) = Some(Stack::one(result));
            }
            a.journal.use_item(id);
            out.changed = Some(bucket_at);
            if result == 326 {
                a.interaction.tell(Feedback::DrewWater, self.time);
            } else if id == 326
                && (!w.generator().is_nether() || a.mode != crate::progress::Mode::Creative)
            {
                a.interaction.tell(Feedback::PouredWater, self.time);
            }
            return true;
        }
        false
    }

    /// Expose only a public courtship cue for visible animals. Feeding
    /// credits, owners and the two parents' timers stay on the host.
    pub fn courting_animals(&self, visible: &[crate::life::ActorView]) -> Vec<u64> {
        if self.environment.love.is_empty() {
            return Vec::new();
        }
        let mut ids: Vec<_> = visible
            .iter()
            .filter(|e| {
                e.health > 0
                    && matches!(e.body, Body::Creature(_))
                    && self
                        .environment
                        .love
                        .get(&e.id)
                        .is_some_and(|&until| until > self.time)
            })
            .map(|e| e.id)
            .collect();
        ids.sort_unstable();
        ids
    }

    /// The HUD uses the same eye height, reach and occlusion test as Use.
    pub fn feeding_target(
        &self,
        w: &mut World,
        player: &rustcraft_voxel::player::Player,
        target: Option<Cell>,
        held: u16,
    ) -> Option<Creature> {
        self.feeding_target_stack(w, player, target, Stack::one(held))
    }

    pub fn feeding_target_stack(
        &self,
        w: &mut World,
        player: &rustcraft_voxel::player::Player,
        target: Option<Cell>,
        item: Stack,
    ) -> Option<Creature> {
        if !Actor::food_offer(item) {
            return None;
        }
        let i = self.nearest_animal(
            w,
            player.feet,
            player.eye().to_array(),
            player.forward().to_array(),
            target,
        )?;
        let e = &self.entities[i];
        e.meal_hint(item, self.environment.owner.contains_key(&e.id))
    }

    fn animal_accepts(&self, i: usize, kind: Creature, item: Stack) -> bool {
        let e = &self.entities[i];
        e.accepts(kind, item, self.environment.owner.contains_key(&e.id))
    }

    pub(super) fn pick_resident(
        &self,
        w: &mut World,
        a: &Explorer,
        aim: Aim,
        player: Option<&rustcraft_voxel::player::Player>,
    ) -> Option<Stack> {
        if self.fleet.views().next().is_some() {
            let (eye, reach) = mechanisms::craft_ray(w, aim, player);
            let hit = aim.hit.map(|(p, _)| p);
            let limit = Actor::near(&self.entities, w, eye, aim.direction, hit)
                .map_or(reach, |(_, distance)| reach.min(distance));
            if let Some(v) = self
                .fleet
                .target_except(eye, aim.direction, limit, a.craft_ticket())
            {
                // The spawner cart has no inventory form. Never copy a
                // privileged load, cargo, fuel or a primed fuse.
                let id = v.kind.item();
                return (!Block::is_operator_item(id)).then_some(Stack::one(id));
            }
        }
        self.pick_egg(self.animal_target(w, aim, player)?)
    }

    /// Pick the nearest body before considering the held item. A different
    /// species in front must not let the player feed through it.
    pub fn animal_target(
        &self,
        w: &mut World,
        aim: Aim,
        player: Option<&rustcraft_voxel::player::Player>,
    ) -> Option<usize> {
        let eye = player.map_or([aim.feet[0], aim.feet[1] + 1.62, aim.feet[2]], |p| {
            p.eye().to_array()
        });
        self.nearest_animal(
            w,
            aim.feet,
            eye,
            aim.direction,
            aim.hit.map(|(cell, _)| cell),
        )
    }

    pub(super) fn nearest_animal(
        &self,
        w: &mut World,
        feet: Point,
        eye: Point,
        direction: Point,
        hit: Option<Cell>,
    ) -> Option<usize> {
        let (index, _) = Actor::near(&self.entities, w, eye, direction, hit)?;
        // Even in packed pens the host must not spend food on a hidden animal.
        if self.entities.len()
            + self.lodged_arrows.len()
            + self.defeated.len()
            + self.fleet.views().count()
            + self.environment.falling_blocks().count()
            + self.machines.primed(self.time).count()
            + self.relics.item_count()
            <= Self::VIEW_LIMIT
        {
            return Some(index);
        }
        // One membership check only needs the number of bodies ahead of
        // this one. Use the frame's ordering without allocating or sorting it.
        let target = self.view_priority(feet, &self.entities[index].as_view());
        self.view_candidates(feet)
            .filter(|e| self.view_priority(feet, e) < target)
            .nth(Self::VIEW_LIMIT - 1)
            .is_none()
            .then_some(index)
    }

    fn feed(&mut self, a: &mut Explorer, slot: usize, i: usize, kind: Creature, held: u16) {
        let meal = if kind.nautilus() {
            self.nautilus_meal(a, i, held)
        } else {
            None
        };
        let e = &mut self.entities[i];
        let id = e.id;
        let env = &mut self.environment;
        let healed =
            matches!(kind, Creature::Camel | Creature::CamelHusk) && e.health < kind.max_hp();
        if healed {
            e.health = (e.health + 2).min(kind.max_hp());
        }
        let note = if let Some(meal) = meal {
            meal
        } else if kind == Creature::CamelHusk {
            Feedback::Recovering
        } else if kind == Creature::Cat
            && env.owner.get(&id) == Some(&a.owner)
            && e.health < kind.max_hp()
        {
            e.health = (e.health + 2).min(kind.max_hp());
            Feedback::Healed
        } else if kind == Creature::Wolf
            && env.owner.contains_key(&id)
            && e.health < TAMED_WOLF_HEALTH
        {
            e.health =
                (e.health + wolf_healing(held).expect("accepted meat")).min(TAMED_WOLF_HEALTH);
            Feedback::Healed
        } else if matches!(e.body, Body::Young(_)) {
            let remaining = kind.growth_ticks().saturating_sub(e.age);
            if remaining == 0 || self.flowers.locked(id) {
                Feedback::Recovering
            } else {
                // Young camels gain ten seconds. Other young animals gain
                // one tenth of the remaining time in whole seconds.
                e.age += if kind == Creature::Camel {
                    200.min(remaining)
                } else {
                    remaining / 200 * 20
                };
                Feedback::Grew
            }
        } else if env
            .cooldown
            .get(&id)
            .is_some_and(|&until| until > self.time)
            || kind == Creature::Hoglin
                && self
                    .brains
                    .get(&id)
                    .is_some_and(|b| b.pacified_hoglin(self.time))
            || matches!(kind, Creature::Frog | Creature::Turtle)
                && self
                    .brains
                    .get(&id)
                    .is_some_and(|brain| brain.nest_wait.is_some())
        {
            Feedback::Recovering
        } else if env.love.get(&id).is_some_and(|&until| until > self.time) {
            Feedback::Ready
        } else {
            env.cooldown.remove(&id);
            env.love.insert(id, self.time + 600);
            self.families.fed(id, a.owner);
            Feedback::Fed
        };
        let note = if healed && matches!(note, Feedback::Recovering | Feedback::Ready) {
            Feedback::Healed
        } else {
            note
        };
        if matches!(
            note,
            Feedback::Healed | Feedback::Grew | Feedback::Fed | Feedback::Taming | Feedback::Tamed
        ) {
            if kind == Creature::Sniffer && note == Feedback::Grew {
                a.achieve(crate::progress::Goal::FeedSnifflet);
            }
            if kind == Creature::Panda
                && let Some(brain) = self.brains.get_mut(&id)
            {
                brain.soothe_panda();
            }
            // A naturally spawned hoglin stays in its player's herd.
            if kind == Creature::Hoglin {
                self.wild_since.remove(&id);
            }
            if note != Feedback::Taming {
                self.affection.insert(id, self.time + 16);
            }
            if kind == Creature::Cat {
                self.pet_meals.insert(id, self.time);
            }
            if matches!(held, crate::fish::REEF_BUCKET..=crate::fish::PUFFER_BUCKET) {
                // Eating a named specimen spends its host record in every mode.
                let spent = a
                    .held(slot)
                    .is_some_and(|s| self.library.take_pond(s).is_some());
                if spent || a.mode != crate::progress::Mode::Creative {
                    *a.held_mut(slot) = Some(Stack::one(326));
                } else if !a
                    .pack
                    .items
                    .belt
                    .iter()
                    .chain(&a.pack.items.bag)
                    .flatten()
                    .any(|s| s.id == 326)
                {
                    let _ = a.pack.items.insert(Stack::one(326));
                }
            } else {
                consume(a.held_mut(slot));
            }
            if held == 413 && a.mode != crate::progress::Mode::Creative {
                *a.held_mut(slot) = Some(Stack::one(281));
            }
            a.journal.use_item(held);
        } else if kind.companion() && env.owner.get(&id) == Some(&a.owner) {
            // Repeated food on a full companion falls through to the order.
            self.command_pet(id);
        }
        // Describe the resulting order. A seated wolf can accept food but
        // cannot court. Only an actual serving should play the feeding cue.
        let note = if kind == Creature::Wolf && self.environment.sitting.contains(&id) {
            match note {
                Feedback::Fed => Feedback::FedSittingWolf,
                Feedback::Ready => Feedback::WolfFull,
                _ => note,
            }
        } else {
            note
        };
        a.interaction.tell(note, self.time);
    }

    // Try the saddle only after feeding and other animal interactions.
    // A blocked mount still consumes the press, never a nearby block.
    pub(super) fn mount_pig(&mut self, w: &mut World, a: &mut Explorer, i: usize) -> bool {
        let e = &self.entities[i];
        if !matches!(e.body, Body::Creature(Creature::Pig)) {
            return false;
        }
        if a.mount.is_some() || self.vehicle_passenger(e.id) {
            return self.saddles.contains_key(&e.id);
        }
        let Some(seat) = self.saddles.get_mut(&e.id) else {
            return false;
        };
        if seat.is_none_or(|(_, t)| self.time.saturating_sub(t) > 5)
            && horses::room_for_passenger(w, [e.at[0], e.at[1] + 1., e.at[2]])
        {
            *seat = Some((a.owner, self.time));
            a.mount = Some(Ride::Pig(e.id));
            a.pig_peak = Some(e.at[1] + 1.);
        }
        true
    }

    pub(super) fn pet_use(&mut self, a: &mut Explorer, slot: usize, i: usize, held: u16) -> bool {
        let e = &self.entities[i];
        if e.health == 0 {
            return false;
        }
        let (kind, young) = match e.body {
            Body::Creature(k) => (k, false),
            Body::Young(k) => (k, true),
            _ => return false,
        };
        if kind == Creature::IronGolem
            && !young
            && held == 265
            && e.health < kind.max_hp()
            && a.held(slot)
                .is_some_and(|stack| stack.id == held && stack.valid())
        {
            self.entities[i].health = (e.health + 25).min(kind.max_hp());
            if a.mode != crate::progress::Mode::Creative {
                consume(a.held_mut(slot));
            }
            a.journal.use_item(held);
            a.interaction.tell(Feedback::Healed, self.time);
            return true;
        }
        if kind == Creature::Armadillo && held == 679 {
            if young {
                a.interaction.tell(Feedback::NeedsAdult, self.time);
            } else if a.held(slot).is_some_and(|s| s.id == held && s.valid()) && self.brush_shell(i)
            {
                a.achieve(crate::progress::Goal::BrushArmadillo);
                if a.mode != crate::progress::Mode::Creative {
                    crate::equipment::spend_tool_points(a.held_mut(slot), 16, self.time);
                }
                a.journal.use_item(held);
            }
            return true;
        }
        if e.rolled_up() {
            return true;
        }
        if matches!(kind, Creature::SulfurCube | Creature::Creeper) && ignition::igniter(held) {
            if young || a.held(slot).is_none_or(|s| s.id != held || !s.valid()) {
                return true;
            }
            if kind == Creature::Creeper {
                // Each fresh press uses the igniter, even during an existing fuse.
                self.light_creeper(i);
            } else if !self.families.prime_cube(e.id, 120) {
                return true;
            }
            a.finish_ignition(slot, self.time);
            return true;
        }
        if kind == Creature::SulfurCube && held == 341 {
            if young {
                self.feed(a, slot, i, kind, held);
            }
            return true;
        }
        // Handled by horse_use, which also needs the rider's head clearance.
        if kind.horse_mount() || kind == Creature::Parrot {
            return true;
        }
        if kind == Creature::HappyGhast && !young {
            return false;
        }
        if kind == Creature::SulfurCube
            && let Some(item) = a.held(slot).filter(|s| Swallowed::of(*s).is_some())
        {
            if young {
                a.interaction.tell(Feedback::NeedsAdult, self.time);
            } else if self.give_block(i, item) {
                if Swallowed::of(item) == Some(Swallowed::Tnt) {
                    a.achieve(crate::progress::Goal::ExplosiveCube);
                }
                consume(a.held_mut(slot));
                a.journal.use_item(held);
            }
            return true;
        }
        if kind == Creature::Mooshroom
            && !young
            && e.form.coat() == 1
            && let Some(stew) = a
                .held(slot)
                .filter(|s| s.id == held && s.valid())
                .and_then(Stack::stew_from_flower)
        {
            // A second offer is handled without spending or replacing anything.
            if let std::collections::btree_map::Entry::Vacant(serving) =
                self.families.stews.entry(e.id)
            {
                serving.insert(stew);
                if a.mode != crate::progress::Mode::Creative {
                    consume(a.held_mut(slot));
                }
                a.journal.use_item(held);
                a.interaction.tell(Feedback::Fed, self.time);
            }
            return true;
        }
        let edible = a
            .held(slot)
            .is_some_and(|s| s.id == held && s.valid() && self.animal_accepts(i, kind, s));
        if edible {
            if a.held(slot)
                .is_some_and(|s| s.is_named_pond() && !self.exact_home(s))
            {
                return true;
            }
            if kind == Creature::Dolphin {
                self.feed_dolphin(i, a, slot, held);
                return true;
            }
            if kind == Creature::Bee && held == 4306 {
                wildlife::bees::eyeblossom_poison(&mut self.alchemy, e.id, self.rules.difficulty);
                consume(a.held_mut(slot));
                a.journal.use_item(held);
                return true;
            }
            if kind == Creature::Bee && held == 250 && a.held(slot).is_some_and(|s| s.meta == 12) {
                self.flowers.fed_bees.insert(e.id, 40);
                consume(a.held_mut(slot));
                a.journal.use_item(held);
                return true;
            }
            self.feed(a, slot, i, kind, held);
            return true;
        }
        // Reserve the press even on a young or already harvested animal.
        // A second visitor can be aiming at the same mooshroom after the
        // first has already turned it into a cow during this tick.
        if matches!(
            (kind, held),
            (Creature::Sheep, 351 | WHITE_DYE | 359)
                | (Creature::Cow | Creature::Mooshroom, 281 | 325 | 359)
                | (Creature::Goat, 325)
                | (
                    Creature::Pig
                        | Creature::SnowGolem
                        | Creature::Bogged
                        | Creature::CopperGolem
                        | Creature::SulfurCube,
                    359
                )
        ) {
            // Lambs can be dyed before their first shearing. A press with
            // fertilizer stays on the sheep without asking for an adult.
            let dyeing = kind == Creature::Sheep && held != 359;
            let dye = a.held(slot).and_then(Stack::dye_color);
            if dyeing && dye.is_none() {
                return true;
            }
            let notice = if young && !dyeing {
                Feedback::NeedsAdult
            } else if kind == Creature::Sheep && e.form.shorn() {
                Feedback::NeedsGrass
            } else if kind == Creature::Cow && held != 325 {
                Feedback::NeedsMooshroom
            } else if dye.is_some_and(|color| e.form.coat() == 15 - color) {
                Feedback::SameDye
            } else if self.harvest_animal(a, slot, i, kind, held) {
                a.journal.use_item(held);
                match held {
                    325 => Feedback::Milked,
                    281 => Feedback::StewReady,
                    351 | WHITE_DYE => Feedback::Dyed,
                    _ => Feedback::Sheared,
                }
            } else {
                return true;
            };
            a.interaction.tell(notice, self.time);
            return true;
        }
        if young {
            return false;
        }
        let id = e.id;
        match (kind, held) {
            (Creature::Pig, 329)
                if !self.saddles.contains_key(&id) && a.held(slot) == Some(Stack::one(329)) =>
            {
                self.saddles.insert(id, None);
                a.journal.use_item(held);
                consume(a.held_mut(slot));
                true
            }
            _ => false,
        }
    }

    /// Report success only after committing the resource and its cost.
    fn harvest_animal(
        &mut self,
        a: &mut Explorer,
        slot: usize,
        i: usize,
        kind: Creature,
        held: u16,
    ) -> bool {
        use Creature::*;
        let Some(tool) = a.held(slot).filter(|s| s.valid()) else {
            return false;
        };
        let creative = a.mode == crate::progress::Mode::Creative;
        let animal = &self.entities[i];
        let at = animal.at;
        match (kind, held) {
            (Cow | Mooshroom | Goat, 325) | (Mooshroom, 281) => {
                let product = if held == 325 {
                    Stack::one(335)
                } else {
                    self.families
                        .stews
                        .remove(&animal.id)
                        .filter(|s| s.stew_effect().is_some())
                        .unwrap_or(Stack::one(282))
                };
                self.fill_container(a, slot, at, product);
            }
            (Sheep, 351 | WHITE_DYE) => {
                let Some(dye) = tool.dye_color() else {
                    return false;
                };
                self.entities[i].paint(15 - dye);
                if !creative {
                    consume(a.held_mut(slot));
                }
            }
            (_, 359) => {
                if kind == Pig {
                    // Equipment removal is a hand interaction. Powered shears
                    // harvest an animal's coat but cannot remove a saddle.
                    if self.saddles.get(&animal.id) != Some(&None) {
                        return false;
                    }
                    self.saddles.remove(&animal.id);
                    self.drop_stack(at, Stack::one(329));
                } else if !self.shear_animal(i) {
                    return false;
                }
                if !creative {
                    crate::use_tool(a.held_mut(slot), self.time);
                }
            }
            _ => return false,
        }
        true
    }
}

impl Actor {
    fn food_offer(item: Stack) -> bool {
        item.valid()
            && (Stack::stew_from_flower(item).is_some()
                || Creature::ALL.iter().any(|k| k.accepts_food_stack(item)))
    }

    fn accepts(&self, kind: Creature, item: Stack, bonded: bool) -> bool {
        kind.accepts_food_stack(item)
            && (!kind.nautilus() || self.nautilus_accepts(item.id, bonded))
    }

    fn meal_hint(&self, item: Stack, bonded: bool) -> Option<Creature> {
        use Creature::*;
        let kind = match self.body {
            Body::Creature(HappyGhast) => return None,
            Body::Creature(Mooshroom)
                if self.form.coat() == 1 && Stack::stew_from_flower(item).is_some() =>
            {
                return Some(Mooshroom);
            }
            Body::Young(k) | Body::Creature(k) => k,

            _ => return None,
        };
        self.accepts(kind, item, bonded).then_some(kind)
    }

    fn near(
        entities: &[impl std::ops::Deref<Target = Self>],
        w: &mut World,
        eye: Point,
        direction: Point,
        hit: Option<Cell>,
    ) -> Option<(usize, f32)> {
        let limit = hit
            .and_then(|cell| rustcraft_voxel::player::surface_distance(w, cell, eye, direction))
            .unwrap_or(4.)
            .min(4.);
        let mut closest = Self::ray(entities, eye, direction, limit, None);
        // Short animals have a raised head above their ordinary body
        // bounds. Include it for care, along with the smaller young models.
        for (index, e) in entities.iter().enumerate() {
            use Creature::*;
            let (kind, scale) = match e.body {
                Body::Young(k) => (k, 0.58),
                Body::Creature(k @ (Chicken | Pig | Wolf)) => (k, 1.),

                _ => continue,
            };
            let (radius, height) = match kind {
                Chicken => (0.25, 0.75),
                Wolf => (0.4, 1.15),
                Pig => (0.45, 1.1),
                Cow | Sheep | Mooshroom => (0.45, 1.4),
                _ => continue,
            };
            if e.health == 0 {
                continue;
            }
            let mut distance = combat::contact(
                eye,
                direction,
                e.at,
                radius * scale + 0.1,
                height * scale + 0.1,
            );
            if matches!(e.body, Body::Young(_)) {
                // The renderer turns each animal independently. Extend the
                // usual box only where its moving parts can project past it.
                let bands: &[(f32, f32, f32)] = match kind {
                    Chicken => &[(0.30, 0.35, 0.25)],             // beak
                    _ => &[(0., 0.39, 0.40), (0.38, 0.68, 0.45)], // legs and head
                };
                for &(bottom, top, reach) in bands {
                    let mut base = e.at;
                    base[1] += bottom;
                    if let Some(d) = turned_part(eye, direction, base, reach, top - bottom) {
                        distance = Some(distance.map_or(d, |old| old.min(d)));
                    }
                }
            }
            if let Some(d) = distance
                && d < closest.map_or(limit, |(_, distance)| distance)
            {
                closest = Some((index, d));
            }
        }
        closest
    }
}

impl ActorView {
    pub fn feeding_target(
        entities: &[Self],
        w: &mut World,
        player: &rustcraft_voxel::player::Player,
        hit: Option<Cell>,
        item: Stack,
    ) -> Option<Creature> {
        if !Actor::food_offer(item) {
            return None;
        }
        let subject = Self::nearest(entities, w, player, hit)?;
        subject.meal_hint(item, subject.bonded())
    }

    /// Pick a body before testing what it offers. Neither a player name
    /// nor a type filter can punch through the animal in front.
    pub fn nearest<'a>(
        entities: &'a [Self],
        w: &mut World,
        player: &rustcraft_voxel::player::Player,
        hit: Option<Cell>,
    ) -> Option<&'a Self> {
        let (i, _) = Actor::near(
            entities,
            w,
            player.eye().to_array(),
            player.forward().to_array(),
            hit,
        )?;
        entities.get(i)
    }
}

/// First intersection with a vertical cylinder swept by a turning model.
/// Start at the bounding box and discard the empty corners. Distances stay
/// on the original ray so a nearer block or resident can still win.
fn turned_part(eye: Point, dir: Point, base: Point, radius: f32, height: f32) -> Option<f32> {
    let t = combat::contact(eye, dir, base, radius, height)?;
    let x = eye[0] - base[0] + t * dir[0];
    let z = eye[2] - base[2] + t * dir[2];
    let outside = x * x + z * z - radius * radius;
    if outside <= 0. {
        return Some(t);
    }
    let approach = -(x * dir[0] + z * dir[2]);
    let discriminant = approach * approach - outside * (dir[0] * dir[0] + dir[2] * dir[2]);
    if approach <= 0. || discriminant < 0. {
        return None;
    }
    let enter = t + outside / (approach + discriminant.sqrt());
    (enter <= 4. && (0. ..=height).contains(&(eye[1] - base[1] + enter * dir[1]))).then_some(enter)
}

#[test]
fn reef_buckets_preserve_the_mount_and_portable_identity_without_harvesting() {
    let mut w = World::new(23);
    let p = [-18, 120, 1];
    for b in Block::ALL
        .iter()
        .copied()
        .filter(|b| b.coral().is_some() && !b.is_waterlogged())
    {
        let mut life = Life::default();
        w.set(p[0], p[1], p[2], b);
        assert_eq!(life.use_bucket(&mut w, p, 327), None);
        assert_eq!(life.use_bucket(&mut w, p, 325), None);
        if b.can_waterlog() {
            assert_eq!(life.use_bucket(&mut w, p, 326), Some(325));
            assert_eq!(at(&mut w, p), b.with_waterlogged(true));
            assert_eq!(life.use_bucket(&mut w, p, 326), None);
            assert_eq!(life.use_bucket(&mut w, p, 327), None);
            assert_eq!(life.use_bucket(&mut w, p, 325), Some(326));
        } else {
            assert_eq!(life.use_bucket(&mut w, p, 326), None);
        }
        assert_eq!(at(&mut w, p), b);
        assert!(life.entities.is_empty());
    }
}

#[test]
fn operator_blocks_automated_buckets_cannot_change_barriers() {
    let mut w = World::new(23);
    let p = [-18, 120, 1];
    let mut life = Life::default();
    for (b, bucket) in [(Block::Barrier, 326), (Block::WetBarrier, 325)] {
        w.set(p[0], p[1], p[2], b);
        assert_eq!(life.use_bucket(&mut w, p, bucket), None);
        assert_eq!(at(&mut w, p), b);
    }
    w.set(p[0], p[1], p[2], Block::Light9);
    assert_eq!(life.use_bucket(&mut w, p, 326), Some(325));
    assert_eq!(at(&mut w, p), Block::WetLight9);
    assert_eq!(life.use_bucket(&mut w, p, 325), Some(326));
    assert_eq!(at(&mut w, p), Block::Light9);
}
