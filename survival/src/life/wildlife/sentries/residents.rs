//! Cages and mansion jails have their own one-time residents. These
//! markers never enter a biome list or compete for the pasture budget.
use super::*;

impl Life {
    pub(in crate::life::wildlife) fn captive_residents(
        &mut self,
        w: &World,
        feet: Point,
        players: &[Point],
    ) {
        let [x, _, z] = cell(feet);
        let (allays, guards) = structures::captive_groups(w.generator(), w.seed(), [x, z]);
        for marker in guards {
            let [x, y, z] = marker;
            let at = [x as f32 + 1., y as f32, z as f32 + 1.];
            let guard = Mob::unowned(Creature::IronGolem, at, false);
            // A golem spans the two-by-two pocket. Check every column,
            // including the wall across a chunk boundary, without loading it.
            if !self.sentries.occupied.contains(&marker)
                && dist(at, feet) <= ACTIVE_RADIUS * ACTIVE_RADIUS
                && (x..=x + 1).all(|a| {
                    (z..=z + 1).all(|b| {
                        w.loaded_block([a, y - 1, b])
                            .is_some_and(|block| !block.tall_barrier())
                            && (y..=y + 2).all(|h| w.loaded_block([a, h, b]) == Some(Block::Air))
                    })
                })
                && self.room_for(guard)
                && self.clear_of_travelers(w, guard, players)
            {
                self.sentries.occupied.insert(marker);
                self.spawn_creature(at, Creature::IronGolem);
            }
        }
        for home in allays {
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
                    p[0] += if i == 0 { 0.23 } else { -0.23 };
                    p[2] += if i == 1 { -0.23 } else { 0.23 };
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

    #[test]
    fn iron_prisoner_occupies_the_whole_pocket_without_overwriting_travelers_or_returning() {
        let mut w = World::with_generator(SEED, Generator::Watersheds);
        let mut l = Life::default();
        let marker = [2701, 67, 1645];
        let [x, y, z] = marker;
        let at = [2702., 67., 1646.];
        let feet = [2705., 67., 1646.];
        let visit = |l: &mut Life, w: &World| l.captive_residents(w, feet, &[feet]);
        visit(&mut l, &w);
        assert_eq!(w.loaded_count(), 0);
        assert!(l.entities.is_empty());
        assert_eq!(w.block_state(marker), Block::Air);
        for dx in 0..=1 {
            for dz in 0..=1 {
                for dy in 0..=2 {
                    let p = [x + dx, y + dy, z + dz];
                    assert_eq!(w.block_state(p), Block::Air);
                    w.set(p[0], p[1], p[2], Block::Stone);
                    visit(&mut l, &w);
                    assert!(l.sentries.occupied.is_empty());
                    assert_eq!(w.block_state(p), Block::Stone);
                    w.set(p[0], p[1], p[2], Block::Air);
                }
            }
        }
        l.captive_residents(&w, feet, &[feet, above(at, 1.5)]);
        assert!(l.entities.is_empty());
        l.spawn_creature(above(at, 0.5), Creature::Bat);
        visit(&mut l, &w);
        assert_eq!(l.entities.len(), 1);
        assert!(l.sentries.occupied.is_empty());
        l.entities.clear();
        visit(&mut l, &w);
        l = reload(&l);
        visit(&mut l, &w);
        assert_eq!(l.entities.len(), 1);
        let guard = &l.entities[0];
        assert!(matches!(guard.body, Body::Creature(Creature::IronGolem)));
        assert_eq!(
            (guard.at, guard.health, guard.form),
            (at, 100, Form::Natural)
        );
        assert!(l.sentries.occupied.contains(&marker));
        l.entities.clear();
        l = reload(&l);
        visit(&mut l, &w);
        assert!(l.entities.is_empty());
    }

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
        let visit = |l: &mut Life, w: &World| l.captive_residents(w, feet, &[feet]);
        visit(&mut l, &w);
        assert_eq!(w.loaded_count(), 0);
        assert!(l.sentries.occupied.is_empty());
        assert_eq!(w.block_state(CAGE), Block::Air);
        let far = [at[0] + 64.01, at[1], at[2]];
        l.captive_residents(&w, far, &[far]);
        l.captive_residents(&w, feet, &[feet, above(at, 1.1)]);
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
        l.captive_residents(&w, edge, &[edge]);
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
            l.captive_residents(&w, other, &[feet, other]);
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

    fn assert_rescuable(w: &mut World, l: &Life, feet: Point, e: &Entity) {
        let eye = above(feet, 1.62);
        let target = above(e.at, 0.35);
        let len = dist(target, eye).sqrt();
        let aim = Aim {
            feet,
            direction: std::array::from_fn(|i| (target[i] - eye[i]) / len),
            slot: 0,
            hit: None,
            can_place: false,
        };
        assert_eq!(
            l.animal_target(w, aim, None).map(|i| l.entities[i].id),
            Some(e.id)
        );
    }

    #[test]
    fn opening_the_roof_gives_access_to_each_resident() {
        for [x, y, z] in [CAGE, [-16008, 67, -1231]] {
            let mut w = World::with_generator(SEED, Generator::Watersheds);
            let mut l = Life::default();
            let site = [x, y, z];
            let mut feet = above(base(site), 3.);
            feet[0] += 0.26;
            w.block_state(site);
            l.captive_residents(&w, feet, &[feet]);
            for dy in 2..=5 {
                w.set(x, y + dy, z, Block::Air);
            }
            let mut seen = 0;
            for e in allays(&l) {
                if cell(e.at)[0] == x && cell(e.at)[2] == z {
                    assert_rescuable(&mut w, &l, feet, e);
                    seen += 1;
                }
            }
            assert_eq!(seen, if site == CAGE { 2 } else { 3 });
        }
    }

    #[test]
    fn three_residents_can_be_selected_from_the_corridor() {
        let mut w = World::with_generator(SEED, Generator::Watersheds);
        let mut l = Life::default();
        let site = [-16008, 67, -1231];
        let feet = [-16005.5, 67., -1231.5];
        w.block_state(site);
        l.captive_residents(&w, feet, &[feet]);
        let mut seen = 0;
        for e in allays(&l) {
            let [x, _, z] = cell(e.at);
            if x != site[0] || z != site[2] {
                continue;
            }
            assert_rescuable(&mut w, &l, feet, e);
            seen += 1;
        }
        assert_eq!(seen, 3);
    }

    #[test]
    fn confined_residents_keep_individual_bodies_during_flight_and_reload() {
        for site in [CAGE, [-16008, 67, -1231]] {
            let mut w = World::with_generator(SEED, Generator::Watersheds);
            let mut l = Life::default();
            let [x, y, z] = site;
            let mut feet = above(base(site), 3.);
            l.rules.spawn_monsters = false;
            w.block_state(site);
            l.captive_residents(&w, feet, &[feet]);
            l.entities
                .retain(|e| cell(e.at)[0] == x && cell(e.at)[2] == z);
            l.rules.spawn_animals = false;
            let count = if site == CAGE { 2 } else { 3 };
            assert_eq!(l.entities.len(), count);
            for j in -1..=2 {
                for i in -1..=1 {
                    for k in -1..=1 {
                        if i != 0 || k != 0 || !(0..=1).contains(&j) {
                            w.set(x + i, y + j, z + k, Block::Stone);
                        }
                    }
                }
            }
            feet[0] += 0.26;
            let start = l.entities[0].at;
            let mut moved = false;
            for t in 1..=500 {
                l.tick(&mut w, &[feet]);
                if matches!(t, 160 | 400) {
                    l = reload(&l);
                }
                let flock = allays(&l);
                assert_eq!(flock.len(), count);
                moved |= flock[0].at != start;
                for (i, a) in flock.iter().enumerate() {
                    for b in &flock[..i] {
                        assert!(
                            !a.collision_body()
                                .unwrap()
                                .overlaps(b.collision_body().unwrap()),
                            "{site:?} t{t} {:?} {:?}",
                            a.at,
                            b.at
                        );
                    }
                }
            }
            assert!(moved);
        }
    }
}
