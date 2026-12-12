//! Player-specific work that runs after the shared world tick.
use super::{
    Block, Cell, Difficulty, Explorer, Life, Point, Ride, Station, Vitals, World, at, cell, dist,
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
        let eye = cell([feet[0], feet[1] + 1.62, feet[2]]);
        let material = at(world, position).launch_id();
        let wet = matches!(material, 8 | 9);
        let submerged = matches!(at(world, eye).launch_id(), 8 | 9);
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
        self.alchemy.actor(actor, feet, self.rules.pvp);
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
        if grounded && actor.mount.is_none() {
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
        actor.weapon = None;
        actor.journal.deaths = actor.journal.deaths.saturating_add(1);
        for s in actor.pack.death_drops() {
            self.drop_stack(feet, s)
        }
        for s in actor.gear.armor.iter_mut().filter_map(Option::take) {
            self.drop_stack(feet, s);
        }
        actor.gear = Default::default();
        actor.station = Station::Closed;
    }
}

impl Explorer {
    pub(super) fn respawn_at_bed_or_spawn(&mut self, world: &mut World) -> Point {
        let start = self
            .bed
            .filter(|&bed| at(world, bed).launch_id() == 26)
            .and_then(|bed| {
                [(1, 0), (-1, 0), (0, 1), (0, -1)]
                    .into_iter()
                    .find_map(|(x, z)| {
                        let position = [bed[0] + x, bed[1], bed[2] + z];
                        (at(world, [position[0], position[1] - 1, position[2]]).is_solid()
                            && at(world, position) == Block::Air
                            && at(world, [position[0], position[1] + 1, position[2]]) == Block::Air)
                            .then_some(position)
                    })
            })
            .unwrap_or_else(|| world.generator().spawn(world.seed()));
        self.vitals = Vitals::default();
        self.last_height = None;
        [
            start[0] as f32 + 0.5,
            start[1] as f32,
            start[2] as f32 + 0.5,
        ]
    }
}
