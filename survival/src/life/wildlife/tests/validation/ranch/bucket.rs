use super::*;

fn filled(meta: u64) -> Stack {
    Stack {
        meta,
        ..Stack::one(523)
    }
}

#[test]
fn bucket_payload_is_canonical_in_inventory_transfer_and_saves() {
    for bucket in [
        filled(1 << 13),       // no block with a variant
        filled(523),           // nested bucket
        filled(12),            // sand
        filled(1 | (1 << 13)), // variant on stone
        filled(8 << 17),       // dead
        filled(1 << 22),
        filled(u64::MAX),
        Stack {
            count: 2,
            ..filled(0)
        },
    ] {
        assert_eq!(bucket.sulfur_cube(), None, "{bucket:?}");
        assert!(!bucket.valid_for_transfer());
        assert!(serde_json::from_slice::<Stack>(&serde_json::to_vec(&bucket).unwrap()).is_err());
    }
    for hp in 1..=8u16 {
        for meta in 0..16 {
            let item = Stack {
                meta,
                ..Stack::one(35)
            };
            let bucket = filled(35 | meta << 13 | u64::from(8 - hp) << 17);
            assert_eq!(bucket.sulfur_cube(), Some((hp, Some(item))));
            assert!(bucket.valid() && bucket.valid_for_transfer());
            assert_eq!(bucket.damage(), 0);
            assert_eq!(
                serde_json::from_slice::<Stack>(&serde_json::to_vec(&bucket).unwrap()).unwrap(),
                bucket
            );
        }
    }
}

#[test]
fn hand_capture_is_lossless_across_saves_and_never_splits_or_creates_water() {
    let (original, mut w) = arena();
    for mode in [Survival, Creative] {
        for item in [
            None,
            Some(Stack {
                meta: 14,
                ..Stack::one(35)
            }),
            Some(Stack::one(46)),
        ] {
            let mut l = original.clone();
            let (mut a, mut p) = farmer(mode);
            p.pitch = -0.55;
            let old = add(&mut l, SulfurCube, 0, -2);
            l.entities[0].health = 5;
            if let Some(s) = item {
                assert!(l.give_block(0, s));
            }
            a.pack.items.belt[0] = Some(Stack::one(325));
            press(&mut l, &mut w, &mut a, &p, Use);
            assert!(l.entities.is_empty());
            assert!(!l.families.carried.contains_key(&old));
            let slot = usize::from(mode == Creative);
            a = saved(&a);
            l = reload(&l);
            let bucket = a.pack.items.belt[slot].unwrap();
            assert_eq!(bucket.sulfur_cube(), Some((5, item)));
            if slot != 0 {
                assert_eq!(a.pack.items.belt[0], Some(Stack::one(325)));
            }
            p.slot = slot;
            press(&mut l, &mut w, &mut a, &p, Use);
            assert_eq!(l.entities.len(), 1);
            assert_eq!(
                a.pack.items.belt[slot],
                Some(if mode == Creative {
                    bucket
                } else {
                    Stack::one(325)
                })
            );
            let fresh = &l.entities[0];
            assert_ne!(old, fresh.id);
            assert_eq!(fresh.health, 5);
            assert_eq!(l.carried(fresh), item);
            assert_eq!(at(&mut w, cell(fresh.at)), Block::Air);
            assert_eq!(l.shear_outlet(&mut w, cell(fresh.at)), item.is_some());
            assert_eq!(drops(&l), item.into_iter().collect::<Vec<_>>());
        }
    }
}

#[test]
fn capture_and_release_require_valid_living_adult_and_loaded_free_space() {
    let (mut l, mut w) = arena();
    let (mut a, mut p) = farmer(Survival);
    p.pitch = -0.55;
    let id = add(&mut l, SulfurCube, 0, -2);
    press(&mut l, &mut w, &mut a, &p, Use);
    a.pack.items.belt[0] = Some(Stack::one(325));
    l.entities[0].body = Body::Young(SulfurCube);
    press(&mut l, &mut w, &mut a, &p, Use);
    assert!(matches!(mob(&l, id).body, Body::Young(SulfurCube)));
    assert_eq!(a.pack.items.belt[0], Some(Stack::one(325)));
    l.entities[0].body = Body::Creature(SulfurCube);
    let pos = cell(l.entities[0].at);
    assert_eq!(l.release_sulfur_cube(&mut w, pos, filled(0)), None);
    assert_eq!(
        l.release_sulfur_cube(&mut w, [5000, Y, 5000], filled(0)),
        None
    );
    assert_eq!(w.loaded_block([5000, Y, 5000]), None);
    l.entities[0].health = 0;
    assert!(l.capture_sulfur_cube(&mut a, 0, 0));
    assert_eq!(a.pack.items.belt[0], Some(Stack::one(325)));
    assert_eq!(l.entities.len(), 1);
}

#[test]
fn full_creative_inventory_and_repeated_capture_never_emit_loose_buckets() {
    for full in [true, false] {
        let (mut l, mut w) = arena();
        let (mut a, mut p) = farmer(Creative);
        p.pitch = -0.55;
        if full {
            a.pack.items.belt.fill(Some(Stack::one(1)));
            a.pack.items.bag.fill(Some(Stack::one(1)));
        }
        a.pack.items.belt[0] = Some(Stack::one(325));
        for _ in 0..2 {
            add(&mut l, SulfurCube, 0, -2);
            press(&mut l, &mut w, &mut a, &p, Use);
            assert!(l.entities.is_empty());
            assert_eq!(a.pack.items.belt[0], Some(Stack::one(325)));
        }
        assert_eq!(
            a.pack
                .items
                .belt
                .iter()
                .flatten()
                .filter(|s| s.id == 523)
                .count(),
            if full { 0 } else { 2 }
        );
    }
}

#[test]
fn dispenser_restores_the_real_block_or_ejects_the_original_bucket() {
    let (base, _) = arena();
    for blocked in [true, false] {
        let mut l = base.clone();
        let (_, mut w) = arena();
        let outlet = [0, Y, -1];
        let switch = [0, Y + 1, -1];
        for (cell, block) in [(outlet, Block::Dispenser), (switch, Block::Lever)] {
            w.set(cell[0], cell[1], cell[2], block);
            l.machines.edit(&mut w, cell, [0., 0., -1.], [0, -1, 0]);
        }
        let bucket = filled(46 | 3 << 17);
        if blocked {
            w.set(0, Y, -2, Block::Stone);
        }
        assert!(
            l.machines
                .load_dispenser(&mut w, outlet, bucket.id, bucket.meta, 1)
        );
        l.machines.interact(&mut w, switch, 0);
        for tick in 0..8 {
            l.tick(&mut w, &[point(0, 4)]);
            if tick == 1 {
                l = reload(&l);
            }
        }
        assert_eq!(
            l.machines.take_dispenser_if(outlet, |_, _| true),
            (!blocked).then_some((325, 0))
        );
        if blocked {
            assert_eq!(drops(&l), [bucket]);
        } else {
            let cube = l
                .entities
                .iter()
                .find(|e| matches!(e.body, Body::Creature(SulfurCube)))
                .unwrap();
            assert_eq!(cube.health, 5);
            assert_eq!(l.carried(cube), Some(Stack::one(46)));
            assert!(drops(&l).is_empty());
        }
    }
}
