use super::*;
use crate::life::{Body, Life, Point};
use rustcraft_voxel::{Block, World};

mod motion;

fn wild() -> Horse {
    Horse::new(Traits {
        health: 25,
        speed: 0.225,
        jump: 0.7,
    })
}

fn tame() -> Horse {
    let mut horse = wild();
    horse.tamer = Some(1);
    horse
}

fn save(horse: &Horse) -> Horse {
    serde_json::from_slice(&serde_json::to_vec(horse).unwrap()).unwrap()
}

#[test]
fn a_trained_pack_animal_and_its_preview_share_a_bond_without_naming_the_tamer() {
    let mut life = Life::default();
    life.entity([0.; 3], Body::Creature(Creature::Donkey), 25);
    let id = life.entities[0].id;
    life.horses.insert(id, wild());
    assert!(!life.visible([0.; 3])[0].bonded());
    life.horses.insert(id, tame());
    let saved = serde_json::to_vec(&life).unwrap();
    let restored: Life = serde_json::from_slice(&saved).unwrap();
    let visitor = restored.visible([0.; 3]);
    assert!(visitor[0].bonded());
    assert!(!visitor[0].seated());
    assert!(!serde_json::to_string(&visitor).unwrap().contains("tamer"));
}

#[test]
fn wild_and_inherited_llama_strength_have_distinct_capped_distributions() {
    fn count(roll: impl Fn(u64) -> u8) -> [i32; 5] {
        let mut n = [0; 5];
        for i in 0..100_000 {
            n[usize::from(roll(i) - 1)] += 1;
        }
        n
    }
    let wild = count(|id| llama_strength(None, 25, id));
    assert!(wild[..3].iter().all(|n| (32_000..33_600).contains(n)));
    assert!(wild[3..].iter().all(|n| (650..950).contains(n)));
    for (stronger, expected) in [
        (1, [97_000, 3_000, 0, 0, 0]),
        (2, [48_500, 50_000, 1_500, 0, 0]),
        (3, [32_333, 33_333, 33_333, 1_000, 0]),
        (4, [24_250, 25_000, 25_000, 25_000, 750]),
        (5, [19_400, 20_000, 20_000, 20_000, 20_600]),
    ] {
        let calves = count(|roll| {
            let strength = calf_strength(1, stronger, roll);
            assert_eq!(strength, calf_strength(stronger, 1, roll));
            strength
        });
        for (got, want) in calves.into_iter().zip(expected) {
            let tolerance = match want {
                0 => 0,
                1..=3000 => 210,
                _ => 700,
            };
            assert!((got - want).abs() <= tolerance, "{stronger}: {calves:?}");
        }
    }
}

#[test]
fn every_coat_is_reachable_and_stable_across_herds_and_births() {
    let mut found = [0; 35];
    let mut children = [0; 35];
    let mut young = 0;
    let mut sizes = [0; 5];
    for roll in 0..100_000 {
        let coat = Coat::wild(roll);
        let sibling = Coat::wild(roll + 100_000);
        let herd = Herd::new(roll);
        sizes[usize::from(herd.size - 2)] += 1;
        let (member, foal) = herd.member(roll + 100_000);
        assert_eq!(member.color, coat.color);
        assert_eq!(member.marking, sibling.marking);
        young += i32::from(foal);
        found[usize::from(coat.code())] += 1;
        children[usize::from(coat.foal(sibling, roll + 200_000).code())] += 1;
    }
    assert!(
        found
            .into_iter()
            .chain(children)
            .all(|n| (2600..3100).contains(&n))
    );
    assert!(
        sizes
            .into_iter()
            .chain([young])
            .all(|n| (19400..20600).contains(&n))
    );
    for code in 0..=255 {
        assert_eq!(
            Coat::from_code(code).map(Coat::code),
            (code < 35).then_some(code)
        );
    }
}

#[test]
fn inheritance_preserves_parent_bias_and_an_independent_random_component() {
    let a = Coat::from_code(0).unwrap();
    let b = Coat::from_code(34).unwrap();
    let mut colors = [0; 7];
    let mut markings = [0; 5];
    let mut both = 0;
    for seed in 0..100_000 {
        let c = a.foal(b, seed);
        colors[c.color as usize] += 1;
        markings[c.marking as usize] += 1;
        both += i32::from(c == a);
    }
    // The random roll can still match a parent.
    assert!(
        [colors[0], colors[6]]
            .into_iter()
            .all(|n| (45100..47000).contains(&n))
    );
    assert!(colors[1..6].iter().all(|n| (1420..1770).contains(n)));
    assert!(
        [markings[0], markings[4]]
            .into_iter()
            .all(|n| (43000..45000).contains(&n))
    );
    assert!((19400..21100).contains(&both));
}

#[test]
fn independent_traits_reflect_at_endpoints_and_never_reroll() {
    let slow = Traits {
        health: 15,
        speed: 0.1125,
        jump: 0.4,
    };
    let fast = Traits {
        health: 30,
        speed: 0.3375,
        jump: 1.,
    };
    let mut sums = [0f64; 3];
    let mut endpoints = [false; 2];
    for seed in 0..20_000 {
        let born = Traits::wild(seed);
        assert!(born.valid());
        sums[0] += f64::from(born.health);
        sums[1] += f64::from(born.speed());
        sums[2] += f64::from(born.jump);
        endpoints[0] |= born.health == 15;
        endpoints[1] |= born.health == 30;
        for a in [slow, fast] {
            for b in [slow, fast] {
                let child = a.foal(b, seed);
                assert!(child.valid());
                assert_eq!(child, b.foal(a, seed));
                // Extreme, identical parents have variation on both draws.
                // Clamping would pin half these results to an endpoint.
                if a == b {
                    assert_ne!(child.speed, a.speed);
                }
            }
        }
    }
    assert_eq!(endpoints, [true; 2]);
    let [health, speed, jump] = sums.map(|v| v / 20_000.);
    assert!(
        (health - 22.5).abs() < 0.1 && (speed - 9.713).abs() < 0.1 && (jump - 0.7).abs() < 0.005
    );
    assert_eq!(save(&wild()).traits, wild().traits);
}

#[test]
fn care_heals_trains_and_grows_only_when_effective() {
    for (item, hp, ticks, temper) in [
        (353, 1, 600, 3),
        (296, 2, 400, 3),
        (4099, 20, 3600, 0),
        (260, 3, 1200, 3),
        (322, 10, 4800, 10),
        (701, 10, 4800, 10),
    ] {
        let mut horse = wild();
        let mut health = 5;
        let mut age = 30;
        assert!(food(Creature::Horse, item));
        assert_eq!(
            horse.feed(Creature::Horse, item, &mut health, &mut age, true, true),
            Feed::Ate
        );
        assert_eq!((health, age, horse.temper), (5 + hp, 30 + ticks, temper));
        assert_eq!(horse.traits, wild().traits);
        age = 23_999;
        assert_eq!(
            horse.feed(Creature::Horse, item, &mut health, &mut age, true, true),
            Feed::Ate
        );
        assert_eq!(age, 24_000);
    }
    let mut horse = tame();
    let mut health = horse.traits.health;
    let mut age = 30_000;
    for item in [0, 260, 296, 353, 322, 329, 4099] {
        assert_eq!(
            horse.feed(Creature::Horse, item, &mut health, &mut age, false, false),
            Feed::Refused
        );
    }
    assert_eq!(
        horse.feed(Creature::Horse, 322, &mut health, &mut age, false, true),
        Feed::Court
    );
    assert_eq!(age, 30_000);
    health = 0;
    assert_eq!(
        horse.feed(Creature::Horse, 322, &mut health, &mut age, false, true),
        Feed::Refused
    );
    let mut heals = 0;
    for seed in 0..900_000 {
        horse.regenerate(&mut health, seed);
        assert_eq!(health, 0);
        let mut hp = 5;
        horse.regenerate(&mut hp, seed);
        heals += u32::from(hp - 5);
    }
    assert!((900..1100).contains(&heals));
}

#[test]
fn taming_roll_only_every_other_tick_and_threshold_survives_bucking_and_reload() {
    let mut horse = wild();
    let mut world = World::new(1);
    let mut at = [8., 110., 8.];
    assert!(!horse.board(Creature::Horse, 7, 0, true, 8));
    assert!(horse.board(Creature::Horse, 7, 0, false, 8));
    let threshold = horse.threshold.unwrap();
    let roll = (0..)
        .find(|x| mix(x ^ 0x4cb2_acd8).is_multiple_of(50))
        .unwrap();
    let mut now = 0;
    for expected in (0..=100).step_by(5) {
        assert_eq!(horse.temper, expected);
        assert_eq!(horse.threshold, Some(threshold));
        assert_eq!(
            horse.drive(Creature::Horse, &mut world, &mut at, now + 1, roll, 1.),
            RideStep::Autonomous
        );
        now += 2;
        let result = horse.drive(Creature::Horse, &mut world, &mut at, now, roll, 1.);
        if expected > threshold {
            assert_eq!(result, RideStep::Tamed);
            assert_eq!(horse.tamer, Some(7));
            break;
        }
        assert_eq!(result, RideStep::Bucked);
        assert!(horse.rider().is_none());
        horse = save(&horse);
        assert!(horse.board(Creature::Horse, 7, now, false, now + 1234));
    }
    assert!(horse.tamer.is_some());
    assert_eq!(
        horse.drive(Creature::Horse, &mut world, &mut at, now + 1, roll, 1.),
        RideStep::Autonomous
    );
}

#[test]
fn tack_exchange_is_atomic_and_shearing_removes_armor_first() {
    let saddle = Stack::one(329);
    let armor = Armor::dye(Stack::one(512), &[[37, 142, 215]]).unwrap();
    let mut horse = wild();
    assert!(!horse.equip(saddle, false));
    horse.tamer = Some(1);
    assert!(!horse.equip(saddle, true));
    assert!(horse.equip(saddle, false));
    assert!(horse.equip(armor, false));
    assert!(!horse.equip(Stack::one(513), false));
    assert!(horse.board(Creature::Horse, 2, 0, false, 5));
    assert!(!horse.board(Creature::Horse, 3, 0, false, 1));
    assert!(!horse.can_equip(false, Some(3)));
    assert!(horse.can_equip(false, Some(2)));
    assert_eq!(horse.shear(), None);
    assert!(!horse.dismount(3));
    assert!(horse.dismount(2));
    let mut cursor = Some(Stack::one(419));
    assert!(!horse.tack.exchange(TackSlot::Armor, None, &mut cursor));
    assert!(
        !horse
            .tack
            .exchange(TackSlot::Saddle, Some(saddle), &mut cursor)
    );
    assert_eq!(cursor, Some(Stack::one(419)));
    assert!(
        horse
            .tack
            .exchange(TackSlot::Armor, Some(armor), &mut cursor)
    );
    assert_eq!(cursor, Some(armor));
    assert!(
        horse
            .tack
            .exchange(TackSlot::Armor, Some(Stack::one(419)), &mut cursor)
    );
    horse = save(&horse);
    assert_eq!(horse.shear(), Some(armor));
    assert_eq!(horse.shear(), Some(saddle));
    assert_eq!(horse.shear(), None);
}

#[test]
fn dye_preserves_full_rgb_and_tack_rejects_foreign_items_and_invalid_metadata() {
    let plain = Stack::one(512);
    assert_eq!(Armor::tint(plain), None);
    for color in [[0; 3], [255; 3], [0, 191, 226], [255, 0, 0]] {
        let dyed = Armor::dye(plain, &[color]).unwrap();
        assert_eq!(Armor::tint(dyed), Some(color));
        assert_eq!(TackSlot::accepts(dyed), Some(TackSlot::Armor));
        assert_eq!(Armor::dye(dyed, &[color; 8]), Some(dyed));
    }
    let red = Armor::dye(plain, &[[255, 0, 0]]).unwrap();
    let purple = Armor::dye(red, &[[0, 0, 255]]).unwrap();
    assert_eq!(Armor::tint(purple), Some([255, 0, 255]));
    assert_eq!(Armor::dye(plain, &[[255, 0, 0], [0, 0, 255]]), Some(purple));
    assert!(Armor::dye(Stack::one(513), &[[1; 3]]).is_none());
    assert!(Armor::dye(plain, &[]).is_none());
    assert!(Armor::dye(plain, &[[255; 3]; 9]).is_none());
    for mut stack in [plain, Stack::one(329), Stack::one(513)] {
        stack.count = 2;
        assert_eq!(TackSlot::accepts(stack), None);
        stack.count = 1;
        stack.meta = u64::MAX;
        assert_eq!(TackSlot::accepts(stack), None);
    }
    assert_eq!(
        TackSlot::accepts(Stack {
            meta: 0x100_0001,
            ..plain
        }),
        None
    );
    assert_eq!(TackSlot::accepts(Stack::one(311)), None);
}

#[test]
fn fractional_protection_persists_and_barding_does_not_wear() {
    let expected = [
        [1.84, 5.856, 11.712],
        [1.76, 5.76, 11.616],
        [1.68, 5.52, 11.52],
        [1.52, 5.04, 11.328],
        [1.184, 3.936, 9.024],
        [0.5382, 1.9636, 4.9745],
    ];
    for (armor, hits) in Armor::ALL.into_iter().zip(expected) {
        let stack = Stack::one(armor as u16);
        let mut horse = tame();
        assert!(horse.equip(stack, false));
        assert!(horse.valid(false));
        assert!(!horse.valid(true));
        assert_eq!(
            armor.knockback_scale(),
            if armor == Armor::Netherite { 0.9 } else { 1. }
        );
        let mut total = 0.;
        let mut spent = 0;
        for (damage, want) in [2, 6, 12].into_iter().zip(hits) {
            assert!((armor.damage(damage) - want).abs() < 0.0001);
            total += want;
            spent += horse.physical_damage(damage);
            horse = save(&horse);
            assert!((f32::from(spent) + horse.wound - total).abs() < 0.001);
            assert_eq!(horse.tack.armor, Some(stack));
        }
    }
}

#[test]
fn wider_birth_sites_leave_room_for_both_parents_over_a_full_turn() {
    use rustcraft_voxel::machines::PressureBody;
    let body = |young| PressureBody::Creature {
        radius: radius(young),
        height: height(young),
    };
    for turn in 0..360 {
        let (s, c) = (turn as f32).to_radians().sin_cos();
        for half_gap in [0., 0.49, 0.70, 0.75] {
            let safe = FOAL_SITES
                .into_iter()
                .filter(|&[x, z]| {
                    [-half_gap, half_gap]
                        .into_iter()
                        .all(|d| !body(true).overlaps([x, 0., z], body(false), [d * s, 0., d * c]))
                })
                .count();
            assert!(safe >= 2, "turn {turn} half-gap {half_gap}");
        }
    }
}
mod play;
