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

mod bucket_flows;
mod stacked_buckets;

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
        (326, 325, [3, 3, 3, 3]),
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
                let lava = id == 327;
                let moved = lava || level != expected;
                if id == 326 && moved {
                    let target = placement::bucket_target(id, block, (SITE, [0, 116, -1]));
                    assert_eq!(target, Some(SITE));
                }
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
                assert_eq!(
                    after,
                    if lava {
                        Block::LavaCauldron
                    } else {
                        Block::cauldron(expected)
                    }
                );
                let adjacent = w.get(0, 116, -1);
                assert_eq!(adjacent, Block::Air);
                let hand = a.pack.items.belt[p.slot].unwrap();
                let exchanged = moved && mode != Mode::Creative;
                assert_eq!(hand, Stack::one(if exchanged { result } else { id }));
                let sample = mode == Mode::Creative && moved;
                assert_eq!(a.pack.items.belt[0], sample.then(|| Stack::one(result)));
                assert_eq!(
                    a.pack.items.belt.iter().flatten().count(),
                    1 + usize::from(sample)
                );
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
                if creative && !full {
                    // One empty bucket from pouring, one water bottle from drawing.
                    assert_eq!(expected.belt[0], Some(Stack::one(325)));
                    expected.belt[1] = Some(water);
                } else if !creative {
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

// Fixed draws selected independently from the section sampler. Advance the
// real weather clock across a clear-to-wet transition on the two storm seeds.
#[test]
fn rain_collects_once_only_in_a_warm_open_overworld_column() {
    use crate::environment::{Environment, Weather};
    for (name, seed, x, z, tick, sky) in [
        ("rain", 714, 0, -2, 65724, Weather::Rain),
        ("thunder", 1202, 0, -2, 66087, Weather::Thunder),
        ("lid", 714, 0, -2, 65724, Weather::Rain),
        ("roof", 714, 0, -2, 65724, Weather::Rain),
        ("water", 714, 0, -2, 65724, Weather::Rain),
        ("distant", 714, 0, -2, 65724, Weather::Rain),
        ("clear", 330, 0, -2, 63, Weather::Clear),
        ("desert", 49, -1002, 835, 72, Weather::Rain),
        ("snow", 49, -826, -49, 32, Weather::Rain),
        ("powder", 49, -826, -49, 32, Weather::Rain),
        ("nether", 714, 0, -2, 65724, Weather::Rain),
        ("end", 714, 0, -2, 65724, Weather::Rain),
    ] {
        let generator = match name {
            "nether" => Generator::Nether,
            "end" => Generator::End,
            // The weather schedule and basin coordinates form a matched pair.
            "desert" | "snow" | "powder" => Generator::Trials,
            _ => Generator::CURRENT,
        };
        for level in 0..=3 {
            let mut w = World::with_generator(seed, generator);
            let initial = if name == "powder" {
                Block::powder_cauldron(level)
            } else {
                Block::cauldron(level)
            };
            w.set(x, 116, z, initial);
            for y in 117..128 {
                let b = match (name, y) {
                    ("lid", 117) | ("roof", 126) => Block::Glass,
                    ("water", 119) => Block::Water,
                    _ => Block::Air,
                };
                w.set(x, y, z, b);
            }
            let mut env = Environment::default();
            env.tick(&mut w, 1, &[]);
            if matches!(name, "desert" | "snow" | "powder" | "nether" | "end") {
                env.weather = sky;
            }
            let dx = if name == "distant" { 256. } else { 0.5 };
            let players = [[x as f32 + dx, 116., z as f32 + 0.5]; 2];
            for t in tick - 10..=tick {
                env.tick(&mut w, t, &players);
            }
            assert_eq!(env.weather, sky);
            let after = w.get(x, 116, z);
            let fill = matches!(name, "rain" | "thunder") && level < 3;
            let snow = name == "snow" && level == 0 || name == "powder" && level < 3;
            let expected = if snow {
                Block::powder_cauldron(level + 1)
            } else if fill {
                Block::cauldron(level + 1)
            } else {
                initial
            };
            assert_eq!(after, expected, "{name}");
            let edits = env.take_changes().contains(&[x, 116, z]);
            assert_eq!(edits, fill || snow);
            record(
                "catchment",
                format!("{name}/{level}"),
                json!({
                    "weather":format!("{:?}",env.weather),"water":after.cauldron_level(),"powder":after.powder_level(),"edit":edits
                }),
            );
        }
    }
}

#[test]
fn only_fire_inside_the_waterline_spends_a_measure() {
    for level in 0..=3 {
        let surface = (5 + 3 * level) as f32 / 16.;
        for (name, x, y) in [
            ("inside", 0.5, 0.3125),
            ("safe", 0.5, 0.3125),
            ("rim", 0.22, 1.),
            ("wall", 0.34, 0.3125),
            ("surface", 0.5, surface),
            ("fall", 0.5, 10.3125),
        ] {
            let mut w = World::new(49);
            w.set(0, 116, -2, Block::cauldron(level));
            let mut a = Explorer::default();
            let mut life = Life::default();
            let mut p = Player::new(49);
            p.relocate([x, 116. + y, -1.5]);
            let falling = name == "fall";
            a.vitals.food = 17; // Isolate fall and fire damage from healing.
            a.vitals.fire_ticks = match name {
                "safe" => 0,
                "fall" => 99,
                _ => 100,
            };
            for t in 1..=if falling { 30 } else { 1 } {
                if !matches!(name, "wall" | "surface") {
                    for _ in 0..3 {
                        p.step(&mut w, Default::default(), false, 1. / 60.);
                    }
                }
                let body = rustcraft_voxel::player::contact(&mut w, p.feet);
                assert!(!body.water && !body.breaks_fall());
                life.time = t;
                life.tick_avatar(&mut w, &mut a, &mut p, false);
            }
            let quenched = level > 0 && matches!(name, "inside" | "fall");
            let water = w.get(0, 116, -2).cauldron_level().unwrap();
            assert_eq!(water, level - u8::from(quenched));
            assert_eq!(a.vitals.fire_ticks == 0, quenched || name == "safe");
            assert_eq!(a.vitals.air, 300);
            let changes = life.take_changes();
            assert_eq!(changes.len(), usize::from(quenched));
            if falling {
                assert_eq!(a.vitals.health, 13);
            }
            record(
                "catchment",
                format!("{name}/{level}"),
                json!({
                    "water":water,"edit":changes.contains(&SITE),"fire":a.vitals.fire_ticks,
                    "air":a.vitals.air,"health":a.vitals.health
                }),
            );
        }
    }
}

#[test]
fn lava_cauldron_exchanges_are_atomic() {
    use Block::*;
    let (mut w, p) = scene(Generator::Tall);
    for mode in MODES {
        for (before, held, after, received) in [
            (Cauldron, 327, LavaCauldron, 325),
            (LavaCauldron, 325, Cauldron, 327),
            (LavaCauldron, 326, CauldronFull, 325),
            (LavaCauldron, 652, PowderCauldronFull, 325),
            (PowderCauldronOne, 327, LavaCauldron, 325),
            (PowderCauldronTwo, 327, LavaCauldron, 325),
            (PowderCauldronFull, 327, LavaCauldron, 325),
            (LavaCauldron, 374, LavaCauldron, 374),
            (LavaCauldron, 327, LavaCauldron, 327),
        ] {
            let mut life = Life::default();
            let mut a = Explorer::default();
            a.mode = mode;
            w.set(0, 116, -2, before);
            a.pack.items.belt[p.slot] = Some(Stack::one(held));
            let moved = before != after;
            assert_eq!(press(&mut w, &mut life, &p, &mut a), moved.then_some(SITE));
            assert_eq!(w.get(0, 116, -2), after);
            assert_eq!(w.get(0, 116, -1), Air);
            let kept = if mode == Mode::Creative {
                held
            } else {
                received
            };
            assert_eq!(a.pack.items.belt[p.slot], Some(Stack::one(kept)));
            assert!(life.entities.is_empty());
        }
    }
}
