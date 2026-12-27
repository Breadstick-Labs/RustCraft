use super::*;
use Creature::{Drowned, ZombieNautilus};

// Independent per marker so observer order, retries, and older saves visiting a
// ruin for the first time select the same equipment and mount.
fn draw(seed: u64, [x, y, z]: Cell) -> u64 {
    let horizontal = (u64::from(x as u32) << 32) | u64::from(z as u32);
    mix(seed ^ 0x7275_696e ^ horizontal ^ (u64::from(y as u32) << 20))
}

impl Life {
    pub(in crate::life::wildlife) fn ruin_residents(
        &mut self,
        w: &mut World,
        feet: Point,
        players: &[Point],
    ) {
        let [x, _, z] = cell(feet);
        for marker in structures::ruin_residents(w.generator(), w.seed(), [x, z]) {
            if self.sentries.occupied.contains(&marker)
                || dist(base(marker), feet) > ACTIVE_RADIUS * ACTIVE_RADIUS
                || w.loaded_block(marker) != Some(Block::Water)
            {
                continue;
            }
            self.ruin_arrival(w, marker, players, draw(w.seed(), marker));
        }
    }

    fn ruin_arrival(&mut self, w: &mut World, marker: Cell, players: &[Point], draw: u64) {
        let at = base(marker);
        let (kit, young) =
            loadout::outfit(Drowned, draw, self.rules.difficulty, self.time).unwrap();
        let mount =
            !young && kit.weapon(Drowned) == Weapon::Trident && Self::nautilus_site(w, at, draw);
        let rider = self.rules.difficulty != Difficulty::Peaceful;
        if self.entities.len() + usize::from(mount) + usize::from(rider) > 256 {
            return;
        }
        let shell = Mob::unowned(ZombieNautilus, at, false);
        let mut guard = Mob::unowned(Drowned, at, young);
        if mount {
            guard.at = jockeys::seat(shell, guard);
        }
        // Reserve both bodies before allocating either ID. A blocked marker
        // retries independently without changing the draw or generating terrain.
        let mut clear = |m: Mob| {
            m.loaded_footprint(w, m.at)
                && self.room_for(m)
                && self.clear_of_travelers(w, m, players)
                && terrain::fits_read(w, m, m.at, terrain::TerrainRead::Loaded)
        };
        if (mount && !clear(shell)) || (rider && !clear(guard)) {
            return;
        }
        // A Peaceful visit consumes the hostile resident but leaves its mount.
        let id = rider.then(|| {
            self.admit_natural(w, guard.at, Drowned, draw);
            self.wild_since.remove(&self.next_id);
            self.sentries.residents.insert(self.next_id);
            self.next_id
        });
        if mount {
            self.add_nautilus(w, at, draw, id);
            self.wild_since.remove(&self.next_id);
        }
        self.sentries.occupied.insert(marker);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Generator::{Trials, Watersheds};

    const SEED: u64 = 3_905_553;
    const REEFS: [(Generator, i32, i32, Cell); 5] = [
        (Watersheds, -3832, -3816, [-3833, 1, -3811]),
        (Watersheds, -3656, -632, [-3651, 1, -632]),
        (Trials, 1000, 1624, [999, 1, 1630]),
        (Trials, -904, 1368, [-905, 6, 1374]),
        (Trials, -904, 1368, [-903, 1, 1361]),
    ];

    fn reef(index: usize) -> (World, Cell) {
        let (g, x, z, mut marker) = REEFS[index];
        let site = structures::dolphin_site(g, SEED, [x, z]).unwrap();
        assert_eq!([site.origin[0], site.origin[2]], [x, z]);
        let mut w = World::with_generator(SEED, g);
        marker[1] += site.origin[1];
        let [x, y, z] = marker;
        w.get(x, y, z);
        (w, marker)
    }

    fn reload(l: &Life) -> Life {
        let persisted = serde_json::to_vec(l).unwrap();
        let restored: Life = serde_json::from_slice(&persisted).unwrap();
        assert!(restored.valid_horses());
        restored
    }

    #[test]
    fn drowned_appear_on_real_warm_and_cold_ruin_markers() {
        for index in 0..REEFS.len() {
            let (mut w, p @ [x, y, z]) = reef(index);
            let mut l = Life::default();
            l.rules.spawn_animals = false;
            // A routine population turn, independent of active spawner scans.
            l.time = 20;
            let obs = [x as f32 + 4.5, y as f32, z as f32 + 0.5];
            let before = w.loaded_count();
            l.spawn_near(&mut w, &[obs]);
            assert_eq!(before, w.loaded_count());
            assert!(l.sentries.occupied.contains(&p), "{p:?}");
            let rider = l
                .entities
                .iter()
                .find(|e| matches!(e.body, Body::Creature(Drowned)) && cell(e.at) == p)
                .unwrap();
            assert!(l.sentries.residents.contains(&rider.id));
            assert!(!l.wild_since.contains_key(&rider.id));
            if index == 4 {
                assert_eq!(rider.weapon(), Weapon::Trident);
                let [j] = l.jockeys[..] else {
                    panic!("missing ruin mount")
                };
                assert_eq!(j.rider, rider.id);
                assert!(!l.wild_since.contains_key(&j.mount));
                assert_eq!(
                    l.entities
                        .iter()
                        .find(|e| e.id == j.mount)
                        .unwrap()
                        .form
                        .coat(),
                    0
                );
            }
        }
    }

    #[test]
    fn a_view_across_the_region_edge_never_generates_the_residents_column() {
        // The warm site's grid and chunk both start at x = -3840.
        let mut w = World::with_generator(SEED, Watersheds);
        let p @ [x, y, z] = [-3833, 43, -3811];
        let feet = [-3840.5, 43., -3810.5];
        w.get(-3841, y, z);
        let mut l = Life::default();
        l.ruin_residents(&mut w, feet, &[feet]);
        assert_eq!(w.loaded_count(), 1);
        assert!(l.sentries.occupied.is_empty());
        assert_eq!(w.get(x, y, z), Block::Water);
        l = reload(&l);
        l.ruin_residents(&mut w, feet, &[feet]);
        assert!(l.sentries.occupied.contains(&p));
        assert_eq!(l.entities.len(), 1);
        assert_eq!(l.entities[0].weapon(), Weapon::Trident);
        assert_eq!(w.loaded_count(), 2);
    }

    #[test]
    fn twin_ruin_is_spent_once_across_order_unload_retirement_and_death() {
        let (mut w, p) = reef(4);
        let q = [-905, 58, 1374];
        let [x, y, z] = base(p);
        let near = [x + 8., y, z];
        // Both visitors are across the chunk edge from the two sentries.
        let [px, py, pz] = cell(near);
        w.get(px, py, pz);
        let before = w.loaded_positions().collect::<BTreeSet<_>>();
        assert_eq!(before.len(), 2);
        let players = [near, above(near, 2.)];
        let mut l = Life::default();
        l.rules.spawn_animals = false;
        l.rules.spawn_monsters = false;
        l.spawn_near(&mut w, &players);
        assert!(l.sentries.occupied.is_empty());
        l.rules.spawn_monsters = true;
        l.ruin_residents(&mut w, near, &[near, base(p)]);
        assert!(!l.sentries.occupied.contains(&p));
        assert!(l.sentries.occupied.contains(&q));
        assert_eq!(l.entities.len(), 1);
        l = reload(&l);
        l.time = 19;
        l.tick(&mut w, &players);
        let [j] = l.jockeys[..] else {
            panic!("expected a pair")
        };
        assert_eq!(l.entities.len(), 3);
        assert_eq!(w.loaded_positions().collect::<BTreeSet<_>>(), before);
        let mut empty = World::with_generator(SEED, Trials);
        let mut untouched = Life::default();
        untouched.ruin_residents(&mut empty, near, &players);
        assert_eq!(empty.loaded_count(), 0);
        assert!(untouched.sentries.occupied.is_empty());
        l = reload(&l);
        l.rules.spawn_monsters = false;
        l.tick(&mut empty, &[[x + 150., y, z]]);
        assert_eq!(l.entities.len(), 3);
        l = reload(&l);
        l.rules.spawn_monsters = true;
        l.spawn_near(&mut w, &[players[1], near]);
        assert_eq!(l.jockeys, [j]);
        assert_eq!(l.entities.len(), 3);
        for dead in std::mem::take(&mut l.entities) {
            l.finish_creature(&mut w, dead, 0);
        }
        l = reload(&l);
        l.time = 19;
        l.tick(&mut w, &players);
        assert!(l.sentries.residents.is_empty());
        assert_eq!(l.sentries.occupied.len(), 2);
        assert!(
            !l.entities
                .iter()
                .any(|e| matches!(e.body, Body::Creature(Drowned | ZombieNautilus)))
        );
    }

    #[test]
    fn a_blocked_or_open_marker_never_loads_a_neighbor_for_connected_shapes() {
        let marker @ [x, y, z] = [-4983, 59, -1105];
        let mut results = vec![];
        for block in [Block::Stone, Block::Fence, Block::GlassPane, Block::Water] {
            let mut w = World::with_generator(SEED, Trials);
            assert_eq!(w.get(x, y, z), Block::Water);
            for [a, b, c] in structures::ruin_residents(Trials, SEED, [x, z]) {
                if [a, b, c] != marker {
                    w.set(a, b, c, Block::Stone);
                }
            }
            w.set(x, y + 1, z, block);
            assert_eq!(w.loaded_count(), 1);
            let mut l = Life::default();
            l.rules.spawn_animals = false;
            l.time = 19;
            let feet = above(base(marker), 7.);
            let open = block == Block::Water;
            let mut p = rustcraft_voxel::player::Player::new(7);
            p.feet = feet;
            l.tick_players(&mut w, [(&crate::life::Explorer::default(), &p)]);
            assert_eq!(l.sentries.occupied.contains(&marker), open);
            assert_eq!(l.entities.len(), usize::from(open));
            results.push((block, w.loaded_count()));
        }
        assert!(results.iter().all(|&(_, n)| n == 1), "{results:?}");
    }

    #[test]
    fn obstructed_or_full_ruins_retry_without_partial_riders() {
        let (mut w, p @ [x, y, z]) = reef(4);
        let near = [x as f32 + 8., y as f32, z as f32];
        let mut l = Life::default();
        l.ruin_residents(&mut w, above(base(p), ACTIVE_RADIUS + 1.), &[near]);
        assert!(!l.sentries.occupied.contains(&p));
        w.set(x, y + 2, z, Block::Stone);
        l.ruin_residents(&mut w, near, &[near]);
        assert!(!l.sentries.occupied.contains(&p));
        w.set(x, y + 2, z, Block::Water);
        let before = l.entities.len();
        while l.entities.len() < 255 {
            l.entity(near, Body::Creature(Creature::Chicken), 4);
        }
        l.ruin_residents(&mut w, near, &[near]);
        assert!(!l.sentries.occupied.contains(&p));
        assert_eq!(l.entities.len(), 255);
        l.entities.truncate(before);
        l = reload(&l);
        l.ruin_residents(&mut w, near, &[near]);
        assert!(l.sentries.occupied.contains(&p));
        assert_eq!(l.jockeys.len(), 1);
    }

    #[test]
    fn peaceful_visit_leaves_only_a_mount_and_never_replaces_the_hostile() {
        let (mut w, p) = reef(4);
        let near = above(base(p), 5.);
        let mut l = Life::default();
        l.rules.spawn_animals = false;
        l.rules.difficulty = Difficulty::Peaceful;
        l.spawn_near(&mut w, &[near]);
        assert_eq!(l.entities.len(), 1);
        assert!(matches!(l.entities[0].body, Body::Creature(ZombieNautilus)));
        assert!(l.jockeys.is_empty());
        l = reload(&l);
        l.rules.difficulty = Difficulty::Normal;
        l.spawn_near(&mut w, &[near]);
        assert_eq!(l.entities.len(), 1);
    }

    #[test]
    fn a_warm_ruin_uses_the_same_coral_adult_and_trident_rules() {
        let (mut w, p) = reef(2);
        for (draw, young, mount) in [(3, false, true), (45, false, false), (221, true, false)] {
            let mut l = Life::default();
            l.ruin_arrival(&mut w, p, &[], draw);
            let l = reload(&l);
            assert_eq!(l.entities[0].weapon(), Weapon::Trident);
            assert_eq!(matches!(l.entities[0].body, Body::Young(Drowned)), young);
            assert_eq!(l.jockeys.len(), usize::from(mount));
            if mount {
                assert_eq!(l.entities[1].form.coat(), 1);
            }
        }
    }
}
