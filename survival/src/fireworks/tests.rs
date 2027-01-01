use super::*;
use crate::{CraftGrid, Inventory};

fn grid(stacks: &[Stack]) -> CraftGrid {
    let mut grid = CraftGrid::default();
    for (slot, &s) in grid.slots.iter_mut().zip(stacks) {
        *slot = Some(s);
    }
    grid
}

#[test]
fn dyed_stars_keep_shape_trail_twinkle_and_replaced_fade() {
    let pigment = |n| Stack::dye(n).unwrap();
    for (id, shape) in [
        (371, Shape::Star),
        (385, Shape::Large),
        (288, Shape::Burst),
        (4320, Shape::Face),
        (4326, Shape::Face),
    ] {
        let mut g = grid(&[
            Stack::one(289),
            Stack::one(id),
            Stack::one(264),
            Stack::one(348),
            pigment(1),
            pigment(15),
            pigment(4),
        ]);
        assert_eq!(g.result(false), None);
        let star = g.collect(true, &mut Inventory::default()).unwrap();
        assert!(g.slots.iter().all(Option::is_none));
        let first = grid(&[pigment(2), star]).result(false).unwrap();
        let second = grid(&[first, pigment(7)]).result(false).unwrap();
        let burst = Burst::read(second.meta).unwrap();
        assert!(burst.trail && burst.twinkle);
        assert_eq!(burst.colors, 0x8012);
        assert_eq!(burst.fade, 128);
        assert_eq!(burst.shapes().collect::<Vec<_>>(), [shape]);
        let desc = crate::labels::tooltip::describe(second, Default::default()).plain();
        for text in [shape.label(), "Trail", "Twinkle", "Fade to"] {
            assert!(desc.contains(text), "{desc}");
        }
    }
}

#[test]
fn each_flight_and_star_count_has_a_transferable_recipe_and_loaded_charge() {
    let one = Stack::one;
    for powder in 1..=3 {
        for stars in 0..=8 - powder {
            let mut recipe = vec![one(339)];
            recipe.extend(std::iter::repeat_n(one(289), powder));
            for i in 0..stars {
                let dye = Stack::dye((i * 2) as u8).unwrap();
                recipe.push(
                    grid(&[
                        one(289),
                        dye,
                        one([288, 371, 385, 4320][i % 4]),
                        one(264),
                        one(348),
                    ])
                    .result(true)
                    .unwrap(),
                );
            }
            let mut g = grid(&recipe);
            let out = g.collect(true, &mut Inventory::default()).unwrap();
            assert!(g.slots.iter().all(Option::is_none));
            assert_eq!((out.id, out.count), (ROCKET, 3));
            let r = Rocket::read(out.meta).unwrap();
            assert_eq!(usize::from(r.flight), powder);
            assert_eq!(usize::from(r.stars), stars);
            assert_eq!(r.burst.colors.count_ones() as usize, stars);
            assert_eq!(r.burst.shapes().count(), stars.min(4));
            let rocket = Stack { count: 1, ..out };
            let mut tool = Stack::checked(532, 464 | (23 << 13) | (3 << 58), 1).unwrap();
            let empty = tool;
            tool.load_arrow(rocket);
            assert!(tool.valid_for_transfer());
            assert_eq!(tool.damage(), 464);
            assert_eq!(tool.previous_work(), 2);
            assert_eq!(tool.spells().level(34), 3);
            tool.enchant(tool.spells());
            let mut restored: Stack =
                serde_json::from_str(&serde_json::to_string(&tool).unwrap()).unwrap();
            assert_eq!(restored.loaded_arrow(), Some(rocket));
            restored.unload_arrow();
            assert_eq!(restored, empty);
        }
    }
}

#[test]
fn bad_or_excess_ingredients_and_forged_component_bits_never_spend_a_stack() {
    let one = Stack::one;
    for ids in [
        &[289, 351, 264, 264][..],
        &[289, 351, 348, 348],
        &[289, 351, 371, 288],
        &[289, 289, 351],
        &[289, 339, 339],
        &[289, 289, 289, 289, 339],
        &[843, 843, 351],
        &[289, 339, 843, 348],
        &[843, 289],
        &[289, 385],
    ] {
        let mut g = grid(&ids.iter().copied().map(one).collect::<Vec<_>>());
        let before = g.slots;
        assert_eq!(g.collect(true, &mut Inventory::default()), None, "{ids:?}");
        assert_eq!(g.slots, before);
    }
    for meta in [1, 1 << 32, 3 << 32 | 1, 1 << 39, u64::MAX] {
        assert!(Stack::checked(STAR, meta, 1).is_none());
    }
    for meta in [3, 4, 1 << 44, 1 << 5, 1 << 37 | 1 << 5 | 30, u64::MAX] {
        assert!(Stack::checked(ROCKET, meta, 1).is_none(), "{meta}");
    }
}

#[test]
fn firework_components_must_fit_their_original_grids_even_when_loaded() {
    let mut ingredients = vec![
        Stack::one(289),
        Stack::one(371),
        Stack::one(264),
        Stack::one(348),
    ];
    ingredients.extend((0..5).map(|n| Stack::dye(n).unwrap()));
    let star = grid(&ingredients).result(true).unwrap();
    let mut added = vec![star];
    added.extend((0..8).map(|n| Stack::dye(n).unwrap()));
    let dyed = grid(&added).result(true).unwrap();
    assert_eq!(Burst::read(dyed.meta).unwrap().fade.count_ones(), 8);
    let invalid = dyed.meta | 1 << 5;
    assert!(Stack::checked(STAR, invalid, 1).is_none());
    let rocket = grid(&[Stack::one(339), Stack::one(289), dyed])
        .result(true)
        .unwrap();
    let impossible = rocket.meta | 1 << 10;
    assert!(Stack::checked(ROCKET, impossible, 1).is_none());

    let mut crossbow = Stack::one(532);
    crossbow.load_arrow(Stack { count: 1, ..rocket });
    assert!(crossbow.valid_for_transfer());
    crossbow.meta |= 1 << 29;
    assert!(!crossbow.valid_for_transfer());

    // With two separate stars, the same color set has enough space.
    assert!(Stack::checked(ROCKET, (impossible & !28) | (2 << 2), 1).is_some());
}
