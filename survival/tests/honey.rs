//! Java bottle accounting through the real grid, hand and world actions.
use rustcraft_survival::{
    CraftGrid, Inventory, ItemSet, Stack,
    alchemy::{Dose, Effect},
    creative, item,
    life::{Aim, Body, Command, Explorer, Life},
    progress::Mode,
};
use rustcraft_voxel::{Block, World};

const AIM: Aim = Aim {
    feet: [-2.5, 110., 10.5],
    direction: [0., 0., -1.],
    slot: 0,
    hit: None,
    can_place: false,
};

fn stack(id: u16, count: u8) -> Stack {
    Stack {
        count,
        ..Stack::one(id)
    }
}

fn units<'a>(stacks: impl Iterator<Item = &'a Option<Stack>>, id: u16) -> usize {
    stacks
        .flatten()
        .filter(|s| s.id == id)
        .map(|s| usize::from(s.count))
        .sum()
}

fn carried(bag: &Inventory, id: u16) -> usize {
    units(bag.belt.iter().chain(&bag.bag), id)
}

#[test]
fn honey_registration_is_bounded_and_opaque_until_the_apiary_tier() {
    for (id, name, limit) in [(238, "Honey Block", 64), (620, "Honey Bottle", 16)] {
        let record = item(id).unwrap_or_else(|| panic!("missing {name}"));
        assert_eq!((record.name, record.limit, record.fuel), (name, limit, 0));
        assert_eq!(
            creative::PALETTE
                .iter()
                .filter(|row| **row == (id, 0))
                .count(),
            1
        );
        assert!(!stack(id, limit + 1).valid());
        assert!(
            !Stack {
                meta: 1,
                ..Stack::one(id)
            }
            .valid()
        );
        let valid = stack(id, limit);
        assert!(valid.valid());
        assert!(!ItemSet::Copper.allows(valid));
        assert!(ItemSet::Current.allows(valid));
        let text = serde_json::to_string(&valid).unwrap();
        assert_eq!(serde_json::from_str::<Stack>(&text).unwrap(), valid);
        assert!(text.contains("\"material\":0"));
    }
    let b = Block::from_item(238, 0).unwrap();
    assert!(!b.can_waterlog());
    assert_eq!(Block::from_state_id(b.state_id()), Some(b));
    assert!(Block::from_item(238, 1).is_none());
    assert!(Block::from_item(620, 0).is_none());
    assert_eq!(
        Block::ALL.iter().filter(|b| b.launch_id() == 238).count(),
        1
    );
}

#[test]
fn honey_crafting_leaves_one_glass_per_drink_and_never_overwrites_a_stack() {
    for count in [1, 2, 16] {
        let mut bag = Inventory::default();
        let mut grid = CraftGrid::default();
        for i in [0, 1, 3, 4] {
            grid.slots[i] = Some(stack(620, count));
        }
        assert_eq!(grid.result(false), Some(Stack::one(238)));
        assert_eq!(grid.collect(false, &mut bag), Some(Stack::one(238)));
        assert_eq!(carried(&bag, 238), 1);
        assert_eq!(units(grid.slots.iter(), 374) + carried(&bag, 374), 4);
        for i in [0, 1, 3, 4] {
            assert_eq!(
                grid.slots[i],
                Some(if count == 1 {
                    Stack::one(374)
                } else {
                    stack(620, count - 1)
                })
            );
        }
        grid = CraftGrid::default();
        grid.slots[4] = Some(stack(620, count));
        let mut bag = Inventory::default();
        assert_eq!(grid.collect(false, &mut bag), Some(stack(353, 3)));
        assert_eq!(carried(&bag, 353), 3);
        assert_eq!(units(grid.slots.iter(), 374) + carried(&bag, 374), 1);
        assert_eq!(units(grid.slots.iter(), 620), usize::from(count) - 1);
    }
    for slot in 0..5 {
        let mut grid = CraftGrid::default();
        for (i, c) in [0, 2, 4, 6, 8].into_iter().enumerate() {
            grid.slots[c] = Some(if i == slot {
                Stack::one(238)
            } else {
                Stack::one(374)
            });
        }
        assert_eq!(grid.result(false), None);
        assert_eq!(grid.result(true), Some(stack(620, 4)));
        let mut bag = Inventory::default();
        assert_eq!(grid.collect(true, &mut bag), Some(stack(620, 4)));
        assert_eq!(carried(&bag, 620), 4);
        assert_eq!(carried(&bag, 374), 0);
        assert_eq!(grid.slots, [None; 9]);
    }
}

#[test]
fn honey_result_with_no_room_for_stacked_ingredient_remainders_is_atomic() {
    let mut grid = CraftGrid::default();
    for i in [0, 1, 3, 4] {
        grid.slots[i] = Some(stack(620, 2));
    }
    let mut bag = Inventory::default();
    bag.belt.fill(Some(stack(4, 64)));
    bag.bag.fill(Some(stack(4, 64)));
    bag.bag[0] = Some(Stack::one(238));
    let prior = grid.slots;
    assert_eq!(grid.collect(false, &mut bag), None);
    assert_eq!(grid.slots, prior);
    assert_eq!(carried(&bag, 238), 1);
    bag.bag[1] = Some(stack(374, 60));
    assert_eq!(grid.collect(false, &mut bag), Some(Stack::one(238)));
    assert_eq!(carried(&bag, 238), 2);
    assert_eq!(carried(&bag, 374), 64);
}

#[test]
fn honey_drink_holds_forty_ticks_at_full_food_and_clears_only_poison() {
    for mode in [Mode::Survival, Mode::Creative] {
        for food in [10, 20] {
            for count in [1, 16] {
                let (mut w, mut l) = (World::new(822), Life::default());
                let mut a = Explorer::default();
                a.mode = mode;
                a.vitals.food = food;
                a.vitals.saturation = 0.;
                a.pack.items.belt[0] = Some(stack(620, count));
                a.poison = 93;
                for (effect, ticks, amplifier) in [
                    (Effect::Speed, 500, 1),
                    (Effect::Poison, 230, 1),
                    (Effect::Poison, 400, 0),
                    (Effect::Hunger, 200, 0),
                ] {
                    a.gear.effects.push(Dose {
                        effect,
                        ticks,
                        amplifier,
                        splash: false,
                    });
                }
                let expected = vec![a.gear.effects[0], a.gear.effects[3]];
                l.act(&mut w, &mut a, AIM, false, Some(Command::Use));
                for t in 1..=40 {
                    assert!(a.interaction.eating(), "tick {t}, {food}, {mode:?}");
                    assert_eq!(a.pack.items.belt[0], Some(stack(620, count)));
                    assert_eq!(a.vitals.food, food);
                    assert_eq!(a.poison, 93);
                    l.time += 1;
                    l.act(
                        &mut w,
                        &mut a,
                        AIM,
                        false,
                        (t == 40).then_some(Command::EndMeal),
                    );
                }
                assert!(!a.interaction.eating());
                assert_eq!(a.vitals.food, (food + 6).min(20));
                assert!((a.vitals.saturation - 1.2).abs() < 0.0001);
                assert_eq!(a.poison, 0);
                assert_eq!(a.gear.effects, expected);
                let used = usize::from(mode == Mode::Survival);
                assert_eq!(carried(&a.pack.items, 374), used);
                assert_eq!(carried(&a.pack.items, 620), usize::from(count) - used);
            }
        }
    }
}

#[test]
fn honey_glass_use_with_full_inventory_drops_only_the_overflow() {
    let p = [-3, 111, 8];
    let hit = Aim {
        hit: Some((p, [-3, 111, 9])),
        can_place: true,
        ..AIM
    };
    for id in [236, 237] {
        for count in [1, 2, 64] {
            let (mut w, mut l) = (World::new(291), Life::default());
            let mut a = Explorer::default();
            a.pack.items.bag.fill(Some(stack(1, 64)));
            a.pack.items.belt.fill(Some(stack(1, 64)));
            a.pack.items.belt[0] = Some(stack(374, count));
            w.set(p[0], p[1], p[2], Block::from_item(id, 5).unwrap());
            let result = l.act(&mut w, &mut a, hit, false, Some(Command::Use));
            assert_eq!(result.changed, Some(p));
            assert_eq!(w.get(p[0], p[1], p[2]).honey(), Some(0));
            assert_eq!(carried(&a.pack.items, 374), usize::from(count) - 1);
            assert_eq!(carried(&a.pack.items, 620), usize::from(count == 1));
            let drops = l
                .entities
                .iter()
                .filter(|e| matches!(e.body,Body::Drop(s) if s==Stack::one(620)))
                .count();
            assert_eq!(drops, usize::from(count != 1));
            assert_eq!(
                l.act(&mut w, &mut a, hit, false, Some(Command::RepeatUse))
                    .changed,
                None
            );
            assert_eq!(carried(&a.pack.items, 374), usize::from(count) - 1);
        }
    }
}
