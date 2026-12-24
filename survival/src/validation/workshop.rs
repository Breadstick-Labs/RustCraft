use super::record;
use crate::{
    CraftGrid, Furnace, ITEMS, Inventory, RECIPES, Recipe, SMELTING, Stack,
    alchemy::{Dose, Effect},
    item,
    life::{Aim, Command, Explorer, Life},
    progress::Mode,
};
use rustcraft_voxel::World;
use serde_json::json;

#[test]
fn each_item_stacks_to_its_limit_and_returns_excess_without_loss() {
    for def in ITEMS {
        let one = Stack::one(def.id);
        let full = Stack {
            count: def.limit,
            ..one
        };
        assert!(full.valid(), "{}", def.name);
        let mut pack = Inventory {
            belt: [Some(full); 9],
            bag: [Some(full); 27],
        };
        let before = pack.clone();
        assert_eq!(pack.insert(one), Some(one));
        assert_eq!(pack, before);
        if def.limit > 1 {
            pack.bag[26].as_mut().unwrap().count -= 1;
            assert_eq!(pack.insert(Stack { count: 2, ..one }), Some(one));
            assert_eq!(pack, before);
        }
        pack.belt[0] = None;
        assert!(pack.insert(full).is_none());
        assert_eq!(pack, before);
        let bytes = serde_json::to_vec(&pack).unwrap();
        assert_eq!(serde_json::from_slice::<Inventory>(&bytes).unwrap(), pack);
        let mut report = json!({
            "name":def.name, "limit":def.limit, "durability":def.wear, "fuel":def.fuel,
            "block_key":def.block_key, "item_key":def.item_key
        });
        if def.wear != 0 {
            let gear = def.equipment;
            report["equipment"] = json!({
                "kind":format!("{:?}",gear.kind), "tier":gear.tier, "speed":gear.speed,
                "block_cost":gear.block_cost, "hit_cost":gear.hit_cost,
                "use_cost":gear.use_cost, "armor":gear.armor
            });
        }
        if def.id == 383 {
            let codes: Vec<_> = crate::eggs::EGGS.iter().map(|egg| egg.meta).collect();
            for &code in &codes {
                assert!(code != 0 && crate::creative::PALETTE.contains(&(def.id, code)));
            }
            report["egg_codes"] = json!(codes);
        }
        record("item", def.id, report);
    }
}

fn exercise(recipe: &Recipe, indexes: impl Iterator<Item = usize>) -> bool {
    let mut grid = CraftGrid::default();
    for (i, index) in indexes.enumerate().take(recipe.inputs.len()) {
        if recipe.inputs[i].0 != 0 {
            grid.slots[index] = Some(recipe.example(i).stack);
        }
    }
    let out = recipe.output;
    assert!(out.valid());
    assert_eq!(grid.result(true), Some(out), "{:?}", grid.slots);
    let portable = [2, 5, 6, 7, 8].into_iter().all(|i| grid.slots[i].is_none());
    assert_eq!(grid.result(false), portable.then_some(out));
    let original = grid.slots;
    let full = Stack {
        count: item(out.id).unwrap().limit,
        ..out
    };
    let mut blocked = crate::Pack {
        grid: grid.clone(),
        cursor: Some(full),
        ..Default::default()
    };
    assert_eq!(blocked.take_result(true, None), None);
    assert_eq!(blocked.cursor, Some(full));
    assert_eq!(blocked.grid.slots, original);
    let mut pack = Inventory {
        belt: [Some(full); 9],
        bag: [Some(full); 27],
    };
    let before = pack.clone();
    assert_eq!(grid.collect(true, &mut pack), None);
    assert_eq!(grid.slots, original);
    assert_eq!(pack, before);
    pack.bag[26] = None;
    assert_eq!(grid.collect(!portable, &mut pack), Some(out));
    assert_eq!(pack.bag[26], Some(out));
    for (left, ingredient) in grid.slots.into_iter().zip(original) {
        assert_eq!(
            left,
            ingredient.and_then(|s| match s.id {
                335 => Some(Stack::one(325)),
                620 => Some(Stack::one(374)),
                _ => None,
            })
        );
    }
    portable
}

// Enumerate each distinct placement. Equal ingredients can trade places
// without changing a grid, so give later copies increasing slot numbers.
fn distribute(r: &Recipe, slots: &mut Vec<usize>, visit: &mut impl FnMut(&[usize])) {
    let i = slots.len();
    if i == r.inputs.len() {
        visit(slots);
        return;
    }
    let start = r.inputs[..i]
        .iter()
        .rposition(|item| *item == r.inputs[i])
        .map_or(0, |last| slots[last] + 1);
    for slot in start..9 {
        if !slots.contains(&slot) {
            slots.push(slot);
            distribute(r, slots, visit);
            slots.pop();
        }
    }
}

#[test]
fn all_recipes_handle_offset_mirror_and_a_blocked_destination() {
    for (i, r) in RECIPES.iter().enumerate() {
        let (w, h) = (usize::from(r.width), usize::from(r.height));
        let mut layouts = 0;
        let mut personal = 0;
        if w == 0 {
            distribute(r, &mut Vec::new(), &mut |cells| {
                personal += usize::from(exercise(r, cells.iter().copied()));
                layouts += 1;
            });
        } else {
            let symmetric = r
                .inputs
                .chunks_exact(w)
                .all(|row| row.iter().eq(row.iter().rev()));
            for x in 0..=3 - w {
                for y in 0..=3 - h {
                    for mirror in [false, true] {
                        if mirror && symmetric {
                            continue;
                        }
                        let cells = (0..w * h).map(|j| {
                            let column = if mirror { w - 1 - j % w } else { j % w };
                            3 * (y + j / w) + x + column
                        });
                        personal += usize::from(exercise(r, cells));
                        layouts += 1;
                    }
                }
            }
        }
        let fits = if w == 0 {
            r.inputs.len() <= 4
        } else {
            w <= 2 && h <= 2
        };
        assert_eq!(personal > 0, fits, "recipe {i}");
        record(
            "craft",
            i,
            json!({"output":r.output,"layouts":layouts,"personal":personal,"width":w,"height":h,"inputs":r.inputs}),
        );
    }
}

#[test]
fn every_smelting_recipe_handles_a_full_slot_and_restart_midway() {
    for &(input, output) in SMELTING {
        let full = Stack {
            count: item(output.id).unwrap().limit,
            ..output
        };
        let mut f = Furnace {
            input: Some(input.stack),
            fuel: Some(Stack::one(263)),
            output: Some(full),
            ..Default::default()
        };
        f.tick();
        assert_eq!((f.burn_left, f.cook_ticks), (0, 0));
        assert_eq!(f.fuel, Some(Stack::one(263)));
        assert_eq!(f.output.take(), Some(full));
        let mut completed = None;
        for tick in 1..=200 {
            f.tick();
            if f.output.is_some() {
                completed.get_or_insert(tick);
            }
            if tick == 137 {
                f = serde_json::from_slice(&serde_json::to_vec(&f).unwrap()).unwrap();
            }
            if tick < 200 {
                assert_eq!(f.cook_ticks, tick);
                assert!(f.output.is_none());
                assert_eq!(f.input, Some(input.stack));
            }
        }
        assert_eq!(f.output, Some(output));
        assert!(f.input.is_none() && f.fuel.is_none());
        assert_eq!(f.cook_ticks, 0);
        record(
            "smelt",
            super::smelt_key(input),
            json!({"output":f.output,"ticks":completed}),
        );
    }
}

#[test]
fn the_furnace_accepts_only_fuel_and_returns_a_reusable_container() {
    for def in ITEMS {
        let mut f = Furnace {
            input: Some(Stack::one(12)),
            fuel: Some(Stack::one(def.id)),
            ..Default::default()
        };
        f.tick();
        let burn_ticks = f.burn_left;
        assert_eq!(burn_ticks, def.fuel, "{}", def.name);
        let left = match (def.id, def.fuel) {
            (_, 0) => Some(Stack::one(def.id)),
            (327, _) => Some(Stack::one(325)),
            _ => None,
        };
        assert_eq!(f.fuel, left, "{}", def.name);
        if f.burn_left > 0 {
            f = serde_json::from_slice(&serde_json::to_vec(&f).unwrap()).unwrap();
            f.tick();
            assert_eq!(f.fuel, left);
            assert_eq!(f.burn_left, def.fuel - 1);
            record(
                "fuel",
                def.id,
                json!({"burn_ticks":burn_ticks,"container":f.fuel}),
            );
        }
    }
}

#[test]
fn stew_and_milk_keep_their_containers_even_in_a_full_pack() {
    let mut w = World::new(14);
    let mut life = Life::default();
    let aim = Aim {
        feet: [0.5, 115., 0.5],
        direction: [0., 0., -1.],
        slot: 0,
        hit: None,
        can_place: false,
    };
    for (item, empty) in [(282, 281), (335, 325)] {
        for mode in [Mode::Survival, Mode::Creative] {
            let mut actor = Explorer::default();
            actor.mode = mode;
            actor.vitals.food = 10;
            actor.poison = 140;
            for effect in [Effect::Speed, Effect::Poison] {
                actor.gear.effects.push(Dose {
                    effect,
                    ticks: 60,
                    amplifier: 0,
                    splash: false,
                });
            }
            let stack = Some(Stack {
                count: 64,
                ..Stack::one(1)
            });
            actor.pack.items = Inventory {
                belt: [stack; 9],
                bag: [stack; 27],
            };
            actor.pack.items.belt[0] = Some(Stack::one(item));
            let start = life.time;
            life.act(&mut w, &mut actor, aim, false, Some(Command::Use));
            while actor.interaction.eating() {
                assert!(life.time - start < 32);
                assert_eq!(actor.pack.items.belt[0], Some(Stack::one(item)));
                assert_eq!(actor.gear.effects.len(), 2);
                life.time += 1;
                life.act(&mut w, &mut actor, aim, false, None);
            }
            assert_eq!(life.time - start, 32);
            let held = if mode == Mode::Creative { item } else { empty };
            assert_eq!(
                actor.pack.items.belt[0],
                Some(Stack::one(held)),
                "item {item}"
            );
            assert_eq!(actor.vitals.food, if item == 282 { 16 } else { 10 });
            assert_eq!(actor.gear.effects.is_empty(), item == 335);
            assert_eq!(actor.poison == 0, item == 335);
            assert!(life.entities.is_empty());
            record(
                "container",
                format!("{item}/{mode:?}"),
                json!({"item":item,"ticks":life.time-start,"after":actor.pack.items.belt[0].unwrap().id,
                    "food_gain":actor.vitals.food - 10,"effects_left":actor.gear.effects.len(),
                    "poison_left":actor.poison}),
            );
        }
    }
}

#[test]
fn a_reloaded_furnace_releases_the_empty_bucket_while_the_fire_keeps_burning() {
    use crate::Slot;
    use rustcraft_voxel::Block;
    let mut world = World::new(58);
    let mut life = Life::default();
    let mut actor = Explorer::default();
    let at = [15, 115, 0];
    let aim = Aim {
        feet: [15.5, 115., 2.5],
        direction: [0., -0.5, -0.866],
        slot: 0,
        hit: Some((at, [15, 115, 1])),
        can_place: false,
    };
    world.set(15, 115, 0, Block::Furnace);
    life.act(&mut world, &mut actor, aim, false, Some(Command::Use));
    for (slot, id) in [(Slot::SmeltInput, 12), (Slot::Fuel, 327)] {
        actor.pack.cursor = Some(Stack::one(id));
        life.act(
            &mut world,
            &mut actor,
            aim,
            false,
            Some(Command::Click(slot, false)),
        );
        assert!(actor.pack.cursor.is_none());
    }
    life.tick(&mut world, &[]);
    life = serde_json::from_slice(&serde_json::to_vec(&life).unwrap()).unwrap();
    life.act(
        &mut world,
        &mut actor,
        aim,
        false,
        Some(Command::Click(Slot::Fuel, false)),
    );
    let recovered = actor.pack.cursor.take().unwrap();
    assert_eq!(recovered, Stack::one(325));
    for _ in 1..200 {
        life.tick(&mut world, &[]);
    }
    let furnace = life.furnace_at(at).unwrap();
    assert_eq!(furnace.output, Some(Stack::one(20)));
    assert!(furnace.fuel.is_none());
    assert_eq!(furnace.burn_left, 19_801);
    record(
        "container",
        "furnace",
        json!({"item":327,"after":recovered.id,"burn_left":furnace.burn_left}),
    );
}

#[test]
fn players_share_seven_servings_and_resume_at_the_same_slice() {
    use rustcraft_voxel::{Block, shape};
    let mut w = World::new(64);
    let mut life = Life::default();
    let mut players = [Explorer::default(), Explorer::default()];
    let p = [16, 116, -1];
    let base = [16, 115, -1];
    let place = Aim {
        feet: [16.5, 116., 1.5],
        direction: [0., -0.7, -0.7],
        slot: 0,
        hit: Some((base, p)),
        can_place: true,
    };
    let eat = Aim {
        hit: Some((p, [16, 117, -1])),
        ..place
    };
    let baker = &mut players[0];
    baker.pack.items.belt[0] = Some(Stack::one(354));
    w.set(16, 115, -1, Block::Stone);
    assert_eq!(
        life.act(&mut w, baker, place, false, Some(Command::Use))
            .changed,
        Some(p)
    );
    assert_eq!(w.get(16, 116, -1), Block::Cake);
    assert!(baker.pack.items.belt[0].is_none());
    assert_eq!(
        life.act(&mut w, baker, eat, false, Some(Command::Use))
            .changed,
        None
    );
    for a in &mut players {
        a.vitals.food = 11;
        a.vitals.saturation = 0.;
        a.pack.items.belt[0] = Some(Stack::one(260));
    }
    for n in 0..7 {
        let block = w.get(16, 116, -1);
        assert_eq!(block.launch_id(), 92);
        assert_eq!(crate::placement::pick(block), Some(Stack::one(354)));
        let visible = shape::at(block, [Block::Air; 4], false);
        let collision = shape::at(block, [Block::Air; 4], true);
        assert_eq!(visible.parts(), collision.parts());
        let bounds = visible.parts()[0];
        let remaining = 7 - n as u8;
        assert_eq!(block.cake_slices(), Some(remaining));
        assert_eq!(bounds.min, [1 + 2 * n as u8, 0, 1]);
        assert_eq!(bounds.max, [15, 8, 15]);
        let width = bounds.max[0] - bounds.min[0];
        let eater = &mut players[n % 2];
        let food = eater.vitals.food;
        let saturation = eater.vitals.saturation;
        assert_eq!(
            life.act(&mut w, eater, eat, false, Some(Command::Use))
                .changed,
            Some(p)
        );
        assert_eq!(eater.vitals.food, food + 2);
        assert!((eater.vitals.saturation - saturation - 0.4).abs() < 0.001);
        assert_eq!(eater.pack.items.belt[0], Some(Stack::one(260)));
        assert!(!eater.journal.used.contains_key(&260));
        let mut bytes = Vec::new();
        w.snapshot().write_to(&mut bytes).unwrap();
        w = World::from_bytes(&bytes).unwrap();
        life = serde_json::from_slice(&serde_json::to_vec(&life).unwrap()).unwrap();
        record(
            "serving",
            n + 1,
            json!({"material":92,"food_gain":eater.vitals.food-food,
                "width":width,"finished":w.get(16,116,-1)==Block::Air}),
        );
    }
    assert_eq!(w.get(16, 116, -1), Block::Air);
    assert_eq!(players.map(|a| a.vitals.food), [19, 17]);
    assert!(life.entities.is_empty());
}

#[test]
fn a_shared_cake_needs_a_floor_and_never_drops_extra_servings() {
    use rustcraft_voxel::Block;
    let mut w = World::new(91);
    let mut life = Life::default();
    let mut baker = Explorer::default();
    baker.pack.items.belt[0] = Some(Stack::one(354));
    w.set(0, 116, 0, Block::Stone);
    let p = [0, 116, 1];
    let aim = Aim {
        feet: [0.5, 116., 3.5],
        direction: [0., 0., -1.],
        slot: 0,
        hit: Some(([0, 116, 0], p)),
        can_place: true,
    };
    assert_eq!(
        life.act(&mut w, &mut baker, aim, false, Some(Command::Use))
            .changed,
        None
    );
    assert_eq!(baker.pack.items.belt[0], Some(Stack::one(354)));
    life.change(&mut w, [0, 115, 1], Block::Stone);
    assert_eq!(
        life.act(&mut w, &mut baker, aim, false, Some(Command::Use))
            .changed,
        Some(p)
    );
    life.change(&mut w, [0, 115, 1], Block::Air);
    life.rules.spawn_monsters = false;
    life.rules.spawn_animals = false;
    // Environment updates pause until someone is in the world.
    life.tick(&mut w, &[]);
    assert_eq!(w.get(0, 116, 1), Block::Cake);
    life.tick(&mut w, &[aim.feet]);
    assert_eq!(w.get(0, 116, 1), Block::Air);
    assert!(life.entities.is_empty());
}

// Count successful spends through breakage, including a save and reload
// immediately before the final point.
#[test]
fn durable_items_reach_the_last_point_and_repair_in_both_grids() {
    for def in ITEMS.iter().filter(|def| def.wear > 0) {
        assert_eq!(def.limit, 1);
        let fresh = Stack::one(def.id);
        let mut slot = Some(fresh);
        let mut points = 0u16;
        while let Some(stack) = slot {
            assert_eq!(stack.id, def.id);
            assert_eq!(stack.damage(), points, "{}", def.name);
            assert!(points < def.wear, "{}", def.name);
            if points == def.wear - 1 {
                slot = serde_json::from_slice(&serde_json::to_vec(&slot).unwrap()).unwrap();
            }
            crate::wear_tool(&mut slot, 1);
            points += 1;
        }
        assert_eq!(points, def.wear);

        // Two different wear values make the order of the slots observable.
        let mut a = Some(fresh);
        let mut b = Some(fresh);
        crate::wear_tool(&mut a, def.wear - 1);
        crate::wear_tool(&mut b, def.wear - 2);
        let mut grid = CraftGrid::default();
        let mut layouts = 0;
        let mut personal = 0;
        let mut damage = None;
        for first in 0..9 {
            for second in (0..9).filter(|&i| i != first) {
                grid.slots[first] = a;
                grid.slots[second] = b;
                let original = grid.slots;
                let portable = [first, second].iter().all(|i| [0, 1, 3, 4].contains(i));
                let repaired = grid.result(true).expect("valid pair");
                assert_eq!(repaired.id, def.id);
                assert_eq!(repaired.count, 1);
                assert_eq!(repaired.meta, u64::from(def.wear - 3 - def.wear / 20));
                assert_eq!(grid.result(false), portable.then_some(repaired));
                let mut pack = Inventory {
                    belt: [Some(fresh); 9],
                    bag: [Some(fresh); 27],
                };
                let before = pack.clone();
                assert_eq!(grid.collect(!portable, &mut pack), None);
                assert_eq!(before, pack);
                assert_eq!(grid.slots, original);
                pack.belt[8] = None;
                assert_eq!(grid.collect(!portable, &mut pack), Some(repaired));
                assert_eq!(pack.belt[8], Some(repaired));
                assert_eq!(grid.slots, [None; 9]);
                damage = Some(repaired.damage());
                layouts += 1;
                personal += usize::from(portable);
            }
        }
        grid.slots[0] = a;
        grid.slots[4] = Some(fresh);
        assert_eq!(grid.result(false), Some(fresh), "{} over-repair", def.name);
        grid.slots[3] = b;
        assert_eq!(grid.result(true), None, "{} third item", def.name);
        record(
            "wear",
            def.id,
            json!({"name":def.name,"points_to_break":points,
            "layouts":layouts,"personal":personal,"repaired_damage":damage}),
        );
    }
}
