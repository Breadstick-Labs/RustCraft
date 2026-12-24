//! Cages and mansion jails have their own one-time residents. These
//! markers never enter a biome list or compete for the pasture budget.
use super::*;

impl Life {
    pub(in crate::life::wildlife) fn captive_allays(
        &mut self,
        w: &World,
        feet: Point,
        players: &[Point],
    ) {
        let [x, _, z] = cell(feet);
        for home in structures::allay_homes(w.generator(), w.seed(), [x, z]) {
            let [x, y, z] = home.cell;
            let at = base(home.cell);
            if self.sentries.occupied.contains(&home.cell)
                || dist(at, feet) > ACTIVE_RADIUS * ACTIVE_RADIUS
                || w.loaded_block(home.cell) != Some(Block::Air)
                || w.loaded_block([x, y + 1, z]) != Some(Block::Air)
                || w.loaded_block([x, y - 1, z])
                    .is_none_or(Block::tall_barrier)
            {
                continue;
            }
            // Admit the whole group or retry after the obstruction clears.
            // Keep each 0.35 × 0.6 body inside the same cleared column.
            // Offset the three perches so a rescuer can aim past a sibling.
            let slots = (0..home.count).map(|i| {
                let mut p = above(
                    at,
                    0.05 + (if home.count == 2 { 0.88 } else { 0.64 }) * f32::from(i),
                );
                if home.count > 1 {
                    p[0] += if i == 1 { 0.23 } else { -0.23 };
                    p[2] += if i == 0 { 0.23 } else { -0.23 };
                }
                p
            });
            if slots.clone().all(|p| {
                let mob = Mob::unowned(Creature::Allay, p, false);
                self.room_for(mob) && self.clear_of_travelers(w, mob, players)
            }) {
                self.sentries.occupied.insert(home.cell);
                for p in slots {
                    self.spawn_creature(p, Creature::Allay);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rustcraft_voxel::Generator;

    const SEED: u64 = 3_905_553;
    const CAGE: Cell = [-1346, 68, -2542];

    fn allays(l: &Life) -> Vec<&Entity> {
        l.entities
            .iter()
            .filter(|e| matches!(e.body, Body::Creature(Creature::Allay)))
            .collect()
    }
    fn reload(l: &Life) -> Life {
        serde_json::from_slice(&serde_json::to_vec(l).unwrap()).unwrap()
    }

    #[test]
    fn first_visit_waits_for_the_whole_pair_and_never_refills_a_rescued_cage() {
        let mut w = World::with_generator(SEED, Generator::Watersheds);
        let mut l = Life::default();
        let [x, y, z] = CAGE;
        let at = base(CAGE);
        let feet = [at[0] + 4., at[1], at[2]];
        let visit = |l: &mut Life, w: &World| l.captive_allays(w, feet, &[feet]);
        visit(&mut l, &w);
        assert_eq!(w.loaded_count(), 0);
        assert!(l.sentries.occupied.is_empty());
        assert_eq!(w.block_state(CAGE), Block::Air);
        let far = [at[0] + 64.01, at[1], at[2]];
        l.captive_allays(&w, far, &[far]);
        l.captive_allays(&w, feet, &[feet, above(at, 1.1)]);
        for dy in [0, 1] {
            w.set(x, y + dy, z, Block::Stone);
            visit(&mut l, &w);
            assert!(l.sentries.occupied.is_empty());
            assert_eq!(w.block_state([x, y + dy, z]), Block::Stone);
            w.set(x, y + dy, z, Block::Air);
        }
        l.spawn_creature(above(at, 0.85), Creature::Bat);
        visit(&mut l, &w);
        assert!(allays(&l).is_empty());
        l.entities.clear();
        l.rules.spawn_animals = false;
        l.rules.spawn_monsters = false;
        l.time = 1;
        l.spawn_near(&mut w, &[feet]);
        assert!(allays(&l).is_empty());
        l.rules.spawn_animals = true;
        let edge = [at[0] + 64., at[1], at[2]];
        l.captive_allays(&w, edge, &[edge]);
        assert_eq!(allays(&l).len(), 2);
        assert_eq!(l.sentries.occupied.len(), 1);
        let mut l = reload(&l);
        visit(&mut l, &w);
        assert_eq!(allays(&l).len(), 2);
        l.entities.clear();
        let mut l = reload(&l);
        w.unload(ChunkPos::at(x, z));
        w.block_state(CAGE);
        visit(&mut l, &w);
        assert!(allays(&l).is_empty());
        for profile in [Generator::WILDERNESS, Generator::Trials] {
            let mut legacy = World::with_generator(SEED, profile);
            legacy.column(ChunkPos::at(x, z));
            let mut other = Life::default();
            visit(&mut other, &legacy);
            assert!(other.sentries.occupied.is_empty());
        }
    }

    #[test]
    fn reversed_mansion_loads_share_one_roster_across_players_and_a_checkpoint() {
        let mut w = World::with_generator(SEED, Generator::Watersheds);
        let center = [-15992, 65, -1224];
        let feet = base(center);
        let other = above(feet, 3.);
        let groups = structures::allay_homes(w.generator(), SEED, [center[0], center[2]]);
        assert_eq!(
            groups.iter().map(|h| h.count).collect::<Vec<_>>(),
            [2, 3, 1, 2]
        );
        let mut l = Life::default();
        l.rules.spawn_monsters = false;
        l.rules.spawn_animals = true;
        l.time = 20;
        for home in groups.iter().rev() {
            w.block_state(home.cell);
            l.captive_allays(&w, other, &[feet, other]);
            l = reload(&l);
        }
        l.spawn_near(&mut w, &[feet, other]);
        assert_eq!(allays(&l).len(), 8);
        assert_eq!(l.sentries.occupied.len(), 4);
        for a in allays(&l) {
            let ma = a.collision_body().unwrap();
            for b in allays(&l) {
                if a.id != b.id {
                    assert!(!ma.overlaps(b.collision_body().unwrap()));
                    let [x, _, z] = a.at;
                    // From above a rescuer can pick out each resident.
                    assert!((x - b.at[0]).hypot(z - b.at[2]) > 0.4);
                }
            }
        }
        l.entities.clear();
        l.spawn_near(&mut w, &[other, feet]);
        assert!(allays(&l).is_empty());
    }
}
