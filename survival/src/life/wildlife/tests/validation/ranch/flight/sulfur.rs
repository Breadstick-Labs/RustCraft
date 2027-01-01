use super::*;

#[test]
fn cold_requires_ground_contact_even_when_crossing_a_block_in_flight() {
    for item in [4172, 4171] {
        let (mut l, mut w) = arena();
        let id = equip(&mut l, 0, item);
        l.entities[0].at[1] += 0.18;
        fire(&mut l, id, 16., 1.);
        for x in 0..=6 {
            w.set(x, Y - 1, -3, Block::Water);
        }
        for t in 1..=5 {
            if t == 2 {
                l = reload(&l);
            }
            l.tick(&mut w, &[point(0, 5)]);
            let at = mob(&l, id).at;
            assert!(at[0] > 1.);
            let grounded = at[1] < Y as f32 + 0.004;
            assert_eq!(grounded, t >= 4, "{item} {t} {at:?}");
            let tile = w.get(at[0] as i32, Y - 1, -3);
            assert_eq!(
                tile == Block::FrostedIce,
                item == 4172 && grounded,
                "{item} {t} {at:?}"
            );
        }
    }
}

#[test]
fn cold_activates_on_equip_and_vertical_landing_but_not_on_every_idle_tick() {
    for raised in [false, true] {
        let (mut l, mut w) = arena();
        let id = equip(&mut l, 0, 4172);
        if raised {
            l.entities[0].at[1] += 0.18;
        }
        for (x, z) in [(0, -3), (0, -5), (2, -4), (1, -1)] {
            w.set(x, Y - 1, z, Block::Water);
        }
        w.set(1, Y, -1, Block::Glass);
        l = reload(&l);
        if raised {
            ticks(&mut l, &mut w, point(0, 5), 2);
            assert!(mob(&l, id).at[1] > Y as f32 + 0.05);
            assert_eq!(w.get(0, Y - 1, -3), Block::Water);
        }
        l.tick(&mut w, &[point(0, 5)]);
        assert_eq!(w.get(0, Y - 1, -3), Block::FrostedIce, "raised {raised}");
        assert_eq!(w.get(2, Y - 1, -4), Block::FrostedIce);
        assert_eq!(w.get(0, Y - 1, -5), Block::Water);
        assert_eq!(w.get(1, Y - 1, -1), Block::Water);
        w.set(0, Y - 1, -3, Block::Water);
        l = reload(&l);
        ticks(&mut l, &mut w, point(0, 5), 3);
        assert_eq!(w.get(0, Y - 1, -3), Block::Water);
    }
}

#[test]
fn airborne_cargo_and_fuse_pause_when_its_own_column_is_unloaded() {
    for item in [46, 35, 4172] {
        let (mut l, mut w) = arena();
        let id = equip(&mut l, 5, item);
        fire(&mut l, id, 4., 0.5);
        assert_eq!(l.families.prime_cube(id, 120), item == 46);
        l.tick(&mut w, &[point(0, 5)]);
        let air = mob(&l, id).at;
        assert!(air[1] > Y as f32);
        let mut warm = reload(&l);
        warm.tick(&mut w, &[point(0, 5)]);
        w.unload(rustcraft_voxel::ChunkPos::at(5, -2));
        l = reload(&l);
        ticks(&mut l, &mut w, point(0, 5), 2);
        assert!(w.loaded_block([5, Y, -2]).is_none(), "item {item}");
        assert_eq!(mob(&l, id).at, air);
        assert_eq!(
            l.families.primer.get(&id).copied(),
            (item == 46).then_some(119)
        );
        w.get(5, Y, -2);
        l = reload(&l);
        l.tick(&mut w, &[point(0, 5)]);
        assert_eq!(mob(&l, id).at, mob(&warm, id).at);
        assert_eq!(
            l.families.primer.get(&id).copied(),
            (item == 46).then_some(118)
        );
    }
}

#[test]
fn stale_payloads_cannot_arm_the_next_birth_or_a_growing_juvenile() {
    for grows in [false, true] {
        let (mut l, mut w) = arena();
        let id = l.next_id + 1;
        if grows {
            l.entity(point(0, -2), Body::Young(SulfurCube), 4);
            l.entities[0].age = SulfurCube.growth_ticks() - 1;
        }
        l.families.carried.insert(id, Stack::one(46));
        l.families.pickup_delay.insert(id, 90);
        l.families.primer.insert(id, 60);
        l = reload(&l);
        if !grows {
            assert_eq!(add(&mut l, SulfurCube, 0, -2), id);
        }
        l.tick(&mut w, &[point(0, 5)]);
        assert!(matches!(mob(&l, id).body, Body::Creature(SulfurCube)));
        assert_eq!(l.carried(mob(&l, id)), None, "grows {grows}");
        assert!(!l.families.primer.contains_key(&id));
        assert!(!l.families.pickup_delay.contains_key(&id));
        assert!(drops(&l).is_empty());
    }
}

#[test]
fn first_fire_or_lava_contact_starts_full_fuse_without_spending_a_tick() {
    for source in [Block::Fire, Block::SoulFire, Block::Lava] {
        let (mut l, mut w) = arena();
        let id = equip(&mut l, 0, 46);
        if source == Block::SoulFire {
            w.set(0, Y - 1, -2, Block::SoulSand);
        }
        w.set(0, Y, -2, source);
        l.tick(&mut w, &[point(0, 5)]);
        assert_eq!(l.families.primer.get(&id), Some(&120), "{source:?}");
        l = reload(&l);
        l.tick(&mut w, &[point(0, 5)]);
        assert_eq!(l.families.primer[&id], 119);
        assert_eq!(mob(&l, id).health, 8);
    }
}

#[test]
fn ordinary_cargo_blocks_physical_impacts_but_not_contact_heat() {
    for (source, damage) in [(Block::Fire, 1), (Block::SoulFire, 2), (Block::Lava, 4)] {
        let (mut l, mut w) = arena();
        let id = equip(&mut l, 0, 1);
        if source == Block::SoulFire {
            w.set(0, Y - 1, -2, Block::SoulSand);
        }
        w.set(0, Y, -2, source);
        l.tick(&mut w, &[point(0, 5)]);
        assert_eq!(mob(&l, id).health, 8 - damage, "{source:?}");
        l = reload(&l);
        ticks(&mut l, &mut w, point(0, 5), 9);
        assert_eq!(mob(&l, id).health, 8 - damage);
        w.set(0, Y, -2, source);
        l.tick(&mut w, &[point(0, 5)]);
        if source == Block::Lava {
            assert!(!l.entities.iter().any(|e| e.id == id && e.health > 0));
            assert_eq!(
                l.entities
                    .iter()
                    .filter(|e| matches!(e.body, Body::Young(SulfurCube)))
                    .count(),
                2
            );
        } else {
            assert_eq!(mob(&l, id).health, 8 - 2 * damage);
        }
    }
}

#[test]
fn both_empty_sizes_take_contact_damage_before_the_next_hop() {
    for young in [true, false] {
        for source in [Block::MagmaBlock, Block::Fire, Block::Lava] {
            let (mut l, mut w) = arena();
            let hp = if young { 4 } else { 8 };
            let body = if young {
                Body::Young(SulfurCube)
            } else {
                Body::Creature(SulfurCube)
            };
            l.entity(point(0, -2), body, hp);
            let id = l.entities[0].id;
            if source == Block::MagmaBlock {
                w.set(0, Y - 1, -2, source);
            } else {
                w.set(0, Y, -2, source);
            }
            l.tick(&mut w, &[point(0, 5)]);
            let health = l
                .entities
                .iter()
                .find(|e| e.id == id)
                .map_or(0, |e| e.health);
            let damage = if source == Block::Lava { 4 } else { 1 };
            assert_eq!(health, hp - damage, "{young} {source:?}");
        }
    }
}

#[test]
fn absorbed_stone_blocks_magma_damage_but_tnt_ignites() {
    for item in [1, 46] {
        let (mut l, mut w) = arena();
        let id = equip(&mut l, 0, item);
        w.set(0, Y - 1, -2, Block::MagmaBlock);
        l.tick(&mut w, &[point(0, 5)]);
        assert_eq!(
            l.families.primer.get(&id).copied(),
            (item == 46).then_some(120)
        );
        l = reload(&l);
        ticks(&mut l, &mut w, point(0, 5), 12);
        assert_eq!(mob(&l, id).health, 8);
        assert_eq!(
            l.families.primer.get(&id).copied(),
            (item == 46).then_some(108)
        );
    }
}

#[test]
fn only_acceptance_of_explosives_by_an_adult_counts() {
    use crate::progress::Goal as Award;
    for (young, item, tossed) in [
        (true, 46, false),
        (false, 1, false),
        (false, 46, false),
        (false, 46, true),
    ] {
        let (mut l, mut w) = arena();
        let mut a = Explorer {
            owner: 47,
            ..Default::default()
        };
        l.entity(
            point(0, -2),
            if young {
                Body::Young(SulfurCube)
            } else {
                Body::Creature(SulfurCube)
            },
            8,
        );
        if tossed {
            l.drop_stack(point(0, -2), Stack::one(item));
            l.pickups.toss(l.next_id, [0.; 3], a.owner);
            l.entities.last_mut().unwrap().age = 40;
            l = reload(&l);
            l.tick(&mut w, &[point(0, 5)]);
            l.record_progress(&mut a, point(0, 5));
        } else {
            a.pack.items.belt[0] = Some(Stack::one(item));
            assert!(l.pet_use(&mut a, 0, 0, item));
        }
        assert_eq!(
            a.journal.has(Award::ExplosiveCube),
            !young && item == 46,
            "{young} {item} {tossed}"
        );
    }
}
