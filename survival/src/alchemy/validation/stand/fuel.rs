use super::*;
use crate::life::StandSound;
use crate::{alchemy::BrewingStand, placement};
use rustcraft_voxel::ChunkPos;

const POWDER: Slot = Slot::Brew(4);

fn pile(id: u16, count: u8) -> Stack {
    Stack {
        count,
        ..Stack::one(id)
    }
}

#[test]
fn twenty_complete_batches_per_powder_independent_of_the_number_of_wells() {
    for held in 1..=3 {
        let mut s = BrewingStand {
            ingredient: Some(pile(372, 21)),
            ..Default::default()
        };
        for _ in 0..500 {
            s.tick();
        }
        assert_eq!(s.remaining, 0);
        s.fuel.powder = Some(Stack::one(377));
        for _ in 0..500 {
            s.tick();
        }
        assert_eq!(s.fuel.powder, Some(Stack::one(377)));
        for batch in 1..=20u8 {
            s.bottles[..held].fill(bottle(0));
            s.tick();
            assert_eq!(s.remaining, 400);
            assert_eq!(s.fuel.powder, None);
            assert_eq!(s.fuel.charges, 20 - batch);
            for tick in 1..=400 {
                if [1, 200, 400].contains(&tick) {
                    s = reload(&s);
                }
                assert_eq!(s.bottles[0], bottle(0));
                s.tick();
                assert_eq!(s.remaining, 400 - tick);
            }
            assert_eq!(s.ingredient, Some(pile(372, 21 - batch)));
            assert_eq!(s.fuel.charges, 20 - batch);
            assert!(s.bottles[..held].iter().all(|&b| b == bottle(16)));
            assert!(s.bottles[held..].iter().all(Option::is_none));
            for _ in 0..401 {
                s.tick();
            }
            assert_eq!(s.fuel.charges, 20 - batch);
            record(
                "stand_charge",
                format!("{held}/{batch}"),
                json!({
                    "output":s.bottles.map(|b| b.map(|i|i.meta)), "charges":s.fuel.charges,
                    "left":s.ingredient.unwrap().count, "powder":s.fuel.powder,"remaining":s.remaining
                }),
            );
        }
        s.bottles[..held].fill(bottle(0));
        for _ in 0..801 {
            s.tick();
        }
        assert!(s.bottles[..held].iter().all(|&b| b == bottle(0)));
        assert_eq!(s.ingredient, Some(Stack::one(372)));
        assert_eq!(s.remaining, 0);
        s.fuel.powder = Some(pile(377, 2));
        s.tick();
        assert_eq!(s.remaining, 400);
        assert_eq!(s.fuel.charges, 19);
        assert_eq!(s.fuel.powder, Some(Stack::one(377)));
    }
}

#[test]
fn old_unfuelled_in_flight_work_finishes_exactly_once_and_invalid_saves_fail_closed() {
    let classic = json!({
        "bottles":[bottle(0),null,null],"ingredient":pile(372,2),
        "remaining":193,"active_ingredient":372
    });
    let mut s: BrewingStand = serde_json::from_value(classic.clone()).unwrap();
    assert_eq!(serde_json::to_value(&s).unwrap(), classic);
    for _ in 0..193 {
        s.tick();
    }
    assert_eq!(s.bottles[0], bottle(16));
    s.bottles[0] = bottle(0);
    s.tick();
    assert_eq!(s.remaining, 0);
    assert_eq!(s.ingredient, Some(Stack::one(372)));
    s.fuel.powder = Some(pile(377, 3));
    s.tick();
    let saved = serde_json::to_value(&s).unwrap();
    assert_eq!(saved["fuel"]["charges"], 19);
    assert!(saved.get("bottles").is_none());
    assert_eq!(s, reload(&s));
    for (path, value) in [
        ("/fuel/charges", json!(21)),
        ("/fuel/powder/id", json!(372)),
        ("/fuel/powder/count", json!(65)),
        ("/fuel/powder/meta", json!(1)),
        ("/brewing_stand/remaining", json!(401)),
        ("/brewing_stand/active_ingredient", json!(348)),
        ("/brewing_stand/bottles/0/count", json!(2)),
        ("/brewing_stand/bottles/0/id", json!(377)),
        ("/brewing_stand/ingredient/id", json!(374)),
    ] {
        let mut invalid = saved.clone();
        *invalid.pointer_mut(path).unwrap() = value;
        assert!(
            serde_json::from_value::<BrewingStand>(invalid).is_err(),
            "{path}"
        );
    }
    let mut duplicate = Life::default();
    duplicate.brewing = vec![(STAND, s.clone()), (STAND, s)];
    assert!(serde_json::from_slice::<Life>(&serde_json::to_vec(&duplicate).unwrap()).is_err());
}

#[test]
fn all_eight_public_states_follow_the_physical_wells_without_changing_ownership() {
    let mut w = World::new(270);
    let mut l = Life::default();
    let mut players = viewers(&mut l, &mut w);
    assert_eq!(Block::brewing_stand(8), None);
    let mut miner = Explorer::default();
    for mask in 0..8u8 {
        for i in 0..3 {
            let want = mask & (1 << i) != 0;
            if l.brewing[0].1.bottles[i].is_some() != want {
                let a = &mut players[i % 2];
                a.pack.cursor = if want { bottle(0) } else { None };
                act(
                    &mut l,
                    &mut w,
                    a,
                    Command::Click(Slot::Brew(i as u8), false),
                );
                assert_eq!(a.pack.cursor, if want { None } else { bottle(0) });
            }
        }
        sync(&mut l, &mut w, &mut players);
        let block = w.loaded_block(STAND).unwrap();
        assert_eq!(block.brewing_wells(), Some(mask));
        assert_eq!(block, Block::brewing_stand(mask).unwrap());
        assert_eq!(block.launch_id(), 117);
        assert_eq!(block.variant(), 0);
        assert_eq!(block.emission(), 1);
        assert_eq!(placement::pick(block), Some(Stack::one(379)));
        assert_eq!(Block::from_state_id(block.state_id()), Some(block));
        if mask > 0 {
            assert_eq!(
                block.state_id(),
                Block::BrewLeft.state_id() + u16::from(mask) - 1
            );
            assert!(l.take_changes().contains(&STAND));
        }
        assert_eq!(block.mining_state(), Block::BrewingStand);
        let previous = miner.progress;
        l.act(&mut w, &mut miner, AIM, true, None);
        assert!(
            miner.progress > previous,
            "changing wells restarted mining at mask {mask}"
        );
        let s = &l.brewing[0].1;
        assert_eq!(s.signal(), [0, 3, 6, 9][mask.count_ones() as usize]);
        record(
            "stand_wells",
            mask,
            json!({
                "id":block.launch_id(),"mask":s.occupancy(),"signal":s.signal(),
                "light":block.emission(),"pick":placement::pick(block).unwrap().id,
                "viewers":players.len(),"saved":reload(s)==*s,"advanced":miner.progress > previous
            }),
        );
    }
    for stack in [Stack::one(117), Stack::one(379)] {
        assert_eq!(placement::block(stack), Some(Block::BrewingStand));
    }
    let s = &mut l.brewing[0].1;
    s.ingredient = Some(pile(372, 64));
    s.fuel.powder = Some(pile(377, 64));
    assert_eq!(s.signal(), 15);
    s.fuel.charges = 20;
    assert_eq!(s.signal(), 15);
    s.bottles.fill(Some(Stack::one(374)));
    assert_eq!(s.signal(), 6);
    s.ingredient = None;
    s.fuel.powder = None;
    assert_eq!(s.signal(), 1);
    s.bottles.fill(None);
    assert_eq!(s.signal(), 0);
}

#[test]
fn every_comparator_boundary_uses_physical_stacks_and_excludes_paid_charges() {
    for units in 0..=320_u16 {
        let mut stand = BrewingStand::default();
        let mut left = units;
        for well in &mut stand.bottles {
            if left >= 64 {
                *well = bottle(0);
                left -= 64;
            }
        }
        if left != 0 {
            let n = left.min(64);
            stand.ingredient = Some(pile(372, n as u8));
            left -= n;
        }
        if left != 0 {
            stand.fuel.powder = Some(pile(377, left as u8));
        }
        let clear = stand.signal();
        stand.fuel.charges = 19;
        let loaded = reload(&stand);
        let expected = if units == 0 { 0 } else { 1 + units * 14 / 320 };
        for signal in [clear, stand.signal(), loaded.signal()] {
            assert_eq!(u16::from(signal), expected, "{units}");
        }
        record(
            "stand_signal",
            units,
            json!({
                "clear": clear, "stored": stand.signal(), "saved": loaded.signal(),
                "potions": loaded.bottles.iter().flatten().count(),
                "reagent": loaded.ingredient.map_or(0, |s| s.count),
                "fuel": loaded.fuel.powder.map_or(0, |s| s.count),
            }),
        );
    }
}

#[test]
fn both_sides_of_a_survey_keep_the_same_map_id_after_a_reload() {
    use rustcraft_voxel::maps::{self, Atlas};
    let mut w = World::new(243);
    let mut atlas = Atlas::default();
    let mut id = 0;
    for p in [[-12, 4], [4, -12]] {
        for mask in 0..8 {
            let block = Block::brewing_stand(mask).unwrap();
            w.set(p[0], 123, p[1], block);
            let live = atlas.survey(&w, &mut id, p);
            assert_eq!(id, 1);
            assert_eq!(live[live.len() / 2], 117);
            atlas = reload(&atlas);
            w.unload(ChunkPos::at(p[0], p[1]));
            let saved = atlas.survey(&w, &mut id, p);
            assert_eq!(live, saved);
            assert_eq!(id, 1);
            record(
                "stand_map",
                format!("{}/{}/{mask}", p[0], p[1]),
                json!({
                    "id": id, "ink": saved[saved.len()/2], "rgb": maps::ink(saved[saved.len()/2]),
                    "saved": saved==live
                }),
            );
        }
    }
}

#[test]
fn unloaded_stands_pause_and_only_real_completions_emit_a_cue() {
    let mut w = World::new(513);
    let mut l = Life::default();
    let mut players = viewers(&mut l, &mut w);
    let a = &mut players[0];
    for (slot, stack) in [
        (MAIN, Stack::one(373)),
        (REAGENT, Stack::one(372)),
        (POWDER, Stack::one(377)),
    ] {
        a.pack.cursor = Some(stack);
        act(&mut l, &mut w, a, Command::Click(slot, false));
        assert!(a.pack.cursor.is_none());
    }
    for _ in 0..400 {
        l.tick(&mut w, &[]);
    }
    assert_eq!(l.brewing[0].1.remaining, 1);
    let pos = ChunkPos::at(STAND[0], STAND[2]);
    w.unload(pos);
    l = reload(&l);
    for _ in 0..50 {
        l.tick(&mut w, &[]);
    }
    assert!(w.loaded(pos).is_none());
    assert_eq!(l.brewing[0].1.remaining, 1);
    let now = l.time;
    assert_eq!(
        l.brewing_view(a, AIM.feet)
            .gain(StandSound::Batch, now - 1, now, AIM.feet),
        0.
    );
    w.column(pos);
    l.tick(&mut w, &[]);
    sync(&mut l, &mut w, &mut players);
    for a in players {
        let view = l.brewing_view(&a, AIM.feet);
        assert!(view.gain(StandSound::Batch, now, now + 1, AIM.feet) > 0.);
        assert_eq!(view.gain(StandSound::Batch, now + 1, now + 1, AIM.feet), 0.);
        assert_eq!(view.gain(StandSound::Batch, now, now + 50, AIM.feet), 0.);
        assert_eq!(
            view.gain(StandSound::Batch, now, now + 1, [17.5, 112.3, 1.5]),
            0.
        );
    }
    assert_eq!(l.brewing[0].1.bottles[0], bottle(16));
    assert_eq!(l.brewing[0].1.fuel.charges, 19);
}

#[test]
fn glass_fills_one_per_well_and_never_flows_back_as_a_bulk_swap() {
    let mut w = World::new(52);
    for gesture in ["primary", "secondary", "move", "sweep", "quick", "creative"] {
        let mut l = Life::default();
        let mut players = viewers(&mut l, &mut w);
        let a = &mut players[usize::from(gesture == "creative")];
        let stack = pile(374, 12);
        a.pack.cursor = Some(stack);
        act(&mut l, &mut w, a, Command::Click(REAGENT, false));
        assert_eq!(a.pack.cursor, Some(stack));
        assert!(l.brewing[0].1.ingredient.is_none());
        match gesture {
            "primary" | "secondary" => {
                for i in 0..3 {
                    let cmd = Command::Click(Slot::Brew(i), gesture == "secondary");
                    act(&mut l, &mut w, a, cmd);
                    act(&mut l, &mut w, a, cmd);
                }
            }
            "quick" | "move" => {
                a.pack.items.belt[0] = a.pack.cursor.take();
                for i in 0..3 {
                    let cmd = if gesture == "move" {
                        Command::MoveStack(Slot::Belt(0), Slot::Brew(i))
                    } else {
                        Command::QuickMove(Slot::Belt(0))
                    };
                    act(&mut l, &mut w, a, cmd);
                }
                a.pack.cursor = a.pack.items.belt[0].take();
            }
            _ => {
                let mut spread = if gesture == "creative" {
                    Spread::CREATIVE_FILL
                } else {
                    Spread::default()
                };
                for i in 0..3 {
                    assert!(spread.visit(Slot::Brew(i), stack, None));
                }
                act(&mut l, &mut w, a, Command::Spread(spread));
            }
        }
        assert_eq!(l.brewing[0].1.bottles, [Some(Stack::one(374)); 3]);
        let expected = if gesture == "creative" { 12 } else { 9 };
        assert_eq!(a.pack.cursor, Some(pile(374, expected)));
        a.pack.items.belt[2] = a.pack.cursor.take();
        act(&mut l, &mut w, a, Command::SwapBelt(MAIN, 2));
        assert_eq!(a.pack.items.belt[2], Some(pile(374, expected)));
        assert_eq!(l.brewing[0].1.bottles[0], Some(Stack::one(374)));
        act(&mut l, &mut w, a, Command::MoveStack(MAIN, Slot::Belt(2)));
        assert_eq!(a.pack.items.belt[2], Some(pile(374, expected + 1)));
        assert!(!a.journal.has(Goal::LocalBrewery));
        a.pack.cursor = bottle(0);
        act(&mut l, &mut w, a, Command::Click(MAIN, false));
        act(&mut l, &mut w, a, Command::MoveStack(MAIN, Slot::Belt(2)));
        assert_eq!(l.brewing[0].1.bottles[0], bottle(0));
        assert!(!a.journal.has(Goal::LocalBrewery));
        sync(&mut l, &mut w, &mut players);
        let restored = reload(&l);
        assert_eq!(restored.brewing, l.brewing);
        record(
            "stand_glass",
            gesture,
            json!({
                "slots":restored.brewing[0].1.bottles.map(|s|s.map(|v|(v.id,v.count))),
                "left":players[usize::from(gesture=="creative")].pack.items.belt[2].unwrap().count,
                "awarded":players.iter().any(|a|a.journal.has(Goal::LocalBrewery))
            }),
        );
    }
}

#[test]
fn fuel_and_reagent_have_separate_slots_and_invalid_inputs_cannot_replace_either() {
    let mut w = World::new(175);
    let mut l = Life::default();
    let mut players = viewers(&mut l, &mut w);
    let [a, b] = &mut players;
    a.pack.items.belt[0] = Some(pile(377, 61));
    act(&mut l, &mut w, a, Command::QuickMove(Slot::Belt(0)));
    assert_eq!(l.brewing[0].1.fuel.powder, Some(pile(377, 61)));
    a.pack.items.belt[0] = Some(pile(377, 7));
    act(&mut l, &mut w, a, Command::QuickMove(Slot::Belt(0)));
    assert_eq!(a.pack.items.belt[0], Some(pile(377, 4)));
    assert_eq!(l.brewing[0].1.ingredient, None);
    act(
        &mut l,
        &mut w,
        a,
        Command::MoveStack(Slot::Belt(0), REAGENT),
    );
    assert_eq!(l.brewing[0].1.ingredient, Some(pile(377, 4)));
    for invalid in [
        Stack::one(263),
        Stack::one(373),
        Stack::one(372),
        Stack {
            meta: 1,
            ..Stack::one(377)
        },
        pile(377, 65),
    ] {
        b.pack.cursor = Some(invalid);
        act(&mut l, &mut w, b, Command::Click(POWDER, false));
        assert_eq!(b.pack.cursor, Some(invalid));
        b.pack.items.belt[2] = b.pack.cursor.take();
        act(&mut l, &mut w, b, Command::SwapBelt(POWDER, 2));
        assert_eq!(b.pack.items.belt[2], Some(invalid));
        assert_eq!(l.brewing[0].1.fuel.powder, Some(pile(377, 64)));
        assert!(!Spread::default().visit(POWDER, invalid, None));
    }
    a.pack.cursor = bottle(16);
    act(&mut l, &mut w, a, Command::Click(MAIN, false));
    l.tick(&mut w, &[]);
    assert_eq!(l.brewing[0].1.fuel.powder, Some(pile(377, 63)));
    assert_eq!(l.brewing[0].1.fuel.charges, 19);
    let mut add = Spread::default();
    assert!(add.visit(POWDER, Stack::one(377), Some(pile(377, 63))));
    b.pack.cursor = Some(Stack::one(377));
    act(&mut l, &mut w, b, Command::Spread(add));
    assert_eq!(b.pack.cursor, None);
    assert_eq!(l.brewing[0].1.remaining, 400);
    for _ in 0..400 {
        l.tick(&mut w, &[]);
    }
    sync(&mut l, &mut w, &mut players);
    let stand = &l.brewing[0].1;
    assert_eq!(stand.ingredient, Some(pile(377, 3)));
    assert_eq!(stand.fuel.powder, Some(pile(377, 64)));
    assert_eq!(stand.fuel.charges, 19);
    assert_eq!(stand.bottles[0], bottle(8201));
}

#[test]
fn both_stand_items_place_in_fixed_orientation_and_all_stone_tier_mixes_craft() {
    use crate::{CraftGrid, Inventory, harvest};
    let stones = [
        Stack::one(4),
        Stack {
            meta: 1,
            ..Stack::one(167)
        },
        Stack {
            meta: 3,
            ..Stack::one(174)
        },
    ];
    for left in stones {
        for middle in stones {
            for right in stones {
                let mut grid = CraftGrid::default();
                grid.slots[1] = Some(Stack::one(369));
                grid.slots[3..6].copy_from_slice(&[left, middle, right].map(Some));
                assert!(grid.result(false).is_none());
                let mut bag = Inventory::default();
                assert_eq!(grid.collect(true, &mut bag), Some(Stack::one(379)));
                assert!(grid.slots.iter().all(Option::is_none));
                assert_eq!(bag.belt[0], Some(Stack::one(379)));
                record(
                    "stand_recipe",
                    format!("{}-{}-{}", left.id, middle.id, right.id),
                    json!({"materials":([left,middle,right].map(|s|(s.id,s.meta))),
                    "collected":bag.belt[0],"remaining":grid.slots.iter().flatten().count()}),
                );
            }
        }
    }
    for (tool, ticks) in [(0, 15), (270, 8), (274, 4), (257, 3), (278, 2), (285, 2)] {
        let cut = harvest(117, tool, false, true).unwrap();
        assert_eq!(cut.drop, Some(Stack::one(379)));
        assert_eq!(cut.ticks, ticks, "tool {tool}");
    }
    for id in [117, 379] {
        for mode in [Mode::Survival, Mode::Creative, Mode::Hardcore] {
            for turn in [[0., 0., 1.], [1., 0., 0.], [0., 0., -1.], [-1., 0., 0.]] {
                let mut l = Life::default();
                let mut w = World::new(22);
                let mut a = Explorer::default();
                a.mode = mode;
                a.pack.items.belt[0] = Some(Stack::one(id));
                let aim = Aim {
                    hit: Some(([1, 111, 1], STAND)),
                    direction: turn,
                    can_place: true,
                    ..AIM
                };
                w.set(1, 111, 1, Block::Stone);
                w.set(1, 112, 1, Block::Air);
                l.act(&mut w, &mut a, aim, false, Some(Command::Use));
                assert_eq!(w.loaded_block(STAND), Some(Block::BrewingStand));
                assert_eq!(a.pack.items.belt[0].is_some(), mode == Mode::Creative);
                act(&mut l, &mut w, &mut a, Command::Use);
                assert!(matches!(a.station, Station::Brew(STAND)));
            }
        }
    }
}

#[test]
fn break_after_saving_drops_each_occupied_slot_once_and_retires_both_viewers() {
    use crate::life::Body;
    let mut l = Life::default();
    let mut w = World::new(401);
    let mut pair = viewers(&mut l, &mut w);
    let input = [
        (MAIN, Stack::one(373)),
        (Slot::Brew(1), Stack::one(374)),
        (Slot::Brew(2), bottle(16).unwrap()),
        (REAGENT, pile(372, 2)),
        (POWDER, pile(377, 3)),
    ];
    for (address, item) in input {
        pair[0].pack.cursor = Some(item);
        act(&mut l, &mut w, &mut pair[0], Command::Click(address, false));
    }
    sync(&mut l, &mut w, &mut pair);
    l = reload(&l);
    pair = reload(&pair);
    sync(&mut l, &mut w, &mut pair);
    assert_eq!(w.loaded_block(STAND), Some(Block::BrewFull));
    assert!(l.change(&mut w, STAND, Block::Air));
    assert!(l.change(&mut w, STAND, Block::BrewingStand));
    l.reconcile_cell(&mut w, STAND);
    for a in &mut pair {
        act(&mut l, &mut w, a, Command::Click(POWDER, false));
        assert_eq!(a.station, Station::Closed);
        assert!(a.pack.cursor.is_none() && a.gear.stand.is_none());
    }
    assert!(l.brewing.is_empty());
    let drops: Vec<_> = l
        .entities
        .iter()
        .filter_map(|e| match e.body {
            Body::Drop(s) => Some(s),
            _ => None,
        })
        .collect();
    assert_eq!(drops.len(), 5);
    for (_, expected) in input {
        assert!(drops.contains(&expected));
    }
}
