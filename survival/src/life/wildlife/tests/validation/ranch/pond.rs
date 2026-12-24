use super::*;

fn bucket(id: u16, meta: u64) -> Stack {
    Stack { id, meta, count: 1 }
}

#[test]
fn only_canonical_health_coat_age_and_timers_cross_inventory_boundaries() {
    for s in [
        Stack {
            count: 2,
            ..Stack::one(524)
        },
        Stack {
            count: 0,
            ..Stack::one(525)
        },
        bucket(524, 5),
        bucket(524, 14 << 3),
        bucket(524, 24_001 << 7),
        bucket(524, 1 << 22),
        bucket(524, 6001 << 23),
        bucket(524, 2401 << 36),
        bucket(524, 1 << 48),
        bucket(524, (1 << 7) | (1 << 23)),
        bucket(525, 1),
        bucket(525, 6 << 3),
        bucket(525, 24_000 << 7),
        bucket(525, (1 << 22) | (1 << 7)),
        bucket(525, 1 << 23),
        bucket(525, 1 << 36),
        bucket(525, u64::MAX),
    ] {
        assert!(!s.valid() && !s.valid_for_transfer(), "{s:?}");
        assert!(serde_json::from_slice::<Stack>(&serde_json::to_vec(&s).unwrap()).is_err());
    }
    for s in [
        Stack::one(524),
        Stack::one(525),
        bucket(524, (24_000 << 7) | (1 << 22)),
        bucket(525, 1 << 22),
        bucket(525, (23_999 << 7) | (5 << 3)),
        bucket(524, 4 | (13 << 3) | (6000 << 23) | (2400 << 36)),
    ] {
        assert!(
            s.valid() && s.valid_for_transfer() && s.requires_block_palette(),
            "{s:?}"
        );
        assert_eq!(s.damage(), 0);
        assert_eq!(s.meta as f64 as u64, s.meta);
        let as_json = serde_json::to_vec(&s).unwrap();
        assert_eq!(serde_json::from_slice::<Stack>(&as_json).unwrap(), s);
        let (mut a, _) = farmer(Survival);
        assert!(a.pack.items.insert(s).is_none());
        assert!(a.pack.items.insert(s).is_none());
        assert_eq!(saved(&a).pack.items.belt[..2], [Some(s); 2]);
    }
}

#[test]
fn actual_hand_and_save_round_trip_keep_age_health_and_clear_stale_courtship() {
    for mode in [Survival, Creative] {
        for (body, hp, age, coat, s) in [
            (
                Body::Young(Frog),
                3,
                1700,
                0,
                bucket(525, (3 << 3) | (1700 << 7)),
            ),
            (
                Body::Young(Axolotl),
                7,
                8700,
                3,
                bucket(524, 3 | (7 << 3) | (15300 << 7)),
            ),
            (
                Body::Creature(Axolotl),
                1,
                0,
                4,
                bucket(524, 4 | (13 << 3) | (6000 << 23) | (2400 << 36)),
            ),
        ] {
            let (mut l, mut w) = arena();
            let (mut a, mut p) = farmer(mode);
            p.pitch = -0.64;
            l.entity(point(0, -2), body, hp);
            let old = l.next_id;
            l.entities[0].fleece = coat;
            l.entities[0].age = age;
            if matches!(body, Body::Creature(_)) {
                l.environment.cooldown.insert(old, l.time + 6000);
                l.families.hunt_pause.insert(old, l.time + 2400);
            }
            l.families.fed(old, 7);
            l.environment.love.insert(old, l.time + 600);
            a.pack.items.belt[0] = Some(Stack::one(326));
            press(&mut l, &mut w, &mut a, &p, Use);
            assert!(l.entities.is_empty(), "{body:?}");
            assert!(!l.environment.love.contains_key(&old));
            assert!(!l.environment.cooldown.contains_key(&old));
            assert!(l.families.hunt_pause.is_empty());
            l = reload(&l);
            a = saved(&a);
            let i = usize::from(mode == Creative);
            assert_eq!(a.pack.items.belt[i], Some(s));
            if mode == Creative {
                assert_eq!(a.pack.items.belt[0], Some(Stack::one(326)));
            }
            p.slot = i;
            press(&mut l, &mut w, &mut a, &p, Use);
            assert_eq!(
                a.pack.items.belt[i],
                Some(if mode == Creative { s } else { Stack::one(325) })
            );
            assert_eq!(l.entities.len(), 1);
            let restored = reload(&l);
            let e = &restored.entities[0];
            assert_ne!(e.id, old);
            assert_eq!((e.fleece, e.health, e.age), (coat, hp, age));
            assert_eq!(w.loaded_block(cell(e.at)), Some(Block::Water));
            assert!(restored.environment.love.is_empty());
            if matches!(body, Body::Creature(_)) {
                assert_eq!(restored.environment.cooldown[&e.id], restored.time + 6000);
                assert_eq!(restored.families.hunt_pause[&e.id], restored.time + 2400);
            }
        }
    }
}

#[test]
fn dry_blocked_and_missing_cells_never_lose_a_packed_amphibian() {
    for (id, meta) in [(524, (24000 << 7) | (1 << 22)), (525, 1 << 22)] {
        let s = bucket(id, meta);
        let (mut l, mut w) = arena();
        let (mut a, _) = farmer(Survival);
        let far = [5000, Y, 5000];
        assert_eq!(l.release_pond(&mut w, far, s), None);
        assert_eq!(w.loaded_block(far), None);
        assert_eq!(l.release_pond(&mut w, [0, Y - 1, -2], s), None);
        let p = [0, Y, -2];
        assert_eq!(l.release_pond(&mut w, p, s), Some(325));
        assert_eq!(l.release_pond(&mut w, p, s), None);
        let old = l.next_id;
        l = reload(&l);
        assert!(l.flowers.locked(old));
        ticks(&mut l, &mut w, point(0, 0), 10);
        assert_eq!(mob(&l, old).age, 0);
        for held in [None, Some(Stack::one(325))] {
            a.pack.items.belt[0] = held;
            assert!(!l.capture_pond(&mut a, 0, 0));
        }
        a.pack.items.belt[0] = Some(Stack::one(326));
        let hp = l.entities[0].health;
        l.entities[0].health = 0;
        assert!(l.capture_pond(&mut a, 0, 0));
        assert_eq!(a.pack.items.belt[0], Some(Stack::one(326)));
        l.entities[0].health = hp;
        assert!(l.capture_pond(&mut a, 0, 0));
        assert_eq!(a.pack.items.belt[0], Some(s));
        assert!(!l.flowers.locked(old));
        assert!(l.entities.is_empty());
    }
}

#[test]
fn powered_release_uses_the_payload_or_ejects_the_bucket_once_after_restart() {
    for s in [
        bucket(524, 2 | (7 << 3) | (22100 << 7)),
        bucket(525, (2 << 3) | (1800 << 7)),
    ] {
        for blocked in [true, false] {
            let (mut l, mut w) = arena();
            let source = [0, Y, -1];
            let switch = [0, Y + 1, -1];
            for (p, b) in [(source, Block::Dispenser), (switch, Block::Lever)] {
                w.set(p[0], p[1], p[2], b);
                l.machines.edit(&mut w, p, [0., 0., -1.], [0, -1, 0]);
            }
            if blocked {
                w.set(0, Y, -2, Block::Stone);
            }
            assert!(l.machines.load_dispenser(&mut w, source, s.id, s.meta, 1));
            l.machines.interact(&mut w, switch, 0);
            ticks(&mut l, &mut w, point(0, 4), 2);
            l = reload(&l);
            ticks(&mut l, &mut w, point(0, 4), 6);
            assert_eq!(
                l.machines.take_dispenser_if(source, |_, _| true),
                (!blocked).then_some((325, 0))
            );
            assert_eq!(l.entities.len(), 1);
            if blocked {
                assert_eq!(drops(&l), [s]);
            } else {
                let e = &l.entities[0];
                let (kind, age, hp, color) = if s.id == 524 {
                    (Axolotl, 1900, 7, 2)
                } else {
                    (Frog, 1800, 4, 0)
                };
                assert!(matches!(e.body,Body::Young(k) if k==kind));
                assert!((age..=age + 8).contains(&e.age));
                assert_eq!((e.health, e.fleece), (hp, color));
                assert_eq!(w.get(0, Y, -2), Block::Water);
            }
        }
    }
}

#[test]
fn water_obeys_the_dimension_and_crowding_at_other_sites_never_discards_the_resident() {
    for g in [
        Generator::CURRENT,
        Generator::RegionalNether,
        Generator::RegionalEnd,
    ] {
        let (mut l, mut w) = arena_in(g);
        let at = [0, Y, 0];
        for _ in 0..300 {
            l.entity(point(18, 5), Body::Creature(Cow), 10);
        }
        let s = bucket(524, 2 | (14 << 7));
        assert_eq!(l.release_pond(&mut w, at, s), Some(325));
        let e = mob(&l, l.next_id);
        assert!(matches!(e.body, Body::Young(Axolotl)));
        assert_eq!((e.age, e.fleece, e.health), (23_986, 2, 14));
        assert_eq!(
            w.get(0, Y, 0),
            if g.is_nether() {
                Block::Air
            } else {
                Block::Water
            }
        );
        assert_eq!(l.release_pond(&mut w, at, s), None);
    }
}

#[test]
fn a_full_creative_pack_never_duplicates_a_captured_specimen() {
    let (mut l, mut w) = arena();
    let (mut a, mut p) = farmer(Creative);
    p.pitch = -0.64;
    a.pack.items.belt.fill(Some(Stack::one(1)));
    a.pack.items.bag.fill(Some(Stack::one(1)));
    a.pack.items.belt[0] = Some(Stack::one(326));
    for body in [Body::Young(Frog), Body::Creature(Axolotl)] {
        l.entity(point(0, -2), body, 5);
        press(&mut l, &mut w, &mut a, &p, Use);
        press(&mut l, &mut w, &mut a, &p, RepeatUse);
        assert!(l.entities.is_empty());
        assert_eq!(a.pack.items.belt[0], Some(Stack::one(326)));
        assert!(
            a.pack
                .items
                .belt
                .iter()
                .chain(&a.pack.items.bag)
                .flatten()
                .all(|s| matches!(s.id, 1 | 326))
        );
    }
}

#[test]
fn lead_care_respects_species_anger_and_release_on_capture() {
    for (body, angry, allowed, pitch) in [
        (Body::Young(Frog), false, false, -0.64),
        (Body::Creature(Frog), false, true, -0.6),
        (Body::Creature(Turtle), false, false, -0.64),
        (Body::Creature(Axolotl), false, true, -0.64),
        (Body::Young(Axolotl), false, true, -0.64),
        (Body::Creature(Dolphin), false, true, -0.6),
        (Body::Creature(Nautilus), false, true, -0.6),
        (Body::Creature(ZombieNautilus), true, false, -0.6),
        (Body::Creature(Nautilus), true, false, -0.6),
        (Body::Creature(Sniffer), false, true, -0.25),
    ] {
        let (mut l, mut w) = arena();
        let (mut a, mut p) = farmer(Survival);
        p.pitch = pitch;
        l.entity(point(0, -2), body, 5);
        if angry {
            l.environment.angry.insert(l.next_id, 100);
        }
        a.pack.items.belt[0] = Some(Stack::one(420));
        press(&mut l, &mut w, &mut a, &p, Use);
        assert_eq!(l.leads.len(), usize::from(allowed), "{body:?}");
        assert_eq!(a.pack.items.belt[0].is_none(), allowed);
        if matches!(body, Body::Creature(Axolotl) | Body::Young(Axolotl)) {
            l = reload(&l);
            a.pack.items.belt[0] = Some(Stack::one(326));
            press(&mut l, &mut w, &mut a, &p, Use);
            assert!(l.leads.is_empty());
            assert_eq!(a.pack.items.belt[0].unwrap().id, 524);
            assert_eq!(drops(&l), [Stack::one(420)]);
        }
    }
}

#[test]
fn only_a_live_reef_fish_feeds_an_axolotl_and_water_is_returned_once() {
    for mode in [Survival, Creative] {
        for young in [false, true] {
            let (mut l, mut w) = arena();
            let (mut a, mut p) = farmer(mode);
            p.pitch = -0.64;
            l.entity(
                point(0, -2),
                if young {
                    Body::Young(Axolotl)
                } else {
                    Body::Creature(Axolotl)
                },
                3,
            );
            let id = l.next_id;
            for held in [349, 341, 520, 521, 522] {
                assert!(!Axolotl.accepts_food(held));
            }
            for n in 1..=2 {
                a.pack.items.belt[0] = Some(Stack::one(519));
                press(&mut l, &mut w, &mut a, &p, Use);
                l = reload(&l);
                let e = mob(&l, id);
                assert_eq!(e.health, 3);
                if young {
                    assert_eq!(e.age, if n == 1 { 2400 } else { 4560 });
                    assert!(!l.environment.love.contains_key(&id));
                } else {
                    assert_eq!(l.environment.love[&id], l.time + 600);
                }
                let fed = young || n == 1;
                assert_eq!(
                    a.pack.items.belt[0],
                    Some(Stack::one(if mode == Survival && fed { 326 } else { 519 }))
                );
                assert_eq!(
                    a.pack.items.belt[1],
                    (mode == Creative).then_some(Stack::one(326))
                );
                assert_eq!(a.pack.items.belt[2], None);
                assert_eq!(l.entities.len(), 1);
            }
        }
    }
}

fn pond_lane(w: &mut World) {
    for x in -10..=10 {
        for z in -2..=2 {
            for h in Y..=Y + 2 {
                w.set(x, h, z, Block::Water);
            }
        }
    }
}

#[test]
fn both_ages_swim_to_a_bucket_and_a_tadpole_accepts_only_slime() {
    for (body, food, hp) in [
        (Body::Creature(Axolotl), 519, 14),
        (Body::Young(Axolotl), 519, 14),
        (Body::Young(Frog), 341, 6),
    ] {
        let (mut l, mut w) = arena();
        pond_lane(&mut w);
        let (mut a, p) = player(44, 4);
        a.pack.items.belt[0] = Some(Stack::one(food));
        l.entity(point(-4, 0), body, hp);
        let id = l.next_id;
        for _ in 0..20 {
            l.tick_players(&mut w, [(&a, &p)]);
        }
        assert!(mob(&l, id).at[0] > -2.);
        assert_eq!(l.brains[&id].plan.goal, Goal::Follow);
        l = reload(&l);
        for _ in 0..65 {
            l.tick_players(&mut w, [(&a, &p)]);
        }
        let delta = dist(mob(&l, id).at, p.feet).sqrt();
        assert!((1.3..1.5).contains(&delta), "{body:?} {delta}");
        a.pack.items.belt[0] = Some(Stack::one(if food == 341 { 519 } else { 341 }));
        l.tick_players(&mut w, [(&a, &p)]);
        assert_ne!(l.brains[&id].plan.goal, Goal::Follow);
        a.pack.items.belt[0] = Some(Stack::one(food));
        w.set(4, Y, 0, Block::Stone);
        w.set(4, Y + 1, 0, Block::Stone);
        l.tick_players(&mut w, [(&a, &p)]);
        assert_ne!(l.brains[&id].plan.goal, Goal::Follow);
    }
}

#[test]
fn an_aquatic_birth_requires_room_and_water_and_keeps_the_coat_through_growth() {
    let (mut l, mut w) = arena();
    for x in [-2, 2] {
        l.entity(point(x, 0), Body::Creature(Axolotl), 14);
        l.entities.last_mut().unwrap().fleece = 4;
        l.environment.love.insert(l.next_id, l.time + 600);
    }
    let spectator = point(8, 5);
    ticks(&mut l, &mut w, spectator, 70);
    assert_eq!(l.entities.len(), 2);
    assert!(l.environment.cooldown.is_empty());
    pond_lane(&mut w);
    ticks(&mut l, &mut w, spectator, 18);
    l = reload(&l);
    ticks(&mut l, &mut w, spectator, 60);
    assert_eq!(l.environment.cooldown.len(), 2);
    let child = l
        .entities
        .iter_mut()
        .find(|e| matches!(e.body, Body::Young(Axolotl)))
        .unwrap();
    assert_eq!((child.health, child.fleece), (14, 4));
    assert_eq!(w.loaded_block(cell(child.at)), Some(Block::Water));
    let id = child.id;
    child.age = 23_999;
    ticks(&mut l, &mut w, spectator, 1);
    assert!(matches!(mob(&l, id).body, Body::Creature(Axolotl)));
    assert_eq!(mob(&l, id).fleece, 4);
}

#[test]
fn beached_amphibians_reach_a_pool_and_recover_full_air_before_the_damage_boundary() {
    for (body, supply, hp) in [
        (Body::Creature(Axolotl), 6000, 14),
        (Body::Young(Axolotl), 6000, 14),
        (Body::Young(Frog), 300, 6),
    ] {
        let (mut l, mut w) = arena();
        l.entity(point(-2, 0), body, hp);
        let id = l.next_id;
        let viewer = point(8, 0);
        ticks(&mut l, &mut w, viewer, 2);
        assert_eq!(l.brains[&id].pond_air, Some(2));
        l.brains.get_mut(&id).unwrap().pond_air = Some(supply + 18);
        l = reload(&l);
        ticks(&mut l, &mut w, viewer, 1);
        assert_eq!(mob(&l, id).health, hp);
        ticks(&mut l, &mut w, viewer, 1);
        assert_eq!(mob(&l, id).health, hp - 2);
        l.brains.get_mut(&id).unwrap().pond_air = Some(supply - 200);
        w.set(0, Y, 0, Block::Water);
        if !matches!(body, Body::Young(Frog)) {
            ticks(&mut l, &mut w, viewer, 25);
            assert_eq!(mob(&l, id).at, point(-2, 0));
            w.set(0, Y + 1, 0, Block::Water);
        }
        ticks(&mut l, &mut w, viewer, 80);
        assert_eq!(cell(mob(&l, id).at), [0, Y, 0], "{body:?}");
        assert_eq!(l.brains[&id].pond_air, None);
        assert_eq!(mob(&l, id).health, hp - 2);
    }
}

mod hunting;
