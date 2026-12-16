//! Paired raw and cooked samples distinguish a change in yield from a
//! change in item identity. Index zero includes trials with no byproduct.
use super::*;

const SAMPLES: u32 = 65_536;

fn sample(life: &mut Life, e: &Entity, level: u8, meat: u16, extra: Option<u16>) -> [usize; 2] {
    life.next_id = e.id;
    life.creature_loot(e, level);
    let mut amounts = [0; 2];
    for spawned in life.entities.drain(..) {
        let Body::Drop(s) = spawned.body else {
            panic!("unexpected animal product")
        };
        assert!(s.valid() && s.count > 0 && s.meta == 0);
        let which = if meat == s.id {
            0
        } else {
            assert_eq!(extra, Some(s.id));
            1
        };
        assert_eq!(amounts[which], 0);
        amounts[which] = usize::from(s.count);
    }
    assert!(!life.burning.contains_key(&e.id));
    amounts
}

#[test]
fn heat_changes_only_the_food_and_larger_bonuses_favor_intermediate_counts() {
    for (kind, raw, other) in [
        (Chicken, 365, Some(288)),
        (Cow, 363, Some(334)),
        (Mooshroom, 363, Some(334)),
        (Pig, 319, None),
    ] {
        let mut life = Life::default();
        for level in 0..=3 {
            let mut hist = [[[0u32; 7]; 2]; 2];
            for t in 0..u64::from(SAMPLES) {
                life.time = t * 73 + 31;
                let e = Entity {
                    id: t + 1,
                    body: Body::Creature(kind),
                    age: 1,
                    at: point(2, -6),
                    health: 0,
                    fleece: 0,
                };
                let cold = sample(&mut life, &e, level, raw, other);
                life.burning.insert(e.id, life.time + 1);
                let hot = sample(&mut life, &e, level, raw + 1, other);
                assert_eq!(cold, hot);
                if level == 3 && t < 256 {
                    assert_eq!(sample(&mut life, &e, u8::MAX, raw, other), cold);
                }
                for (bins, amounts) in hist.iter_mut().zip([cold, hot]) {
                    for (by_count, n) in bins.iter_mut().zip(amounts) {
                        by_count[n] += 1;
                    }
                }
            }
            for (i, [food, extra]) in hist.into_iter().enumerate() {
                assert_eq!(food[0], 0);
                if kind == Chicken && level >= 2 {
                    // A uniform roll can have the same average as the
                    // intended bonus. Compare the mass away from the ends.
                    for middle in &food[2..=usize::from(level)] {
                        for endpoint in [food[1], food[usize::from(level) + 1]] {
                            assert!(
                                middle * 10 > endpoint * 18 && middle * 10 < endpoint * 22,
                                "level {level}, observed {food:?}"
                            );
                        }
                    }
                }
                let variant = if i == 0 { "raw" } else { "cooked" };
                record(
                    "farm_yield",
                    format!("{kind:?}/{level}/{variant}"),
                    json!({
                        "entity":expected(kind).0,"samples":SAMPLES,
                        "item":raw+i as u16, "counts":food,
                        "extra":other.map(|id|json!({"item":id,"counts":extra}))
                    }),
                );
            }
        }
    }
}
