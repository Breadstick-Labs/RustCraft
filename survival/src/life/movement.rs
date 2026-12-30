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
    glide: Option<rustcraft_voxel::player::Glide>,
    crawling: bool,
    soul_step: Option<super::Cell>,
}

impl Life {
    /// Refresh the temporary support surface from authoritative or visible bodies.
    /// The surface cannot outlive the next frame, teleport, or save.
    pub fn refresh_deck(
        player: &mut Player,
        entities: &[impl std::ops::Deref<Target = super::Actor>],
    ) {
        use super::{Body, Creature, horses};
        let [x, y, z] = player.feet;
        let height = horses::seat(Creature::HappyGhast);
        let deck = entities
            .iter()
            .filter_map(|e| {
                if e.health == 0 || !matches!(e.body, Body::Creature(Creature::HappyGhast)) {
                    return None;
                }
                let [cx, cy, cz] = e.at;
                let top = cy + height;
                let dx = (cx - x).abs();
                let dz = (cz - z).abs();
                // Allow an approach during the next tick. The actual collision
                // tests the player's footprint at each vertical step.
                if !(0.0..=8.).contains(&(y - top)) || dx > 4.5 || dz > 4.5 {
                    return None;
                }
                Some(([cx, top, cz], dx.max(dz), e.id))
            })
            .min_by(|(a, da, ia), (b, db, ib)| {
                (*da > 2.29)
                    .cmp(&(*db > 2.29))
                    .then_with(|| b[1].total_cmp(&a[1]))
                    .then_with(|| da.total_cmp(db))
                    .then_with(|| ia.cmp(ib))
            });
        player.set_platform(deck.map(|(at, _, _)| at), 2.);
    }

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

    /// Refresh movement eligibility from Life or the owner's current frame.
    pub fn visible_blindness(&mut self, ticks: u16) {
        self.spell_blind = ticks > 0;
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
        if self.spell_blind {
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

    /// The last point is reserved for an anvil repair, never consumed.
    pub fn has_wings(&self) -> bool {
        self.gear.armor[1].is_some_and(|s| {
            s.id == 842 && s.valid() && s.durability().is_some_and(|d| d.remaining > 1)
        })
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
            player.fold_wings();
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
            player.fold_wings();
            player.settle(w, DT);
            return Effort::default();
        }
        let sprint = self.sprinting(run, direction[1], descend);
        if self.mode == Mode::Creative && self.flying {
            player.fold_wings();
            player.fly_with_sprint(
                w,
                direction.into(),
                f32::from(jump) - f32::from(descend),
                sprint,
                DT,
            );
            return Effort {
                sprint,
                crawling: player.prone(),
                ..Effort::default()
            };
        }
        use crate::alchemy::Effect;
        if self.has_wings() && self.gear.active(Effect::Levitation).is_none() {
            if let Some(glide) = player.glide_step(
                w,
                jump,
                self.rocket_boost != 0,
                self.gear.active(Effect::SlowFalling).is_some(),
            ) {
                return Effort {
                    glide: Some(glide),
                    crawling: !glide.airborne && player.prone(),
                    ..Default::default()
                };
            }
        } else {
            player.fold_wings();
        }
        // A sprint stroke normally covers 2.8 * 1.3 m/s. Change only
        // horizontal travel in the same water volume as the controller.
        let mut speed = self.movement_speed(sprint);
        if self.gear.active(Effect::DolphinsGrace).is_some() && player.contact(w).swimming() {
            speed *= 9.8 / (2.8 * 1.3);
        }
        let soul_speed = self.gear.armor[3].map_or(0, |s| {
            if s.soul_speed_boots() > 0 && s.valid() {
                s.soul_speed_boots()
            } else {
                0
            }
        });
        let control = rustcraft_voxel::player::Motion {
            soul_speed,
            speed,
            sprint,
            jump_speed: (8.3 + 2. * f32::from(self.gear.jump_level()))
                * (1. - f32::from(self.gear.frost()) / 280.),
            slow_falling: self.gear.active(Effect::SlowFalling).is_some(),
            levitating: self.gear.active(Effect::Levitation).is_some(),
            weaving: self.gear.active(Effect::Weaving).is_some(),
            leather_boots: self.gear.armor[3].is_some_and(|s| s.id == 301 && s.valid()),
        };
        let from = player.feet;
        let stride = player.step_with_motion(w, direction.into(), jump, DT, control);
        let soul_step = (soul_speed > 0
            && player.grounded()
            && super::cell(player.feet) != super::cell(from)
            && rustcraft_voxel::player::soul_surface(w, player.feet))
        .then(|| super::cell(player.feet));
        Effort {
            sprint,
            stride,
            glide: None,
            crawling: player.prone(),
            soul_step,
        }
    }
}

impl Effort {
    pub fn apply(self, actor: &mut Explorer) {
        actor.interaction.crawling = self.crawling;
        actor.interaction.gliding = self.glide.is_some_and(|g| g.airborne) && actor.has_wings();
        actor.rocket_boost = if actor.interaction.gliding {
            actor.rocket_boost.saturating_sub(1)
        } else {
            0
        };
        actor.sprint_swim = self.sprint && self.stride.swim > 0.;
        actor.sprinting_now = self.sprint;
        if self.stride.jumped {
            actor.journal.jumps = actor.journal.jumps.saturating_add(1);
        }
        if actor.mode == Mode::Creative {
            return;
        }
        if let Some(glide) = self.glide {
            if glide.impact > 0 && actor.apply_hit(glide.impact, 2, false) {
                actor.vitals.fatal(crate::vitals::FatalHit::Fall);
            }
            if glide.wear
                && actor.has_wings()
                && let Some(wings) = actor.gear.armor[1].as_mut()
                && crate::environment::mix(actor.owner ^ actor.journal.ticks.rotate_left(17))
                    .is_multiple_of(1 + u64::from(wings.spells().level(34)))
            {
                wings.set_damage(wings.damage() + 1);
                if !actor.has_wings() {
                    actor.interaction.gliding = false;
                    actor.rocket_boost = 0;
                }
            }
            // The host simulates three strides before applying their wear.
            // Keep the low body for this stride and any already flown after
            // it. The next movement step checks clearance before standing.
            if glide.airborne && !actor.interaction.gliding {
                actor.interaction.crawling = true;
            }
        }
        if let Some([x, y, z]) = self.soul_step
            && let Some(boots) = actor.gear.armor[3]
            && boots.soul_speed_boots() > 0
        {
            // Roll once per crossed block, never during client prediction.
            use crate::environment::mix;
            let point = ((x as u64) << 32) | u64::from(z as u32);
            let draw = mix(point
                ^ actor.owner.rotate_left(13)
                ^ mix(actor.journal.ticks ^ (y as u64).rotate_left(47)));
            if draw.is_multiple_of(25)
                && super::equipment::wear::spends(boots.spells().level(34), draw)
            {
                crate::wear_tool(&mut actor.gear.armor[3], 1);
            }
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
    fn a_living_adult_ghast_holds_still_for_walkers_without_a_harness() {
        use crate::life::{Body, Creature::HappyGhast};
        let (mut world, mut player) = platform();
        let mut life = Life::default();
        life.rules.spawn_animals = false;
        life.rules.spawn_monsters = false;
        let actor = Explorer::default();
        player.relocate([8.5, 119., 8.5]);
        let base = [8.5, 115., 8.5];
        life.entity(base, Body::Young(HappyGhast), 10);
        life.entity(base, Body::Creature(HappyGhast), 20);
        life.entities[1].health = 0;
        Life::refresh_deck(&mut player, &life.entities);
        actor.move_player(&mut world, &mut player, [0.; 2], false, false, false);
        assert!(player.feet[1] < 119.);
        life.entities.clear();
        life.entity(base, Body::Creature(HappyGhast), 20);
        player.relocate([8.5, 119., 8.5]);
        for _ in 0..180 {
            Life::refresh_deck(&mut player, &life.entities);
            actor.move_player(&mut world, &mut player, [0.; 2], false, false, false);
            life.tick_players(&mut world, [(&actor, &player)]);
            assert_eq!(life.entities[0].at, base);
            assert_eq!(player.feet[1], 119.);
        }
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

#[cfg(test)]
mod gliding {
    use super::*;
    use crate::{
        Stack,
        life::{Aim, Command},
        workshop::Kind,
    };
    use rustcraft_voxel::Generator;

    #[test]
    fn equip_swap_does_not_copy_the_displaced_chestpiece_and_wings_are_not_armor() {
        for mode in [Mode::Survival, Mode::Creative] {
            let mut w = World::with_generator(31, Generator::Void);
            let mut a = Explorer {
                mode,
                ..Default::default()
            };
            let mut l = Life::default();
            let aim = Aim {
                feet: [8.5, 116., 8.5],
                direction: [1., 0., 0.],
                slot: 0,
                hit: None,
                can_place: false,
            };
            a.pack.items.belt[0] = Some(Stack::one(842));
            a.gear.armor[1] = Some(Stack::one(311));
            l.act(&mut w, &mut a, aim, false, Some(Command::Use));
            assert_eq!(a.pack.items.belt[0], Some(Stack::one(311)));
            assert!(a.has_wings());
            assert_eq!(Stack::one(842).armor_slot(), Some(1));
            assert!(!Stack::one(842).trimmable());
            a.hurt(4, 0, true);
            assert_eq!(a.gear.armor[1], Some(Stack::one(842)));
        }
    }

    #[test]
    fn a_revoked_elytra_counts_on_the_first_tick_with_actual_wear() {
        use crate::{
            life::{AchievementEdit, AchievementSelection::Only},
            progress::Goal,
        };
        let mut w = World::with_generator(31, Generator::Void);
        let mut player = Player::from_pose([8.5, 116., 8.5], 0., 0., 0);
        let mut actor = Explorer::default();
        let mut life = Life::default();
        actor.gear.armor[1] = Some(Stack::one(842));
        actor.recover_inventory_progress();
        let edit = AchievementEdit {
            grant: false,
            selection: Only(Goal::Elytra, None),
        };
        assert_eq!(edit.apply(&mut actor), Ok(1));
        for step in 0..60 {
            actor
                .move_player(&mut w, &mut player, [0.; 2], step == 0, false, false)
                .apply(&mut actor);
            if step % 3 == 2 {
                life.time += 1;
                life.tick_avatar(&mut w, &mut actor, &mut player, false);
                assert_eq!(actor.journal.has(Goal::Elytra), step == 59);
            }
        }
        assert_eq!(actor.gear.armor[1].unwrap().damage(), 1);
    }

    #[test]
    fn flight_wear_is_authoritative_and_preserves_the_last_point_for_repair() {
        for mode in [Mode::Survival, Mode::Creative] {
            let mut w = World::with_generator(31, Generator::Void);
            let mut actor = Explorer {
                mode,
                ..Default::default()
            };
            let mut player = Player::from_pose([8.5, 116., 8.5], 0., 0., 0);
            let near = Stack::checked(842, 430, 1).unwrap();
            actor.gear.armor[1] = Some(near);
            let mut predicted = player;
            for step in 0..60 {
                actor.move_player(&mut w, &mut predicted, [0.; 2], step == 0, false, false);
            }
            assert_eq!(actor.gear.armor[1], Some(near));
            for step in 0..60 {
                if step == 30 {
                    player = serde_json::from_slice(&serde_json::to_vec(&player).unwrap()).unwrap();
                    assert!(player.gliding());
                }
                actor
                    .move_player(&mut w, &mut player, [0.; 2], step == 0, false, false)
                    .apply(&mut actor);
            }
            assert_eq!(player.feet, predicted.feet);
            let worn = actor.gear.armor[1].unwrap();
            if mode == Mode::Creative {
                assert_eq!(worn, near);
                continue;
            }
            assert_eq!(worn.damage(), 431);
            assert!(!actor.has_wings());
            assert_eq!(actor.body_height(), player.height());
            assert!(actor.interaction.gesture(0).crawling);
            actor
                .move_player(&mut w, &mut player, [0.; 2], false, false, false)
                .apply(&mut actor);
            assert!(!player.gliding());
            assert_eq!(actor.body_height(), player.height());
            actor.station = Station::Workshop([2, 116, 0], Kind::Anvil);
            actor.pack.grid.slots[0] = actor.gear.armor[1].take();
            actor.pack.grid.slots[1] = Some(Stack::one(587));
            let offer = actor.workshop().unwrap();
            assert_eq!(offer.result.damage(), 323);
            assert!(offer.result.valid());
            assert_eq!(offer.levels, 1);
        }
    }

    #[test]
    fn worn_out_wings_keep_the_low_pose_through_the_remaining_host_strides() {
        let mut w = World::with_generator(31, Generator::Void);
        let mut actor = Explorer::default();
        let mut player = Player::from_pose([8.5, 116., 8.5], 0., 0., 0);
        actor.gear.armor[1] = Stack::checked(842, 430, 1);
        for step in 0..59 {
            actor
                .move_player(&mut w, &mut player, [0.; 2], step == 0, false, false)
                .apply(&mut actor);
        }
        assert!(actor.interaction.gesture(0).gliding);
        actor.rocket_boost = 12;
        let strides =
            [(); 3].map(|_| actor.move_player(&mut w, &mut player, [0.; 2], false, false, false));
        assert!(player.prone());
        for stride in strides {
            stride.apply(&mut actor);
            let pose = actor.interaction.gesture(0);
            assert!(pose.crawling && !pose.gliding);
            assert_eq!(actor.body_height(), player.height());
            assert_eq!(actor.eye_height(false), rustcraft_voxel::player::PRONE_EYE);
            assert_eq!(actor.rocket_boost, 0);
        }
        actor
            .move_player(&mut w, &mut player, [0.; 2], false, false, false)
            .apply(&mut actor);
        assert!(!player.prone() && !actor.prone());
    }

    #[test]
    fn a_low_landing_folds_the_wings_and_allows_exit_even_after_a_reload() {
        use rustcraft_voxel::{Block, player::PRONE_EYE};
        let mut world = World::with_generator(31, Generator::Void);
        for x in 0..=15 {
            world.set(x, 113, 2, Block::Stone);
            if (1..=4).contains(&x) {
                // A log roof also goes through the grown-tree recovery check.
                world.set(x, 115, 2, Block::Log);
            }
        }
        let mut actor = Explorer::default();
        actor.gear.armor[1] = Some(Stack::one(842));
        let mut player = Player::from_pose([0.5, 114.22, 2.5], std::f32::consts::FRAC_PI_2, 0., 0);
        player.reconcile_launch(Some([20., -2., 0.]));
        for tick in 0..30 {
            actor
                .move_player(&mut world, &mut player, [0.; 2], tick == 0, false, false)
                .apply(&mut actor);
            if player.grounded() {
                break;
            }
            assert!(actor.interaction.gesture(0).gliding);
            assert_eq!(actor.eye_height(false), PRONE_EYE);
        }
        assert!(player.grounded() && player.prone() && !player.gliding());
        let pose = actor.interaction.gesture(0);
        assert!(pose.crawling && !pose.gliding);
        assert!((1.0..5.).contains(&player.feet[0]));
        // The landing posture belongs to movement, even without the equipment.
        actor.gear.armor[1] = None;
        let saved = serde_json::to_vec(&(actor, player)).unwrap();
        let (mut actor, mut player): (Explorer, Player) = serde_json::from_slice(&saved).unwrap();
        assert!(!Life::default().recover_player(&mut world, &mut player));
        assert!(player.prone());
        let mut peer = Player::from_pose(player.feet, player.yaw, player.pitch, player.slot);
        assert!(peer.restore_kinematics(player.kinematics(), player.launch_velocity()));
        for _ in 0..240 {
            actor.move_player(&mut world, &mut peer, [0., 1.], false, false, false);
            actor
                .move_player(&mut world, &mut player, [0., 1.], false, false, false)
                .apply(&mut actor);
            assert_eq!(peer.feet, player.feet);
            assert_eq!(peer.eye(), player.eye());
            assert_eq!(actor.interaction.gesture(0).crawling, player.prone());
            if !player.prone() {
                break;
            }
        }
        assert!(!player.prone() && player.feet[0] >= 5.28);
        assert_eq!(actor.eye_height(false), 1.62);
        assert_eq!(world.get(2, 115, 2), Block::Log);
    }

    #[test]
    fn removing_wings_or_levitating_cancels_a_boost() {
        for unequip in [false, true] {
            let mut w = World::with_generator(31, Generator::Void);
            let mut a = Explorer::default();
            let mut p = Player::from_pose([8.5, 116., 8.5], 0., 0., 0);
            a.gear.armor[1] = Some(Stack::one(842));
            a.move_player(&mut w, &mut p, [0.; 2], true, false, false)
                .apply(&mut a);
            assert!(a.interaction.gliding);
            a.rocket_boost = 42;
            if unequip {
                a.gear.armor[1] = None;
            } else {
                a.levitate(20);
            }
            a.move_player(&mut w, &mut p, [0.; 2], false, false, false)
                .apply(&mut a);
            assert!(!p.gliding() && !a.interaction.gliding);
            assert_eq!(a.rocket_boost, 0);
        }
    }
}
