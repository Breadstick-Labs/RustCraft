use super::*;
use Creature::PolarBear;

#[test]
fn one_fish_draw_per_adult_respects_fire_and_looting_and_spares_the_cub() {
    for looting in [0, 3] {
        let mut cod = 0;
        let mut salmon = 0;
        let mut maximum = 0;
        for time in 0..512 {
            let mut l = Life {
                time,
                ..Life::default()
            };
            l.spawn_creature(point(0, 0), PolarBear);
            let mut e = l.entities.pop().unwrap();
            l.creature_loot(&e, looting);
            let raw = l.entities.pop().map(|drop| {
                let Body::Drop(s) = drop.body else { panic!() };
                assert!(s.valid());
                maximum = maximum.max(s.count);
                let id = match s.id {
                    349 => {
                        cod += 1;
                        350
                    }
                    crate::fish::RAW_SALMON => {
                        salmon += 1;
                        crate::fish::COOKED_SALMON
                    }
                    _ => panic!(),
                };
                (id, s.count)
            });
            assert!(l.entities.is_empty());
            l.burning.insert(e.id, time + 1);
            l.creature_loot(&e, looting);
            let cooked = l.entities.pop().map(|drop| {
                let Body::Drop(s) = drop.body else { panic!() };
                assert!(s.valid());
                (s.id, s.count)
            });
            assert_eq!(raw, cooked);
            e.body = Body::Young(PolarBear);
            l.creature_loot(&e, looting);
            assert!(l.entities.is_empty());
        }
        assert_eq!(maximum, 2 + looting);
        assert!(salmon > 40 && cod > 2 * salmon && cod < 5 * salmon);
        assert!(cod + salmon < 512);
    }
}
