use super::*;
use crate::travel::{Dimension, Travel};

fn collect(l: &mut Life, w: &mut World, id: u64, item: u16, count: u8) {
    l.drop_stack(
        mob(l, id).at,
        Stack {
            count,
            ..Stack::one(item)
        },
    );
    l.entities.last_mut().unwrap().age = 10;
    ticks(l, w, point(20, 0), 1);
    assert!(drops(l).is_empty());
}

fn piles(l: &Life, item: u16) -> Vec<u8> {
    let mut counts = drops(l)
        .into_iter()
        .filter(|s| s.id == item)
        .map(|s| {
            assert!(s.valid());
            s.count
        })
        .collect::<Vec<_>>();
    counts.sort_unstable();
    counts
}

#[test]
fn a_remapped_guest_returns_its_stash_and_pending_ingot_once_on_death() {
    let (mut dst, mut target) = arena();
    let (mut src, mut origin) = arena_in(target.generator().nether());
    let id = add(&mut src, Piglin, 0, 0);
    collect(&mut src, &mut origin, id, 371, 56);
    reload(&mut src);
    collect(&mut src, &mut origin, id, 371, 17);
    let (mut actor, _) = buyer();
    assert!(src.offer_gold(&mut actor, 0, 0));
    reload(&mut src);

    for w in [&mut origin, &mut target] {
        rustcraft_voxel::portals::build_gate(w, [0, Y, 0]);
    }
    src.entities[0].at = point(0, 0);
    dst.entity(point(4, 4), Body::Creature(Creature::Cow), 10);
    let trip = Travel {
        dest: Dimension::Overworld,
        from: [0, Y, 0],
        return_home: false,
    };
    let group = src.gate_guests(&mut origin, &actor, trip).unwrap();
    group.arrive(&mut src, &mut dst, &mut target, point(0, 0), &[]);
    assert!(src.entities.is_empty() && !src.brains.contains_key(&id));
    reload(&mut dst);
    let guest = dst.entities[1].id;
    assert_ne!(guest, id);
    let data = serde_json::to_value(&dst.brains[&guest]).unwrap();
    assert_eq!(data["barter"]["nuggets"], 73);
    assert!(dst.brains[&guest].inspecting_gold());

    let victim = dst.entities.remove(1);
    dst.finish_creature(&mut target, victim, 0);
    reload(&mut dst);
    ticks(&mut dst, &mut target, point(20, 0), 2);
    assert_eq!(piles(&dst, 371), [9, 64]);
    assert_eq!(piles(&dst, 266), [1]);
}

#[test]
fn conversion_sheds_the_stash_and_pending_payment_but_keeps_the_juvenile_hand() {
    let (mut l, mut w) = arena();
    let id = add(&mut l, Piglin, 0, 0);
    l.entities[0].body = Body::Young(Piglin);
    collect(&mut l, &mut w, id, 266, 1);
    ticks(&mut l, &mut w, point(20, 0), 120);
    collect(&mut l, &mut w, id, 371, 19);
    // Take the second payment on the last tick before conversion.
    ticks(&mut l, &mut w, point(20, 0), 177);
    collect(&mut l, &mut w, id, 266, 1);
    reload(&mut l);
    assert!(l.brains[&id].inspecting_gold());
    ticks(&mut l, &mut w, point(20, 0), 1);
    reload(&mut l);
    assert!(matches!(mob(&l, id).body, Body::Young(Pigman)));
    assert_eq!(piles(&l, 371), [19]);
    assert_eq!(piles(&l, 266), [1]);

    let mut forged = serde_json::to_value(&l.brains[&id]).unwrap();
    assert!(forged["barter"].get("nuggets").is_none());
    forged["barter"]["nuggets"] = 1.into();
    let original = l
        .brains
        .insert(id, serde_json::from_value(forged).unwrap())
        .unwrap();
    assert!(!l.valid_barters());
    l.brains.insert(id, original);

    // Isolate the carried hand from the Pigman's normal random nugget loot.
    let index = l.entities.iter().position(|e| e.id == id).unwrap();
    let victim = l.entities.remove(index);
    l.return_unspent_gold(&victim);
    reload(&mut l);
    l.return_unspent_gold(&victim);
    assert_eq!(piles(&l, 371), [19]);
    assert_eq!(piles(&l, 266), [1, 1]);
}

#[test]
fn a_saved_stash_fits_eight_stacks_and_older_inspections_start_empty() {
    let (mut l, _) = arena();
    let id = add(&mut l, Piglin, 0, 0);
    let (mut a, _) = buyer();
    assert!(l.offer_gold(&mut a, 0, 0));
    let mut saved = serde_json::to_value(&l.brains[&id]).unwrap();
    assert!(saved["barter"].get("nuggets").is_none());
    l.brains
        .insert(id, serde_json::from_value(saved.clone()).unwrap());
    assert!(l.brains[&id].inspecting_gold());
    let victim = l.entities.remove(0);
    l.return_unspent_gold(&victim);
    assert_eq!(drops(&l), [Stack::one(266)]);
    for n in [512, 513, 65535] {
        saved["barter"]["nuggets"] = n.into();
        assert_eq!(
            serde_json::from_value::<Brain>(saved.clone()).is_ok(),
            n == 512
        );
    }
}
