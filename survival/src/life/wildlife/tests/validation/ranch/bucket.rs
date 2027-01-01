use super::*;
use crate::{inventory::POND_TICKET_LIMIT, travel::Dimension::Overworld};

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
fn a_named_sulfur_bucket_has_one_private_ticket_and_twenty_public_bits() {
    let plain = filled(35 | (15 << 13) | (7 << 17));
    for ticket in [4, POND_TICKET_LIMIT - 2] {
        let named = plain.with_pond_ticket(ticket);
        assert!(named.valid_for_transfer() && named.has_payload());
        assert!(!named.creative_copyable());
        assert_eq!(named.public_cargo(), plain);
        assert_eq!(named.sulfur_cube(), plain.sulfur_cube());
        assert_eq!(named.pond_ticket(), Some(ticket));
        assert_eq!(
            serde_json::from_slice::<Stack>(&serde_json::to_vec(&named).unwrap()).unwrap(),
            named
        );
        for bad in [
            plain.with_pond_ticket(0),
            plain.with_pond_ticket(7),
            plain.with_pond_ticket(POND_TICKET_LIMIT),
            filled(named.meta | (1 << 53)),
            filled(named.meta | (1 << 21)),
            filled(named.meta | (1 << 20)),
            filled(523).with_pond_ticket(ticket),
        ] {
            assert_eq!(bad.sulfur_cube(), None);
            assert!(!bad.valid());
        }
    }
}

#[test]
fn a_named_sulfur_cube_keeps_its_real_block_and_name_through_capture_and_release() {
    for mode in [Survival, Creative] {
        let (mut l, mut w) = arena();
        let (mut a, mut p) = farmer(mode);
        p.pitch = -0.55;
        let old = add(&mut l, SulfurCube, 0, -2);
        let wool = Stack {
            meta: 14,
            ..Stack::one(35)
        };
        l.entities[0].health = 5;
        assert!(l.give_block(0, wool));
        pond::tag_pond(&mut l, &mut w, &mut a, &p, "Garnet");
        assert_eq!(l.name_for(old), Some("Garnet"));
        a.pack.items.belt[0] = Some(Stack::one(325));
        press(&mut l, &mut w, &mut a, &p, Use);
        assert!(l.entities.is_empty() && !l.has_names());
        p.slot = usize::from(mode == Creative);
        a = saved(&a);
        l = reload(&l);
        let bucket = a.pack.items.belt[p.slot].unwrap();
        assert!(bucket.has_payload() && l.exact_home(bucket));
        assert_eq!(bucket.sulfur_cube(), Some((5, Some(wool))));
        assert!(Life::valid_books([(Overworld, &l)], [&a]));
        assert!(!Life::valid_books([(Overworld, &l)], [&a, &a]));
        let target = [0, Y, -2];
        for bad in [
            bucket.with_pond_ticket(bucket.pond_ticket().unwrap() + 4),
            filled(bucket.meta ^ (1 << 17)),
            filled(bucket.meta ^ (1 << 13)),
        ] {
            assert!(bad.valid() && !l.exact_home(bad));
            assert_eq!(l.release_sulfur_cube(&mut w, target, bad), None);
        }
        assert_eq!(l.release_sulfur_cube(&mut w, [5000, Y, 5000], bucket), None);
        assert_eq!(w.loaded_block([5000, Y, 5000]), None);
        assert!(l.exact_home(bucket));
        press(&mut l, &mut w, &mut a, &p, Use);
        assert_eq!(a.pack.items.belt[p.slot], Some(Stack::one(325)));
        let mut l = reload(&l);
        assert_eq!(l.entities.len(), 1);
        let cube = &l.entities[0];
        assert_ne!(cube.id, old);
        assert_eq!(l.name_for(cube.id), Some("Garnet"));
        assert_eq!((cube.health, l.carried(cube)), (5, Some(wool)));
        assert!(Life::valid_books([(Overworld, &l)], [&a]));
        assert_eq!(l.release_sulfur_cube(&mut w, [4, Y, 0], bucket), None);
    }
}

#[test]
fn a_named_sulfur_cube_stays_put_if_creative_is_full_or_name_ids_are_exhausted() {
    let (mut l, mut w) = arena();
    let (mut a, mut p) = farmer(Creative);
    p.pitch = -0.55;
    let old = add(&mut l, SulfurCube, 0, -2);
    a.pack.items.belt.fill(Some(Stack::one(1)));
    a.pack.items.bag.fill(Some(Stack::one(1)));
    // Issue a real tag so the checkpoint includes the otherwise empty library.
    pond::tag_pond(&mut l, &mut w, &mut a, &p, "Quartz");
    assert_eq!(l.name_for(old), Some("Quartz"));
    a.pack.items.belt[0] = Some(Stack::one(325));
    press(&mut l, &mut w, &mut a, &p, Use);
    assert_eq!(l.name_for(old), Some("Quartz"));
    assert!(Life::valid_books([(Overworld, &l)], [&a]));
    a.pack.items.bag[1] = None;
    let mut checkpoint = serde_json::to_value(&l).unwrap();
    checkpoint["library"]["issued"] = ((POND_TICKET_LIMIT >> 2) - 1).into();
    let mut l: Life = serde_json::from_value(checkpoint).unwrap();
    press(&mut l, &mut w, &mut a, &p, Use);
    assert_eq!(l.name_for(old), Some("Quartz"));
    assert_eq!(l.entities.len(), 1);
    assert_eq!(a.pack.items.bag[1], None);
    assert_eq!(a.pack.items.belt[0], Some(Stack::one(325)));
    assert!(Life::valid_books([(Overworld, &l)], [&a]));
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
    assert!(l.capture_sulfur_cube(&w, &mut a, 0, 0));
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
    for (blocked, named) in [(true, false), (false, false), (true, true), (false, true)] {
        let mut l = base.clone();
        let (_, mut w) = arena();
        let outlet = [0, Y, -1];
        let switch = [0, Y + 1, -1];
        for (cell, block) in [(outlet, Block::Dispenser), (switch, Block::Lever)] {
            w.set(cell[0], cell[1], cell[2], block);
            l.machines.edit(&mut w, cell, [0., 0., -1.], [0, -1, 0]);
        }
        let plain = filled(46 | 3 << 17);
        let bucket = if named {
            l.library
                .seal_pond(&w, plain, TagName::new("Flint").unwrap())
                .unwrap()
        } else {
            plain
        };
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
        let l = reload(&l);
        assert!(Life::valid_books([(Overworld, &l)], []));
        if blocked {
            assert_eq!(drops(&l), [bucket]);
            let drops = l.visible(point(0, 4));
            assert!(
                drops
                    .iter()
                    .any(|e| matches!(e.body, Body::Drop(s) if s == plain) && e.valid_for_play())
            );
        } else {
            let cube = l
                .entities
                .iter()
                .find(|e| matches!(e.body, Body::Creature(SulfurCube)))
                .unwrap();
            assert_eq!(cube.health, 5);
            assert_eq!(l.carried(cube), Some(Stack::one(46)));
            assert_eq!(l.name_for(cube.id), named.then_some("Flint"));
            assert!(drops(&l).is_empty());
        }
    }
}
