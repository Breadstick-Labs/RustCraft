//! Amphibians keep age, health, a custom name and applicable delays in
//! their water bucket. A new release receives a fresh entity ID.
use super::*;
use Creature::{Axolotl, Frog};
use std::collections::BTreeMap;

impl Mob {
    pub(super) fn feigning(self) -> bool {
        self.kind == Axolotl && self.feigning
    }

    pub(super) fn amphibian(self) -> bool {
        self.kind == Axolotl || self.kind == Frog && self.young
    }

    // Probe both sides of a seam before a detailed collision test. The
    // center of a small swimmer can still be in the previous chunk.
    pub(super) fn loaded_footprint(self, w: &World, [x, y, z]: Point) -> bool {
        let r = self.radius();
        [x - r, x + r].into_iter().all(|x| {
            [z - r, z + r]
                .into_iter()
                .all(|z| w.loaded_block(cell([x, y, z])).is_some())
        })
    }
}

impl Families {
    /// Capture the victim of the final blow before wildlife chooses its next
    /// target. A previous hit, an abandoned pursuit and a wild projectile
    /// have no claim. Only the player who owns the hit can collect it.
    pub(in crate::life) fn assist(
        &mut self,
        brains: &BTreeMap<u64, Brain>,
        victim: &Entity,
        owner: u64,
        now: u64,
    ) {
        let (Body::Creature(kind) | Body::Young(kind)) = victim.body else {
            return;
        };
        if victim.health != 0
            || !(passive_prey(kind, matches!(victim.body, Body::Young(_)))
                || matches!(
                    kind,
                    Creature::Drowned | Creature::Guardian | Creature::ElderGuardian
                ))
        {
            return;
        }
        for (&id, b) in brains {
            if b.kind == Axolotl
                && !b.feigning()
                && b.plan.goal == Goal::Pursue
                && b.plan.until >= now
                && b.plan.until <= now.saturating_add(1)
                && b.plan.focus == Some(brain::Focus::Creature(victim.id))
            {
                self.assists
                    .entry(owner)
                    .or_default()
                    .insert(id, now.saturating_add(1));
            }
        }
    }
}

impl Life {
    pub(in crate::life) fn pond_support(&mut self, owner: u64, [x, y, z]: Point) -> usize {
        let Some(hunters) = self.families.assists.remove(&owner) else {
            return 0;
        };
        self.entities
            .iter()
            .filter(|e| {
                if e.health == 0
                    || !hunters.get(&e.id).is_some_and(|end| *end >= self.time)
                    || !matches!(e.body, Body::Creature(Axolotl) | Body::Young(Axolotl))
                {
                    return false;
                }
                // Intersect both body boxes, including the smaller juvenile. This
                // is an expansion on each axis, not a spherical sight check.
                let [width, height, _] = Axolotl
                    .species()
                    .dimensions(matches!(e.body, Body::Young(_)));
                let reach = 20. + 0.3 + width * 0.5;
                (e.at[0] - x).abs() < reach
                    && (e.at[2] - z).abs() < reach
                    && y < e.at[1] + height + 20.
                    && e.at[1] < y + 1.8 + 20.
            })
            .count()
    }

    pub(super) fn pond_baby_site(&self, w: &mut World, young: Mob) -> Option<Point> {
        let [x, y, z] = young.at;
        // Diagonally aligned shells can cover the center and all four
        // adjacent cells. Keep the usual water and clearance checks.
        let corners = [[1., 1.], [-1., 1.], [1., -1.], [-1., -1.]];
        [[0., 0.], [0., 1.], [0., -1.], [1., 0.], [-1., 0.]]
            .into_iter()
            .chain(
                corners
                    .into_iter()
                    .filter(|_| young.kind == Creature::Nautilus),
            )
            .map(|[dx, dz]| [x + dx, y, z + dz])
            .find(|&p| {
                young.loaded_footprint(w, p)
                    && w.loaded_block(cell(p)).is_some_and(terrain::water)
                    && terrain::fits(w, young, p)
                    && clear_line(w, young.at, p)
                    && self.room_for_young(Mob { at: p, ..young })
            })
    }
}

impl Brain {
    pub(in crate::life) fn feigning(&self) -> bool {
        self.kind == Axolotl && self.play_dead.is_some_and(|t| t > 0)
    }

    pub(in crate::life) fn splash_air(&mut self) {
        if self.kind == Axolotl
            && let Some(spent) = self.pond_air
        {
            self.pond_air = spent.checked_sub(1800).filter(|s| *s != 0);
        }
    }

    // Injury by an attacker only. No roll for heat, air loss, a missed
    // attack, an existing recovery, or a killing blow. A projectile may
    // arrive before the first turn so the brain is created on demand.
    pub(in crate::life) fn axolotl_impact(
        brains: &mut BTreeMap<u64, Self>,
        w: &World,
        e: &Entity,
        now: u64,
        damage: u16,
    ) -> bool {
        if !matches!(e.body, Body::Creature(Axolotl) | Body::Young(Axolotl))
            || damage == 0
            || damage >= e.health
            || !w.loaded_block(cell(e.at)).is_some_and(terrain::water)
            || brains.get(&e.id).is_some_and(Self::feigning)
        {
            return false;
        }
        let roll = mix(w.seed() ^ e.id.rotate_left(29) ^ now);
        if !roll.is_multiple_of(3) || e.health >= 7 && (roll >> 8) % 3 >= u64::from(damage) {
            return false;
        }
        let Some(mut me) = e.collision_body() else {
            return false;
        };
        me.id = e.id;
        let b = brains.entry(e.id).or_insert_with(|| Self::new(me, now));
        b.play_dead = Some(200);
        b.strike = None;
        b.plan = Plan::wait(Goal::Rest, e.at);
        b.navigation.clear_route();
        true
    }

    pub(super) fn pond_turn(
        &mut self,
        w: &mut World,
        e: &mut Entity,
        s: &Senses,
        wet: bool,
        rain: bool,
        resting: bool,
    ) {
        if wet || rain {
            self.pond_air = None;
        } else {
            let spent = self.pond_air.get_or_insert(0);
            *spent = spent.saturating_add(1);
            let supply = if self.kind == Axolotl { 6000 } else { 300 };
            if *spent >= supply + 20 {
                e.health = e.health.saturating_sub(2);
                *spent = supply;
            }
        }
        if let Some(t) = self.play_dead.take()
            && t > 1
        {
            self.play_dead = Some(t - 1);
            self.plan = Plan::wait(Goal::Rest, e.at);
            let lower = above(e.at, -0.08);
            if wet
                && w.loaded_block(cell(lower)).is_some_and(terrain::water)
                && s.me.loaded_footprint(w, lower)
                && terrain::fits(w, s.me, lower)
            {
                self.plan = Plan::go(Goal::Rest, lower, 0.08).within(0.);
            }
            return;
        }
        self.plan = self.pond_plan(w, s, wet, resting);
    }

    fn pond_plan(&self, w: &mut World, s: &Senses, wet: bool, resting: bool) -> Plan {
        if !wet {
            return self.bank(w, s);
        }
        if let Some(mate) = s.mate {
            return herd::court(s.me, mate);
        }
        if let Some(p) = s.closest_player(10., |p| {
            p.offers(|s| self.kind.accepts_food_stack(s) && s.valid())
        }) {
            return Plan::go(Goal::Follow, p.feet, 0.10).within(2.5_f32.next_down());
        }
        if self.kind == Axolotl {
            let visible = |w: &mut World, m: &Mob| {
                w.loaded_block(cell(m.at)).is_some_and(terrain::water)
                    && clear_line(
                        w,
                        above(s.me.at, s.me.eye_height()),
                        above(m.at, m.eye_height() * 0.75),
                    )
            };
            // A passive kill never delays defense against a hostile.
            let range = 8f32.next_up();
            let target = s
                .closest(range, |m| {
                    matches!(
                        m.kind,
                        Creature::Drowned | Creature::Guardian | Creature::ElderGuardian
                    ) && visible(w, m)
                })
                .or_else(|| {
                    (!resting)
                        .then(|| {
                            s.closest(range, |m| passive_prey(m.kind, m.young) && visible(w, m))
                        })
                        .flatten()
                });
            if let Some(prey) = target {
                // A dormant chunk must not keep a combat claim indefinitely.
                return herd::chase(prey, 0.13).until(s.now.saturating_add(1));
            }
        }
        if self.kind == Axolotl
            && s.me.young
            && let Some(adult) = s.closest(16., |m| m.kind == Axolotl && !m.young)
            && dist(adult.at, s.me.at) > 4.
        {
            return Plan::go(Goal::Follow, adult.at, 0.09).within(1.4);
        }
        self.squid(w, s)
    }

    fn bank(&self, w: &World, s: &Senses) -> Plan {
        let pool = |p: Cell| {
            let [x, y, z] = p;
            w.loaded_block(p).is_some_and(terrain::water)
                && (self.kind != Axolotl
                    || [y - 1, y + 1]
                        .into_iter()
                        .any(|h| w.loaded_block([x, h, z]).is_some_and(terrain::water)))
        };
        // Retry a failed search once a second. Never hydrate a new column
        // just to check if there might be water there.
        if self.plan.until > s.now
            && (self.plan.goal == Goal::Shelter && pool(cell(self.plan.destination))
                || self.plan.goal == Goal::Rest && self.plan.until != u64::MAX)
        {
            return self.plan;
        }
        let [x, y, z] = cell(s.me.at);
        let reach = if self.kind == Axolotl { 16 } else { 8 };
        for d in 1..=reach {
            for n in -d..d {
                for [dx, dz] in [[d, n], [-n, d], [-d, -n], [n, -d]] {
                    if dx * dx + dz * dz > reach * reach {
                        continue;
                    }
                    for h in [y, y - 1, y + 1] {
                        let p = [x + dx, h, z + dz];
                        if pool(p) {
                            return Plan::go(Goal::Shelter, center(p), 0.065).until(s.now + 40);
                        }
                    }
                }
            }
        }
        Plan::wait(Goal::Rest, s.me.at).until(s.now + 20)
    }
}

pub(super) fn passive_prey(kind: Creature, young: bool) -> bool {
    kind.fish() || matches!(kind, Creature::Squid | Creature::GlowSquid) || kind == Frog && young
}

/// The complete stored occupant. The display on a named bucket carries
/// only a projection. Release always reads the original library record.
#[derive(Clone, Copy)]
pub(crate) struct Specimen {
    pub(crate) body: Body,
    pub(crate) health: u16,
    pub(crate) coat: u8,
    pub(crate) age: u32,
    pub(crate) locked: bool,
    pub(crate) breeding: u64,
    pub(crate) hunting: u64,
}

impl Stack {
    pub(crate) fn pond_component(self) -> Option<crate::Components> {
        let (display, ticket) = if self.is_named_pond() {
            (
                self.pond_display(),
                Some(crate::PayloadId::read(self.pond_ticket()?)?),
            )
        } else {
            (self, None)
        };
        let animal = display.stored_amphibian()?;
        Some(crate::Components::Pond {
            coat: animal.coat,
            young: matches!(animal.body, Body::Young(_)),
            health: animal.health,
            ticket,
        })
    }

    // 0..2 coat, 3..6 missing health, 7..21 age, 22 locked,
    // 23..35 breeding delay, 36..47 time before hunting passive prey.
    // Axolotl age counts down from a day. Tadpole age counts up from
    // zero so that an unmarked bucket yields a newly hatched tadpole.
    pub(crate) fn stored_amphibian(self) -> Option<Specimen> {
        let Stack { id, meta, count } = self;
        if count != 1 || meta >> 48 != 0 {
            return None;
        }
        let coat = (meta & 7) as u8;
        let damage = ((meta >> 3) & 15) as u16;
        let ticks = (meta >> 7) & 32767;
        let locked = meta & (1 << 22) != 0;
        let breeding = (meta >> 23) & 8191;
        let hunting = meta >> 36;
        let (body, max, age) = match id {
            524 if coat <= 4 && ticks <= DAY && breeding <= 6000 && hunting <= 2400 => {
                if ticks == 0 {
                    if locked {
                        return None;
                    }
                    (Body::Creature(Axolotl), 14, 0)
                } else {
                    if breeding != 0 {
                        return None;
                    }
                    (Body::Young(Axolotl), 14, DAY - ticks)
                }
            }
            525 if coat == 0 && ticks < DAY && breeding == 0 && hunting == 0 => {
                (Body::Young(Frog), 6, ticks)
            }
            _ => return None,
        };
        if damage >= max || locked && age != 0 {
            return None;
        }
        Some(Specimen {
            body,
            health: max - damage,
            coat,
            age: age as u32,
            locked,
            breeding,
            hunting,
        })
    }
}

impl Explorer {
    // Creative retains the original bucket. Reserve space for a captured
    // animal before issuing its name ticket and removing the live animal.
    pub(super) fn can_store_named_bucket(&self) -> bool {
        self.mode != crate::progress::Mode::Creative
            || self
                .pack
                .items
                .belt
                .iter()
                .chain(&self.pack.items.bag)
                .any(Option::is_none)
    }
}

impl Specimen {
    pub(crate) fn bucket(self) -> Option<Stack> {
        let Self {
            body,
            health,
            coat,
            age,
            locked,
            breeding,
            hunting,
        } = self;
        // A young body that grew into insufficient space is still a juvenile.
        // Retry maturation on the first tick after it is released.
        let age = u64::from(age).min(DAY - 1);
        let (item, max, ticks, coat) = match body {
            Body::Creature(Axolotl) => (524, 14, 0, coat),
            Body::Young(Axolotl) => (524, 14, DAY - age, coat),
            Body::Young(Frog) => (525, 6, age, 0),
            _ => return None,
        };
        if health == 0 || health > max || coat > 4 || breeding > 6000 || hunting > 2400 {
            return None;
        }
        let bucket = Stack {
            meta: u64::from(coat)
                | u64::from(max - health) << 3
                | ticks << 7
                | u64::from(locked) << 22
                | breeding << 23
                | hunting << 36,
            ..Stack::one(item)
        };
        bucket.valid().then_some(bucket)
    }
}

impl Life {
    // Capture and issue the unique name together. Leave a named animal
    // intact if the pack is full in Creative or no more tickets can be issued.
    pub(super) fn carry_bucket_name(
        &mut self,
        w: &World,
        actor: &Explorer,
        id: u64,
        bucket: Stack,
    ) -> Option<Stack> {
        let Some(name) = self.names.get(&id) else {
            return Some(bucket);
        };
        if !actor.can_store_named_bucket() {
            return None;
        }
        let named = self.library.seal_pond(w, bucket, TagName::new(name)?)?;
        self.names.remove(&id);
        Some(named)
    }

    pub(in crate::life) fn capture_pond(
        &mut self,
        w: &World,
        actor: &mut Explorer,
        slot: usize,
        index: usize,
    ) -> bool {
        if actor.held(slot) != Some(Stack::one(326)) {
            return false;
        }
        let e = &self.entities[index];
        if !matches!(
            e.body,
            Body::Creature(Axolotl) | Body::Young(Axolotl | Frog)
        ) {
            return false;
        }
        let id = e.id;
        let delay =
            |until: Option<&u64>| until.copied().unwrap_or_default().saturating_sub(self.time);
        let occupant = Specimen {
            body: e.body,
            health: e.health,
            coat: e.form.coat(),
            age: e.age,
            locked: self.flowers.locked(id),
            breeding: delay(self.environment.cooldown.get(&id)),
            hunting: delay(self.families.hunt_pause.get(&id)),
        };
        let Some(bucket) = occupant.bucket() else {
            return true;
        };
        let Some(bucket) = self.carry_bucket_name(w, actor, id, bucket) else {
            return true;
        };
        self.unclip_resident(id);
        self.wild_since.remove(&id);
        self.families.forget(id);
        self.families.hunt_pause.remove(&id);
        self.flowers.growth.remove(&id);
        self.affection.remove(&id);
        self.environment.cooldown.remove(&id);
        self.environment.love.remove(&id);
        self.brains.remove(&id);
        self.burning.remove(&id);
        self.creature_recovery.remove(&id);
        self.alchemy.clear_creature(id);
        self.entities.remove(index);
        if actor.mode == crate::progress::Mode::Creative {
            actor.pack.items.insert(bucket);
        } else {
            *actor.held_mut(slot) = Some(bucket);
        }
        actor.achieve(if matches!(occupant.body, Body::Young(Frog)) {
            crate::progress::Goal::TadpoleBucket
        } else {
            crate::progress::Goal::AxolotlBucket
        });
        actor.journal.use_item(326);
        actor.interaction.tell(Feedback::DrewWater, self.time);
        true
    }

    pub(in crate::life) fn release_pond(
        &mut self,
        w: &mut World,
        p: Cell,
        bucket: Stack,
    ) -> Option<u16> {
        let stored = if bucket.is_named_pond() {
            self.library.pond(bucket)?.bucket
        } else {
            bucket
        };
        let s = stored.stored_amphibian()?;
        let feet = [p[0] as f32 + 0.5, p[1] as f32, p[2] as f32 + 0.5];
        let kind = if bucket.id == 524 { Axolotl } else { Frog };
        let mob = Mob::unowned(kind, feet, matches!(s.body, Body::Young(_)));
        let block = w.loaded_block(p)?;
        if !self.spawn_room(w, mob) {
            return None;
        }
        if block != Block::Water {
            self.use_bucket(w, p, 326)?;
        }
        self.entity(feet, s.body, s.health);
        let e = self.entities.last_mut().unwrap();
        e.paint(s.coat);
        e.age = s.age;
        if s.locked {
            self.flowers.restore_lock(e.id);
        }
        if s.breeding != 0 {
            self.environment
                .cooldown
                .insert(e.id, self.time.saturating_add(s.breeding));
        }
        if s.hunting != 0 {
            self.families
                .hunt_pause
                .insert(e.id, self.time.saturating_add(s.hunting));
        }
        if let Some(packed) = self.library.take_pond(bucket) {
            self.names.insert(e.id, packed.name.to_string());
        }
        Some(325)
    }
}
