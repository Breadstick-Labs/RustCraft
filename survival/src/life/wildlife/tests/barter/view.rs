use super::*;

const LOOKING: u32 = 1 << 19;
const KEPT: u32 = 1 << 20;

fn check(l: &Life, id: u64, view: u32) {
    let saved = mob(l, id);
    let base = u32::from(saved.kit);
    assert_eq!(base & (LOOKING | KEPT), 0);
    for x in [-9, 12] {
        let e = l
            .visible(point(x, 0))
            .into_iter()
            .find(|e| e.id == id)
            .unwrap();
        let mut expected = saved.kit;
        if view != 0 && matches!(saved.body, Body::Young(_)) {
            expected = expected.with_weapon(Weapon::Bare);
        }
        assert_eq!(u32::from(e.kit), u32::from(expected) | view);
    }
    assert_eq!(u32::from(mob(l, id).kit), base);
}

#[test]
fn both_views_show_an_ingot_until_settlement_without_replacing_the_weapon() {
    for weapon in [Weapon::GoldenSword, Weapon::Crossbow] {
        let (mut l, mut w) = arena();
        let (mut buyer, _) = buyer();
        let id = add(&mut l, Piglin, 0, 0);
        l.entities[0].kit = MobKit::default()
            .with_weapon(weapon)
            .with_left_handed(true)
            .with_armor(1, ArmorMaterial::Gold);
        check(&l, id, 0);
        assert!(l.offer_gold(&mut buyer, 0, 0));
        check(&l, id, LOOKING);
        ticks(&mut l, &mut w, point(20, 0), 119);
        reload(&mut l);
        check(&l, id, LOOKING);
        l.entities[0].health = 0;
        check(&l, id, 0);
        l.entities[0].health = 16;
        ticks(&mut l, &mut w, point(20, 0), 1);
        check(&l, id, 0);
        assert_eq!(drops(&l).len(), 1);
        assert_eq!(mob(&l, id).weapon(), weapon);
    }
}

#[test]
fn a_child_can_hold_the_previous_ingot_while_considering_another() {
    let (_, w) = arena();
    let (mut l, mut nether) = arena_in(w.generator().nether());
    let id = add(&mut l, Piglin, 0, 0);
    l.entities[0].body = Body::Young(Piglin);
    for held in [0, KEPT] {
        check(&l, id, held);
        l.drop_stack(point(0, 0), Stack::one(266));
        l.entities.last_mut().unwrap().age = 10;
        ticks(&mut l, &mut nether, point(20, 0), 1);
        reload(&mut l);
        check(&l, id, held | LOOKING);
        ticks(&mut l, &mut nether, point(20, 0), 120);
        reload(&mut l);
        check(&l, id, KEPT);
        assert!(drops(&l).is_empty());
    }
}

#[test]
fn projected_ingots_cannot_enter_a_save() {
    for kind in [Piglin, PiglinBrute, Creature::Drowned] {
        let (mut l, _) = arena();
        add(&mut l, kind, 0, 0);
        for flags in [LOOKING, KEPT, LOOKING | KEPT] {
            let mut save = serde_json::to_value(&l).unwrap();
            save["entities"][0]["kit"] = flags.into();
            assert!(serde_json::from_value::<Life>(save).is_err());
        }
    }
}

#[test]
fn converted_gold_is_only_a_juvenile_main_hand_without_an_exchange_clock() {
    let (mut l, mut w) = arena();
    let id = add(&mut l, Piglin, 0, 0);
    l.entities[0].body = Body::Young(Piglin);
    l.drop_stack(point(0, 0), Stack::one(266));
    l.entities.last_mut().unwrap().age = 10;
    ticks(&mut l, &mut w, point(20, 0), 121);
    reload(&mut l);
    check(&l, id, KEPT);
    // A fatal hit before conversion also releases exactly the paid hand.
    let mut prior = serde_json::from_slice::<Life>(&serde_json::to_vec(&l).unwrap()).unwrap();
    let victim = prior.entities.remove(0);
    prior.finish_creature(&mut w, victim, 0);
    assert_eq!(drops(&prior), [Stack::one(266)]);
    ticks(&mut l, &mut w, point(20, 0), 180);
    reload(&mut l);
    check(&l, id, KEPT);
    let mut forged = serde_json::from_slice::<Life>(&serde_json::to_vec(&l).unwrap()).unwrap();
    for seed in 1..64 {
        forged
            .recovery
            .roll_scavenger(id, Pigman, seed, Difficulty::Hard, 3_600_000);
    }
    assert!(!forged.valid_scavengers());
    forged.brains.remove(&id);
    assert!(forged.valid_scavengers());
    let data = serde_json::to_value(&l.brains[&id]).unwrap();
    for (looking, refusing, kept) in [(1, 0, true), (0, 1, true), (0, 0, false)] {
        let mut broken = data.clone();
        broken["barter"]["looking"] = looking.into();
        broken["barter"]["refusing"] = refusing.into();
        broken["barter"]["kept"] = kept.into();
        l.brains.insert(id, serde_json::from_value(broken).unwrap());
        assert!(!l.valid_barters());
    }
    l.brains
        .insert(id, serde_json::from_value(data.clone()).unwrap());
    for body in [
        Body::Creature(Pigman),
        Body::Young(Piglin),
        Body::Young(PiglinBrute),
        Body::Young(Creature::Zombie),
    ] {
        l.entities[0].body = body;
        assert!(!l.valid_barters());
    }
    let e = &mut l.entities[0];
    e.body = Body::Young(Pigman);
    let kit = e.kit;
    for bad in [kit.with_weapon(Weapon::GoldenSword), kit.with_shell(true)] {
        l.entities[0].kit = bad;
        assert!(!l.valid_barters());
    }
    l.entities[0].kit = kit;
    let mut legacy = data;
    legacy.as_object_mut().unwrap().remove("barter");
    l.brains.insert(id, serde_json::from_value(legacy).unwrap());
    reload(&mut l);
    check(&l, id, 0);
}
