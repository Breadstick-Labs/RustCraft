//! A dry coral schedules one visit. On that tick it may already be in
//! water, gone, or attached to a different surface. Never revive dead growth.
use super::{ADJ, Cell, Environment, Point, World, add, get, mix, motion};
use rustcraft_voxel::{Block, Coral};

fn delay(seed: u64, t: u64, [x, y, z]: Cell) -> u64 {
    let cell = (x as u64).rotate_left(21) ^ (y as u64).rotate_left(42) ^ z as u64;
    60 + mix(seed ^ cell ^ t.wrapping_mul(0x9e3779b97f4a7c15)) % 40
}

fn hydrated(coral: Coral, p: Cell, mut read: impl FnMut(Cell) -> Block) -> bool {
    coral.wet()
        || ADJ
            .iter()
            .any(|&d| read(add(p, d)).water_material().is_water())
}

impl Environment {
    /// Save the visit before any client has to drain frame changes. Repeated
    /// contacts share one slot and leave the original dry deadline intact.
    pub(crate) fn recheck_coral(&mut self, t: u64, p: Cell) {
        self.pending.schedule(t.saturating_add(1), p);
    }

    pub(crate) fn cancel_coral_visit(&mut self, p: Cell) {
        self.drying.cancel(p);
    }

    pub(super) fn expose_coral(&mut self, w: &World, t: u64, p: Cell, coral: Coral) {
        // Never generate columns on a write. A cold, unedited neighbor can
        // only add an unnecessary visit. The final check sees actual water.
        if coral.alive()
            && self.drying.deadline(p).is_none()
            && !hydrated(coral, p, |q| {
                w.loaded_block(q)
                    .or_else(|| w.edited_block(q))
                    .unwrap_or(Block::Air)
            })
        {
            self.drying
                .schedule(t.saturating_add(delay(w.seed(), t, p)), p);
        }
    }

    pub(super) fn tick_corals(&mut self, w: &mut World, t: u64, players: &[Point]) {
        while let Some(p) = self.drying.pop(t) {
            if !motion::nearby(players, p) {
                // Use the same inactive-region retry interval as fluid visits.
                if let Some(next) = t.checked_add(100) {
                    self.drying.schedule(next, p);
                }
                continue;
            }
            if let Some(coral) = get(w, p).coral()
                && coral.alive()
                && !hydrated(coral, p, |q| get(w, q))
            {
                self.set(w, t, p, coral.dead());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::environment::Updates;
    use rustcraft_voxel::ChunkPos;

    const P: Cell = [-17, 121, 5];
    const PLAYER: Point = [-16.5, 119., 5.5];

    #[test]
    fn reef_anchor_checks_coalesce_without_resetting_the_original_dry_clock() {
        for wet in [false, true] {
            let mut w = World::new(79);
            let [x, y, z] = P;
            w.set(x, y - 1, z, Block::Stone);
            let b = Block::BrainCoral.with_waterlogged(wet);
            w.set(x, y, z, b);
            let mut env = Environment::default();
            env.expose_coral(&w, 1, P, b.coral().unwrap());
            let deadline = env.drying.deadline(P);
            assert_eq!(deadline.is_some(), !wet);
            for t in [11, 7, 7, 9] {
                env.recheck_coral(t, P);
            }
            assert_eq!(env.pending.live().due.len(), 1);
            assert_eq!(env.pending.deadline(P).unwrap(), 8);
            let mut restored: Environment =
                serde_json::from_slice(&serde_json::to_vec(&env).unwrap()).unwrap();
            restored.tick(&mut w, 8, &[PLAYER]);
            assert!(restored.pending.deadline(P).is_none());
            assert_eq!(restored.drying.deadline(P), deadline);
            if let Some(end) = deadline {
                restored.tick_corals(&mut w, end - 1, &[PLAYER]);
                assert_eq!(get(&mut w, P), b);
                restored.tick_corals(&mut w, end, &[PLAYER]);
                assert_eq!(get(&mut w, P), Block::DeadBrainCoral);
            } else {
                restored.tick_corals(&mut w, 200, &[PLAYER]);
                assert_eq!(get(&mut w, P), b);
            }
        }
    }

    #[test]
    fn reef_six_face_hydration_checks_every_source_current_and_waterlogged_neighbor() {
        let mut cases = 0;
        for c in Block::ALL
            .iter()
            .filter_map(|b| b.coral())
            .filter(|c| c.alive())
        {
            for assignment in 0..729u16 {
                let mut code = assignment;
                let ring = ADJ.map(|_| {
                    let value = [
                        Block::Stone,
                        Block::Water,
                        Block::Slab.with_waterlogged(true),
                    ][(code % 3) as usize];
                    code /= 3;
                    value
                });
                let wet = hydrated(c, P, |p| {
                    let side = ADJ.iter().position(|&d| p == add(P, d)).unwrap();
                    ring[side]
                });
                assert_eq!(wet, c.wet() || assignment != 0);
                cases += 1;
            }
            for d in ADJ {
                for level in 0..=8 {
                    assert!(hydrated(c, P, |q| if q == add(P, d) {
                        Block::water(level)
                    } else {
                        Block::Air
                    }));
                }
            }
            assert_eq!(
                hydrated(c, P, |p| if p == add(P, [1, 1, 0]) {
                    Block::Water
                } else {
                    Block::Air
                }),
                c.wet()
            );
        }
        assert_eq!(cases, 47_385);
    }

    #[test]
    fn reef_each_deadline_visits_once_preserves_mount_and_rechecks_late_water() {
        let mut samples = [false; 40];
        for t in 0..4096 {
            let n = delay(7, t, P);
            assert!((60..=99).contains(&n));
            samples[(n - 60) as usize] = true;
        }
        assert!(samples.into_iter().all(|n| n));
        let mut w = World::new(8);
        for [x, y, z] in ADJ.map(|d| add(P, d)) {
            w.set(x, y, z, Block::Stone);
        }
        let [x, y, z] = P;
        let mut cases = 0;
        for c in Block::ALL
            .iter()
            .filter_map(|b| b.coral())
            .filter(|c| c.alive() && !c.wet())
        {
            for n in 60..=99 {
                for rescued in [false, true] {
                    let mut env = Environment::default();
                    w.set(x, y, z, c.block());
                    w.set(x, y + 1, z, Block::Stone);
                    env.drying.schedule(n, P);
                    env.tick_corals(&mut w, n - 1, &[PLAYER]);
                    assert_eq!(get(&mut w, P), c.block());
                    assert_eq!(env.drying.live().due.len(), 1);
                    if rescued {
                        w.set(x, y + 1, z, Block::Water);
                    }
                    env.tick_corals(&mut w, n, &[PLAYER]);
                    assert_eq!(get(&mut w, P), if rescued { c.block() } else { c.dead() });
                    assert!(env.drying.is_empty());
                    w.set(x, y + 1, z, Block::Water);
                    env.tick_corals(&mut w, n + 1, &[PLAYER]);
                    assert_eq!(get(&mut w, P), if rescued { c.block() } else { c.dead() });
                    cases += 1;
                }
            }
        }
        assert_eq!(cases, 2800);
    }

    #[test]
    fn reef_old_world_shape_cold_region_and_replacement_never_reuse_a_visit() {
        let mut w = World::new(33);
        let [x, y, z] = P;
        let mut env = Environment::default();
        assert!(
            !serde_json::to_value(&env)
                .unwrap()
                .as_object()
                .unwrap()
                .contains_key("drying")
        );
        let old = serde_json::to_string(&env).unwrap();
        env = serde_json::from_str(&old).unwrap();
        assert!(env.set(&mut w, 2, P, Block::TubeCoralBlock));
        let due = env.drying.deadline(P).unwrap();
        assert!(env.set(&mut w, due - 1, P, Block::FireCoralBlock));
        let fresh = env.drying.deadline(P).unwrap();
        assert!((due + 59..=due + 98).contains(&fresh));
        assert_eq!(env.drying.live().due.len(), 1);
        env.tick_corals(&mut w, due, &[PLAYER]);
        assert_eq!(get(&mut w, P), Block::FireCoralBlock);
        w.unload(ChunkPos::at(x, z));
        assert_eq!(w.loaded_count(), 0);
        env.tick_corals(&mut w, fresh, &[[1024., 121., 1024.]]);
        assert_eq!(w.loaded_count(), 0);
        assert_eq!(w.edited_block(P), Some(Block::FireCoralBlock));
        assert!(env.set(&mut w, fresh + 1, P, Block::Stone));
        assert!(env.drying.is_empty());
        env.tick_corals(&mut w, fresh + 100, &[PLAYER]);
        assert_eq!(w.get(x, y, z), Block::Stone);

        // A saved source on the cold side of a border is decisive.
        let mut w = World::new(17);
        w.set(x + 1, y, z, Block::Water);
        w.unload(ChunkPos::at(x + 1, z));
        assert!(env.set(&mut w, 3, P, Block::TubeCoralBlock));
        assert!(env.drying.is_empty());
        assert_eq!(w.loaded_count(), 1);
        assert!(env.set(&mut w, 4, add(P, [1, 0, 0]), Block::Stone));
        env.tick(&mut w, 5, &[PLAYER]);
        assert!((64..=103).contains(&env.drying.deadline(P).unwrap()));
        let mut incoming = Updates::default();
        incoming.schedule(91, P);
        incoming.schedule(85, P);
        incoming.schedule(93, P);
        assert_eq!(incoming.pop(85), Some(P));
        assert_eq!(incoming.pop(93), None);
    }

    #[test]
    fn reef_a_blast_cancels_only_the_destroyed_growths_dry_visits() {
        use crate::life::Life;

        let mut w = World::new(79);
        let mut life = Life::default();
        life.rules.spawn_animals = false;
        life.rules.spawn_monsters = false;
        let plant = add(P, [-1, 0, 0]);
        let fan = add(P, [1, 0, 0]);
        let far = add(P, [12, 0, 0]);
        for p in [plant, fan, far] {
            assert!(life.change(&mut w, add(p, [0, -1, 0]), Block::Obsidian));
        }
        assert!(life.change(&mut w, P, Block::Tnt));
        assert!(life.machines.prime(&mut w, P, 0));
        while life.time < 27 {
            life.tick(&mut w, &[PLAYER]);
        }
        // The fuse expires before any of these dry visits can run.
        assert!(life.change(&mut w, plant, Block::TubeCoral));
        assert!(life.change(&mut w, fan, Block::TubeCoralFan));
        assert!(life.change(&mut w, far, Block::BrainCoral));
        let original = life.environment.drying.deadline(far).unwrap();
        while life.time < 80 {
            life.tick(&mut w, &[PLAYER]);
        }
        let mut restored: Life =
            serde_json::from_slice(&serde_json::to_vec(&life).unwrap()).unwrap();
        for p in [plant, fan] {
            assert_eq!(get(&mut w, p), Block::Air);
            assert!(restored.change(&mut w, p, Block::FireCoral));
            assert!((140..=179).contains(&restored.environment.drying.deadline(p).unwrap()));
        }
        assert_eq!(get(&mut w, far), Block::BrainCoral);
        assert_eq!(restored.environment.drying.deadline(far).unwrap(), original);
    }
}
