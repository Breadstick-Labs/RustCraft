//! Player-specific work that runs after the shared world tick.
use super::{
    Body, Cell, Command, Difficulty, Explorer, Life, Outcome, Point, Ride, Vitals, World, at, cell,
    dist,
};

impl Life {
    pub(super) fn record_progress(&mut self, actor: &mut Explorer, feet: Point) {
        if let Some((kills, snipe, deflected)) = self.ranged_kills.remove(&actor.owner) {
            actor.journal.kills = actor.journal.kills.saturating_add(kills);
            actor.journal.award(crate::progress::Goal::Enemy);
            if snipe {
                actor.journal.award(crate::progress::Goal::Snipe);
            }
            if deflected {
                actor.journal.award(crate::progress::Goal::ReturnFire);
            }
        }
        if let Some(Ride::Craft(ticket)) = actor.mount
            && self.fleet.rider_kind(ticket) == Some(rustcraft_voxel::vehicles::VehicleKind::Cart)
        {
            let origin = *actor.rail_origin.get_or_insert(feet);
            if (origin[0] - feet[0]).hypot(origin[2] - feet[2]) >= 1000. {
                actor.journal.award(crate::progress::Goal::Rail);
            }
        } else {
            actor.rail_origin = None;
        }
        if matches!(actor.mount, Some(Ride::Pig(_))) {
            let peak = actor.pig_peak.get_or_insert(feet[1]);
            *peak = peak.max(feet[1]);
            if *peak - feet[1] > 5. {
                actor.journal.award(crate::progress::Goal::Pig);
                *peak = feet[1];
            }
        } else {
            actor.pig_peak = None;
        }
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

    pub(super) fn tick_survival(
        &mut self,
        world: &mut World,
        actor: &mut Explorer,
        feet: Point,
        position: Cell,
        descending: bool,
    ) {
        let eye = [feet[0], feet[1] + 1.62, feet[2]];
        let material = at(world, position).launch_id();
        let wet = world.medium(feet).is_water();
        let submerged = world.medium(eye).is_water();
        let lava = matches!(material, 10 | 11);
        let before_air = actor.vitals.air;
        let fireproof = actor
            .gear
            .active(crate::alchemy::Effect::FireResistance)
            .is_some();
        if fireproof {
            actor.vitals.fire_ticks = 0;
        }
        actor.vitals.tick_with_heat(
            if actor.mode == crate::progress::Mode::Hardcore {
                Difficulty::Hard
            } else {
                self.rules.difficulty
            },
            submerged,
            wet,
            material == 51 && !fireproof,
            lava && !fireproof,
            |accepted, contact| actor.gear.reduce_damage(accepted, 1, contact),
        );
        let breath = actor.gear.armor_enchantment(5);
        if submerged
            && breath > 0
            && before_air > 0
            && !self.time.is_multiple_of(1 + u64::from(breath))
        {
            actor.vitals.air = before_air;
        }
        if actor.vitals.health == 0 {
            return;
        }
        self.alchemy.actor(actor, feet, self.rules.pvp);
        if actor.vitals.health == 0 {
            return;
        }
        self.tick_effects(actor, feet);
        if world.generator() == rustcraft_voxel::Generator::End
            && feet[1] <= -64.
            && self.time.is_multiple_of(10)
        {
            actor.vitals.hit(4);
        }
        if actor.moving {
            actor.vitals.exhaust(0.002);
        }
        let grounded = at(
            world,
            [position[0], (feet[1] - 0.06).floor() as i32, position[2]],
        )
        .is_solid();
        actor.falling = descending
            && !grounded
            && !wet
            && actor.mount.is_none()
            && at(world, position).launch_id() != 65;
        let height = actor.last_height.unwrap_or(feet[1]).max(feet[1]);
        if grounded && !wet && actor.mount.is_none() {
            let fall = (height - feet[1] - 3.).ceil().max(0.) as u8;
            if fall > 0 {
                actor.hurt(fall, 2, false)
            }
        }
        actor.last_height = Some(if grounded || wet || actor.mount.is_some() {
            feet[1]
        } else {
            height
        });
    }

    pub fn hit_player(&mut self, actor: &mut Explorer, feet: Point, damage: u8, projectile: bool) {
        if actor.mode == crate::progress::Mode::Creative || actor.vitals.health == 0 {
            return;
        }
        actor.hurt(damage, if projectile { 4 } else { 0 }, true);
        if actor.vitals.health == 0 {
            self.drop_on_death(actor, feet);
        }
    }

    pub(super) fn drop_on_death(&mut self, actor: &mut Explorer, feet: Point) {
        debug_assert_eq!(actor.vitals.health, 0);
        actor.journal.deaths = actor.journal.deaths.saturating_add(1);
        self.release_life(actor, feet);
    }

    // Draining the actual slots also makes this safe on old death-screen
    // saves with unclaimed items, without guessing at past journal counts.
    fn release_life(&mut self, actor: &mut Explorer, feet: Point) {
        for s in actor.pack.death_drops() {
            self.drop_stack(feet, s)
        }
        for s in actor.gear.armor.iter_mut().filter_map(Option::take) {
            self.drop_stack(feet, s);
        }
        self.depart(actor, feet);
        self.arrivals.remove(&actor.owner);
        for entity in &self.entities {
            if matches!(entity.body, Body::Thrown { item: 368, .. })
                && self.throwers.get(&entity.id) == Some(&actor.owner)
            {
                self.throwers.remove(&entity.id);
            }
        }
        actor.reset_life();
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
        actor.interaction = Default::default();
        if !matches!(command, Some(Command::Respawn))
            || actor.mode == crate::progress::Mode::Hardcore
        {
            return result;
        }

        self.release_life(actor, feet);
        actor.vitals = Vitals::default();
        if actor.journey.dimension != Dimension::Overworld {
            result.travel = Some(Travel {
                dest: Dimension::Overworld,
                from: cell(feet),
                return_home: true,
            });
        } else {
            result.teleport = Some(actor.home_position(world));
        }
        actor.journey.teleported(Dimension::Overworld);
        result
    }
}

impl Explorer {
    fn reset_life(&mut self) {
        self.chart.clear();
        self.gear = Default::default();
        self.poison = 0;
        self.reset_fall();
        self.last_position = None;
        self.rail_origin = None;
        self.pig_peak = None;
        self.falling = false;
        self.moving = false;
        self.jump_held = false;
        self.break_delay = 0;
        self.swing = 0;
    }
}
