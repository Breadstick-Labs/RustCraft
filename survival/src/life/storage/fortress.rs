//! Fields and Watersheds share the same Nether terrain. Furnish the
//! fortress only on a live visit from a Fields world. Both placement
//! and removal become ordinary saved edits, so neither reopening nor
//! streaming the room back in can replenish the supplies.
use super::*;
use rustcraft_voxel::{ChunkPos, structures};
use std::collections::BTreeSet;

impl Life {
    pub(in crate::life) fn fortress_supplies(
        &mut self,
        w: &mut World,
        feet: &[Point],
        players: &[wildlife::Observer],
    ) {
        let mut visited = BTreeSet::new();
        let mut rooms = BTreeSet::new();
        for player in players.iter().filter(|p| p.active) {
            let [x, _, z] = cell(player.feet);
            let column = ChunkPos::at(x, z);
            if !visited.insert(column) {
                continue;
            }
            for site in structures::sites_in(w.generator(), w.seed(), column) {
                if site.kind == structures::Kind::NetherFortress {
                    rooms.insert(site.origin);
                }
            }
        }
        for [x, y, z] in rooms {
            // Opposite alcoves in the room, inside the walls but clear
            // of the wart beds, cage and the approaches to both bridges.
            for side in [-1, 1] {
                let p = [x + side * 6, y + 1, z - side * 6];
                let floor = [p[0], y, p[2]];
                let above = [p[0], y + 2, p[2]];
                if [p, floor, above]
                    .into_iter()
                    .any(|q| w.edited_block(q).is_some())
                    || adjacent(p).into_iter().any(|q| w.edited_block(q).is_some())
                    || w.loaded_cell(p) != Some(Block::Air)
                    || w.loaded_cell(floor) != Some(Block::NetherBricks)
                    || w.loaded_cell(above) != Some(Block::Air)
                    || self.environment.chests.contains_key(&p)
                {
                    continue;
                }
                let block = Block::Chest.chest_pose(if side < 0 { 0 } else { 2 }, 0);
                let bodies = FarmOccupants {
                    players: feet,
                    entities: &self.entities,
                    user: None,
                };
                let shape = rustcraft_voxel::shape::resolve(block, p, true, |q| w.loaded_state(q));
                if !self.placement_blocked(bodies, p, &shape) && self.change(w, p, block) {
                    self.environment
                        .chests
                        .insert(p, supplies(site_seed(w.seed(), p)));
                }
            }
        }
    }
}

fn supplies(seed: u64) -> Chest {
    let mut slots = [None; 27];
    let mut roll = mix(seed);
    for slot in slots.iter_mut().take(2 + (roll % 3) as usize) {
        roll = mix(roll.wrapping_add(1));
        let (id, min, choices) = match roll % 78 {
            0..=4 => (264, 1, 3),
            5..=9 => (265, 1, 5),
            10..=24 => (266, 1, 3),
            25..=29 => (283, 1, 1),
            30..=34 => (315, 1, 1),
            35..=39 => (259, 1, 1),
            40..=44 => (372, 3, 5),
            45..=54 => (329, 1, 1),
            55..=62 => (418, 1, 1),
            63..=67 => (513, 1, 1),
            68..=72 => (417, 1, 1),
            73..=75 => (419, 1, 1),
            _ => (49, 2, 3),
        };
        let count = min + ((roll / 78) % choices) as u8;
        *slot = Some(Stack {
            count,
            ..Stack::one(id)
        });
    }
    if mix(seed ^ u64::from(crate::trim::RIB)).is_multiple_of(15) {
        slots[4] = Some(Stack::one(crate::trim::RIB));
    }
    slots
}

#[cfg(test)]
mod tests {
    use super::*;
    use rustcraft_voxel::Generator;

    #[test]
    fn independent_rib_chance_preserves_two_to_four_bridge_draws() {
        let mut templates = 0;
        let mut seen = BTreeSet::new();
        for seed in 0..16384 {
            let items = supplies(seed);
            assert!((2..=4).contains(&items[..4].iter().flatten().count()));
            assert!(items[5..].iter().all(Option::is_none));
            if let Some(s) = items[4] {
                assert_eq!(s, Stack::one(751));
                templates += 1;
            }
            for &s in items[..4].iter().flatten() {
                assert!(s.valid());
                seen.insert(s.id);
                let range = match s.id {
                    264 | 266 => 1..=3,
                    265 => 1..=5,
                    372 => 3..=7,
                    49 => 2..=4,
                    283 | 315 | 259 | 329 | 418 | 513 | 417 | 419 => 1..=1,
                    _ => panic!("unexpected {s:?}"),
                };
                assert!(range.contains(&s.count));
            }
        }
        assert_eq!(seen.len(), 13);
        assert!((955..=1230).contains(&templates), "{templates}");
    }

    #[test]
    fn only_fields_visits_furnish_pristine_fortresses_once() {
        let view = structures::preview(structures::Kind::NetherFortress);
        let [x, y, z] = view.origin;
        let shelf = [x + 6, y + 1, z - 6];
        let blocked = [x - 6, y + 1, z + 6];
        for home in [Generator::Watersheds, Generator::Fields] {
            let mut w = World::with_generator(view.seed, home.nether());
            let mut l = Life::default();
            l.rules.spawn_animals = false;
            l.rules.spawn_monsters = false;
            let mut a = Explorer::default();
            a.journey.set_home(home);
            let mut player = Player::in_world(&w);
            player.relocate([x as f32 + 0.5, (y + 1) as f32, z as f32 + 0.5]);
            assert_eq!(w.block_state(shelf), Block::Air);
            assert_eq!(w.block_state(blocked), Block::Air);
            assert!(l.change(&mut w, blocked, Block::Stone));
            l.tick_players(&mut w, [(&a, &player)]);
            assert_eq!(w.block_state(blocked), Block::Stone);
            assert_eq!(w.block_state(shelf).is_chest(), home.has_fields());
            assert_eq!(l.chest(shelf).is_some(), home.has_fields());
            if !home.has_fields() {
                continue;
            }
            assert_eq!(
                l.chest(shelf).unwrap(),
                &supplies(site_seed(view.seed, shelf))
            );
            l.environment.chests.insert(shelf, [None; 27]);
            let mut l: Life = serde_json::from_slice(&serde_json::to_vec(&l).unwrap()).unwrap();
            l.time = 20;
            l.tick_players(&mut w, [(&a, &player)]);
            assert_eq!(l.chest(shelf), Some(&[None; 27]));
            assert!(l.change(&mut w, shelf, Block::Air));
            assert!(l.change(&mut w, blocked, Block::Air));
            let mut bytes = Vec::new();
            w.snapshot().write_to(&mut bytes).unwrap();
            let mut restored = World::from_bytes(&bytes).unwrap();
            for p in [shelf, blocked] {
                assert_eq!(restored.block_state(p), Block::Air);
            }
            l.time = 40;
            l.tick_players(&mut restored, [(&a, &player)]);
            for p in [shelf, blocked] {
                assert_eq!(restored.block_state(p), Block::Air);
            }
        }
    }
}
