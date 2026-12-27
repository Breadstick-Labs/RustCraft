use super::*;
use Creature::Camel;

impl Life {
    pub(in crate::life::wildlife) fn village_camels(
        &mut self,
        w: &World,
        feet: Point,
        players: &[Point],
    ) {
        let [x, _, z] = cell(feet);
        for marker in structures::village_camels(w.generator(), w.seed(), [x, z]) {
            let at = base(marker);
            let camel = Mob::unowned(Camel, at, false);
            if self.sentries.occupied.contains(&marker)
                || dist(at, feet) > ACTIVE_RADIUS * ACTIVE_RADIUS
                || !self.may_spawn(Camel)
                || !clear_square(w, marker)
                || !self.room_for(camel)
                || !self.clear_of_travelers(w, camel, players)
            {
                continue;
            }
            self.spawn_creature(at, Camel);
            self.sentries.residents.insert(self.next_id);
            self.sentries.occupied.insert(marker);
        }
    }
}

// A standing adult straddles the eight cells around the marker. Only fill
// the authored open volume, deferring on partial loads and player edits.
fn clear_square(w: &World, [x, y, z]: Cell) -> bool {
    w.loaded_block([x, y - 1, z])
        .is_some_and(terrain::spawn_floor)
        && (x - 1..=x + 1).all(|a| {
            (z - 1..=z + 1).all(|b| {
                w.loaded_block([a, y - 1, b])
                    .is_some_and(|block| !block.tall_barrier())
                    && (y..=y + 2).all(|h| w.loaded_block([a, h, b]) == Some(Block::Air))
            })
        })
}

#[cfg(test)]
mod tests {
    use super::*;
    use rustcraft_voxel::Generator;

    const SEED: u64 = 3_905_553;

    fn village() -> (World, Cell) {
        let mut w = World::with_generator(SEED, Generator::Watersheds);
        let pos = ChunkPos::at(-1336, 40);
        let [x, y, z] = structures::sites_in(w.generator(), SEED, pos)
            .into_iter()
            .find(|s| s.kind == structures::Kind::DesertVillage)
            .unwrap()
            .origin;
        w.column(pos);
        (w, [x, y + 1, z])
    }

    #[test]
    fn a_desert_pack_can_still_choose_a_single_camel_in_raw_skylight() {
        use rustcraft_voxel::Column;
        let mut w = World::with_generator(7, Generator::CopperVeins);
        let p = [-4144, 116, -4080];
        let [x, y, z] = p;
        let chunk = ChunkPos::at(x, z);
        for a in chunk.x - 2..=chunk.x + 2 {
            for b in chunk.z - 2..=chunk.z + 2 {
                w.install(ChunkPos { x: a, z: b }, Column::empty_for(w.generator()));
            }
        }
        for a in x - 8..=x + 8 {
            for b in z - 8..=z + 8 {
                w.set(a, y - 1, b, Block::Sand);
            }
        }
        let mut life = evening();
        assert_eq!(w.light_at(p, 15), 15);
        assert!(life.try_group(&mut w, p, Camel, 43));
        assert_eq!(life.entities.len(), 1);
        assert!(matches!(life.entities[0].body, Body::Creature(Camel)));
        assert!(life.sentries.occupied.is_empty());
        assert!(life.sentries.residents.is_empty());

        let candidate = |w: &mut World| evening().natural_position(Camel, w, p, 43).is_some();
        w.set(x, y - 1, z, Block::Stone);
        assert!(!candidate(&mut w));
        w.set(x, y - 1, z, Block::Sand);
        for a in x - 9..=x + 9 {
            for b in z - 9..=z + 9 {
                w.set(a, y + 4, b, Block::Stone);
            }
        }
        for d in [7, 6] {
            w.set(x + d, y, z, Block::Glowstone);
            assert_eq!(w.light_at(p, 15), 15 - d as u8);
            assert_eq!(candidate(&mut w), d == 6);
            w.set(x + d, y, z, Block::Air);
        }
    }

    fn evening() -> Life {
        // Neither daylight column population nor the 400-tick pasture draw.
        let mut life = Life {
            time: 20,
            ..Default::default()
        };
        life.set_world_time(18_000);
        life.rules.spawn_monsters = false;
        life
    }

    #[test]
    fn the_first_active_camel_step_uses_only_the_loaded_square() {
        let marker = [-19491, 74, -696];
        for manual in [false, true] {
            let mut w = World::with_generator(888721, Generator::Watersheds);
            w.column(ChunkPos::at(marker[0], marker[2]));
            let mut l = evening();
            l.time = 19;
            l.rules.spawn_animals = !manual;
            if manual {
                l.entity(base(marker), Body::Creature(Camel), Camel.max_hp());
            }
            let feet = above(base(marker), 5.);
            l.tick(&mut w, &[feet, feet]);
            assert_eq!(l.entities.len(), 1);
            assert!(matches!(l.entities[0].body, Body::Creature(Camel)));
            assert_eq!(l.sentries.occupied.contains(&marker), !manual);
            assert_eq!(w.loaded_count(), 1, "manual={manual}");
        }
    }

    #[test]
    fn desert_meeting_point_has_one_camel_without_a_pasture_draw() {
        let (mut w, marker) = village();
        let mut l = evening();
        let feet = above(base(marker), 6.);
        l.spawn_near(&mut w, &[feet]);
        let mut camels = l
            .entities
            .iter()
            .filter(|e| matches!(e.body, Body::Creature(Camel)));
        let camel = camels.next().expect("missing camel at the meeting point");
        assert!(camels.next().is_none());
        assert_eq!(camel.at, base(marker));
        assert_eq!(camel.health, Camel.max_hp());
        assert!(l.sentries.occupied.contains(&marker));
        assert!(l.sentries.residents.contains(&camel.id));
        assert!(!l.wild_since.contains_key(&camel.id));
        let id = camel.id;
        let reload =
            |l: &Life| serde_json::from_slice::<Life>(&serde_json::to_vec(l).unwrap()).unwrap();
        let [x, y, z] = marker;
        let pos = ChunkPos::at(x, z);
        w.unload(pos);
        l = reload(&l);
        l.tick(&mut w, &[[x as f32 + 150., y as f32, z as f32]]);
        assert!(w.loaded(pos).is_none());
        assert!(l.sentries.residents.contains(&id));
        w.column(pos);
        l = reload(&l);
        l.entities.iter_mut().find(|e| e.id == id).unwrap().at[0] += 5.;
        l.time = 40;
        l.spawn_near(&mut w, &[feet]);
        assert_eq!(
            l.entities
                .iter()
                .filter(|e| matches!(e.body, Body::Creature(Camel)))
                .count(),
            1
        );
        let index = l.entities.iter().position(|e| e.id == id).unwrap();
        let dead = l.entities.remove(index);
        l.finish_creature(&mut w, dead, 0);
        l.time = 59;
        l = reload(&l);
        l.tick(&mut w, &[feet]);
        assert!(l.sentries.occupied.contains(&marker));
        assert!(!l.sentries.residents.contains(&id));
        assert!(
            !l.entities
                .iter()
                .any(|e| matches!(e.body, Body::Creature(Camel)))
        );
    }

    #[test]
    fn all_three_desert_centers_use_their_rotated_marker_only_when_inhabited() {
        use structures::Kind::{AbandonedVillage, DesertVillage, Village};
        for (g, x, z, kind, offset) in [
            (
                Generator::Watersheds,
                -1336,
                40,
                DesertVillage,
                Some([0, 0]),
            ),
            (
                Generator::Watersheds,
                -1448,
                -1864,
                DesertVillage,
                Some([5, 0]),
            ),
            (
                Generator::Watersheds,
                -1592,
                -2632,
                DesertVillage,
                Some([0, 1]),
            ),
            (Generator::Natural, 2008, -1608, DesertVillage, Some([0, 5])),
            (Generator::Watersheds, -4808, 20456, AbandonedVillage, None),
            (Generator::Watersheds, 1672, 2808, Village, None),
        ] {
            let mut w = World::with_generator(SEED, g);
            let pos = ChunkPos::at(x, z);
            let [_, y, _] = structures::sites_in(g, SEED, pos)
                .into_iter()
                .find(|s| s.kind == kind && s.origin[0] == x && s.origin[2] == z)
                .unwrap()
                .origin;
            if kind == AbandonedVillage {
                assert_eq!(
                    w.surface(x, z).biome,
                    rustcraft_voxel::climate::Biome::Desert
                );
            }
            let markers = structures::village_camels(g, SEED, [x, z]);
            let expected = offset.map(|[dx, dz]| [x + dx, y + 1, z + dz]);
            assert_eq!(markers, expected.as_slice(), "{g:?} {x} {z}");
            let mut life = evening();
            let feet = above(base([x, y, z]), 6.);
            life.village_camels(&w, feet, &[feet]);
            assert_eq!(w.loaded_count(), 0);
            assert!(life.sentries.occupied.is_empty());
            w.column(pos);
            life.village_camels(&w, feet, &[feet]);
            assert_eq!(w.loaded_count(), 1);
            assert_eq!(
                life.entities.iter().map(|e| e.at).collect::<Vec<_>>(),
                expected.map(base).as_slice(),
                "{g:?} {x} {z}"
            );
        }
        for g in [Generator::Void, Generator::Landmarks] {
            assert!(structures::village_camels(g, SEED, [2008, -1608]).is_empty());
        }
    }

    #[test]
    fn a_blocked_meeting_point_retries_inside_the_active_radius() {
        let (mut w, p @ [x, y, z]) = village();
        let mut l = evening();
        let near = above(base(p), ACTIVE_RADIUS);
        let far = above(near, 0.1);
        l.village_camels(&w, far, &[far]);
        l.village_camels(&w, near, &[near, base(p)]);
        l.rules.spawn_animals = false;
        l.spawn_near(&mut w, &[near]);
        l.rules.spawn_animals = true;
        for b in [Block::Water, Block::Fence, Block::GlassPane] {
            w.set(x + 1, y + 1, z + 1, b);
            l.village_camels(&w, near, &[near]);
        }
        w.set(x + 1, y + 1, z + 1, Block::Air);
        l.spawn_creature(base(p), Creature::Rabbit);
        l.village_camels(&w, near, &[near]);
        l.entities.clear();
        assert!(l.sentries.occupied.is_empty());
        l.village_camels(&w, near, &[near]);
        assert!(l.sentries.occupied.contains(&p));
        assert_eq!(l.entities.len(), 1);
    }
}
