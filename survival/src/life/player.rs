//! Player-specific work that runs after the shared world tick.
use super::{
    Body, Combatant, Command, Difficulty, Explorer, Life, Outcome, Player, Point, Ride, Vitals,
    World, cell, combat, dist,
};
use crate::vitals::Hazard;
use rustcraft_voxel::machines::ResourceSound;

impl Life {
    pub(super) fn record_progress(&mut self, actor: &mut Explorer, feet: Point) {
        actor.recover_inventory_progress();
        self.deliver_progress(actor);
        if let Some(Ride::Craft(ticket)) = actor.mount
            && self.fleet.rider_kind(ticket) == Some(rustcraft_voxel::vehicles::VehicleKind::Cart)
            && let Some(seat) = self.fleet.rider_position(ticket)
        {
            let origin = *actor.rail_origin.get_or_insert(seat);
            if (origin[0] - seat[0]).hypot(origin[2] - seat[2]) >= 1000. {
                actor.achieve(crate::progress::Goal::Rail);
            }
        } else {
            actor.rail_origin = None;
        }
        self.record_pig_ride(actor);
        actor.journal.ticks = actor.journal.ticks.saturating_add(1);
        if let Some(old) = actor.last_position.replace(feet) {
            let meters = dist(old, feet).sqrt();
            if meters < 12. {
                actor.journal.travel_cm = actor
                    .journal
                    .travel_cm
                    .saturating_add((meters * 100.).round() as u64);
            }
        }
    }

    pub(super) fn frost_walk(
        &mut self,
        w: &mut World,
        actor: &mut Explorer,
        feet: Point,
        player: Option<&rustcraft_voxel::player::Player>,
    ) {
        let previous = actor.frost_step.take();
        let Some((id, level)) = actor.frost_walker() else {
            return;
        };
        if actor.vitals.health == 0
            || actor.flying
            || actor.mount.is_some()
            || actor.interaction.resting()
            || actor.journey.ending == crate::encounter::Ending::Reading
            || player.is_some_and(|p| !p.grounded())
            || rustcraft_voxel::player::support(w, feet).is_none()
        {
            return;
        }
        // The Java effect offsets the wearer's block position by -1.
        // A partial surface in the feet cell must not raise the water disk.
        let [x, y, z] = cell(feet);
        let ground = [x, y - 1, z];
        actor.frost_step = Some((ground, id, level));
        if actor.frost_step != previous {
            // The world tick already captured active bodies after piston
            // pushes. Position-only callers may not have supplied the wearer.
            let mut players = std::mem::take(&mut self.growth_players);
            players.push(feet);
            self.freeze_water(w, ground, level, &players);
            players.pop();
            self.growth_players = players;
        }
    }

    pub(super) fn trample_field(
        &mut self,
        world: &mut World,
        actor: &mut Explorer,
        player: &mut super::Player,
        soil: super::Cell,
        distance: f32,
    ) {
        use rustcraft_voxel::{Block, machines::PressureBody, player::occupied_cells};

        let feet = player.feet;
        if world.loaded_block(soil) != Some(Block::Farmland) {
            return;
        }
        let bits = crate::environment::mix(world.seed() ^ self.time.rotate_left(27) ^ actor.owner);
        let draw = (bits >> 40) as f32 / 16_777_216.;
        if draw >= distance - 0.5 {
            return;
        }

        // Lifting the landing player must not bury another occupant or
        // push this body into a low ceiling at the edge of the plot.
        let mut lifted = feet;
        if PressureBody::Player.intersects(feet, soil, Block::Dirt) {
            lifted[1] = soil[1] as f32 + 1.;
        }
        let mut self_index = None;
        for (i, &other) in self.growth_players.iter().enumerate() {
            if other == feet && self_index.is_none() {
                self_index = Some(i);
            } else if PressureBody::Player.intersects(other, soil, Block::Dirt) {
                return;
            }
        }
        let occupants = super::FarmOccupants {
            entities: &self.entities,
            ..Default::default()
        };
        if occupants.blocks(soil, Block::Dirt)
            || occupied_cells(lifted).any(|p| {
                let b = super::at(world, p);
                b.is_solid() && PressureBody::Player.intersects(lifted, p, b)
            })
        {
            return;
        }
        if self.change(world, soil, Block::Dirt) {
            player.feet = lifted;
            actor.last_position = Some(lifted);
            actor.last_height = Some(lifted[1]);
            if let Some(i) = self_index {
                self.growth_players[i] = lifted;
            }
        }
    }

    pub(super) fn tick_food(&mut self, actor: &mut Explorer) {
        actor.food_due = false;
        let mut rules = self.rules;
        rules.difficulty = rules.difficulty.for_mode(actor.mode);
        let health = actor.vitals.health;
        actor
            .vitals
            .tick_food(rules, |hit| actor.gear.spend_absorption(hit));
        actor.check_rescue(health);
        self.finish_rescue(actor);
    }

    pub(super) fn finish_food_if_due(&mut self, actor: &mut Explorer, feet: Point) {
        if actor.food_due {
            self.tick_food(actor);
            if actor.vitals.health == 0 {
                self.drop_on_death(actor, feet);
            }
        }
    }

    /// Returns whether the body touched a thorny bush during this tick.
    pub(super) fn tick_survival(
        &mut self,
        world: &mut World,
        actor: &mut Explorer,
        feet: Point,
        motion: rustcraft_voxel::player::Descent,
        descending: bool,
    ) -> bool {
        let eye = [
            feet[0],
            feet[1] + actor.eye_height(motion.sneaking),
            feet[2],
        ];
        let riding_shell = matches!(actor.mount, Some(Ride::Horse(id))
            if self.mounted_at(id, actor.owner).is_some_and(|(kind, _)| kind.nautilus()));
        let (body, head) = if riding_shell {
            (
                rustcraft_voxel::player::Contact::loaded(world, feet),
                world.loaded_medium(eye),
            )
        } else {
            (
                if actor.prone() {
                    rustcraft_voxel::player::prone_contact(world, feet)
                } else {
                    rustcraft_voxel::player::contact(world, feet)
                },
                world.medium(eye),
            )
        };
        let wet = body.water || motion.wet;
        let head_wet = head.is_water();
        let submerged = head_wet
            && !super::at(world, cell(eye)).is_bubble_column()
            && actor
                .gear
                .active(crate::alchemy::Effect::WaterBreathing)
                .is_none();
        // The rider retains their existing air, including for a short time
        // after leaving the seat. A claimed mount alone cannot grant relief.
        if riding_shell
            && (self.time.is_multiple_of(40)
                || self
                    .shell_breath
                    .get(&actor.owner)
                    .is_none_or(|t| *t <= self.time))
        {
            self.shell_breath
                .insert(actor.owner, self.time.saturating_add(60));
        }
        let hold_air = submerged
            && self
                .shell_breath
                .get(&actor.owner)
                .is_some_and(|t| *t > self.time);
        let before_air = actor.vitals.air;
        let burning = actor.vitals.fire_ticks > 0;
        let fireproof = actor
            .gear
            .active(crate::alchemy::Effect::FireResistance)
            .is_some();
        if actor.vitals.health > 0
            && actor.vitals.fire_ticks > 0
            && !wet
            && !body.lava
            && !body.fire
        {
            // Direct contact spends one measure if still burning on entry.
            // Rain on an earlier step can prevent that cost. Neither counts
            // as a swim, interrupts a fall or masks a direct heat source.
            let immersed = body
                .quench(cell(feet))
                .is_some_and(|(p, next)| self.change(world, p, next));
            if immersed
                || self.environment.weather.precipitation(world, feet)
                    == Some(crate::environment::Precipitation::Rain)
            {
                actor.vitals.fire_ticks = 0;
            }
        }
        let health = actor.vitals.health;
        use crate::vitals::Burn;
        let seed = actor.armor_seed();
        actor.vitals.tick_hazards(
            submerged && !hold_air,
            if wet {
                Burn::Quench
            } else if fireproof {
                Burn::Protected
            } else {
                Burn::Exposed
            },
            if body.fire && !wet && !fireproof {
                1 + u8::from(body.soul_fire)
            } else {
                0
            },
            body.lava && !fireproof,
            |accepted, source| {
                if accepted > 0. {
                    actor.gear.infested_hit(actor.owner, health);
                }
                actor.gear.reduce_damage(
                    accepted,
                    u8::from(!matches!(source, Hazard::Drown)),
                    matches!(source, Hazard::Contact),
                    seed,
                )
            },
        );
        if hold_air {
            actor.vitals.air = before_air;
        }
        actor.check_rescue(health);
        self.finish_rescue(actor);
        // Active food effects participate in this tick's balance. The
        // common effect clock below still ages every dose exactly once.
        actor.tick_food_effects();
        // Contact heat still hurts underwater, but never ignites the player.
        let protected = fireproof
            || actor
                .gear
                .active(crate::alchemy::Effect::FireResistance)
                .is_some()
            || actor.frost_walker().is_some();
        if !protected && !motion.sneaking && actor.mount.is_none() {
            let [x, y, z] = cell(feet);
            if feet[1] - y as f32 <= 3. / 16.
                && world.get(x, y - 1, z) == rustcraft_voxel::Block::MagmaBlock
                && rustcraft_voxel::player::support(world, feet).is_some()
            {
                actor.hurt(1, 1, true);
            }
        }
        if !protected && body.campfire_damage != 0 {
            actor.hurt(body.campfire_damage, 1, true);
        }
        if self.flowers.tick_player_effects(
            actor,
            self.time,
            body.wither_rose,
            self.rules.difficulty.for_mode(actor.mode) != Difficulty::Peaceful,
        ) {
            actor.hurt(1, 0, false);
        }
        let breath = actor.gear.armor_enchantment(5);
        if submerged
            && breath > 0
            && before_air > 0
            && !self.time.is_multiple_of(1 + u64::from(breath))
        {
            actor.vitals.air = before_air;
        }
        if actor.vitals.health == 0 {
            return false;
        }
        self.alchemy
            .actor(actor, feet, self.rules.pvp, &self.combat_roster);
        self.alchemy
            .live_actor(actor, feet, self.rules.pvp, &self.combat_roster);
        if actor.vitals.health == 0 {
            return false;
        }
        // Sample before aging effects, including the last protected landing.
        let protected_from_falls = actor.protected_from_falls();
        let jump = f32::from(actor.gear.jump_level());
        self.tick_body_effects(
            actor,
            feet,
            body.lava || body.fire || burning,
            body.powder_snow.is_some(),
        );
        // Regeneration and the expiry of golden hearts precede starvation
        // whether idle or finishing a serving in the following action.
        if !actor.food_due {
            self.tick_food(actor);
        }
        if actor.vitals.health == 0 {
            return false;
        }
        actor.gear.shell(head_wet);
        if world.sulfur_gas(feet, 0.3, actor.body_height()) {
            actor.apply(crate::alchemy::SULFUR_GAS);
        }
        if let Some(damage) = self
            .environment
            .spike_damage(feet, 0.3, actor.body_height())
        {
            let helmet = actor.gear.armor[0].is_some();
            let damage = if helmet { damage * 3 / 4 } else { damage };
            if actor.apply_hit(damage, 0, true) {
                if helmet {
                    actor.wear_helmet(damage);
                }
                actor.vitals.fatal(crate::vitals::FatalHit::Stalactite);
            }
        }
        if world.generator().is_end()
            && feet[1] <= world.min_y() as f32 - 64.
            && self.time.is_multiple_of(10)
        {
            // Falling out of the world spends temporary hearts but forbids rescue.
            let accepted = actor.vitals.accept_hit(4.);
            actor.vitals.apply_impact(crate::vitals::Impact {
                damage: actor.gear.spend_absorption(accepted),
                physical: false,
            });
        }
        let support = rustcraft_voxel::player::support(world, feet);
        let soft = rustcraft_voxel::player::slime_surface(world, feet, support)
            || support.is_some_and(|b| matches!(b.launch_id(), 171 | 188 | 189)) && {
                let [x, y, z] = cell(feet);
                world.get(x, y - 1, z) == rustcraft_voxel::Block::PowderSnow
            };
        let landing = motion
            .touchdown
            .or_else(|| support.map(|b| (feet[1], b.springy_landing())));
        let stopped = body.breaks_fall() || actor.mount.is_some() || protected_from_falls;
        let airborne = !stopped && landing.is_none();
        let peak = actor.fall_peak(feet[1], motion);
        actor.wind_ascent((airborne && !actor.flying && !motion.interrupted).then_some(feet[1]));
        actor.falling = descending && airborne;
        if motion.interrupted || actor.last_height.is_none() {
            actor.wind_height = None;
        }
        if let Some((y, springy)) = landing
            && actor.mount.is_none()
            && !protected_from_falls
            && !soft
            && body.sweet_berry_age.is_none()
            && (!stopped || motion.touchdown.is_some())
        {
            let from = peak.min(actor.wind_height.unwrap_or(peak));
            let distance = (from - y).max(0.) * if springy { 0.5 } else { 1. };
            // A fraction of the first block beyond the safe distance is
            // not a full health point. Measure from the actual surface.
            let icicle = support.is_some_and(|b| b.icicle() == Some((false, 0)));
            let impaled = icicle || support == Some(rustcraft_voxel::Block::PointedDripstone);
            let mut damage = if icicle {
                (distance * 2. - 2. - jump).ceil().max(0.) as u8
            } else if impaled {
                (distance * 2. - 1. - jump).floor().max(0.) as u8
            } else {
                (distance - 3. - jump).floor().max(0.) as u8
            };
            let (honey, hay) = if motion.touchdown.is_some() {
                (motion.honey_landing, motion.hay_landing)
            } else {
                (
                    support == Some(rustcraft_voxel::Block::HoneyBlock),
                    support.is_some_and(rustcraft_voxel::Block::is_hay_bale),
                )
            };
            if honey {
                damage = damage.div_ceil(5);
            } else if hay {
                // One point per five blocks beyond the safe distance.
                damage /= 5;
            }
            if distance >= 1.
                && !wet
                && !motion.interrupted
                && !actor.interaction.resting()
                && let Some(surface) = support
            {
                let mut at = cell([feet[0], y - 0.01, feet[2]]);
                if surface.tall_barrier() {
                    at[1] -= 1;
                }
                if !motion.sneaking && !surface.dampens_vibrations() {
                    self.machines
                        .vibrate_from(world, cell(feet), self.time, 2, Some(actor.owner));
                }
                if let Some(material) = surface.garden() {
                    if damage > 0 {
                        self.machines.garden_landing(self.time, at, material.sound);
                    }
                } else if damage > 0
                    || (!matches!(surface.launch_id(), 242..=246 | 249 | 254 | 4163..=4170 | 4309..=4316)
                        && ResourceSound::of(surface).is_none())
                {
                    self.machines.landing(self.time, at, surface);
                }
            }
            if actor.interaction.resting() {
                actor.pending_fall = actor.pending_fall.max(damage);
            } else if damage > 0 && actor.apply_hit(damage, 2, false) {
                actor.vitals.fatal(if impaled {
                    crate::vitals::FatalHit::Stalagmite
                } else {
                    crate::vitals::FatalHit::Fall
                });
            }
        }
        if landing.is_some() || body.breaks_fall() || motion.interrupted {
            actor.finished_fall(peak, landing.map_or(feet[1], |(y, _)| y));
        }
        actor.last_height = Some(if stopped || landing.is_some() {
            actor.wind_height = None;
            feet[1]
        } else {
            peak.max(feet[1])
        });
        matches!(body.sweet_berry_age, Some(1..))
    }

    /// Direct player strikes precede the avatar tick. Sample the current
    /// selection and facing now so a turn or a swap cannot leave a stale
    /// guard. A block consumes the contact before armor and hit effects.
    pub fn hit_player_melee(
        &mut self,
        actor: &mut Explorer,
        player: &Player,
        origin: Point,
        damage: u8,
        disables_shield: bool,
        attacker: u64,
    ) -> bool {
        let now = self.time.wrapping_add(1);
        actor.select_hand(player.slot);
        actor.sync_weapon(now, player.slot);
        if actor.mode != crate::progress::Mode::Creative
            && actor.weapon.is_some_and(|held| held.item == combat::SHIELD)
        {
            actor.guard_facing = [player.yaw.sin(), -player.yaw.cos()];
            let incoming = std::array::from_fn(|i| player.feet[i] - origin[i]);
            if actor.guard_against(now, incoming, damage, Combatant::Player(attacker)) {
                if disables_shield {
                    actor.weapon = None;
                    actor.weapon_pose = None;
                    self.afflictions.disable(actor.owner, now);
                }
                return false;
            }
        }
        self.hit_player_from(actor, player.feet, damage, false, Some(attacker))
    }

    /// True when the hit got past immunity, even if armor absorbed it.
    pub fn hit_player(
        &mut self,
        actor: &mut Explorer,
        feet: Point,
        damage: u8,
        projectile: bool,
    ) -> bool {
        self.hit_player_from(actor, feet, damage, projectile, None)
    }

    /// Credit an authenticated source before a lethal hit releases the pack.
    pub fn hit_player_from(
        &mut self,
        actor: &mut Explorer,
        feet: Point,
        damage: u8,
        projectile: bool,
        source: Option<u64>,
    ) -> bool {
        if !actor.apply_hit(damage, if projectile { 4 } else { 0 }, true) {
            return false;
        }
        if let Some(owner) = source {
            actor.attacked_by(Combatant::Player(owner));
        }
        // The host's melee pass precedes the next simulation clock.
        // Statuses must already be gone if a checkpoint falls in between.
        self.clear_rescue_effects(actor);
        if actor.vitals.health == 0 {
            self.drop_on_death(actor, feet);
        }
        true
    }

    pub(super) fn drop_on_death(&mut self, actor: &mut Explorer, feet: Point) {
        debug_assert_eq!(actor.vitals.health, 0);
        // Later turns in this tick must neither see this player in a
        // spyglass nor include them in new construction events. Keep the
        // shared positions stable for other slots and already queued credit.
        if let Some(slot) = self
            .growth_slots
            .iter_mut()
            .find(|s| s.owner == actor.owner)
        {
            slot.index = None;
        }
        if self.acting_player.is_some_and(|(id, ..)| id == actor.owner) {
            self.acting_player = None;
        }
        let killer = self.player_died(actor);
        self.shell_breath.remove(&actor.owner);
        actor.awake_ticks = 0;
        // Hits can arrive without a World borrow. Resolve the catalyst on
        // the next world step, before any pending rewards can be collected.
        self.environment
            .player_deaths
            .push(crate::environment::PlayerDeath(
                cell(feet),
                actor.gear.levels.min(14) * 7,
                killer,
            ));
        self.alchemy.avatar(actor, feet, true);
        actor.journey.died_at(cell(feet));
        actor.journal.deaths = actor.journal.deaths.saturating_add(1);
        self.release_life(actor, feet);
    }

    // Draining the actual slots also makes this safe on old death-screen
    // saves with unclaimed items, without guessing at past journal counts.
    fn release_life(&mut self, actor: &mut Explorer, feet: Point) {
        self.flowers.rose_players.remove(&actor.owner);
        self.flowers.clear_player(actor.owner);
        self.afflictions.after_death(actor.owner);
        actor.visible_blindness(0);
        self.relics.clear_omen(actor.owner);
        self.release_leads(actor.owner);
        for s in actor.pack.death_drops() {
            self.drop_stack(feet, s)
        }
        for s in actor
            .gear
            .armor
            .iter_mut()
            .chain(std::iter::once(&mut actor.gear.offhand))
            .filter_map(Option::take)
        {
            self.drop_stack(feet, s);
        }
        self.depart(actor, feet);
        self.cancel_pearls(actor.owner);
        actor.reset_life();
    }

    /// Old checkpoints may contain both an impact and another pearl in
    /// flight. Keep the objects visible but remove their ability to move
    /// this owner after death or a new visit to this dimension.
    pub fn cancel_pearls(&mut self, owner: u64) {
        self.arrivals.remove(&owner);
        for entity in &self.entities {
            if matches!(entity.body, Body::Thrown { item: 368, .. })
                && self.throwers.get(&entity.id) == Some(&owner)
            {
                self.throwers.remove(&entity.id);
            }
        }
    }

    pub(super) fn dead_action(
        &mut self,
        world: &mut World,
        actor: &mut Explorer,
        feet: Point,
        command: Option<Command>,
    ) -> Outcome {
        use crate::travel::{Dimension, Travel};
        let mut result = Outcome::default();
        self.clear_abandoned_beds(world);
        self.leave_bed(world, actor);
        actor.serving = None;
        actor.interaction = Default::default();
        if !matches!(command, Some(Command::Respawn))
            || actor.mode == crate::progress::Mode::Hardcore
        {
            return result;
        }

        self.release_life(actor, feet);
        actor.awake_ticks = 0;
        actor.vitals = Vitals::default();
        actor.marks.restart_location_clock(actor.journal.ticks);
        actor.settle_achievement_xp();
        actor.recover_inventory_progress();
        let here = Dimension::of(world);
        if here == Dimension::Nether && actor.anchor.is_some() {
            if let Some(exit) = self.spawn_at_anchor(world, actor, true) {
                actor.journey.teleported(Dimension::Nether);
                result.teleport = Some(exit);
                return result;
            }
            actor.anchor = None;
            actor.bed = None;
            actor.journey.missing_anchor = true;
        }
        let dest = if actor.anchor.is_some() {
            Dimension::Nether
        } else {
            Dimension::Overworld
        };
        if actor.journey.dimension != dest {
            result.travel = Some(Travel {
                dest,
                from: cell(feet),
                return_home: true,
            });
        } else {
            result.teleport = Some(actor.home_position(world));
        }
        actor.journey.teleported(dest);
        result
    }
}

impl Explorer {
    pub(super) fn fall_peak(&self, y: f32, motion: super::Descent) -> f32 {
        let peak = motion.peak.unwrap_or(y);
        if motion.interrupted {
            peak
        } else {
            peak.max(self.last_height.unwrap_or(peak))
        }
    }

    fn tracks_fall(&self) -> bool {
        self.vitals.health > 0
            && self.mount.is_none()
            && !self.flying
            && !self.interaction.resting()
            && !self.protected_from_falls()
    }

    /// Creative skips damage and hunger, but a builder on foot still has
    /// real launches and landings, including the ones that trample soil.
    pub(super) fn creative_fall(&mut self, player: Option<&Player>, motion: super::Descent) {
        let Some(p) = player.filter(|_| self.tracks_fall()) else {
            self.last_height = None;
            self.wind_height = None;
            self.wind_ascent(None);
            return;
        };
        let y = p.feet[1];
        let peak = self.fall_peak(y, motion);
        let landed = p.grounded() || motion.touchdown.is_some();
        if landed || motion.interrupted {
            self.finished_fall(peak, motion.touchdown.map_or(y, |(end, _)| end));
            self.wind_height = None;
            self.wind_ascent(None);
        } else {
            self.wind_ascent(Some(y));
        }
        self.last_height = (!landed).then_some(peak);
    }

    /// Only a fresh landing can trample a plot. A delayed position sample,
    /// walking across a seam and standing still are not new impacts.
    pub(super) fn field_impact(
        &self,
        feet: Point,
        motion: super::Descent,
    ) -> Option<(super::Cell, f32)> {
        let (y, _) = motion.touchdown?;
        // Old checkpoints lack the landing cell. Never infer it from a later
        // sample or accept a distant plot from a stale checkpoint.
        let [x, z] = motion.field_landing?;
        let [now_x, _, now_z] = cell(feet);
        if now_x.abs_diff(x) > 1
            || now_z.abs_diff(z) > 1
            || !(0.0..=0.5).contains(&(feet[1] - y))
            || (y - y.floor() - 15. / 16.).abs() > 0.0001
            || !self.tracks_fall()
        {
            return None;
        }
        let distance = self.fall_peak(y, motion) - y;
        (distance > 0.5).then_some(([x, y.floor() as i32, z], distance))
    }

    fn reset_life(&mut self) {
        self.food_due = false;
        self.chart.clear();
        self.gear = Default::default();
        self.poison = 0;
        self.pending_fall = 0;
        self.reset_fall();
        self.last_position = None;
        self.rail_origin = None;
        self.pig_peak = None;
        self.falling = false;
        self.moving = false;
        self.break_delay = 0;
        self.swing = 0;
    }
}

#[test]
fn wool_slabs_and_stairs_muffle_player_steps_and_landings() {
    use rustcraft_voxel::Block::{SculkSensor, Stone, UpperWhiteWoolSlab, UpperWhiteWoolStairs};
    let feet = [8.5, 116., 8.5];
    let sensor = [10, 116, 8];
    for floor in [Stone, UpperWhiteWoolSlab, UpperWhiteWoolStairs] {
        for (landing, sneaking) in [(false, false), (true, false), (false, true), (true, true)] {
            let mut life = Life::default();
            let mut w = World::new(7);
            w.set(8, 115, 8, floor);
            w.set(10, 115, 8, Stone);
            w.set(10, 116, 8, SculkSensor);
            let mut actor = Explorer {
                last_position: Some([7.9, 116., 8.5]),
                last_height: Some(if landing { 118. } else { 116. }),
                ..Explorer::default()
            };
            let mut player = Player::new(7);
            player.relocate(feet);
            player.sneaking = sneaking;
            player.step(&mut w, Default::default(), false, 0.05);
            assert!(player.grounded(), "{floor:?}");
            life.tick_avatar(&mut w, &mut actor, &mut player, !landing);
            for _ in 0..3 {
                life.tick(&mut w, &[]);
            }
            let audible = floor == Stone && !sneaking;
            let frequency = if audible { 1 + u8::from(landing) } else { 0 };
            assert_eq!(
                life.machines.sculk_frequency(sensor),
                frequency,
                "{floor:?} landing={landing} sneaking={sneaking}"
            );
        }
    }
}

#[test]
fn crossing_between_stone_and_level_wool_uses_the_new_surface() {
    use rustcraft_voxel::Block::{SculkSensor, Stone, UpperWhiteWoolSlab, UpperWhiteWoolStairs};
    for wool in [UpperWhiteWoolSlab, UpperWhiteWoolStairs] {
        for (west, east) in [(Stone, wool), (wool, Stone)] {
            for landing in [false, true] {
                let mut w = World::new(7);
                w.set(7, 115, 8, west);
                w.set(8, 115, 8, east);
                w.set(10, 115, 8, Stone);
                w.set(10, 116, 8, SculkSensor);
                let mut life = Life::default();
                let mut actor = Explorer::default();
                let start = if landing {
                    [8.12, 118., 8.5]
                } else {
                    [7.95, 116., 8.5]
                };
                let mut player = Player::from_pose(start, 0., 0., 0);
                life.tick_avatar(&mut w, &mut actor, &mut player, false);
                let movement = if landing { [0., 0.] } else { [1., 0.] };
                for _ in 0..20 {
                    player.step(&mut w, movement.into(), false, 0.05);
                    life.tick_avatar(&mut w, &mut actor, &mut player, !landing);
                    if player.grounded() && player.feet[0] >= 8. {
                        break;
                    }
                }
                // The foot spans the seam, but its center is over the east block.
                assert!(player.grounded() && (8.0..8.3).contains(&player.feet[0]));
                for _ in 0..3 {
                    life.tick(&mut w, &[]);
                }
                let expected = if east == Stone {
                    1 + u8::from(landing)
                } else {
                    0
                };
                assert_eq!(
                    life.machines.sculk_frequency([10, 116, 8]),
                    expected,
                    "{west:?} to {east:?} landing={landing}"
                );
            }
        }
    }
}

#[test]
fn player_steps_use_the_edge_that_supports_the_foot() {
    use rustcraft_voxel::Block::*;
    for (center, edge, expected) in [(SnowLayer2, BlackWoolSlab, 0), (WhiteCarpet, Slab, 1)] {
        let mut life = Life::default();
        let mut w = World::new(7);
        w.set(4, 115, 4, Stone);
        w.set(4, 116, 4, center);
        w.set(5, 116, 4, edge);
        w.set(3, 115, 4, Stone);
        w.set(3, 116, 4, SculkSensor);
        let mut actor = Explorer {
            last_position: Some([4.875, 116.5, 3.95]),
            ..Explorer::default()
        };
        let mut player = Player::new(7);
        player.relocate([4.875, 116.5, 4.05]);
        player.step(&mut w, Default::default(), false, 0.05);
        assert!(player.grounded());
        life.tick_avatar(&mut w, &mut actor, &mut player, true);
        for _ in 0..3 {
            life.tick(&mut w, &[]);
        }
        assert_eq!(
            life.machines.sculk_frequency([3, 116, 4]),
            expected,
            "{edge:?}"
        );
    }
}

#[test]
fn wood_fall_uses_the_landed_material_once_even_on_a_multitick_descent() {
    use rustcraft_voxel::{Block, machines::DeviceSound, player::Descent, wood};
    let mut w = World::new(31);
    let feet = [15.5, 116., -0.5];
    let mut life = Life::default();
    for (n, k) in wood::ALL.iter().enumerate() {
        let mut a = Explorer::default();
        life.time = 100 * n as u64 + 3;
        let at = [15, 115, -1];
        w.set(15, 115, -1, k.planks);
        w.set(15, 116, -1, Block::Air);
        w.set(15, 117, -1, Block::Air);
        a.last_height = Some(118.);
        life.tick_survival(&mut w, &mut a, feet, Descent::default(), true);
        life.tick_survival(&mut w, &mut a, feet, Descent::default(), false);
        let events: Vec<_> = life.machines.audible_devices(life.time, feet).collect();
        assert_eq!(events.len(), 1);
        let e = events[0];
        assert_eq!(e.at, at);
        assert_eq!(e.sound, DeviceSound::WoodFall(k.sound));
        assert_eq!(e.sound.volume(), 0.5);
        assert_eq!(e.sound.pitch(123), 0.75);
        assert!(e.gain([30.5, 115.5, -0.5]).is_some());
        assert!(e.gain([32.5, 115.5, -0.5]).is_none());
        life.time += 100;
        life.tick_survival(
            &mut w,
            &mut a,
            feet,
            Descent {
                peak: Some(118.),
                wet: true,
                ..Default::default()
            },
            true,
        );
        assert!(
            life.machines
                .audible_devices(life.time, feet)
                .next()
                .is_none()
        );
    }
}

#[test]
fn landing_plays_each_surface_once_only_on_a_damaging_drop() {
    use rustcraft_voxel::{Block::*, GardenSound, machines::DeviceSound::*, player::Descent};
    let mut w = World::new(31);
    for (b, top, sound) in [
        (RootedDirt, 116., GardenFall(GardenSound::RootedDirt)),
        (MossBlock, 116., GardenFall(GardenSound::Moss)),
        (BigDripleaf, 115.9375, GardenFall(GardenSound::BigDripleaf)),
        (PackedMud, 116., MudFall(false)),
        (MudBricks, 116., MudFall(true)),
        (MudBrickSlab, 115.5, MudFall(true)),
        (UpperMudBrickStairs, 116., MudFall(true)),
        (MudBrickWall, 116.5, MudFall(true)),
        (FlowerPot, 115.375, PotFall),
        (PottedDandelion, 115.375, PotFall),
        (CoalBlock, 116., ResourceFall(ResourceSound::Stone)),
        (BoneBlock, 116., ResourceFall(ResourceSound::Bone)),
        (BoneBlockX, 116., ResourceFall(ResourceSound::Bone)),
        (BoneBlockZ, 116., ResourceFall(ResourceSound::Bone)),
        (RawGoldBlock, 116., ResourceFall(ResourceSound::Stone)),
        (RawIronBlock, 116., ResourceFall(ResourceSound::Stone)),
        (NetheriteBlock, 116., ResourceFall(ResourceSound::Netherite)),
        (AncientDebris, 116., ResourceFall(ResourceSound::Debris)),
        (
            DeepslateIronOre,
            116.,
            ResourceFall(ResourceSound::Deepslate),
        ),
        (
            DeepslateGlowingOre,
            116.,
            ResourceFall(ResourceSound::Deepslate),
        ),
        (NetherGoldOre, 116., ResourceFall(ResourceSound::GoldOre)),
        (Prismarine, 116., ResourceFall(ResourceSound::Stone)),
        (PrismarineBricks, 116., ResourceFall(ResourceSound::Stone)),
        (DarkPrismarine, 116., ResourceFall(ResourceSound::Stone)),
        (SeaLantern, 116., ResourceFall(ResourceSound::Glass)),
        (PurpurPillarX, 116., ResourceFall(ResourceSound::Stone)),
        (UpperPurpurStairs, 116., ResourceFall(ResourceSound::Stone)),
        (PurpurSlab, 115.5, ResourceFall(ResourceSound::Stone)),
        (PetrifiedOakSlab, 115.5, ResourceFall(ResourceSound::Stone)),
        (Cinnabar, 116., ResourceFall(ResourceSound::Cinnabar)),
        (
            PolishedCinnabarSlab,
            115.5,
            ResourceFall(ResourceSound::Cinnabar),
        ),
        (
            CinnabarBrickWall,
            116.5,
            ResourceFall(ResourceSound::Cinnabar),
        ),
        (Sulfur, 116., ResourceFall(ResourceSound::Sulfur)),
        (
            UpperSulfurBrickStairs,
            116.,
            ResourceFall(ResourceSound::Sulfur),
        ),
        (
            PolishedSulfurWall,
            116.5,
            ResourceFall(ResourceSound::Sulfur),
        ),
        (
            ChiseledSoulshale,
            116.,
            ResourceFall(ResourceSound::ChiseledSoulshale),
        ),
        (
            ChiseledPackedIce,
            116.,
            ResourceFall(ResourceSound::PackedIce),
        ),
        (
            PackedIceBrickSlab,
            115.5,
            ResourceFall(ResourceSound::PackedIce),
        ),
        (PackedIce, 116., ResourceFall(ResourceSound::PackedIce)),
        (BlueIce, 116., ResourceFall(ResourceSound::BlueIce)),
        (SnowBricks, 116., ResourceFall(ResourceSound::Snow)),
        (SnowBrickWall, 116.5, ResourceFall(ResourceSound::Snow)),
        (DriedKelpBlock, 116., ResourceFall(ResourceSound::Grass)),
        (HayBlock, 116., ResourceFall(ResourceSound::Grass)),
        (HayBlockX, 116., ResourceFall(ResourceSound::Grass)),
        (HayBlockZ, 116., ResourceFall(ResourceSound::Grass)),
        (
            LitPoweredWaxedWeatheredCopperBulb,
            116.,
            CopperFall(rustcraft_voxel::CopperSound::Bulb),
        ),
        (CopperChain, 116., ChainFall),
        (ExposedCopperChainX, 115.625, ChainFall),
        (WaxedOxidizedCopperChainZ, 115.625, ChainFall),
    ] {
        let feet = [15.5, top, -0.5];
        w.set(15, 115, -1, b);
        w.set(15, 116, -1, Air);
        w.set(15, 117, -1, Air);
        let damaging = if b.is_hay_bale() { 8. } else { 4. };
        for distance in [2., damaging - 0.125, damaging] {
            let mut life = Life::default();
            let mut actor = Explorer {
                last_height: Some(top + distance),
                ..Default::default()
            };
            life.tick_survival(&mut w, &mut actor, feet, Descent::default(), true);
            life.tick_survival(&mut w, &mut actor, feet, Descent::default(), false);
            let mut heard = life.machines.audible_devices(life.time, feet);
            if distance == damaging {
                let event = heard
                    .next()
                    .unwrap_or_else(|| panic!("missing landing on {b:?}"));
                assert_eq!(event.at, [15, 115, -1]);
                assert_eq!(event.sound, sound);
            }
            assert_eq!(heard.next(), None);
        }
    }
}

#[test]
fn landing_sounds_match_copper_or_supporting_hardware_and_never_the_writing_surface() {
    use rustcraft_voxel::{
        Block,
        machines::DeviceSound,
        signs::{Board, Mount},
        wood,
    };
    let mut surfaces = Vec::new();
    for k in wood::ALL {
        for mount in [
            Mount::Post,
            Mount::Wall,
            Mount::Parallel,
            Mount::Converging,
            Mount::Bracket,
        ] {
            let b = Board {
                kind: k.meta,
                mount,
                rotation: 4,
                wet: false,
            }
            .block()
            .unwrap();
            let sound = (mount == Mount::Bracket).then_some(DeviceSound::BeamFall(k.sound));
            surfaces.push((b, 116., sound));
        }
    }
    use rustcraft_voxel::CopperSound;
    for &b in Block::ALL {
        let sound = match b {
            Block::CopperOre | Block::RawCopperBlock => CopperSound::Stone,
            Block::DeepslateCopperOre => CopperSound::Deepslate,
            _ if b.launch_id() == 219 => CopperSound::Copper,
            _ => continue,
        };
        surfaces.push((b, 116., Some(DeviceSound::CopperFall(sound))));
    }
    for b in [Block::IronChainX, Block::IronChain, Block::IronChainZ] {
        let y = if b == Block::IronChain { 116. } else { 115.625 };
        surfaces.push((b, y, Some(DeviceSound::ChainFall)));
    }
    check_landings(surfaces);
}

#[test]
fn reef_only_solid_corals_make_a_landing_sound() {
    use rustcraft_voxel::{Block, machines::DeviceSound};
    let poses = Block::ALL.iter().copied().filter(|b| b.coral().is_some());
    check_landings(poses.map(|b| {
        let cue = (b.launch_id() == 216).then_some(DeviceSound::CoralFall(b.variant() < 5));
        (b, 116., cue)
    }));
}

#[cfg(test)]
fn check_landings(
    surfaces: impl IntoIterator<
        Item = (
            rustcraft_voxel::Block,
            f32,
            Option<rustcraft_voxel::machines::DeviceSound>,
        ),
    >,
) {
    use rustcraft_voxel::{Block, player::Descent};
    let mut w = World::new(31);
    let mut life = Life::default();
    for (i, (b, y, expected)) in surfaces.into_iter().enumerate() {
        let feet = [15.5, y, -0.5];
        let mut actor = Explorer::default();
        life.time = 100 * (i as u64 + 1);
        w.set(15, 115, -1, b);
        w.set(15, 116, -1, Block::Air);
        w.set(15, 117, -1, Block::Air);
        actor.last_height = Some(119.);
        life.tick_survival(&mut w, &mut actor, feet, Descent::default(), true);
        life.tick_survival(&mut w, &mut actor, feet, Descent::default(), false);
        let mut events = life.machines.audible_devices(life.time, feet);
        let event = events.next();
        assert_eq!(event.map(|e| e.sound), expected, "{b:?}");
        assert!(events.next().is_none());
        if let Some(e) = event {
            assert_eq!(e.at, [15, 115, -1]);
            assert_eq!(e.sound.volume(), 0.5);
            assert_eq!(e.sound.pitch(12), 0.75);
        }
    }
}

#[test]
fn copper_shape_landings_use_the_actual_surface_and_do_not_double_play_underwater() {
    use rustcraft_voxel::{Block, CopperSound, machines::DeviceSound, player::Descent};
    let mut w = World::new(31);
    let mut life = Life::default();
    let mut count = [0; 11];
    for &block in Block::ALL
        .iter()
        .filter(|b| matches!(b.launch_id(), 220 | 221 | 224..=229))
    {
        let horizontal = block.rod_facing().is_some_and(|f| f[1] == 0);
        let y = if horizontal {
            115.625
        } else if block.is_lower_slab() {
            115.5
        } else {
            116.
        };
        let feet = if block.copper_fixture().is_some() {
            let p = rustcraft_voxel::shape::at(block, [Block::Air; 4], true).parts()[0];
            let mid = |i: usize| f32::from(p.min[i] + p.max[i]) / 32.;
            [15. + mid(0), 115. + f32::from(p.max[1]) / 16., -1. + mid(2)]
        } else {
            [15.5, y, -0.5]
        };
        let y = feet[1];
        let submerged = y < 116. && block.is_waterlogged();
        count[match block.launch_id() {
            220 => 0,
            221 => 1 + usize::from(submerged),
            224 => 3 + usize::from(submerged),
            225 => 5,
            226 => 6,
            227 => 7,
            228 => 8,
            229 => 9 + usize::from(submerged),
            _ => unreachable!(),
        }] += 1;
        w.set(15, 115, -1, block);
        w.set(15, 116, -1, Block::Air);
        w.set(15, 117, -1, Block::Air);
        assert_eq!(rustcraft_voxel::player::support(&mut w, feet), Some(block));
        for drop in [0.75, 1., 4.] {
            let mut actor = Explorer::default();
            life.time += 100;
            actor.last_height = Some(y + drop);
            life.tick_survival(&mut w, &mut actor, feet, Descent::default(), true);
            life.tick_survival(&mut w, &mut actor, feet, Descent::default(), false);
            let mut contacts = life.machines.audible_devices(life.time, feet);
            let event = contacts.next();
            // Preserve the shared device-contact threshold for all materials.
            let sound = if block.launch_id() == 227 {
                CopperSound::Grate
            } else {
                CopperSound::Copper
            };
            let expected = (!submerged && drop >= 1.).then_some(DeviceSound::CopperFall(sound));
            assert_eq!(event.map(|e| e.sound), expected, "{block:?} {drop}");
            assert!(contacts.next().is_none());
            if let Some(hit) = event {
                assert_eq!(hit.at, [15, 115, -1]);
                assert_eq!(hit.sound.volume(), 0.5);
                assert_eq!(hit.sound.pitch(12), 0.75);
            }
        }
    }
    assert_eq!(count, [16, 128, 64, 32, 8, 128, 16, 16, 512, 448, 64]);
}

#[test]
fn drowning_uses_general_protection_without_fire_protection_or_wear() {
    use rustcraft_voxel::{Block, Generator, player::Descent};
    let mut world = World::with_generator(42, Generator::Tall);
    world.set(8, -36, 8, Block::Stone);
    for y in [-35, -34] {
        world.set(8, y, 8, Block::Water);
    }
    for (spell, expected) in [(0, 18.32), (1, 18.)] {
        let mut actor = Explorer::default();
        let mut boots = crate::Stack::one(313);
        let mut spells = boots.spells();
        spells.add(spell, 4);
        boots.enchant(spells);
        actor.gear.armor[3] = Some(boots);
        actor.vitals.air = -19;
        Life::default().tick_survival(
            &mut world,
            &mut actor,
            [8.5, -35., 8.5],
            Descent::default(),
            false,
        );
        assert!((actor.vitals.exact_health() - expected).abs() < 1e-5);
        assert_eq!(actor.gear.armor[3], Some(boots));
        assert_eq!(
            serde_json::to_value(&actor.vitals).unwrap()["exhaustion"],
            0.
        );
    }
}

#[test]
fn currents_replenish_air_and_heat_respects_contact_and_sneaking() {
    use rustcraft_voxel::{Block::*, Generator, player::Descent};
    let mut world = World::with_generator(42, Generator::Tall);
    let mut life = Life::default();
    let feet = [8.5, -35., 8.5];
    for (floor, body, sneaking, health) in [
        (MagmaBlock, BubbleColumnDown, false, 19),
        (MagmaBlock, BubbleColumnDown, true, 20),
        (SoulSand, BubbleColumn, false, 20),
        (SoulSoil, Water, false, 20),
        (SoulSoil, SoulFire, false, 18),
        (MagmaBlock, Air, false, 19),
    ] {
        world.set(8, -36, 8, floor);
        world.set(8, -35, 8, body);
        world.set(8, -34, 8, if body.is_water() { body } else { Air });
        let mut actor = Explorer::default();
        actor.vitals.air = 100;
        life.tick_survival(
            &mut world,
            &mut actor,
            feet,
            Descent {
                sneaking,
                ..Default::default()
            },
            false,
        );
        assert_eq!(actor.vitals.air, if body == Water { 99 } else { 300 });
        assert_eq!(actor.vitals.health, health, "{floor:?} {body:?} {sneaking}");
        assert_eq!(actor.vitals.fire_ticks > 0, body == SoulFire);
    }
}

#[test]
fn recovery_bearing_follows_the_bearer_and_only_the_last_fatal_location() {
    use crate::travel::Dimension::{Nether, Overworld};
    let mut life = Life::default();
    let mut actor = Explorer::default();
    assert_eq!(actor.journey.recovery_target(), None);
    let mut previous = serde_json::to_value(&actor.journey).unwrap();
    previous.as_object_mut().unwrap().remove("last_death");
    actor.journey = serde_json::from_value(previous).unwrap();
    actor.journey.teleported(Nether);
    actor.vitals.health = 0;
    life.drop_on_death(&mut actor, [-1.25, 71.2, 16.75]);
    let mut actor: Explorer = serde_json::from_slice(&serde_json::to_vec(&actor).unwrap()).unwrap();
    assert_eq!(actor.journey.recovery_target(), Some([-2, 71, 16]));
    assert_eq!(Explorer::default().journey.recovery_target(), None);
    actor.journey.teleported(Overworld);
    assert_eq!(actor.journey.recovery_target(), None);
    actor.vitals.health = 0;
    life.drop_on_death(&mut actor, [8.5, 77., -0.25]);
    assert_eq!(actor.journey.recovery_target(), Some([8, 77, -1]));
    actor.journey.teleported(Nether);
    assert_eq!(actor.journey.recovery_target(), None);
}
