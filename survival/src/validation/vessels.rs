//! The same ray and press used by a player, including a blocked adjacent cell.
use super::record;
use crate::{
    Stack,
    life::{Aim, Body, Command, Creature, Explorer, Life, equipment::cauldron_hint},
    placement,
    progress::Mode,
};
use rustcraft_voxel::{Block, Generator, World, player::Player};
use serde_json::json;

const SITE: [i32; 3] = [0, 116, -2];
const MODES: [Mode; 3] = [Mode::Survival, Mode::Creative, Mode::Hardcore];

fn scene(generator: Generator) -> (World, Player) {
    let mut w = World::with_generator(45, generator);
    for z in -3..=1 {
        w.set(0, 115, z, Block::Stone);
        for y in 116..=120 {
            w.set(0, y, z, Block::Air);
        }
    }
    let mut p = Player::in_world(&w);
    p.relocate([0.5, 116., 0.2]);
    p.pitch = -0.55;
    p.yaw = 0.;
    p.slot = 6;
    (w, p)
}

fn look(w: &mut World, p: &Player, a: &Explorer) -> Aim {
    let t = placement::target(w, p, a.pack.items.belt[p.slot]).unwrap();
    Aim {
        feet: p.feet,
        direction: p.forward().into(),
        hit: Some(t.hit),
        slot: p.slot,
        can_place: t.clear_of(p),
    }
}

fn press(w: &mut World, life: &mut Life, p: &Player, a: &mut Explorer) -> Option<[i32; 3]> {
    let aim = look(w, p, a);
    assert_eq!(aim.hit, Some((SITE, [0, 116, -1])));
    assert!(!aim.can_place);
    life.act_from(w, a, aim, false, Some(Command::Use), Some(p))
        .changed
}

#[test]
fn a_fresh_press_moves_water_once_or_leaves_both_sides_alone() {
    let (mut w, p) = scene(Generator::CURRENT);
    // Expected levels indexed by the initial number of bottles.
    for (id, result, levels) in [
        (325, 326, [0, 1, 2, 0]),
        (326, 325, [3, 1, 2, 3]),
        (327, 325, [0, 1, 2, 3]),
        (373, 374, [1, 2, 3, 3]),
        (374, 373, [0, 0, 1, 2]),
    ] {
        for mode in MODES {
            for (level, expected) in (0..=3).zip(levels) {
                let mut a = Explorer::default();
                a.mode = mode;
                let mut life = Life::default();
                let block = Block::cauldron(level);
                w.set(0, 116, -2, block);
                let hand = Stack::one(id);
                a.pack.items.belt[p.slot] = Some(hand);
                let hint = cauldron_hint(block, hand, "Tap Use").unwrap();
                let moved = level != expected;
                assert_eq!(hint.starts_with("Tap Use to"), moved);
                let change = press(&mut w, &mut life, &p, &mut a);
                assert_eq!(change, moved.then_some(SITE));
                assert_eq!(life.take_changes(), change.into_iter().collect::<Vec<_>>());
                // A held button must not reverse the exchange with the new hand.
                for time in 1..=40 {
                    life.time = time;
                    let aim = look(&mut w, &p, &a);
                    let cmd = if time == 40 {
                        Command::EndMeal
                    } else {
                        Command::RepeatUse
                    };
                    let out = life.act_from(&mut w, &mut a, aim, false, Some(cmd), Some(&p));
                    assert!(out.changed.is_none());
                }
                assert!(!a.interaction.eating());
                let after = w.get(0, 116, -2);
                assert_eq!(after, Block::cauldron(expected));
                let adjacent = w.get(0, 116, -1);
                assert_eq!(adjacent, Block::Air);
                let hand = a.pack.items.belt[p.slot].unwrap();
                let exchanged = moved && mode != Mode::Creative;
                assert_eq!(hand, Stack::one(if exchanged { result } else { id }));
                assert_eq!(a.pack.items.belt.iter().flatten().count(), 1);
                assert!(a.pack.items.bag.iter().all(Option::is_none));
                assert!(life.entities.is_empty());
                let used = a.journal.used.get(&id).copied().unwrap_or_default();
                assert_eq!(used, u32::from(moved));
                record(
                    "cauldron",
                    format!("{mode:?}/{level}/{id}"),
                    json!({"water": after.cauldron_level(), "state": after.state_id(),
                        "hand":hand, "used":used, "adjacent":adjacent.launch_id()}),
                );
            }
        }
    }
}

#[test]
fn glass_stacks_with_and_without_room_conserve_the_filled_bottle_across_reload() {
    let (mut w, p) = scene(Generator::Nether);
    for mode in MODES {
        for full in [false, true] {
            for count in [1, 2, 64] {
                let mut a = Explorer::default();
                a.mode = mode;
                let mut life = Life::default();
                w.set(0, 116, -2, Block::Cauldron);
                if full {
                    let filler = Some(Stack {
                        count: 64,
                        ..Stack::one(4)
                    });
                    a.pack.items.bag.fill(filler);
                    a.pack.items.belt.fill(filler);
                }
                a.pack.items.belt[p.slot] = Some(Stack::one(326));
                assert_eq!(press(&mut w, &mut life, &p, &mut a), Some(SITE));
                assert_eq!(w.get(0, 116, -2), Block::CauldronFull);
                let creative = mode == Mode::Creative;
                assert_eq!(
                    a.pack.items.belt[p.slot],
                    Some(Stack::one(if creative { 326 } else { 325 }))
                );
                let glass = Stack {
                    count,
                    ..Stack::one(374)
                };
                a.pack.items.belt[p.slot] = Some(glass);
                let mut expected = a.pack.items.clone();
                assert_eq!(press(&mut w, &mut life, &p, &mut a), Some(SITE));
                let mut bytes = Vec::new();
                w.snapshot().write_to(&mut bytes).unwrap();
                w = World::from_bytes(&bytes).unwrap();
                let bytes = serde_json::to_vec(&(life, a)).unwrap();
                let (life, a): (Life, Explorer) = serde_json::from_slice(&bytes).unwrap();
                assert_eq!(w.get(0, 116, -2), Block::CauldronTwo);
                let water = Stack::one(373);
                if !creative {
                    if count == 1 {
                        expected.belt[p.slot] = Some(water);
                    } else {
                        expected.belt[p.slot] = Some(Stack {
                            count: count - 1,
                            ..glass
                        });
                        if !full {
                            expected.belt[0] = Some(water);
                        }
                    }
                }
                assert_eq!(expected, a.pack.items);
                let overflow = !creative && full && count > 1;
                assert_eq!(life.entities.len(), usize::from(overflow));
                if overflow {
                    let e = &life.entities[0];
                    assert!(matches!(e.body, Body::Drop(s) if s == water));
                    assert_eq!(e.at, p.feet);
                }
            }
        }
    }
}

#[test]
fn an_intervening_cow_gets_the_bucket_and_an_open_menu_blocks_use() {
    let (mut w, p) = scene(Generator::CURRENT);
    let mut a = Explorer::default();
    let mut life = Life::default();
    w.set(0, 116, -2, Block::CauldronFull);
    a.pack.items.belt[p.slot] = Some(Stack::one(325));
    life.entity([0.5, 116., -0.65], Body::Creature(Creature::Cow), 10);
    assert_eq!(press(&mut w, &mut life, &p, &mut a), None);
    assert_eq!(a.pack.items.belt[p.slot], Some(Stack::one(335)));
    life.entities.clear();
    a.pack.items.belt[p.slot] = Some(Stack::one(325));
    let aim = look(&mut w, &p, &a);
    life.act_from(
        &mut w,
        &mut a,
        aim,
        false,
        Some(Command::Inventory),
        Some(&p),
    );
    assert_eq!(press(&mut w, &mut life, &p, &mut a), None);
    assert_eq!(a.pack.items.belt[p.slot], Some(Stack::one(325)));
    assert_eq!(w.get(0, 116, -2), Block::CauldronFull);
    for meta in [16, 8194, 8236, 16389] {
        let potion = Stack {
            meta,
            ..Stack::one(373)
        };
        assert!(cauldron_hint(Block::Cauldron, potion, "Right-click").is_none());
    }
}

#[test]
fn a_nonwater_bottle_at_the_rim_requires_a_real_hold() {
    for mode in MODES {
        for level in 0..=3 {
            let (mut w, p) = scene(Generator::Uplands);
            let mut life = Life::default();
            let mut a = Explorer::default();
            a.mode = mode;
            a.vitals.health = 10;
            let block = Block::cauldron(level);
            w.set(0, 116, -2, block);
            let filled = Stack {
                meta: 8236,
                ..Stack::one(373)
            };
            a.pack.items.belt[p.slot] = Some(filled);
            assert_eq!(press(&mut w, &mut life, &p, &mut a), None);
            assert!(a.interaction.eating());
            for tick in 1..=35 {
                life.time = tick;
                let aim = look(&mut w, &p, &a);
                let command = (tick == 31).then_some(Command::EndMeal);
                life.act_from(&mut w, &mut a, aim, false, command, Some(&p));
                assert_eq!(a.interaction.eating(), tick < 31);
                assert_eq!(a.vitals.health, 10);
                assert_eq!(a.pack.items.belt[p.slot], Some(filled));
                assert_eq!(w.get(0, 116, -2), block);
                assert_eq!(w.get(0, 116, -1), Block::Air);
                assert!(life.entities.is_empty());
            }
            assert!(!a.journal.used.contains_key(&373));
        }
    }
}

#[test]
fn a_filled_vessel_breaks_into_one_empty_portable_item() {
    let (mut w, mut p) = scene(Generator::CURRENT);
    p.relocate([0.5, 116., 0.5]);
    p.step(&mut w, Default::default(), false, 0.05);
    assert!(p.grounded());
    for level in 1..=3 {
        let mut a = Explorer::default();
        let mut life = Life::default();
        let block = Block::cauldron(level);
        w.set(0, 116, -2, block);
        a.pack.items.belt[p.slot] = Some(Stack::one(278));
        assert_eq!(placement::pick(block), Some(Stack::one(380)));
        let aim = look(&mut w, &p, &a);
        for _ in 0..32 {
            if life
                .act_from(&mut w, &mut a, aim, true, None, Some(&p))
                .changed
                == Some(SITE)
            {
                break;
            }
        }
        assert_eq!(w.get(0, 116, -2), Block::Air);
        assert_eq!(life.entities.len(), 1);
        let Body::Drop(s) = life.entities.remove(0).body else {
            panic!()
        };
        assert_eq!(s, Stack::one(380));
        // Restore the hole and put the dropped item back on the same floor.
        let mut bytes = Vec::new();
        w.snapshot().write_to(&mut bytes).unwrap();
        w = World::from_bytes(&bytes).unwrap();
        assert_eq!(w.get(0, 116, -2), Block::Air);
        a.pack.items.belt[p.slot] = Some(s);
        let mut placing = p;
        placing.pitch = -0.68;
        let aim = look(&mut w, &placing, &a);
        let out = life.act_from(
            &mut w,
            &mut a,
            aim,
            false,
            Some(Command::Use),
            Some(&placing),
        );
        assert_eq!(out.changed, Some(SITE));
        assert_eq!(w.get(0, 116, -2), Block::Cauldron);
        assert!(a.pack.items.belt[p.slot].is_none());
    }
}
