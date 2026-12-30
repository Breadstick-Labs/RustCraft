use super::*;
mod charge;
mod pose;
pub(in crate::life) use charge::{Contacts, Impact};
use charge::{Drive, Victim};
pub use pose::{DISENGAGED, EXPIRED, FIRST_TIRED, LAST_TIRED, hand_pose};

#[derive(Clone, Copy)]
pub struct Tier {
    pub damage: u8,
    pub period: u8,
    pub(super) delay: u8,
    unseat_until: u16,
    push_until: u16,
    damage_until: u16,
    unseat_speed: f32,
    multiplier: f32,
}

pub fn profile(id: u16) -> Option<Tier> {
    let (damage, period, delay, unseat_until, push_until, damage_until, unseat_speed, multiplier) =
        match id {
            533 => (1, 13, 15, 100, 200, 300, 14., 0.7),
            534 => (2, 15, 14, 90, 180, 275, 13., 0.82),
            535 => (2, 17, 13, 80, 165, 250, 12., 0.82),
            536 => (3, 19, 12, 50, 135, 225, 11., 0.95),
            537 => (1, 19, 14, 70, 170, 275, 13., 0.7),
            538 => (4, 21, 10, 60, 130, 200, 10., 1.075),
            539 => (5, 23, 8, 50, 110, 175, 9., 1.2),
            _ => return None,
        };
    Some(Tier {
        damage,
        period,
        delay,
        unseat_until,
        push_until,
        damage_until,
        unseat_speed,
        multiplier,
    })
}

impl Tier {
    pub(in crate::life) fn mob_duration(self) -> u16 {
        u16::from(self.delay) + self.damage_until
    }

    pub(in crate::life) fn mob_active(self, held: u16) -> bool {
        held > u16::from(self.delay) && held <= self.mob_duration()
    }

    // The creature thresholds are one fifth of the player's. Damage still
    // uses the full closing velocity, with the attacker's own base power.
    pub(in crate::life) fn mob_hit(
        self,
        held: u16,
        power: u8,
        speed: f32,
        relative: f32,
    ) -> Option<Impact> {
        if !self.mob_active(held) {
            return None;
        }
        // The first active frame tests the zero-based kinetic windows.
        let age = held - u16::from(self.delay) - 1;
        let push = age <= self.push_until && speed >= 5.1 * 0.2;
        let unseat = age <= self.unseat_until && speed >= self.unseat_speed * 0.2;
        let damage = if speed >= 0. && relative >= 4.6 * 0.2 {
            power.saturating_add((relative * self.multiplier) as u8)
        } else {
            0
        };
        (damage > 0 || push || unseat).then_some(Impact {
            damage,
            push,
            unseat,
        })
    }
}

pub(in crate::life) fn mob_reaches(
    w: &mut World,
    eye: Point,
    dir: Point,
    feet: Point,
    radius: f32,
    height: f32,
) -> bool {
    // Check each candidate to its own front face. Probing an empty
    // extension behind the last body could load another column.
    SpearRay {
        eye,
        dir,
        min: 1.,
        limit: 2.25,
    }
    .distance(w, feet, radius, height)
    .is_some_and(|d| arrows::contact(w, eye, dir.map(|v| v * d)).is_none())
}

/// Both the short blind spot and maximum reach clip the segment before
/// testing bodies. A large target can straddle either end of the segment.
struct SpearRay {
    eye: Point,
    dir: Point,
    min: f32,
    limit: f32,
}

impl SpearRay {
    fn new(w: &mut World, eye: Point, dir: Point, creative: bool) -> Self {
        let reach = if creative { 6.5 } else { 4.5 };
        let limit =
            arrows::contact(w, eye, dir.map(|v| v * reach)).map_or(reach, |h| reach * h.fraction);
        Self {
            eye,
            dir,
            min: 2.,
            limit,
        }
    }

    fn distance(&self, w: &mut World, feet: Point, radius: f32, height: f32) -> Option<f32> {
        if let Some(hit) = interval(
            self.eye, self.dir, feet, radius, height, self.min, self.limit,
        ) && hit < self.limit
        {
            return Some(hit);
        }
        // A glancing hit can enter the outer margin, but starting in it
        // cannot shorten the blind spot or reach through a solid face.
        let mut expanded = feet;
        expanded[1] -= 0.125;
        let hit = interval(
            self.eye,
            self.dir,
            expanded,
            radius + 0.125,
            height + 0.25,
            self.min,
            self.limit,
        )?;
        if hit <= self.min {
            return None;
        }
        let to_body = std::array::from_fn(|i| {
            let delta = feet[i] - self.eye[i];
            let (lo, hi) = if i == 1 {
                (delta, delta + height)
            } else {
                (delta - radius, delta + radius)
            };
            (self.dir[i] * hit).clamp(lo, hi)
        });
        arrows::contact(w, self.eye, to_body)
            .is_none()
            .then_some(hit)
    }
}

// Boat seats have different tickets even when both refer to one boat.
// Fleet IDs and animal IDs are separate namespaces.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Vehicle {
    Animal(u64),
    Craft(u64),
}

impl Vehicle {
    fn of(life: &Life, ride: Option<Ride>) -> Option<Self> {
        Some(match ride? {
            Ride::Horse(id) | Ride::Pig(id) => {
                // A grown Strider can still be riding its parent. Valid
                // jockey links never chain to a third animal.
                let root = life
                    .jockeys
                    .iter()
                    .find(|j| j.rider == id)
                    .map_or(id, |j| j.mount);
                Self::Animal(root)
            }
            Ride::Craft(ticket) => Self::Craft(life.fleet.rider_view(ticket)?.id),
            Ride::Cushion(_) => return None,
        })
    }

    fn carries(self, life: &Life, id: u64) -> bool {
        match self {
            Self::Animal(mount) => {
                id == mount
                    || life
                        .jockeys
                        .iter()
                        .any(|j| j.mount == mount && j.rider == id)
                    || life
                        .horses
                        .get(&mount)
                        .is_some_and(|h| h.jockey == Some(id))
            }
            Self::Craft(_) => {
                let ride = life.passengers.get(&id).copied().map(Ride::Craft);
                Self::of(life, ride) == Some(self)
            }
        }
    }
}

/// The host tests other players against the same unobstructed segment
/// and weapon that struck the mobs, even on the final use of a spear.
pub struct Thrust {
    owner: u64,
    vehicle: Option<Vehicle>,
    mob_contacts: usize,
    lunge: u8,
    hand: Hand,
    ray: SpearRay,
    drive: Option<Drive>,
    damage: u8,
    knock: f32,
    slot: usize,
}

impl Thrust {
    pub fn hit_peer(
        &self,
        life: &mut Life,
        w: &mut World,
        defender: &mut Explorer,
        player: &mut Player,
    ) -> bool {
        if !life.rules.pvp
            || defender.vitals.health == 0
            || self
                .vehicle
                .is_some_and(|v| Vehicle::of(life, defender.mount) == Some(v))
            || self
                .ray
                .distance(w, player.feet, 0.3, player.height())
                .is_none()
        {
            return false;
        }
        let mut dismounted = false;
        let (damage, push) = if let Some(drive) = self.drive {
            let motion = life.spear_motion(defender, Some(player));
            let Some(hit) = drive.contact(life, Victim::Peer(defender.owner), motion) else {
                return false;
            };
            if hit.unseat
                && let Some(ride) = defender.mount.take()
            {
                life.release_ride_in(w, ride, defender.owner);
                defender.reset_fall();
                dismounted = true;
            }
            (hit.damage_with(self.damage), hit.push)
        } else {
            (self.damage, true)
        };
        defender.select_hand(player.slot);
        let hurt = damage > 0
            && defender.mode != crate::progress::Mode::Creative
            && !defender.guard_against(
                life.time,
                self.ray.dir,
                damage,
                Combatant::Player(self.owner),
            )
            && life.hit_player_from(defender, player.feet, damage, false, Some(self.owner));
        if hurt && defender.vitals.health > 0 {
            life.defend_player(defender.owner, self.owner, player.feet);
        }
        // Guard and immunity can absorb the injury, but do not prevent
        // the separate impulse or the spear's contact cost.
        if push && defender.vitals.health > 0 {
            let distance = self.knock * defender.gear.knockback_scale();
            player.knockback(w, self.ray.dir.map(|v| v * distance).into());
        }
        if (hurt || push || dismounted)
            && let Some(drive) = self.drive
        {
            drive.affected(life, Victim::Peer(defender.owner));
        }
        true
    }

    /// Resolve a jab once, after every intersected body has charged wear.
    /// A spear broken by contact cannot propel its user. A miss still can.
    pub fn finish(self, actor: &mut Explorer, tick: u64, peers: usize, body: &mut Player) {
        self.spend(actor, tick, peers);
        if self.drive.is_some() {
            return;
        }
        let contacts = self.mob_contacts + peers;
        let level = if actor.pack.items.belt[self.slot].is_some() {
            self.lunge
        } else {
            0
        };
        if level > 0 || (contacts > 0 && actor.mount.is_none()) {
            body.lunge(self.ray.dir, level, contacts);
        }
        if level == 0 {
            return;
        }
        if actor.mode != crate::progress::Mode::Creative {
            crate::wear_on_hit(
                actor.stack_in_mut(self.hand, self.slot),
                wear_seed(tick, contacts),
            );
            actor.vitals.exhaust(4. * f32::from(self.lunge));
        }
        actor.interaction.last_sound = Some((tick, ActionSound::Lunge));
    }

    fn spend(&self, actor: &mut Explorer, tick: u64, contacts: usize) {
        if actor.mode != crate::progress::Mode::Creative {
            // Mob contacts are resolved first, followed by peers and then
            // Lunge. Each durability point has its own Unbreaking roll.
            for index in self.mob_contacts..self.mob_contacts + contacts {
                crate::wear_on_hit(
                    actor.stack_in_mut(self.hand, self.slot),
                    wear_seed(tick, index),
                );
                actor.vitals.exhaust(0.1);
            }
            if actor.stack_in(self.hand, self.slot).is_none() {
                actor.weapon = None;
                actor.weapon_pose = None;
            }
        }
    }
}

fn wear_seed(tick: u64, point: usize) -> u64 {
    tick.wrapping_add((point as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15))
}

impl Life {
    pub(in crate::life) fn thrust(
        &mut self,
        w: &mut World,
        actor: &mut Explorer,
        aim: Aim,
        player: Option<&Player>,
        tier: Tier,
    ) -> Option<Thrust> {
        use rustcraft_voxel::machines::PressureBody;
        actor.reset_mining();
        let hand = actor.weapon.map_or(Hand::Main, |u| u.hand);
        let held = actor.stack_in(hand, aim.slot)?;
        let spells = held.spells();
        // The displayed copper period rounds to 17, but its floating
        // point attack delay is just above 17 at the full-charge gate.
        let ready = u64::from(tier.period) + u64::from(held.id == 535);
        let drive = if actor.weapon.is_some() {
            Some(Drive::start(self, actor, aim, player, tier)?)
        } else if actor
            .attack_elapsed(self.time)
            .is_some_and(|elapsed| elapsed < ready)
        {
            return None;
        } else {
            None
        };
        let eye = player.map_or([aim.feet[0], aim.feet[1] + 1.62, aim.feet[2]], |p| {
            p.eye().to_array()
        });
        let creative = actor.mode == crate::progress::Mode::Creative;
        let ray = SpearRay::new(w, eye, aim.direction, creative);
        let vehicle = Vehicle::of(self, actor.mount);
        let mut hits: Vec<_> = self
            .entities
            .iter()
            .filter_map(|e| {
                if e.health == 0 || vehicle.is_some_and(|v| v.carries(self, e.id)) {
                    return None;
                }
                let PressureBody::Creature { radius, height } = e.pressure_body() else {
                    return None;
                };
                ray.distance(w, e.at, radius, height).map(|d| (d, e.id))
            })
            .collect();
        hits.sort_unstable_by(|(a, i), (b, j)| a.total_cmp(b).then(i.cmp(j)));
        // A single thrust can kill both. As in the wildlife death pass, settle
        // the rider while the link still exists. Leave unrelated contacts in place.
        if hits.len() > 1 {
            for seat in &self.jockeys {
                if let Some(m) = hits.iter().position(|&(_, id)| id == seat.mount)
                    && let Some(r) = hits.iter().position(|&(_, id)| id == seat.rider)
                    && m < r
                    && self.entities.iter().any(|e| {
                        e.id == seat.mount
                            && matches!(
                                e.body,
                                Body::Creature(Creature::ZombieHorse | Creature::CamelHusk)
                            )
                    })
                {
                    hits.swap(m, r);
                }
            }
        }
        let level = spells.level(crate::enchant::LUNGE);
        let lunge = if drive.is_none()
            && level > 0
            && actor.mount.is_none()
            && (actor.mode == crate::progress::Mode::Creative || actor.vitals.sprint_allowed())
            && !rustcraft_voxel::player::contact(w, aim.feet).water
        {
            level
        } else {
            0
        };
        let mut thrust = Thrust {
            owner: actor.owner,
            vehicle,
            lunge,
            mob_contacts: 0,
            hand,
            ray,
            drive,
            damage: if drive.is_some() {
                spells.level(16)
            } else {
                actor.contact_damage(held.id, self.time, spells.level(16), false)
            },
            knock: 0.4 + f32::from(spells.level(19)),
            slot: aim.slot,
        };
        let mut contacts = 0;
        for (_, id) in hits {
            // A lethal strike may swap the next victim into the vacated slot.
            if let Some(i) = self.entities.iter().position(|e| e.id == id) {
                let hit = if let Some(drive) = drive {
                    let motion = self.spear_contacts.mob(&self.entities[i]);
                    let Some(hit) = drive.contact(self, Victim::Mob(id), motion) else {
                        continue;
                    };
                    Some(hit)
                } else {
                    None
                };
                if self.attack_with(w, aim, held.id, actor, i, hit)
                    && let Some(drive) = drive
                {
                    drive.affected(self, Victim::Mob(id));
                }
                contacts += 1;
            }
        }
        thrust.spend(actor, self.time, contacts);
        thrust.mob_contacts = contacts;
        if drive.is_none() {
            actor.record_attack(self.time);
        }
        Some(thrust)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn thrust(w: &mut World, life: &mut Life, user: &mut Explorer) {
        let (s, c) = 10_f32.to_radians().sin_cos();
        let aim = Aim {
            feet: [7.5, 112., 4.5],
            direction: [0., -s, c],
            slot: 0,
            can_place: false,
            hit: None,
        };
        life.act(w, user, aim, false, Some(Command::Attack));
    }

    #[test]
    fn spear_wear_rolls_continue_across_mobs_peers_and_lunge() {
        let mut w = World::new(77);
        for z in 4..=12 {
            for y in 112..=114 {
                w.set(7, y, z, Block::Air);
            }
        }
        let (s, c) = 10_f32.to_radians().sin_cos();
        let aim = Aim {
            feet: [7.5, 112., 4.5],
            direction: [0., -s, c],
            slot: 0,
            can_place: false,
            hit: None,
        };
        let mut spear = Stack::one(536);
        let mut spells = crate::enchant::Enchantments::default();
        spells.add(crate::enchant::LUNGE, 3);
        spells.add(34, 3);
        spear.enchant(spells);
        let mut bins = [0; 4];
        for tick in 0..256 {
            let mut wear = [0; 3];
            for (mobs, damage) in wear.iter_mut().enumerate() {
                let mut p = Player::new(77);
                p.relocate(aim.feet);
                let mut a = Explorer::default();
                a.pack.items.belt[0] = Some(spear);
                let mut life = Life {
                    time: tick,
                    ..Default::default()
                };
                for i in 0..mobs {
                    life.spawn_creature([7.5, 112., 7. + i as f32], Creature::Cow);
                }
                let out =
                    life.act_from(&mut w, &mut a, aim, false, Some(Command::Attack), Some(&p));
                out.thrust.unwrap().finish(&mut a, tick, 2 - mobs, &mut p);
                *damage = a.pack.items.belt[0].unwrap().damage();
            }
            assert_eq!(wear, [wear[0]; 3]);
            bins[usize::from(wear[0])] += 1;
        }
        assert!(bins.into_iter().all(|n| n > 0), "{bins:?}");
    }

    #[test]
    fn spear_does_not_turn_a_walking_step_into_a_second_impulse() {
        let mut w = World::new(77);
        for z in 3..=12 {
            w.set(7, 111, z, Block::Stone);
            for y in 112..=114 {
                w.set(7, y, z, Block::Air);
            }
        }
        for rank in [0, 3] {
            for contacts in 0..=2 {
                for keep in [0., 1.] {
                    let mut p = Player::new(77);
                    p.relocate([7.5, 112., 4.5]);
                    p.yaw = std::f32::consts::PI;
                    p.step(&mut w, [0., 1.].into(), false, 0.05);
                    let walk = p.throw_motion()[2];
                    assert!(walk > 0.2);
                    let z = p.feet[2];
                    p.lunge([0., 0., 1.], rank, contacts);
                    p.step(&mut w, [0., keep].into(), false, 0.05);
                    let expected = walk * keep + 0.458 * f32::from(rank);
                    assert!((p.feet[2] - z - expected).abs() < 0.0001);
                }
            }
        }
    }

    #[test]
    fn spear_lunge_charges_after_contacts_but_never_after_breakage() {
        let mut w = World::new(77);
        for z in 4..=12 {
            for y in 112..=114 {
                w.set(7, y, z, Block::Air);
            }
        }
        let (s, c) = 10_f32.to_radians().sin_cos();
        let aim = Aim {
            feet: [7.5, 112., 4.5],
            direction: [0., -s, c],
            slot: 0,
            can_place: false,
            hit: None,
        };
        for n in 0..=2 {
            for remaining in [1, 2, 3, 200] {
                for food in [6, 7, 20] {
                    for rank in 0..=3 {
                        let mut life = Life::default();
                        let mut a = Explorer::default();
                        a.vitals.food = food;
                        let mut p = Player::new(77);
                        p.relocate(aim.feet);
                        p.reconcile_launch(Some([0., 5., 2.]));
                        let mut stack = Stack::one(536);
                        stack.meta = 250 - remaining;
                        let mut spells = crate::enchant::Enchantments::default();
                        spells.add(crate::enchant::LUNGE, rank);
                        stack.enchant(spells);
                        a.pack.items.belt[0] = Some(stack);
                        for i in 0..n {
                            life.spawn_creature([7.5, 112., 7. + i as f32], Creature::Cow);
                        }
                        let out = life.act_from(
                            &mut w,
                            &mut a,
                            aim,
                            false,
                            Some(Command::Attack),
                            Some(&p),
                        );
                        out.thrust.unwrap().finish(&mut a, life.time, 0, &mut p);
                        assert!(life.entities.iter().all(|e| e.health == 7));
                        let level = if food >= 7 && remaining > n { rank } else { 0 };
                        let cost = n + u64::from(level > 0);
                        assert_eq!(
                            a.pack.items.belt[0].map_or(0, |s| 250 - u64::from(s.damage())),
                            remaining.saturating_sub(cost)
                        );
                        let exhaustion = serde_json::to_value(&a.vitals).unwrap()["exhaustion"]
                            .as_f64()
                            .unwrap();
                        assert!(
                            (exhaustion - 0.1 * n as f64 - 4. * f64::from(level)).abs() < 0.0001
                        );
                        let [x, y, z] = p.launch_velocity().unwrap();
                        assert_eq!([x, y], [0., 5.]);
                        assert!(
                            (z - 2. * 0.6f32.powi(n as i32) - 9.16 * f32::from(level) * c).abs()
                                < 0.0001
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn spear_lunge_excludes_water_mounts_and_early_jabs() {
        let mut w = World::new(77);
        let aim = Aim {
            feet: [7.5, 112., 4.5],
            direction: [0., 0., 1.],
            slot: 0,
            can_place: false,
            hit: None,
        };
        for wet in [false, true] {
            w.set(7, 112, 4, if wet { Block::Water } else { Block::Air });
            for mounted in [false, true] {
                let mut l = Life::default();
                let mut a = Explorer::default();
                let mut p = Player::new(77);
                p.relocate(aim.feet);
                let mut s = Stack::one(536);
                s.meta = 3 << 19;
                a.pack.items.belt[0] = Some(s);
                if mounted {
                    a.mount = Some(Ride::Horse(2));
                }
                let fire = |l: &mut Life, w: &mut World, a: &mut Explorer, p: &Player| {
                    l.act_from(w, a, aim, false, Some(Command::Attack), Some(p))
                        .thrust
                };
                fire(&mut l, &mut w, &mut a, &p)
                    .unwrap()
                    .finish(&mut a, l.time, 0, &mut p);
                let active = !wet && !mounted;
                assert_eq!(p.launch_velocity().is_some(), active);
                assert!(fire(&mut l, &mut w, &mut a, &p).is_none());
                assert_eq!(a.pack.items.belt[0].unwrap().damage(), u16::from(active));
            }
        }
    }

    #[test]
    fn spear_transfer_checks_damage_and_count_even_without_enchantments() {
        for id in 533..=539 {
            let mut stack = Stack::one(id);
            assert!(stack.requires_block_palette());
            stack.meta = u64::from(crate::item(id).unwrap().wear - 1);
            assert!(stack.valid_for_transfer());
            stack.meta += 1;
            assert!(!stack.valid_for_transfer());
            stack.meta = 0;
            stack.count = 2;
            assert!(!stack.valid_for_transfer());
        }
    }

    #[test]
    fn jab_margin_neither_shortens_the_blind_spot_nor_penetrates_a_wall() {
        let mut w = World::new(77);
        for z in 4..=12 {
            for y in 112..=114 {
                w.set(7, y, z, Block::Air);
            }
        }
        for wall in [false, true] {
            if wall {
                w.set(7, 113, 7, Block::Stone);
            }
            let ray = SpearRay::new(&mut w, [7.5, 113.37, 4.5], [0., 0., 1.], false);
            let mut hits = |x: f32, z: f32| {
                ray.distance(&mut w, [7.5 + x, 112., 4.5 + z], 0.45, 1.4)
                    .is_some()
            };
            assert!(!hits(0., 1.549));
            assert!(hits(0., 1.551));
            assert!(hits(0., 2.50));
            assert!(!hits(0.51, 2.50));
            assert!(hits(0., 2.949));
            assert_eq!(hits(0., 2.951), !wall);
            assert_eq!(hits(0., 3.0), !wall);
            assert_eq!(hits(0., 4.95), !wall);
            assert!(hits(0.51, 2.58));
            assert_eq!(hits(0., 5.074), !wall);
            assert!(!hits(0., 5.076));
        }
    }

    #[test]
    fn jab_intersects_every_visible_body_in_the_reach_band_and_spends_per_hit() {
        let mut w = World::new(77);
        for z in 4..=12 {
            for y in 112..=114 {
                w.set(7, y, z, Block::Air);
            }
        }
        for wall in [false, true] {
            if wall {
                for y in 112..=113 {
                    w.set(7, y, 7, Block::Stone);
                }
            }
            for (id, damage) in (533..=539).zip([1, 2, 2, 3, 1, 4, 5]) {
                let mut life = Life::default();
                let mut user = Explorer::default();
                user.pack.items.belt[0] = Some(Stack::one(id));
                for distance in [0.7, 1.6, 2.1, 2.8, 3.5, 4.45, 4.9, 5., 5.1] {
                    life.spawn_creature([7.5, 112., 4.5 + distance], Creature::Cow);
                }
                thrust(&mut w, &mut life, &mut user);
                let losses: Vec<_> = life.entities.iter().map(|e| 10 - e.health).collect();
                let count = if wall { 3 } else { 7 };
                let mut expected = [0; 9];
                expected[1..=count].fill(damage);
                assert_eq!(losses, expected, "id {id}, wall {wall}");
                assert_eq!(user.pack.items.belt[0].unwrap().meta, count as u64);
            }
        }
    }

    #[test]
    fn spear_breaks_after_all_contacts_even_if_first_victim_is_immune() {
        let mut w = World::new(77);
        for z in 4..=12 {
            for y in 112..=114 {
                w.set(7, y, z, Block::Air);
            }
        }
        let mut life = Life::default();
        let mut user = Explorer::default();
        life.spawn_creature([7.5, 112., 6.5], Creature::Cow);
        user.pack.items.belt[0] = Some(Stack::one(536));
        thrust(&mut w, &mut life, &mut user);
        assert_eq!(life.entities[0].health, 7);
        user.attack_clock = Default::default();
        thrust(&mut w, &mut life, &mut user);
        assert_eq!(life.entities[0].health, 7);
        assert_eq!(user.pack.items.belt[0].unwrap().meta, 2);
        for d in [3.9, 3.5, 3., 2.5] {
            life.spawn_creature([7.5, 112., 4.5 + d], Creature::Cow);
        }
        user.pack.items.belt[0].as_mut().unwrap().meta = 249;
        user.attack_clock = Default::default();
        thrust(&mut w, &mut life, &mut user);
        assert!(life.entities.iter().all(|e| e.health == 7));
        assert_eq!(user.pack.items.belt[0], None);
    }

    #[test]
    fn jab_miss_starts_one_clock_and_premature_swings_do_not_restart_it() {
        let mut w = World::new(77);
        for z in 4..=12 {
            for y in 112..=114 {
                w.set(7, y, z, Block::Air);
            }
        }
        for (id, period) in (533..=539).zip([13, 15, 18, 19, 19, 21, 23]) {
            let mut life = Life::default();
            let mut user = Explorer::default();
            user.pack.items.belt[0] = Some(Stack::one(id));
            thrust(&mut w, &mut life, &mut user);
            life.spawn_creature([7.5, 112., 7.5], Creature::Cow);
            life.time += period - 1;
            thrust(&mut w, &mut life, &mut user);
            assert_eq!(life.entities[0].health, 10, "id {id}");
            life.time += 1;
            thrust(&mut w, &mut life, &mut user);
            assert!(life.entities[0].health < 10, "id {id}");
        }
    }
}
