//! Use one fixed controller step for solo, host, agents and prediction.
//! Only authoritative callers spend the resulting effort.
use super::{Explorer, Life, Player, Ride, Station, World};
use crate::progress::Mode;
use rustcraft_voxel::player::Stride;

pub const PHYSICS_HZ: f32 = 60.;

#[derive(Default)]
pub struct Effort {
    pub sprint: bool,
    stride: Stride,
}

impl Life {
    // Guard contacts and avatar snapshots can precede the next hand
    // command. Interrupt an existing draw the moment the driver takes the
    // oars, even if no ReleaseWeapon has arrived.
    pub(super) fn occupy_oars(&self, actor: &mut Explorer) -> bool {
        if actor.craft_ticket().is_some_and(|t| self.fleet.rowing(t)) {
            actor.weapon = None;
            actor.weapon_pose = None;
            return true;
        }
        false
    }

    /// Solo can queue a short tap between world ticks. The host supplies
    /// one sample per tick. Prediction never advances the fleet.
    pub fn control_carts(
        &mut self,
        actor: &mut Explorer,
        player: &Player,
        [side, forward]: [f32; 2],
    ) {
        if self.fleet.views().next().is_none()
            || actor.station != Station::Closed
            || actor.vitals.health == 0
            || actor.interaction.resting()
            || actor.journey.ending == crate::encounter::Ending::Reading
        {
            return;
        }
        match actor.mount {
            Some(Ride::Craft(ticket))
                if self.fleet.rider_kind(ticket).is_some_and(|k| k.boat()) =>
            {
                self.fleet.control_boat(ticket, [side, forward], self.time);
                self.occupy_oars(actor);
            }
            _ if [side, forward] == [0.; 2] => {}
            Some(Ride::Craft(ticket))
                if self.fleet.rider_kind(ticket)
                    == Some(rustcraft_voxel::vehicles::VehicleKind::Cart) =>
            {
                let (sin, cos) = player.yaw.sin_cos();
                let direction = [sin * forward + cos * side, 0., -cos * forward + sin * side];
                self.fleet.steer(ticket, direction, true, self.time);
            }
            None if !actor.flying
                && player.grounded()
                && let Some(from) = actor.last_position =>
            {
                self.fleet.push_carts(from, player.feet);
            }
            _ => {}
        }
    }
}

impl Explorer {
    /// A Shulker hit refreshes the duration without stacking lift.
    pub fn levitate(&mut self, ticks: u16) {
        self.apply(crate::alchemy::Dose {
            effect: crate::alchemy::Effect::Levitation,
            ticks,
            amplifier: 0,
            splash: false,
        });
    }

    pub(super) fn protected_from_falls(&self) -> bool {
        use crate::alchemy::Effect;
        self.gear.active(Effect::SlowFalling).is_some()
            || self.gear.active(Effect::Levitation).is_some()
    }

    /// The local camera and the authoritative controller use the same eligibility.
    pub fn sprinting(&self, requested: bool, forward: f32, descend: bool) -> bool {
        if self
            .gear
            .active(crate::alchemy::Effect::Blindness)
            .is_some()
        {
            return false;
        }
        if self.mode == Mode::Creative && self.flying {
            requested
                && forward > 0.
                && self.mount.is_none()
                && !self.interaction.resting()
                && self.station == Station::Closed
        } else {
            self.running(requested, forward, descend)
        }
    }

    pub fn move_player(
        &self,
        w: &mut World,
        player: &mut Player,
        direction: [f32; 2],
        jump: bool,
        descend: bool,
        run: bool,
    ) -> Effort {
        const DT: f32 = 1. / PHYSICS_HZ;
        if self.mount.is_some() {
            return Effort::default();
        }
        // An open station takes the controls, but it cannot hold an
        // explorer in midair or cancel a current, descent or landing.
        let (direction, jump, descend, run) = if self.station == Station::Closed {
            (direction, jump, descend, run)
        } else {
            ([0., 0.], false, false, false)
        };
        player.sneaking = descend && !self.flying;
        if self.interaction.resting() {
            player.settle(w, DT);
            return Effort::default();
        }
        let sprint = self.sprinting(run, direction[1], descend);
        if self.mode == Mode::Creative && self.flying {
            player.fly_with_sprint(
                w,
                direction.into(),
                f32::from(jump) - f32::from(descend),
                sprint,
                DT,
            );
            return Effort {
                sprint,
                ..Effort::default()
            };
        }
        use crate::alchemy::Effect;
        // A sprint stroke normally covers 2.8 * 1.3 m/s. Change only
        // horizontal travel in the same water volume as the controller.
        let mut speed = self.movement_speed(sprint);
        if self.gear.active(Effect::DolphinsGrace).is_some()
            && rustcraft_voxel::player::contact(w, player.feet).swimming()
        {
            speed *= 9.8 / (2.8 * 1.3);
        }
        let control = rustcraft_voxel::player::Motion {
            speed,
            sprint,
            jump_speed: (8.3 + 2. * f32::from(self.gear.jump_level()))
                * (1. - f32::from(self.gear.frost()) / 280.),
            slow_falling: self.gear.active(Effect::SlowFalling).is_some(),
            levitating: self.gear.active(Effect::Levitation).is_some(),
            weaving: self.gear.active(Effect::Weaving).is_some(),
            leather_boots: self.gear.armor[3].is_some_and(|s| s.id == 301 && s.valid()),
        };
        let stride = player.step_with_motion(w, direction.into(), jump, DT, control);
        Effort { sprint, stride }
    }
}

impl Effort {
    pub fn apply(self, actor: &mut Explorer) {
        actor.sprint_swim = self.sprint && self.stride.swim > 0.;
        actor.sprinting_now = self.sprint;
        if self.stride.jumped {
            actor.journal.jumps = actor.journal.jumps.saturating_add(1);
        }
        if actor.mode == Mode::Creative {
            return;
        }
        let mut cost = self.stride.swim * 0.01;
        if self.sprint {
            cost += self.stride.ground * 0.1;
        }
        if self.stride.jumped {
            cost += if self.sprint { 0.2 } else { 0.05 };
        }
        actor.vitals.exhaust(cost);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Stack, alchemy::Effect};
    use rustcraft_voxel::Block;

    fn platform() -> (World, Player) {
        let mut world = World::new(42);
        world.set(8, 109, 8, Block::Stone);
        for y in 110..126 {
            world.set(8, y, 8, Block::Air);
        }
        let mut player = Player::new(42);
        player.relocate([8.5, 110., 8.5]);
        (world, player)
    }

    fn tick(life: &mut Life, world: &mut World, actor: &mut Explorer, player: &mut Player) {
        for _ in 0..3 {
            actor
                .move_player(world, player, [0.; 2], false, false, false)
                .apply(actor);
        }
        life.time += 1;
        life.tick_avatar(world, actor, player, false);
    }

    #[test]
    fn levitation_lifts_for_ten_seconds_then_falls_from_the_new_peak() {
        let (mut world, mut player) = platform();
        let mut life = Life::default();
        let mut actor = Explorer::default();
        actor.levitate(200);
        actor.levitate(10);
        assert_eq!(actor.condition_label().as_deref(), Some("Levitation 10s"));
        for t in 1..=200 {
            tick(&mut life, &mut world, &mut actor, &mut player);
            assert_eq!(
                actor.gear.active(Effect::Levitation),
                (t < 200).then_some(0)
            );
            if t == 100 {
                let save = serde_json::to_vec(&(actor, player)).unwrap();
                (actor, player) = serde_json::from_slice(&save).unwrap();
                assert_eq!(actor.condition_label().as_deref(), Some("Levitation 5s"));
            }
        }
        assert!((118.8..119.).contains(&player.feet[1]), "{:?}", player.feet);
        assert_eq!(actor.vitals.health, 20);
        for _ in 0..24 {
            tick(&mut life, &mut world, &mut actor, &mut player);
            if player.grounded() {
                break;
            }
        }
        assert_eq!(player.feet[1], 110.);
        assert_eq!(actor.vitals.health, 15);
    }

    #[test]
    fn levitation_respects_headroom_refresh_milk_and_death() {
        let (mut world, mut player) = platform();
        let mut actor = Explorer::default();
        let mut life = Life::default();
        world.set(8, 113, 8, Block::Stone);
        actor.levitate(60);
        for _ in 0..50 {
            tick(&mut life, &mut world, &mut actor, &mut player);
        }
        assert!((111.19..=111.201).contains(&player.feet[1]));
        actor.levitate(200);
        assert_eq!(actor.gear.effects.len(), 1);
        assert_eq!(actor.gear.effects[0].ticks, 200);
        world.set(8, 113, 8, Block::Air);
        tick(&mut life, &mut world, &mut actor, &mut player);
        assert!(player.feet[1] > 111.2);
        actor.pack.items.belt[0] = Some(Stack::one(335));
        actor.consume_meal(0, 335, 42);
        assert_eq!(actor.condition_label(), None);
        actor.levitate(200);
        assert!(life.hit_player(&mut actor, player.feet, 40, true));
        actor.levitate(200);
        assert_eq!(actor.condition_label(), None);
    }

    #[test]
    fn levitation_protects_last_tick_touchdown_and_loads_older_gear() {
        let (mut world, mut player) = platform();
        let mut life = Life::default();
        let mut old = serde_json::to_value(Explorer::default()).unwrap();
        old["gear"].as_object_mut().unwrap().remove("effects");
        let mut actor: Explorer = serde_json::from_value(old).unwrap();
        assert!(actor.gear.effects.is_empty());
        player.relocate([8.5, 119.5, 8.5]);
        for _ in 0..17 {
            tick(&mut life, &mut world, &mut actor, &mut player);
        }
        assert!(!player.grounded());
        assert_eq!(actor.melee_damage(4), 6);
        actor.levitate(1);
        assert_eq!(actor.melee_damage(4), 4);
        tick(&mut life, &mut world, &mut actor, &mut player);
        assert!(player.grounded(), "{:?}", player.feet);
        assert_eq!(actor.condition_label(), None);
        assert_eq!(actor.vitals.health, 20);
    }

    #[test]
    fn levitation_keeps_fluid_flight_mount_and_pack_controls() {
        let (mut world, player) = platform();
        let mut actor = Explorer::default();
        actor.levitate(200);
        for block in [Block::Water, Block::Lava] {
            world.set(8, 110, 8, block);
            let mut body = player;
            actor.move_player(&mut world, &mut body, [0.; 2], false, false, false);
            assert_eq!(body.feet, player.feet);
        }
        world.set(8, 110, 8, Block::Air);
        actor.mode = Mode::Creative;
        actor.flying = true;
        let mut body = player;
        actor.move_player(&mut world, &mut body, [0.; 2], false, false, false);
        assert_eq!(body.feet, player.feet);
        actor.flying = false;
        actor.mode = Mode::Survival;
        actor.mount = Some(Ride::Pig(5));
        actor.move_player(&mut world, &mut body, [0.; 2], false, false, false);
        assert_eq!(body.feet, player.feet);
        actor.mount = None;
        actor.station = Station::Pack;
        actor.move_player(&mut world, &mut body, [0., 1.], false, false, false);
        assert!(body.feet[1] > player.feet[1]);
        assert_eq!(body.feet[2], player.feet[2]);
    }
}
