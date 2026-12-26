use rustcraft_survival::{Furnace, Stack};
use rustcraft_voxel::Block;

#[test]
fn a_short_fuel_gap_cools_each_meal_and_refuelling_resumes_across_saves() {
    for (raw, cooked) in [
        (319, 320),
        (349, 350),
        (363, 364),
        (365, 366),
        (411, 412),
        (423, 424),
        (516, 517),
        (659, 660),
        (4279, 656),
    ] {
        for (station, duration) in [(Block::Furnace, 200), (Block::Smoker, 100)] {
            let mut oven = Furnace {
                input: Some(Stack::one(raw)),
                fuel: Some(Stack::one(280)), // one stick, half a cook
                ..Default::default()
            };
            for _ in 0..duration / 2 {
                oven.tick_at(station);
            }
            assert_eq!((oven.burn_left, oven.cook_ticks), (1, duration / 2));
            assert_eq!((oven.fuel, oven.output), (None, None));
            for gap in 1..=7 {
                oven.tick_at(station);
                assert_eq!(oven.cook_ticks, duration / 2 - gap * 2, "{raw} {station:?}");
            }
            let bytes = serde_json::to_vec(&oven).unwrap();
            let mut cold: Furnace = serde_json::from_slice(&bytes).unwrap();
            for _ in 0..duration {
                cold.tick_at(station);
            }
            assert_eq!(
                (cold.cook_ticks, cold.input, cold.output),
                (0, oven.input, None)
            );

            let mut hot: Furnace = serde_json::from_slice(&bytes).unwrap();
            hot.fuel = Some(Stack::one(5));
            for _ in 1..duration / 2 + 14 {
                hot.tick_at(station);
                assert_eq!(hot.output, None);
            }
            hot.tick_at(station);
            assert_eq!((hot.input, hot.fuel, hot.cook_ticks), (None, None, 0));
            assert_eq!(hot.output, Some(Stack::one(cooked)));
        }
    }
}
