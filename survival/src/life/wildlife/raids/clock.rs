use super::*;
use rustcraft_voxel::ChunkPos;

impl Life {
    pub(in crate::life::wildlife) fn tick_raids(&mut self, w: &mut World, observers: &[Observer]) {
        self.relics.tick_heroes(observers);
        if self.raids.empty() {
            return;
        }
        if !self.rules.allows_monsters() || w.generator().is_nether() {
            self.raids.0.clear();
            return;
        }
        let mut events = std::mem::take(&mut self.raids);
        // A replacement meeting site cannot absorb another raid's members.
        let mut centers: BTreeSet<_> = events.0.iter().map(|r| r.center).collect();
        let remembered = events
            .0
            .iter()
            .filter(|r| r.outcome == Outcome::Ongoing)
            .flat_map(|r| &r.landmarks)
            .filter_map(|&(p, id)| Some((p, Block::from_state_id(id)?)))
            .collect();
        let mut village = None;
        let mut dormant = None;
        events.0.retain_mut(|raid| {
            if raid.outcome != Outcome::Ongoing {
                raid.celebration += 1;
                return raid.celebration < FINISH;
            }
            let [x, _, z] = raid.center;
            if w.loaded(ChunkPos::at(x, z)).is_none() {
                return true;
            }
            let sites = village.get_or_insert_with(|| Village::survey(self, w));
            // A resident or either end of a claimed bed can arrive later
            // than the center. Share the fallback census across all raids.
            raid.waiting_for_resident = !sites.contains(raid.center)
                && in_village(
                    dormant.get_or_insert_with(|| horde::dormant_claims(self, w, &remembered)),
                    raid.center,
                );
            if raid.waiting_for_resident {
                return true;
            }
            centers.remove(&raid.center);
            let keep = raid.advance(self, w, observers, sites, &centers);
            if keep {
                centers.insert(raid.center);
            }
            keep
        });
        self.raids = events;
    }
}

impl Village {
    // A lost meeting site can leave a neighboring section in the same village.
    pub(super) fn relocate(&self, old: Cell, centers: &BTreeSet<Cell>) -> Option<Cell> {
        let base = section(old);
        let mut nearest = None;
        for dx in -2..=2 {
            for dy in -2..=2 {
                for dz in -2..=2 {
                    let mut point = base;
                    for (s, d) in point.iter_mut().zip([dx, dy, dz]) {
                        *s = (*s + d).saturating_mul(16).saturating_add(8);
                    }
                    if valid_center(point) && !centers.contains(&point) && self.contains(point) {
                        let candidate = (distance_sq(point, old), point);
                        nearest = Some(nearest.map_or(candidate, |n| std::cmp::min(n, candidate)));
                    }
                }
            }
        }
        nearest.map(|(_, p)| p)
    }
}

impl Raid {
    fn advance(
        &mut self,
        life: &mut Life,
        w: &mut World,
        observers: &[Observer],
        village: &Village,
        centers: &BTreeSet<Cell>,
    ) -> bool {
        if !village.contains(self.center) {
            if let Some(center) = village.relocate(self.center, centers) {
                self.center = center;
                self.site = None;
            } else if self.wave == 0 {
                return false;
            } else {
                self.final_progress = Some(self.gauge(life).0);
                self.outcome = Outcome::Defeat;
                self.contributors.clear();
                return true;
            }
        }
        self.landmarks.retain(|&(p, id)| {
            w.edited_block(p).is_none() && w.loaded_block(p).is_none_or(|b| b.state_id() == id)
        });
        self.remember(village);
        self.active_ticks += 1;
        if self.active_ticks >= TIMEOUT {
            return false;
        }

        // A stored ID can outlive a defeat animation or a dimension change.
        // Only adult wave species in this world may hold the countdown.
        let mut departed = false;
        let mut remaining_health = 0;
        self.members.retain(|id| {
            let Some(e) = life
                .entities
                .iter()
                .find(|e| e.id == *id && wave::eligible(e) && !life.relics.trial_member(e.id))
            else {
                return false;
            };
            if self.active_ticks.is_multiple_of(20)
                && distance_sq(cell(e.at), self.center) >= 112 * 112
            {
                departed = true;
                self.total_health = self.total_health.saturating_sub(u32::from(e.health));
                return false;
            }
            remaining_health += u32::from(e.health);
            true
        });
        // Volunteers may have healed since joining. Subtracting their
        // current health cannot wipe out the remaining members' share.
        if departed {
            self.total_health = self.total_health.max(remaining_health);
        }
        self.volunteers.retain(|id| self.members.contains(id));
        // The intermission and victory clocks use the live count before
        // the range check. Deployment uses the count after it, so the
        // last fleeing raider may leave a wave ready to launch right now.
        if !self.members.is_empty() || departed && (self.cooldown > 0 || self.wave == self.waves())
        {
            return true;
        }
        if self.wave == self.waves() {
            if self.settling == SETTLE {
                self.outcome = Outcome::Victory;
                for owner in std::mem::take(&mut self.contributors) {
                    if observers
                        .iter()
                        .any(|o| o.owner == owner && o.active && !o.position_only)
                    {
                        life.relics.award_hero(owner, self.level);
                        life.achievements.award(owner, crate::progress::Goal::Hero);
                    }
                }
            } else {
                self.settling += 1;
            }
            return true;
        }
        if self.cooldown == 0 && !departed {
            self.cooldown = PREPARE;
            return true;
        }
        let seed = self
            .center
            .into_iter()
            .fold(w.seed() ^ life.time.rotate_left(29), |s, n| {
                mix(s ^ n as u64)
            });
        if self.cooldown > 0 {
            self.scout(w, village, seed);
            self.cooldown -= 1;
            if self.cooldown > 0 {
                return true;
            }
        }

        if !self.deploy(life, w, village, observers, seed) {
            return false;
        }
        // A normal final wave starts the tick empty.
        if self.wave == self.waves() && !departed {
            self.settling = 1;
        }
        true
    }
}
