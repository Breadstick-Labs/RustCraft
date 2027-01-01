//! A carried parrot has one identity and one storage location. Removing
//! the world body keeps every projectile, vehicle and area effect from
//! treating the bird as a second target inside the player's hit box.
use super::*;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(in crate::life::wildlife) struct Perch {
    #[serde(deserialize_with = "Entity::restore_nested")]
    bird: Entity,
    owner: u64,
    left: bool,
    settled: u64,
    peak: f32,
    health: u8,
    struck: bool,
    gaze: Point,
    effects: splash::Suspended,
    withering: [u16; 3],
    echo: Option<(u8, u64)>,
}

fn overlap(e: &Entity, p: Observer) -> bool {
    (e.at[0] - p.feet[0]).abs() < 0.55
        && (e.at[2] - p.feet[2]).abs() < 0.55
        && e.at[1] < p.eye[1] + 0.18
        && e.at[1] + 0.9 > p.feet[1]
}

fn unsafe_perch(w: &World, p: Observer) -> bool {
    if p.swimming || p.sleep.is_some() {
        return true;
    }
    // A foot can enter a pool while the center of the actor is still dry.
    let [x, y, z] = p.feet;
    let [x0, y0, z0] = cell([x - 0.299, y + 0.001, z - 0.299]);
    let [x1, y1, z1] = cell([
        x + 0.299,
        y + if p.quiet { 1.499 } else { 1.799 },
        z + 0.299,
    ]);
    (x0..=x1).any(|x| {
        (z0..=z1).any(|z| {
            (y0..=y1).any(|y| {
                w.loaded_block([x, y, z]).is_some_and(|b| {
                    b.is_water()
                        || b.is_fire()
                        || matches!(b, Block::Lava | Block::FlowingLava | Block::PowderSnow)
                })
            })
        })
    })
}

impl Perch {
    fn occupied(&mut self, w: &World, p: Observer, now: u64) -> bool {
        let fell = self.peak - p.feet[1] > 0.5;
        let damaged = p.health < self.health || p.struck && !self.struck;
        self.bird.at = p.feet;
        self.gaze = p.gaze;
        self.peak = if p.grounded {
            p.feet[1]
        } else {
            self.peak.max(p.feet[1])
        };
        self.health = p.health;
        self.struck = p.struck;
        // Departures, death and mount transitions have no grace period.
        if !p.active || p.ride_or_flight {
            return false;
        }
        if now.saturating_sub(self.settled) <= 20 {
            return true;
        }
        if fell {
            // The owner is descending past the bird. Spread the left and
            // right birds beside the shoulders instead of pushing both
            // through the wearer's face. Don't enter a wall or a hazard.
            let [x, _, z] = perch_offset(self.left, p.gaze[0].atan2(-p.gaze[2]));
            let mut side = p;
            side.feet[0] += x * 1.25;
            side.feet[2] += z * 1.25;
            let [width, height, _] = Creature::Parrot.species().dimensions(false);
            let at = above(side.feet, 0.45);
            if !unsafe_perch(w, side) && terrain::loaded_space(w, at, width * 0.5, height) {
                self.bird.at = side.feet;
            }
            return false;
        }
        !(damaged || unsafe_perch(w, p))
    }

    fn view(&self, now: u64) -> ActorView {
        let [x, y, z] = self.gaze;
        let yaw = x.atan2(-z);
        let pitch = y.atan2(x.hypot(z));
        let mut e = self.bird.as_view();
        let shift = perch_offset(self.left, yaw);
        e.at = std::array::from_fn(|i| e.at[i] + shift[i]);
        let call = self
            .echo
            .filter(|(_, until)| now < *until)
            .and_then(|(code, _)| ParrotCall::decode(code));
        e.with_mob_pose(MobSignal::Rest, yaw, pitch, false)
            .with_companion_pose(true, false)
            .with_parrot_pose(false, Some(self.left), call)
    }
}

fn perch_offset(left: bool, yaw: f32) -> Point {
    let side = if left { -0.4 } else { 0.4 };
    [yaw.cos() * side, 1.32, yaw.sin() * side]
}

impl ActorView {
    /// Estimate the wearer's feet from a visible bird and its quantized yaw.
    /// This is for camera occlusion only. It does not identify the player.
    pub fn parrot_carrier_position(&self) -> Option<Point> {
        let shift = perch_offset(self.parrot_shoulder()?, self.aim_yaw()?);
        Some(std::array::from_fn(|i| self.at[i] - shift[i]))
    }
}

impl Life {
    pub(in crate::life) fn perched_birds(&self) -> impl Iterator<Item = &Entity> {
        self.families.shoulders.iter().map(|p| &p.bird)
    }

    pub(in crate::life) fn shoulder_ids(&self) -> impl Iterator<Item = u64> + '_ {
        self.perched_birds().map(|bird| bird.id)
    }

    pub(in crate::life) fn shoulder_views(
        &self,
        feet: Point,
    ) -> impl Iterator<Item = ActorView> + '_ {
        self.families
            .shoulders
            .iter()
            .filter(move |p| dist(p.bird.at, feet) < 96. * 96.)
            .map(|p| p.view(self.time))
    }

    pub(in crate::life) fn valid_shoulders(&self) -> bool {
        if self.families.shoulders.is_empty() {
            return true;
        }
        let mut slots = BTreeSet::new();
        let mut ids = BTreeSet::new();
        self.families.shoulders.iter().all(|p| {
            let e = &p.bird;
            e.id != 0
                && e.id <= self.next_id
                && ids.insert(e.id)
                && slots.insert((p.owner, p.left))
                && matches!(e.body, Body::Creature(Creature::Parrot))
                && e.health > 0
                && e.at.iter().all(|n| n.is_finite())
                && p.gaze.iter().all(|n| n.is_finite())
                && p.peak.is_finite()
                && p.effects.valid()
                && p.withering.into_iter().all(|n| n <= 800)
                && p.echo
                    .is_none_or(|(code, _)| ParrotCall::decode(code).is_some())
                && !self.passengers.contains_key(&e.id)
                && !self.environment.owner.contains_key(&e.id)
                && !self.brains.contains_key(&e.id)
                && !self.environment.sitting.contains(&e.id)
                && !self
                    .leads
                    .iter()
                    .any(|l| l.holds(e.id) || l.resident_holder() == Some(e.id))
        }) && !self.entities.iter().any(|e| ids.contains(&e.id))
            && !self.lodged_arrows.iter().any(|s| ids.contains(&s.arrow.id))
    }

    fn leave_perch(&mut self, p: Perch) {
        let mut e = p.bird;
        let id = e.id;
        // A fall can leave a bird beside the owner. Transfers use the
        // owner's column, including in ordinary two-block openings.
        e.at = above(e.at, 0.45);
        self.environment.owner.insert(id, p.owner);
        self.alchemy.resume_creature(id, p.effects);
        for (timer, duration) in [
            &mut self.flowers.mobs,
            &mut self.flowers.struck_mobs,
            &mut self.flowers.skull_mobs,
        ]
        .into_iter()
        .zip(p.withering)
        {
            if duration != 0 {
                timer.expose(id, self.time, duration.into());
            }
        }
        self.entities.push(e);
    }

    pub(in crate::life) fn release_shoulders(&mut self, owner: u64, feet: Point) {
        if self.families.shoulders.is_empty() {
            return;
        }
        for mut perch in std::mem::take(&mut self.families.shoulders) {
            if perch.owner == owner {
                perch.bird.at = feet;
                self.leave_perch(perch);
            } else {
                self.families.shoulders.push(perch);
            }
        }
    }

    fn perch_bird(&mut self, bird: Entity, wearer: Observer, left: bool) {
        let id = bird.id;
        let echo = self
            .brains
            .remove(&id)
            .and_then(|b| b.bird)
            .and_then(|b| b.echo);
        self.environment.owner.remove(&id);
        self.creature_recovery.remove(&id);
        self.affection.remove(&id);
        self.wild_since.remove(&id);
        let withering = [
            self.flowers.mobs.pause(id, self.time),
            self.flowers.struck_mobs.pause(id, self.time),
            self.flowers.skull_mobs.pause(id, self.time),
        ];
        // Both slots share the last boarding time.
        for p in &mut self.families.shoulders {
            if p.owner == wearer.owner {
                p.settled = self.time;
            }
        }
        self.families.shoulders.push(Perch {
            bird: Entity {
                actor: Actor {
                    at: wearer.feet,
                    ..bird.actor
                },
                ..bird
            },
            owner: wearer.owner,
            left,
            settled: self.time,
            peak: wearer.feet[1],
            health: wearer.health,
            struck: wearer.struck,
            gaze: wearer.gaze,
            effects: self.alchemy.suspend_creature(id),
            withering,
            echo,
        });
    }

    pub(in crate::life::wildlife) fn shoulder_step(&mut self, w: &World, players: &[Observer]) {
        let mut taken = BTreeSet::new();
        for mut p in std::mem::take(&mut self.families.shoulders) {
            if let Some(&owner) = players
                .iter()
                .find(|a| !a.position_only && a.owner == p.owner)
                && p.occupied(w, owner, self.time)
            {
                taken.insert((p.owner, p.left));
                self.families.shoulders.push(p);
            } else {
                self.leave_perch(p);
            }
        }
        if self.environment.owner.is_empty() || players.is_empty() {
            return;
        }
        // Resolve simultaneous landings by stable ID, before movement can
        // change the order of the animal vector or a missile sees the bird.
        let mut arrivals = Vec::new();
        for (index, e) in self.entities.iter().enumerate() {
            if !matches!(e.body, Body::Creature(Creature::Parrot))
                || e.health == 0
                || self.environment.sitting.contains(&e.id)
                || self.passengers.contains_key(&e.id)
                || self.burning.contains_key(&e.id)
                || self.brains.get(&e.id).is_none_or(|b| {
                    b.bird.as_ref().is_none_or(|p| p.ready < 100)
                        || b.fleeing_danger()
                        || b.alarm.is_some_and(|a| a.until > self.time)
                })
                || self
                    .leads
                    .iter()
                    .any(|l| l.holds(e.id) || l.resident_holder() == Some(e.id))
            {
                continue;
            }
            if let Some(&id) = self.environment.owner.get(&e.id)
                && let Some(&owner) = players
                    .iter()
                    .find(|a| a.owner == id && !a.position_only && a.active)
                && !owner.ride_or_flight
                && !owner.struck
                && overlap(e, owner)
                && !unsafe_perch(w, owner)
            {
                arrivals.push((e.id, index, owner));
            }
        }
        if arrivals.is_empty() {
            return;
        }
        arrivals.sort_unstable_by_key(|a| a.0);
        let mut remove = BTreeSet::new();
        for (id, index, owner) in arrivals {
            if let Some(left) = [true, false]
                .into_iter()
                .find(|&left| taken.insert((owner.owner, left)))
            {
                self.perch_bird(self.entities[index].clone(), owner, left);
                remove.insert(id);
            }
        }
        if !remove.is_empty() {
            self.entities.retain(|e| !remove.contains(&e.id));
        }
    }

    pub(in crate::life::wildlife) fn shoulder_calls(
        &mut self,
        mobs: &[(usize, Mob)],
        players: &[Observer],
    ) {
        for i in 0..self.families.shoulders.len() {
            let p = &self.families.shoulders[i];
            let draw = mix(self.time ^ mix(p.bird.id));
            // Shoulder ambient attempts occur twice as often as free flight.
            if draw.is_multiple_of(400)
                && p.echo.is_none_or(|(_, until)| until < self.time)
                && let Some(carrier) = players
                    .iter()
                    .find(|a| a.owner == p.owner && !a.position_only)
                && let Some(call) = self.imitation(
                    p.bird.at,
                    [0.3, if carrier.quiet { 1.5 } else { 1.8 }],
                    mobs,
                    draw,
                )
            {
                self.families.shoulders[i].echo = Some((call, self.time + 8));
            }
        }
    }
}
