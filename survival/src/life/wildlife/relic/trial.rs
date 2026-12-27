use super::*;
use rustcraft_voxel::ChunkPos;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub(super) struct Wave {
    players: BTreeSet<u64>,
    living: BTreeSet<u64>,
    spawned: usize,
    next: u64,
    cooldown: u64,
    reward: u64,
    // Existing payouts with a saved seed must finish using the original pool.
    #[serde(default)]
    potato_rewards: bool,
}

impl Relics {
    pub(in crate::life) fn wave_cells(&self) -> impl Iterator<Item = Cell> + '_ {
        self.waves.keys().copied()
    }

    pub(in crate::life) fn wave_matches(&self, cell: Cell, phase: u8) -> bool {
        match (phase, self.waves.get(&cell)) {
            (0 | 1, None) => true,
            (2..=4, Some(wave)) => {
                !wave.players.is_empty()
                    && wave.living.len() <= wave.spawned
                    && (phase == 2 || wave.living.is_empty())
            }
            (5, Some(wave)) => wave.players.is_empty() && wave.living.is_empty(),
            _ => false,
        }
    }

    pub(in crate::life::wildlife) fn trial_member(&self, id: u64) -> bool {
        self.waves.values().any(|wave| wave.living.contains(&id))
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

impl Life {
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
