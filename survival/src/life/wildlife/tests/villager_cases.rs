use super::*;
use crate::progress::Mode;
use villagers::{Origin, Outfit, Profession};

const JOBS: [(Profession, u16, u16); 13] = {
    use Profession::*;
    [
        (Armorer, 42, 61),
        (Butcher, 17, 61),
        (Cartographer, 20, 58),
        (Cleric, 1, 117),
        (Farmer, 86, 58),
        (Fisherman, 5, 54),
        (Fletcher, 13, 58),
        (Leatherworker, 1, 118),
        (Librarian, 5, 47),
        (Mason, 1, 58),
        (Shepherd, 35, 58),
        (Toolsmith, 42, 58),
        (Weaponsmith, 4, 61),
    ]
};

fn site(w: &mut World, x: i32, z: i32, job: Profession) {
    let &(_, base, top) = JOBS.iter().find(|j| j.0 == job).unwrap();
    w.set(x, Y, z, Block::from_launch_id(base).unwrap());
    w.set(x, Y + 1, z, Block::from_launch_id(top).unwrap());
}

fn press(
    life: &mut Life,
    w: &mut World,
    a: &mut Explorer,
    x: i32,
    z: i32,
    hand: Stack,
) -> Option<Stack> {
    a.pack.items.belt[0] = Some(hand);
    life.act(
        w,
        a,
        Aim {
            feet: point(x, z + 2),
            ..aim(0.)
        },
        false,
        Some(Command::Use),
    );
    a.pack.items.belt[0]
}

fn quantity(id: u16, count: u8) -> Stack {
    Stack {
        count,
        ..Stack::one(id)
    }
}

fn climate(w: &World, origin: Origin) -> (i32, i32) {
    (-2200..2200)
        .step_by(41)
        .flat_map(|x| (-2200..2200).step_by(43).map(move |z| (x, z)))
        .find(|&(x, z)| {
            Origin::at(w, point(x, z)) == origin
                && !matches!(
                    w.surface(x, z).biome,
                    rustcraft_voxel::climate::Biome::MushroomIsland
                        | rustcraft_voxel::climate::Biome::MushroomShore
                )
        })
        .unwrap_or_else(|| panic!("no {origin:?} town"))
}

#[test]
fn villager_birthplaces_jobs_and_both_exchanges_work_in_every_climate() {
    use rustcraft_voxel::Generator;
    every_job(Generator::Uplands, 371, 388);
    every_job(Generator::EmeraldHighlands, 388, 371);
}

fn every_job(generator: rustcraft_voxel::Generator, tender: u16, other: u16) {
    let mut w = World::with_generator(64, generator);
    let mut appearances = std::collections::BTreeSet::new();
    for &origin in Origin::ALL {
        let (x, z) = climate(&w, origin);
        let floor = w.surface(x, z).height;
        for h in floor + 1..=floor + 8 {
            w.set(x, h, z, Block::Air);
        }
        w.set(x, floor, z, Block::Gravel);
        w.set(x + 2, floor + 1, z, Block::from_launch_id(5).unwrap());
        // Exercise naturally generated residents on real settlement terrain,
        // including the rarer non-working adults.
        let mut wild = Life::default();
        wild.rules.spawn_animals = true;
        while !mix(w.seed() ^ (wild.next_id + 1).rotate_left(17)).is_multiple_of(10) {
            wild.next_id += 1;
        }
        assert!(wild.village_resident(&mut w, [x, floor + 1, z]));
        let resident = &wild.entities[0];
        let green = Outfit {
            origin,
            profession: Profession::Nitwit,
        };
        assert_eq!(resident.villager(), Some(green));
        assert!(appearances.insert(resident.villager().unwrap().code()));
        println!(
            "Village {origin:?} Nitwit {x} {z} {}",
            resident.villager().unwrap().code()
        );
        for i in x - 3..=x + 3 {
            for j in z - 3..=z + 3 {
                w.set(i, Y - 1, j, Block::Stone);
                for h in Y..Y + 4 {
                    w.set(i, h, j, Block::Air);
                }
            }
        }
        let egg = Stack {
            meta: 120,
            ..Stack::one(383)
        };
        // Spawn by an adult egg first. A second use on the resident
        // produces a local child rather than a second adult.
        for &profession in Profession::ALL {
            let mut life = Life::default();
            life.set_world_time(2500);
            life.rules.spawn_animals = true;
            life.rules.spawn_monsters = false;
            assert!(life.hatch_at(
                &mut w,
                crate::eggs::from_meta(120).unwrap(),
                [x, Y, z],
                [0, 1, 0]
            ));
            if profession == Profession::Nitwit {
                // The naturally spawned green coat cannot take a job.
                life.entities[0].form = resident.form;
                site(&mut w, x + 1, z, Profession::Farmer);
            } else if profession.offer().is_some() {
                site(&mut w, x + 1, z, profession);
            }
            life.rules.spawn_animals = false;
            life.tick(&mut w, &[point(x, z + 2)]);
            life.rules.spawn_animals = true;
            let expected = Outfit { origin, profession };
            let e = &life.entities[0];
            assert_eq!(e.villager(), Some(expected), "{origin:?} {profession:?}");
            assert_eq!(
                (e.villager().unwrap().code(), e.health),
                (expected.code(), 20)
            );
            if profession != Profession::Nitwit {
                assert!(appearances.insert(e.villager().unwrap().code()));
                println!(
                    "Village {origin:?} {profession:?} {x} {z} {}",
                    e.villager().unwrap().code()
                );
            }
            let mut actor = Explorer::default();
            if let Some(offer) = profession.offer() {
                assert!(offer.buys.valid() && offer.sells.valid());
                let wrong = quantity(other, offer.price);
                assert_eq!(
                    press(&mut life, &mut w, &mut actor, x, z, wrong),
                    Some(wrong)
                );
                assert_eq!(
                    press(&mut life, &mut w, &mut actor, x, z, offer.buys),
                    Some(Stack::one(tender)),
                    "{expected:?} sale"
                );
                let (price, goods) = if profession == Profession::Leatherworker && tender == 388 {
                    // Emerald-world cauldrons draw two novice offers. This resident
                    // buys leather and sells a tunic. The old leggings price is short.
                    let short = quantity(tender, 3);
                    assert_eq!(
                        press(&mut life, &mut w, &mut actor, x, z, short),
                        Some(short)
                    );
                    let view =
                        life.village_view(point(x, z + 2), actor.owner, &life.resident_views());
                    let sale = view
                        .market_offer(&life.entities[0], 0, Some(short))
                        .unwrap();
                    assert_eq!(sale.cost, quantity(tender, 7));
                    assert!(sale.goods.leather_tint().is_some());
                    assert_eq!(sale.goods.without_leather_tint(), Some(Stack::one(299)));
                    (7, sale.goods)
                } else {
                    (offer.price, offer.sells)
                };
                assert_eq!(
                    press(&mut life, &mut w, &mut actor, x, z, quantity(tender, price)),
                    Some(goods),
                    "{expected:?} purchase"
                );
            } else {
                let payment = quantity(tender, 12);
                assert_eq!(
                    press(&mut life, &mut w, &mut actor, x, z, payment),
                    Some(payment)
                );
                assert!(life.careers.is_empty());
                if profession == Profession::Unemployed {
                    assert_eq!(press(&mut life, &mut w, &mut actor, x, z, egg), None);
                    let child = life.entities.last().unwrap();
                    assert!(matches!(child.body, Body::Young(Creature::Villager)));
                    assert_eq!(child.villager(), Some(expected));
                    println!(
                        "Village {origin:?} Baby {x} {z} {}",
                        child.villager().unwrap().code()
                    );
                }
            }
            let restored: Life =
                serde_json::from_str(&serde_json::to_string(&life).unwrap()).unwrap();
            assert_eq!(restored.entities[0].villager(), Some(expected));
            assert_eq!(restored.careers.len(), life.careers.len());
            w.set(x + 1, Y + 1, z, Block::Air);
            w.set(x + 1, Y, z, Block::Air);
        }
    }
    assert_eq!(appearances.len(), 105);
}

fn bakery() -> (Life, World, u64) {
    let (mut l, mut w) = arena();
    l.set_world_time(2500);
    let id = add(&mut l, Creature::Villager, 0, 0);
    site(&mut w, 1, 0, Profession::Farmer);
    l.tick(&mut w, &[point(0, 2)]);
    assert_eq!(
        mob(&l, id).villager().unwrap().profession,
        Profession::Farmer
    );
    (l, w, id)
}

#[test]
fn an_engraved_tag_labels_both_merchants_and_the_next_payment_still_trades() {
    for visitor in [false, true] {
        let (mut l, mut w, id) = if visitor {
            let (mut l, w) = arena();
            let id = add(&mut l, Creature::WanderingTrader, 0, 0);
            (l, w, id)
        } else {
            bakery()
        };
        let mut a = Explorer::default();
        let tag = l
            .library
            .engrave(&w, Stack::one(421), TagName::new("Lee").unwrap())
            .unwrap();
        assert_eq!(press(&mut l, &mut w, &mut a, 0, 0, tag), None);
        let mut l: Life = serde_json::from_slice(&serde_json::to_vec(&l).unwrap()).unwrap();
        let view = l.village_view(point(0, 2), a.owner, &l.resident_views());
        assert_eq!(view.name_for(id), Some("Lee"));
        let (cost, goods) = if visitor {
            let offer = view.trader_offer(mob(&l, id), 0).unwrap();
            assert!(!offer.sold_out);
            (offer.cost, offer.goods)
        } else {
            (Stack::one(388), quantity(297, 6))
        };
        assert_eq!(press(&mut l, &mut w, &mut a, 0, 0, cost), Some(goods));
        assert_eq!(l.name_for(id), Some("Lee"));
    }
}

#[test]
fn villager_stock_and_payments_are_shared_exact_and_atomic_across_restores() {
    let (mut l, mut w, id) = bakery();
    let mut a = Explorer::default();
    let emerald = Stack::one(388);
    let bread = quantity(297, 6);
    for rejected in [
        Stack::one(296),
        Stack::one(371),
        quantity(296, 19),
        quantity(296, 65),
        Stack { meta: 1, ..emerald },
        Stack::one(3),
    ] {
        assert_eq!(
            press(&mut l, &mut w, &mut a, 0, 0, rejected),
            Some(rejected)
        );
    }
    a.mode = Mode::Creative;
    assert_eq!(press(&mut l, &mut w, &mut a, 0, 0, emerald), Some(emerald));
    a = Explorer::default();
    a.pack.items.bag.fill(Some(Stack::one(1)));
    a.pack.items.belt.fill(Some(Stack::one(1)));
    a.pack.items.belt[2] = Some(quantity(297, 63));
    a.pack.items.belt[0] = Some(quantity(388, 2));
    let full = a.pack.items.clone();
    press(&mut l, &mut w, &mut a, 0, 0, quantity(388, 2));
    assert_eq!(a.pack.items, full);
    a = Explorer::default();
    for i in 0..12 {
        if i == 5 {
            l = serde_json::from_str(&serde_json::to_string(&l).unwrap()).unwrap();
        }
        assert_eq!(press(&mut l, &mut w, &mut a, 0, 0, emerald), Some(bread));
    }
    assert!(mob(&l, id).sold_out());
    let mut b = player(77, 0).0;
    assert_eq!(press(&mut l, &mut w, &mut b, 0, 0, emerald), Some(emerald));
    ticks(&mut l, &mut w, point(0, 2), 25);
    assert!(mob(&l, id).sold_out());
    w.set(1, Y + 1, 0, Block::Air);
    site(&mut w, 1, 0, Profession::Librarian);
    l.set_world_time(5600);
    ticks(&mut l, &mut w, point(0, 2), 25);
    assert_eq!(
        mob(&l, id).villager().unwrap().profession,
        Profession::Farmer
    );
    assert!(mob(&l, id).sold_out());
    site(&mut w, 1, 0, Profession::Farmer);
    ticks(&mut l, &mut w, point(0, 2), 25);
    assert!(!mob(&l, id).sold_out());
    assert_eq!(press(&mut l, &mut w, &mut b, 0, 0, emerald), Some(bread));
}

#[test]
fn villager_work_claims_are_exclusive_and_an_untraded_post_can_change() {
    let (mut l, mut w, id) = bakery();
    let other = add(&mut l, Creature::Villager, 2, 0);
    ticks(&mut l, &mut w, point(0, 2), 2);
    assert_eq!(
        mob(&l, other).villager().unwrap().profession,
        Profession::Unemployed
    );
    site(&mut w, 1, 0, Profession::Librarian);
    ticks(&mut l, &mut w, point(0, 2), 20);
    assert_eq!(
        mob(&l, id).villager().unwrap().profession,
        Profession::Librarian
    );
    assert_eq!(l.careers.len(), 1);
    w.set(1, Y + 1, 0, Block::Air);
    ticks(&mut l, &mut w, point(0, 2), 20);
    assert!(l.careers.is_empty());
    assert_eq!(
        mob(&l, id).villager().unwrap().profession,
        Profession::Unemployed
    );
}

#[test]
fn wandering_merchant_is_only_offered_when_the_visible_body_can_take_payment() {
    let (mut l, mut w, id) = bakery();
    let (.., mut p) = player(12, 0);
    p.feet = point(0, 2);
    p.yaw = 0.;
    p.pitch = 0.;
    l.entities[0].body = Body::Creature(Creature::WanderingTrader);
    assert_eq!(l.villager_target(&mut w, &p, None).unwrap().id, id);
    w.set(0, Y + 1, 1, Block::Stone);
    assert!(l.villager_target(&mut w, &p, None).is_none());
    w.set(0, Y + 1, 1, Block::Air);
    // A level ray clears the cow's back. A lower aim hits it first.
    add(&mut l, Creature::Cow, 0, 1);
    assert_eq!(l.villager_target(&mut w, &p, None).unwrap().id, id);
    p.pitch = -0.38;
    assert!(l.villager_target(&mut w, &p, None).is_none());
    l.entities.pop();
    assert_eq!(l.villager_target(&mut w, &p, None).unwrap().id, id);
    l.entities[0].health = 0;
    assert!(l.villager_target(&mut w, &p, None).is_none());
}

#[test]
fn villager_aim_requires_a_clear_nearest_body_of_the_right_size() {
    let (mut l, mut w, id) = bakery();
    let mut a = Explorer::default();
    let (.., mut p) = player(12, 0);
    p.feet = point(0, 2);
    p.yaw = 0.;
    p.pitch = 0.;
    assert_eq!(l.villager_target(&mut w, &p, None).unwrap().id, id);
    w.set(0, Y + 1, 1, Block::Stone);
    assert!(l.villager_target(&mut w, &p, None).is_none());
    let emerald = Stack::one(388);
    assert_eq!(press(&mut l, &mut w, &mut a, 0, 0, emerald), Some(emerald));
    w.set(0, Y + 1, 1, Block::Air);
    add(&mut l, Creature::Zombie, 0, 1);
    assert!(l.villager_target(&mut w, &p, None).is_none());
    l.entities.pop();
    l.entities[0].body = Body::Young(Creature::Villager);
    assert!(l.villager_target(&mut w, &p, None).is_none());
    p.pitch = -0.5;
    assert_eq!(l.villager_target(&mut w, &p, None).unwrap().id, id);
    a.pack.items.belt[0] = Some(emerald);
    l.act(
        &mut w,
        &mut a,
        Aim {
            feet: p.feet,
            direction: p.forward().to_array(),
            ..aim(0.)
        },
        false,
        Some(Command::Use),
    );
    assert_eq!(a.pack.items.belt[0], Some(emerald));
}

#[test]
fn villager_bread_and_a_free_complete_bed_enable_one_birth_and_later_growth() {
    let (mut l, mut w) = arena();
    l.set_world_time(0);
    let mut a = Explorer::default();
    let adults = [
        add(&mut l, Creature::Villager, 0, 0),
        add(&mut l, Creature::Villager, 1, 0),
    ];
    for x in [0, 1] {
        assert_eq!(
            press(&mut l, &mut w, &mut a, x, 0, quantity(297, 2)),
            Some(quantity(297, 2))
        );
        assert_eq!(press(&mut l, &mut w, &mut a, x, 0, quantity(297, 3)), None);
        assert_eq!(
            press(&mut l, &mut w, &mut a, x, 0, quantity(297, 3)),
            Some(quantity(297, 3))
        );
    }
    for x in [0, 1, 2] {
        w.set(x, Y, -4, Block::BedHeadNorth);
        if x != 2 {
            w.set(x, Y, -3, Block::BedFootNorth);
        }
    }
    ticks(&mut l, &mut w, point(0, 3), 80);
    assert_eq!(l.entities.len(), 2);
    w.set(2, Y, -3, Block::BedFootNorth);
    w.set(2, Y + 2, -4, Block::Stone);
    ticks(&mut l, &mut w, point(0, 3), 40);
    assert_eq!(l.entities.len(), 2);
    w.set(2, Y + 2, -4, Block::Air);
    l = serde_json::from_str(&serde_json::to_string(&l).unwrap()).unwrap();
    ticks(&mut l, &mut w, point(0, 3), 20);
    assert_eq!(l.entities.len(), 3);
    let child = &l.entities[2];
    assert!(matches!(child.body, Body::Young(Creature::Villager)));
    let outfit = child.villager();
    assert_eq!(outfit.unwrap().profession, Profession::Unemployed);
    assert!(
        adults
            .iter()
            .all(|id| l.environment.cooldown[id] == l.time + 6000)
    );
    l.entities[2].age = DAY as u32 - 1;
    l.tick(&mut w, &[point(0, 3)]);
    assert!(matches!(
        l.entities[2].body,
        Body::Creature(Creature::Villager)
    ));
    assert_eq!(l.entities[2].villager(), outfit);
}

#[test]
fn villager_progress_and_regeneration_survive_reloads_without_a_second_promotion() {
    let (mut l, mut w, id) = bakery();
    l.entities[0].health = 12;
    let mut a = Explorer::default();
    for _ in 0..9 {
        assert_eq!(
            press(&mut l, &mut w, &mut a, 0, 0, Stack::one(388)),
            Some(quantity(297, 6))
        );
    }
    l.tick(&mut w, &[point(0, 2)]);
    assert_eq!(mob(&l, id).health, 12);
    l = serde_json::from_str(&serde_json::to_string(&l).unwrap()).unwrap();
    assert_eq!(
        press(&mut l, &mut w, &mut a, 0, 0, Stack::one(388)),
        Some(quantity(297, 6))
    );
    assert_eq!(press(&mut l, &mut w, &mut a, 0, 0, quantity(297, 3)), None);
    assert_eq!(
        press(&mut l, &mut w, &mut a, 0, 0, Stack::one(388)),
        Some(quantity(297, 6))
    );
    let serialized = serde_json::to_value(&l.encounter).unwrap();
    let rewards = serialized["rewards"].as_array().unwrap();
    assert_eq!(rewards.len(), 11);
    for (i, reward) in rewards.iter().enumerate() {
        let range = if i == 10 { 8..=11 } else { 3..=6 };
        assert!(range.contains(&reward["xp"].as_u64().unwrap()));
    }
    for (elapsed, health) in [(1, 13), (50, 14), (50, 15), (50, 16), (50, 16)] {
        ticks(&mut l, &mut w, point(0, 2), elapsed);
        assert_eq!(mob(&l, id).health, health);
        l = serde_json::from_str(&serde_json::to_string(&l).unwrap()).unwrap();
    }
}

#[test]
fn villager_migrating_a_roaming_legacy_resident_checks_local_work_before_walking() {
    let (mut l, mut w) = arena();
    l.set_world_time(2500);
    let id = add(&mut l, Creature::Villager, 0, 0);
    l.tick(&mut w, &[point(0, 2)]);
    assert!(l.brains.contains_key(&id));
    assert_ne!((l.time + 1) % 20, id % 20);
    let mut save = serde_json::to_value(&l).unwrap();
    save["entities"][0].as_object_mut().unwrap().remove("form");
    assert!(save.get("careers").is_none());
    let mut restored: Life = serde_json::from_value(save).unwrap();
    site(&mut w, 1, 0, Profession::Mason);
    restored.tick(&mut w, &[point(0, 2)]);
    assert_eq!(
        mob(&restored, id).villager().unwrap().profession,
        Profession::Mason
    );
}

#[test]
fn clerics_keep_the_claim_through_every_bottle_mask_and_sound_only_when_working() {
    use crate::life::StandSound;
    let (mut l, mut w) = arena();
    let listener = point(0, 2);
    let viewer = Explorer::default();
    l.set_world_time(2500);
    let id = add(&mut l, Creature::Villager, 0, 0);
    site(&mut w, 1, 0, Profession::Cleric);
    l.tick(&mut w, &[listener]);
    assert_eq!(
        mob(&l, id).villager().unwrap().profession,
        Profession::Cleric
    );
    let heard = |l: &Life| {
        l.brewing_view(&viewer, listener)
            .gain(StandSound::Cleric, l.time - 1, l.time, listener)
    };
    assert!(heard(&l) > 0.);
    let competitor = add(&mut l, Creature::Villager, 2, 0);
    for mask in 0..8 {
        w.set(1, Y + 1, 0, Block::brewing_stand(mask).unwrap());
        ticks(&mut l, &mut w, listener, 20);
        assert_eq!(
            mob(&l, id).villager().unwrap().profession,
            Profession::Cleric
        );
        assert_eq!(
            mob(&l, competitor).villager().unwrap().profession,
            Profession::Unemployed
        );
        assert_eq!(l.careers.len(), 1);
        assert_eq!(heard(&l), 0.);
        l = serde_json::from_slice(&serde_json::to_vec(&l).unwrap()).unwrap();
    }
    w.set(1, Y + 1, 0, Block::Air);
    ticks(&mut l, &mut w, listener, 20);
    assert!(l.careers.is_empty());
    assert_eq!(
        mob(&l, id).villager().unwrap().profession,
        Profession::Unemployed
    );
}
