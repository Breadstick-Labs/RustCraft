use super::*;
use Creature::ElderGuardian;

impl Life {
    pub(in crate::life::wildlife) fn monument_residents(
        &mut self,
        w: &World,
        feet: Point,
        players: &[Point],
    ) {
        let [x, _, z] = cell(feet);
        for marker in structures::monument_residents(w.generator(), w.seed(), [x, z]) {
            if self.sentries.occupied.contains(&marker)
                || dist(base(marker), feet) > ACTIVE_RADIUS * ACTIVE_RADIUS
                || w.loaded_block(marker).is_none()
            {
                continue;
            }
            // Visiting in Peaceful spends the marker even in an edited room.
            // Disabling monster spawns postpones the visit in spawn_near.
            if self.rules.difficulty != Difficulty::Peaceful {
                let elder = Mob::unowned(ElderGuardian, base(marker), false);
                if !self.may_spawn(ElderGuardian)
                    || !flooded(w, marker)
                    || !self.room_for(elder)
                    || !self.clear_of_travelers(w, elder, players)
                {
                    continue;
                }
                self.spawn_creature(elder.at, ElderGuardian);
                self.sentries.residents.insert(self.next_id);
            }
            self.sentries.occupied.insert(marker);
        }
    }
}

// A two-block elder centered in the marker cell reaches both neighbors.
// Wait for the whole space to be streamed, even across a corner.
fn flooded(w: &World, [x, y, z]: Cell) -> bool {
    (x - 1..=x + 1).all(|i| {
        (z - 1..=z + 1)
            .all(|j| (y..=y + 1).all(|k| w.loaded_block([i, k, j]) == Some(Block::Water)))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use Generator::{Trials, Watersheds};

    const SEED: u64 = 3_905_553;

    fn temple(layout: Generator, x: i32, z: i32) -> (World, Cell) {
        let mut w = World::with_generator(SEED, layout);
        let site = structures::sites_in(layout, SEED, ChunkPos::at(x, z))
            .into_iter()
            .find(|s| s.kind == structures::Kind::OceanMonument)
            .unwrap();
        for i in [x - 14, x, x + 14] {
            for j in [z - 14, z, z + 14] {
                w.column(ChunkPos::at(i, j));
            }
        }
        (w, site.origin)
    }

    fn reload(l: &Life) -> Life {
        serde_json::from_slice(&serde_json::to_vec(l).unwrap()).unwrap()
    }

    // A visit can also populate dark caves below the monument. Account
    // for every actor, keeping the three residents out of the wild pool.
    fn elders(l: &Life, observer: Point) -> Vec<&Entity> {
        let (residents, wild): (Vec<_>, Vec<_>) = l
            .entities
            .iter()
            .partition(|e| matches!(e.body, Body::Creature(ElderGuardian)));
        assert_eq!(residents.len(), 3);
        assert_eq!(l.sentries.residents.len(), 3);
        for e in &residents {
            assert!(l.sentries.residents.contains(&e.id));
            assert!(!l.wild_since.contains_key(&e.id));
        }
        for e in wild {
            assert!(
                matches!(e.body, Body::Creature(k) | Body::Young(k) if k.monster()),
                "{e:?}"
            );
            assert!(dist(e.at, observer) > 24. * 24.);
            assert!(l.wild_since.contains_key(&e.id));
            assert!(!l.sentries.residents.contains(&e.id));
        }
        residents
    }

    #[test]
    fn three_persistent_elders_in_actual_flooded_rooms_after_each_turn() {
        for (x, z, wings) in [
            (-20152, -5352, [[-9, -6], [9, -6]]),
            (728, 5400, [[6, -9], [6, 9]]),
            (-8872, -264, [[9, 6], [-9, 6]]),
            (712, -2360, [[-6, 9], [-6, -9]]),
        ] {
            let (mut w, [_, y, _]) = temple(Trials, x, z);
            let here = base([x + 3, y + 6, z]);
            let mut l = Life {
                time: 20,
                ..Life::default()
            };
            l.rules.spawn_animals = false;
            let count = w.loaded_count();
            l.spawn_near(&mut w, &[here, here]);
            assert_eq!(count, w.loaded_count());
            let rooms = wings.map(|[dx, dz]| [x + dx, y + 1, z + dz]);
            let expected = [rooms[0], rooms[1], [x, y + 6, z]];
            assert_eq!(l.sentries.occupied, expected.into());
            for (elder, p) in elders(&l, here).into_iter().zip(expected) {
                assert_eq!(elder.at, base(p));
                assert_eq!(elder.health, 80);
            }
        }
    }

    #[test]
    fn current_monument_visits_defer_and_deaths_stay_spent() {
        let (mut w, [x, y, z]) = temple(Watersheds, 600, 216);
        let near = base([x + 3, y + 6, z]);
        let crown = [x, y + 6, z];
        let mut l = Life::default();
        l.rules.spawn_animals = false;
        l.rules.spawn_monsters = false;
        l.time = 20;
        l.spawn_near(&mut w, &[near]);
        assert!(l.sentries.occupied.is_empty());
        l = reload(&l);
        l.rules.spawn_monsters = true;
        l.spawn_near(&mut w, &[near, base(crown)]);
        assert_eq!(l.sentries.occupied.len(), 2);
        assert!(!l.sentries.occupied.contains(&crown));
        l = reload(&l);
        l.spawn_near(&mut w, &[near]);
        let id = elders(&l, near)[2].id;
        let index = l.entities.iter().position(|e| e.id == id).unwrap();
        let victim = l.entities.remove(index);
        assert_eq!(cell(victim.at), crown);
        l.finish_creature(&mut w, victim, 0);
        l = reload(&l);
        l.time = 39;
        l.tick(&mut w, &[near]);
        assert_eq!(l.sentries.residents.len(), 2);
        assert_eq!(l.sentries.occupied.len(), 3);
        assert_eq!(
            l.entities
                .iter()
                .filter(|e| matches!(e.body, Body::Creature(ElderGuardian)))
                .count(),
            2
        );
    }

    #[test]
    fn a_partial_wing_waits_for_water_space_and_an_active_observer() {
        // The north wing's last row is across the signed chunk seam.
        let (x, y, z) = (
            706,
            structures::monument_residents(Trials, SEED, [712, -2360])[1][1],
            -2369,
        );
        let wing = [x, y, z];
        let mut w = World::with_generator(SEED, Trials);
        assert_eq!(w.get(x, y, z), Block::Water);
        let mut l = Life::default();
        let near = base([x, y, z - 4]);
        let visit = |l: &mut Life, w: &World, p: Point| l.monument_residents(w, p, &[p]);
        visit(&mut l, &w, near);
        assert_eq!(w.loaded_count(), 1);
        assert!(l.sentries.occupied.is_empty());
        w.set(x + 1, y + 1, z + 1, Block::Glass);
        visit(&mut l, &w, near);
        assert!(!l.sentries.occupied.contains(&wing));
        w.set(x + 1, y + 1, z + 1, Block::Water);
        l = reload(&l);
        let mut edge = base(wing);
        edge[2] -= ACTIVE_RADIUS;
        visit(&mut l, &w, [edge[0], edge[1], edge[2] - 0.25]);
        assert!(!l.sentries.occupied.contains(&wing));
        l.entity(base(wing), Body::Creature(Creature::Squid), 10);
        visit(&mut l, &w, edge);
        assert!(!l.sentries.occupied.contains(&wing));
        l.entities.pop();
        visit(&mut l, &w, edge);
        assert!(l.sentries.occupied.contains(&wing));
        assert_eq!(w.loaded_count(), 2);
    }

    #[test]
    fn the_last_free_slot_spends_one_room_then_retries_the_others() {
        let (w, [x, y, z]) = temple(Trials, 712, -2360);
        let near = base([x + 3, y + 6, z]);
        let mut l = Life::default();
        for _ in 0..256 {
            l.spawn_creature(near, Creature::Squid);
        }
        l.monument_residents(&w, near, &[near]);
        assert!(l.sentries.occupied.is_empty());
        l.entities.pop();
        l.monument_residents(&w, near, &[near]);
        assert_eq!(l.entities.len(), 256);
        assert_eq!(l.sentries.occupied.len(), 1);
        l.entities.drain(..2);
        l.monument_residents(&w, near, &[near]);
        assert_eq!(l.entities.len(), 256);
        assert_eq!(l.sentries.occupied.len(), 3);
    }
}
