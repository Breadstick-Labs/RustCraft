use super::*;
use Creature::Piglin;
use Weapon::{Bare, Crossbow, GoldenSpear, GoldenSword};

#[test]
fn piglin_age_and_all_four_gold_slots_are_independent_of_difficulty() {
    let mut hands = [0u32; 4];
    let mut armor = [0u32; 4];
    let mut sets = [0u32; 16];
    for seed in 0..65536 {
        let (kit, young) = outfit(Piglin, seed, Difficulty::Normal, 0).unwrap();
        assert_eq!(
            outfit(Piglin, seed, Difficulty::Hard, 3600000),
            Some((kit, young))
        );
        hands[match (young, kit.weapon(Piglin)) {
            (true, Bare) => 0,
            (false, Crossbow) => 1,
            (false, GoldenSword) => 2,
            (false, GoldenSpear) => 3,
            other => panic!("unexpected loadout {other:?}"),
        }] += 1;
        let mut mask = 0;
        for (slot, n) in armor.iter_mut().enumerate() {
            match kit.armor(slot) {
                ArmorMaterial::None => (),
                ArmorMaterial::Gold if !young => {
                    *n += 1;
                    mask |= 1 << slot;
                }
                other => panic!("unexpected armor {other:?}"),
            }
        }
        if !young {
            sets[mask] += 1;
        }
    }
    assert!((12500..13700).contains(&hands[0]), "{hands:?}");
    assert!((25500..27000).contains(&hands[1]), "{hands:?}");
    assert!((22800..24400).contains(&hands[2]), "{hands:?}");
    assert!((2350..2900).contains(&hands[3]), "{hands:?}");
    assert!(armor.iter().all(|n| (4800..5700).contains(n)), "{armor:?}");
    assert!(sets.iter().all(|n| *n > 0), "{sets:?}");
}

#[test]
fn piglin_age_boundary_and_three_adult_hands_survive_nether_admission_and_reload() {
    use rustcraft_voxel::{Generator, climate::Habitat};
    let w = World::with_generator(77, Generator::RegionalNether);
    for habitat in [Habitat::CrimsonForest, Habitat::NetherWastes] {
        let x = (0..10000)
            .map(|n| n * 32)
            .find(|x| w.habitat(*x, 65, 0) == habitat)
            .unwrap();
        let at = [x as f32 + 0.5, 65., 0.5];
        for (salt, ticket, expected) in [
            (0xa61, 1999, Bare),
            (0xa61, 2000, Crossbow),
            (0x51d, 4999, Crossbow),
            (0x51d, 5000, GoldenSword),
            (0x51d, 9499, GoldenSword),
            (0x51d, 9500, GoldenSpear),
        ] {
            let draw = (0..500000)
                .find(|n| {
                    mix(n ^ salt) % 10000 == ticket
                        && (mix(n ^ 0xa61) % 10000 < 2000) == (expected == Bare)
                        && (salt != 0xa61 || expected == Bare || mix(n ^ 0x51d) % 10000 < 5000)
                })
                .unwrap();
            let mut life = Life::default();
            life.admit_natural(&w, at, Piglin, draw);
            let e = &life.entities[0];
            assert_eq!(e.weapon(), expected);
            assert_eq!(matches!(e.body, Body::Young(Piglin)), expected == Bare);
            let loaded: Life = serde_json::from_slice(&serde_json::to_vec(&life).unwrap()).unwrap();
            let saved = &loaded.entities[0];
            assert_eq!(saved.id, e.id);
            assert_eq!(saved.weapon(), expected);
            assert_eq!(saved.kit, e.kit);
            assert_eq!(matches!(saved.body, Body::Young(Piglin)), expected == Bare);
        }
    }
}
