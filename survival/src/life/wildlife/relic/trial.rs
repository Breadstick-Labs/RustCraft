use super::*;
use rustcraft_voxel::ChunkPos;
#[cfg(test)]
mod admission;
mod spent;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub(super) struct Wave {
    #[serde(deserialize_with = "unique_ids")]
    players: BTreeSet<u64>,
    #[serde(deserialize_with = "unique_ids")]
    living: BTreeSet<u64>,
    spawned: usize,
    next: u64,
    // Ominous waves reuse the post-victory clock until payout begins.
    cooldown: u64,
    reward: u64,
    // Existing payouts with a saved seed must finish using the original pool.
    #[serde(default)]
    potato_rewards: bool,
}

fn unique_ids<'de, D: serde::Deserializer<'de>>(d: D) -> Result<BTreeSet<u64>, D::Error> {
    let mut ids = BTreeSet::new();
    for id in Vec::<u64>::deserialize(d)? {
        if !ids.insert(id) {
            return Err(serde::de::Error::custom("duplicate trial participant"));
        }
    }
    Ok(ids)
}

impl Relics {
    pub(in crate::life) fn has_wave(&self, cell: Cell) -> bool {
        self.waves.contains_key(&cell)
    }

    pub(in crate::life::wildlife) fn trial_member(&self, id: u64) -> bool {
        self.waves.values().any(|wave| wave.living.contains(&id))
    }
}

impl Wave {
    fn valid_progress(&self, cage: Block, ominous: bool, phase: u8) -> bool {
        let remaining = self.players.len();
        if self.living.len() > self.spawned || phase != 2 && !self.living.is_empty() {
            return false;
        }
        let total = |extra| limits(cage, ominous, extra).1;
        match phase {
            2 => remaining > 0 && self.spawned <= total(remaining - 1),
            3 => remaining > 0 && self.spawned == total(remaining - 1),
            // Delivering a reward removes one player at a time. The original
            // group had at least as many members as the remaining payees.
            4 | 5 if (phase == 5) == (remaining == 0) => {
                let step = total(1) - total(0);
                self.spawned >= total(remaining.saturating_sub(1))
                    && (self.spawned - total(0)).is_multiple_of(step)
            }
            _ => false,
        }
    }
}

/// Interval, total budget and simultaneous cap. Chamber profiles differ
/// from egg configured trials, even if the occupants are the same.
fn limits(cage: Block, ominous: bool, extra: usize) -> (u64, usize, usize) {
    use Block::*;
    let total = 6 + 2 * extra;
    match cage {
        EmptySpawner => (40, total, 2 + extra),
        TrialBreezeSpawner => (20, 2 + extra, 1 + extra / 2),
        TrialBabyZombieSpawner => (20, total, 2 + extra / 2),
        TrialSlowSkeletonSpawner | TrialSlowStraySpawner | TrialSlowBoggedSpawner => {
            (160, total, 4 + 2 * extra)
        }
        TrialSpiderSpawner
        | TrialCaveSpiderSpawner
        | TrialSilverfishSpawner
        | TrialSlimeSpawner
            if ominous =>
        {
            (20, total * 2, 4 + extra / 2)
        }
        _ => (20, total, 3 + extra / 2),
    }
}

impl Relics {
    // An existing Trial Omen takes priority across the whole group. Otherwise
    // only the last eligible player converts Bad Omen, including hidden tiers.
    fn trigger_omen(&mut self, players: &[u64], now: u64) -> bool {
        let mut candidate = None;
        for owner in players {
            let Some(omen) = self.omens.get(owner) else {
                continue;
            };
            if now < omen.trial_until {
                return true;
            }
            if let Some(level) = omen.bad_level(now) {
                candidate = Some((*owner, level));
            }
        }
        let Some((owner, level)) = candidate else {
            return false;
        };
        self.omens.insert(
            owner,
            Omen {
                trial_until: now.saturating_add(18_000 * level),
                ..Omen::default()
            },
        );
        true
    }
}

impl Egg {
    // These conversions keep the original handle. A newly spawned helper,
    // offspring or split slime receives its own handle and is never enrolled.
    fn can_be_member(self, e: &Entity) -> bool {
        use Creature::*;
        let (Body::Creature(actual) | Body::Young(actual)) = e.body else {
            return false;
        };
        let kind = self.kind;
        if let Some(sizes) = self.cubes() {
            // Old cubes have an effective size for movement and splitting.
            // Trial spawners have always recorded the actual size draw.
            return actual == kind
                && matches!(e.form, Form::Cube { units } if sizes.contains(units));
        }
        // Tadpoles can mature. Infected villagers and the three Nether
        // hatchlings draw their age. A baby zombie stays young through
        // every conversion. All other trials start with an adult.
        let young = matches!(e.body, Body::Young(_));
        let possible = match SpawnSpec::from_egg(self) {
            SpawnSpec::Young(Frog) | SpawnSpec::ZombieVillager => true,
            SpawnSpec::Young(_) => young,
            SpawnSpec::Adult(Piglin | Hoglin | Zoglin) => true,
            SpawnSpec::Adult(_) => !young,
            SpawnSpec::Dragon => false,
        };
        if !possible {
            return false;
        }
        if self.infected() || kind == Villager {
            return actual == Villager
                || actual == Witch && !young
                || e.zombie_villager().is_some();
        }
        if e.zombie_villager().is_some() {
            return false;
        }
        kind == actual
            || matches!(
                (kind, actual),
                (
                    Zombie | Husk | Drowned | Frostbite,
                    Zombie | Drowned | Frostbite
                ) | (Skeleton, Stray)
                    | (Hoglin, Zoglin)
                    | (Pig | Piglin | PiglinBrute, Pigman)
                    | (Mooshroom, Cow)
            )
    }
}

impl Life {
    // Another encounter can retain its claim until its own cleanup tick,
    // even after the resident disappears. Count overlapping claims once.
    // Raid volunteers explicitly exclude living trial members.
    fn other_births(&self) -> BTreeSet<u64> {
        let mut ids = self.sentries.residents.clone();
        if let Some(mill) = &self.mill {
            ids.extend(mill.trader);
            ids.extend(mill.herd.into_iter().flatten());
        }
        // These clocks are issued with a new caravan or a Warden
        // emerging from the ground. They survive changes of name or lead.
        ids.extend(self.families.visitors.keys().copied());
        ids.extend(self.recovery.emerging.keys().copied());
        self.reserve_jockey_births(&mut ids);
        ids.extend(self.storm_residents());
        ids.extend(self.raids.members());
        ids.extend(self.brains.iter().filter_map(|(&id, brain)| {
            (brain.vex_owner().is_some() || brain.patrol.is_some()).then_some(id)
        }));
        ids
    }

    fn possible_trial_birth(&self, e: &Entity) -> bool {
        // Ordinary fish acquire an inactivity clock even in a trial.
        // Bucket release, in contrast, creates a new handle. A chicken
        // can acquire the same clock by accepting a rider after birth.
        let origin_fits = if let Some(fish) = self.swimmers.get(&e.id) {
            fish.wild()
        } else {
            !self.wild_since.contains_key(&e.id)
                || matches!(e.body, Body::Creature(Creature::Chicken))
        };
        // Ocelots learn trust during play, but foxes inherit it from
        // their parents. A fox can still remember them after growing up.
        let inherited = matches!(
            e.body,
            Body::Creature(Creature::Fox) | Body::Young(Creature::Fox)
        ) && self.families.trust.contains_key(&e.id);
        e.birth.is_none()
            && !inherited
            && e.carried_hp.is_none()
            && !matches!(e.form, Form::Constructed | Form::Captain)
            && !e.linked_creaking()
            && origin_fits
            && self.glow_squids.get(&e.id).is_none_or(|s| !s.wild)
    }

    pub(in crate::life) fn check_waves(
        &self,
        mut read: impl FnMut(Cell) -> std::io::Result<Block>,
    ) -> Result<(), Cell> {
        let Some((&first, _)) = self.relics.waves.first_key_value() else {
            return Ok(());
        };
        let mut claims = BTreeMap::new();
        let mut spent = spent::Births::default();
        let other = self.other_births();
        let mut available = self.next_id.checked_sub(other.len() as u64).ok_or(first)?;
        for (&p, wave) in &self.relics.waves {
            let block = read(p).map_err(|_| p)?;
            let (cage, ominous, phase) = block.trial_state().ok_or(p)?;
            let occupant = self.configured_egg(p, block).ok_or(p)?;
            if !wave.valid_progress(cage, ominous, phase) {
                return Err(p);
            }
            // Every successful birth spends a distinct local handle, even
            // if this cage has already paid some players or a mob has died.
            available = available.checked_sub(wave.spawned as u64).ok_or(p)?;
            spent.record(occupant, wave.spawned - wave.living.len());
            for &id in &wave.living {
                if id == 0
                    || id > self.next_id
                    || other.contains(&id)
                    || claims.insert(id, (p, occupant)).is_some()
                {
                    return Err(p);
                }
            }
        }
        // A defeated member can be absent until the cage next ticks. Its
        // handle cannot be reissued. Still check every present resident
        // before an omen can retire it or a wave can grant a reward.
        for e in self.saved_actors() {
            if let Some(&(p, occupant)) = claims.get(&e.id) {
                if !self.possible_trial_birth(e) || !occupant.can_be_member(e) {
                    return Err(p);
                }
            } else if !other.contains(&e.id)
                && (!self.possible_trial_birth(e) || !spent.may_have_left(e))
            {
                available = available.checked_sub(1).ok_or(first)?;
            }
        }
        spent.fits(available).then_some(()).ok_or(first)
    }

    pub(super) fn tick_trial(
        &mut self,
        w: &mut World,
        observers: &[Observer],
        p: Cell,
        (cage, mut ominous, mut phase): (Block, bool, u8),
    ) {
        let Some(egg) = self.configured_egg(p, cage.trial_pose(ominous, phase)) else {
            return;
        };
        let mut wave = self.relics.waves.remove(&p).unwrap_or_default();
        if phase == 5 && self.time >= wave.cooldown
            || matches!(phase, 2..=4) && wave.players.is_empty()
        {
            self.set_relic(w, p, cage.trial_pose(false, 1));
            return;
        }
        if matches!(phase, 1 | 2 | 5) && self.rules.allows_monsters() {
            let visible = observers.iter().filter(|o| o.vulnerable).filter_map(|o| {
                let from = above(o.feet, 0.9);
                (dist(from, middle(p)) < 196. && terrain::sees_device(w, from, middle(p)))
                    .then_some(o.owner)
            });
            if !ominous && !self.relics.omens.is_empty() {
                let visible: Vec<_> = visible.collect();
                if self.relics.trigger_omen(&visible, self.time) {
                    ominous = true;
                    let mut retired = Vec::new();
                    self.entities.retain(|e| {
                        if !wave.living.contains(&e.id) {
                            return true;
                        }
                        self.brains.remove(&e.id);
                        self.wild_since.remove(&e.id);
                        retired.push(e.id);
                        false
                    });
                    self.discard_mob_cargo(retired);
                    wave.living.clear();
                    wave.spawned = 0;
                    wave.cooldown = 0;
                    phase = 1;
                }
                if phase != 5 {
                    wave.players.extend(visible);
                }
            } else if phase != 5 {
                wave.players.extend(visible);
            }
        }
        if phase == 1 && wave.players.is_empty() {
            return;
        }
        match phase {
            1 => {
                phase = 2;
                wave.next = self.time + limits(cage, ominous, 0).0;
                if ominous {
                    wave.cooldown = self.time.saturating_add(160);
                }
            }
            2 => {
                let (interval, total, cap) = limits(cage, ominous, wave.players.len() - 1);
                let due = wave.spawned < total && self.time >= wave.next;
                let mut concurrent = 0;
                // Unloaded mobs still belong to the encounter and must die
                // before payout. Only resident mobs occupy simultaneous slots.
                wave.living.retain(|id| {
                    let Some(e) = self.entities.iter().find(|e| e.id == *id && e.health > 0) else {
                        return false;
                    };
                    if due {
                        let [x, _, z] = cell(e.at);
                        concurrent += usize::from(w.loaded(ChunkPos::at(x, z)).is_some());
                    }
                    true
                });
                if ominous
                    && self.rules.allows_monsters()
                    && self.time >= wave.cooldown
                    && self.arm_trial_item(w, p, observers, &wave.players, &wave.living)
                {
                    wave.cooldown = self.time.saturating_add(160);
                }
                if wave.spawned >= total && wave.living.is_empty() {
                    phase = 3;
                    wave.next = self.time + 40;
                    wave.cooldown = self.time + 36000;
                    wave.reward = draw(p, w.seed(), self.time);
                    wave.potato_rewards = true;
                } else if due && concurrent < cap {
                    // A blocked attempt waits the full interval. Reopening
                    // one space must not trigger a per-tick search.
                    wave.next = self.time + interval;
                    if self.may_spawn(egg.kind)
                        && let Some(id) = self.trial_mob(w, p, egg)
                    {
                        wave.spawned += 1;
                        wave.living.insert(id);
                    }
                }
            }
            3 if self.time >= wave.next => {
                phase = 4;
                wave.next = self.time + 30;
            }
            4 if self.time >= wave.next => {
                if let Some(owner) = wave.players.pop_first() {
                    let reward = loot::trial(
                        wave.reward,
                        ominous && cage != Block::EmptySpawner,
                        owner,
                        wave.potato_rewards,
                    );
                    self.drop_stack(above(middle(p), 0.7), reward);
                }
                if wave.players.is_empty() {
                    phase = 5;
                }
                wave.next = self.time + 30;
            }
            _ => {}
        }
        let next = cage.trial_pose(ominous, phase);
        if at(w, p) != next {
            self.set_relic(w, p, next);
        }
        self.relics.waves.insert(p, wave);
    }

    fn trial_mob(&mut self, w: &mut World, p: Cell, egg: Egg) -> Option<u64> {
        let mut roll = draw(p, w.seed(), self.time);
        for _ in 0..16 {
            roll = mix(roll.wrapping_add(1));
            let pos = [
                p[0] + (roll % 9) as i32 - 4,
                p[1] + ((roll >> 16) % 3) as i32 - 1,
                p[2] + ((roll >> 32) % 9) as i32 - 4,
            ];
            let c = middle(pos);
            if dist(c, middle(p)) > 16. || !terrain::sees_device(w, c, middle(p)) {
                continue;
            }
            let b = at(w, pos);
            let aquatic = egg.kind.aquatic_cage();
            if aquatic && !b.is_water() || !aquatic && b.is_fluid() {
                continue;
            }
            let mob = hatch::hatchling(self, egg, above(c, -0.5), roll);
            if self.spawn_room(w, mob) {
                return Some(self.spawn_hatchling(w, mob, roll));
            }
        }
        None
    }
}
