use super::*;
use crate::{SMELTING, validation::record};
use serde_json::json;

const SITE: Cell = [15, 112, 4];
const AIM: Aim = Aim {
    feet: [15.5, 112., 6.5],
    direction: [0., 0., -1.],
    hit: Some((SITE, [15, 112, 5])),
    can_place: true,
    slot: 0,
};

fn click(l: &mut Life, w: &mut World, a: &mut Explorer, command: Command) {
    l.act(w, a, AIM, false, Some(command));
}

fn reload<T: Serialize + serde::de::DeserializeOwned>(value: &T) -> T {
    serde_json::from_slice(&serde_json::to_vec(value).unwrap()).unwrap()
}

fn stack(id: u16, count: u8) -> Stack {
    Stack {
        count,
        ..Stack::one(id)
    }
}

fn start(input: Stack, fuel: Stack) -> (Life, World, Explorer, Explorer) {
    start_at(Block::Furnace, input, fuel)
}

fn start_at(block: Block, input: Stack, fuel: Stack) -> (Life, World, Explorer, Explorer) {
    let mut w = World::new(92);
    let mut l = Life::default();
    l.rules.spawn_animals = false;
    l.rules.spawn_monsters = false;
    w.set(15, 111, 4, Block::Stone);
    assert!(l.change(&mut w, SITE, block));
    let mut first = Explorer {
        owner: 1,
        ..Default::default()
    };
    let mut second = Explorer {
        owner: 2,
        ..Default::default()
    };
    for a in [&mut first, &mut second] {
        click(&mut l, &mut w, a, Command::Use);
        assert!(matches!(a.station, Station::Furnace(SITE)));
    }
    for (a, slot, s) in [
        (&mut first, Slot::SmeltInput, input),
        (&mut second, Slot::Fuel, fuel),
    ] {
        a.pack.cursor = Some(s);
        click(&mut l, &mut w, a, Command::Click(slot, false));
        assert_eq!(a.pack.cursor, None);
    }
    (l, w, first, second)
}

fn advance(l: &mut Life, w: &mut World, steps: usize) {
    for _ in 0..steps {
        l.tick(w, &[]);
        l.take_changes();
    }
}

fn xp(a: &Explorer) -> u32 {
    a.gear.progress + (0..a.gear.levels).map(|n| 7 + n * 7 / 2).sum::<u32>()
}

#[test]
fn full_batches_accrue_only_at_completion_and_split_between_collectors() {
    let rates = [2u32, 2, 20, 14, 2, 3, 4, 20, 14, 20, 7, 6, 7, 7, 7, 7]
        .into_iter()
        .chain([2; 21])
        .chain([20; 2])
        .chain([2, 7])
        .chain([3; 3])
        .chain([4])
        .chain([2; 8])
        .chain([2; 3]) // leaves to litter
        .chain([2, 14, 14, 14]) // horse armor, two ores and raw copper
        .chain([20, 14]) // raw gold and raw iron
        .chain([40, 2, 20, 20, 14, 4, 14, 20]) // debris, deepslate ores and Nether gold
        .chain([2, 2, 3]) // popped chorus fruit, resin brick, dry sponge
        .chain([7]) // baked potato
        .chain([2, 2]) // dried kelp and lime dye
        .chain([7, 7]) // cooked rabbit and mutton
        .chain([2; 3]) // nautilus armor
        .chain([2; 3]) // copper, iron and golden spears
        .chain([2]) // copper hoe
        .chain([2; 4]) // copper armor
        .chain([2; 4]) // copper sword, pickaxe, shovel and axe
        .chain([2; 23]); // remaining iron, chain and gold equipment
    assert_eq!(SMELTING.len(), rates.clone().count());
    for (&(input, output), rate) in SMELTING.iter().zip(rates) {
        // Equipment cannot stack. Feed each piece as the prior one
        // completes, without idling the furnace between inputs.
        let single = crate::item(input.stack.id).unwrap().limit == 1;
        let batch = Stack {
            count: if single { 1 } else { 20 },
            ..input.stack
        };
        assert!(batch.valid());
        let (mut l, mut w, mut a, mut b) = start(batch, stack(263, 3));
        advance(&mut l, &mut w, 199);
        assert!(l.furnace_xp.is_empty());
        assert!(l.forge(SITE).output.is_none());
        l = reload(&l);
        if single {
            assert_eq!(
                output,
                Stack::one(match input.stack.id {
                    283..=286 | 294 | 314..=317 | 418 | 528 | 537 => 371,
                    513 | 526 | 535 | 722 | 725..=728 | 761..=764 => 606,
                    256..=258 | 267 | 292 | 302..=309 | 417 | 527 | 536 => 452,
                    _ => panic!("unexpected single-item recipe {input:?}"),
                })
            );
            advance(&mut l, &mut w, 1);
            for _ in 1..20 {
                assert!(l.forge(SITE).input.is_none());
                a.pack.cursor = Some(batch);
                click(
                    &mut l,
                    &mut w,
                    &mut a,
                    Command::Click(Slot::SmeltInput, false),
                );
                assert!(a.pack.cursor.is_none());
                advance(&mut l, &mut w, 200);
            }
        } else {
            advance(&mut l, &mut w, 3801);
        }
        assert_eq!(
            l.forge(SITE).output,
            Some(Stack {
                count: 20,
                ..output
            })
        );
        assert_eq!(l.forge(SITE).burn_left, 801);
        assert_eq!(xp(&a) + xp(&b), 0);
        assert!(l.encounter.view(AIM.feet).rewards.is_empty());
        a.pack.cursor = Some(Stack {
            count: 57,
            ..output
        });
        click(
            &mut l,
            &mut w,
            &mut a,
            Command::TakeOutput(Slot::SmeltResult),
        );
        assert_eq!(
            a.pack.cursor,
            Some(Stack {
                count: 64,
                ..output
            })
        );
        assert_eq!(xp(&a), rate * 7 / 20);
        // A repeated command sees the full cursor and cannot claim a second share.
        click(
            &mut l,
            &mut w,
            &mut a,
            Command::TakeOutput(Slot::SmeltResult),
        );
        click(&mut l, &mut w, &mut a, Command::Close);
        l = reload(&l);
        a = reload(&a);
        b = reload(&b);
        assert_eq!(xp(&a), rate * 7 / 20);
        let left = Some(Stack {
            count: 13,
            ..output
        });
        assert_eq!(l.forge(SITE).output, left);
        click(
            &mut l,
            &mut w,
            &mut b,
            Command::QuickMove(Slot::SmeltResult),
        );
        assert_eq!(b.pack.items.belt[0], left);
        assert!(l.forge(SITE).output.is_none());
        assert_eq!(xp(&a) + xp(&b), rate);
        assert!(l.furnace_xp.is_empty());
        assert!(l.change(&mut w, SITE, Block::Air));
        assert!(l.encounter.view(AIM.feet).rewards.is_empty());
        record(
            "smelt_xp",
            crate::validation::smelt_key(input),
            json!({"output":output,"items":20,"ticks":4000,"burn_left":801,
           "first_items":7,"second_items":13,"first_xp":xp(&a),"second_xp":xp(&b),"total_xp":rate}),
        );
    }
}

#[test]
fn all_six_routes_pay_only_for_accepted_items_and_break_releases_the_balance_once() {
    let (mut l, mut w, a, b) = start(stack(14, 9), stack(263, 2));
    advance(&mut l, &mut w, 1800);
    let mut bytes = Vec::new();
    w.snapshot().write_to(&mut bytes).unwrap();
    let result = Slot::SmeltResult;
    for (route, cmd) in [
        ("left", Command::Click(result, false)),
        ("right", Command::Click(result, true)),
        ("quick", Command::QuickMove(result)),
        ("take", Command::TakeOutput(result)),
        ("drag", Command::MoveStack(result, Slot::Belt(0))),
        ("key", Command::SwapBelt(result, 0)),
    ] {
        for room in [0u8, 1, 9, 64] {
            let (mut l, mut w, mut a, mut b) = (
                reload(&l),
                World::from_bytes(&bytes).unwrap(),
                reload(&a),
                reload(&b),
            );
            a.pack.items.belt.fill(Some(stack(4, 64)));
            a.pack.items.bag.fill(Some(stack(4, 64)));
            let cursor = route == "take";
            let dst = if room == 64 {
                None
            } else {
                Some(stack(266, 64 - room))
            };
            if cursor {
                a.pack.cursor = dst;
                // Reserve room for Close to return the carried stack. Only
                // the furnace contents should spill on removal below.
                a.pack.items.bag[0] = None;
            } else {
                a.pack.items.belt[0] = dst;
            }
            click(&mut l, &mut w, &mut a, cmd);
            let taken = room.min(9);
            let left = 9 - taken;
            let arrived = if cursor {
                a.pack.cursor
            } else {
                a.pack.items.belt[0]
            };
            assert_eq!(arrived, Some(stack(266, 64 - room + taken)));
            assert_eq!(xp(&a), u32::from(taken));
            assert_eq!(l.forge(SITE).output.map_or(0, |s| s.count), left);
            click(&mut l, &mut w, &mut a, Command::Close);
            if cursor {
                assert_eq!(a.pack.items.bag[0], arrived);
            }
            assert!(l.entities.is_empty());
            l = reload(&l);
            assert!(l.change(&mut w, SITE, Block::Air));
            l.reconcile_cell(&mut w, SITE);
            l = reload(&l);
            let orbs = l.encounter.view(AIM.feet).rewards;
            assert_eq!(orbs.len(), usize::from(left > 0));
            let drops = l
                .entities
                .iter()
                .filter_map(|e| match e.body {
                    Body::Drop(s) if s.id == 266 => Some(s.count),
                    _ => None,
                })
                .sum::<u8>();
            assert_eq!(drops, left);
            click(&mut l, &mut w, &mut b, cmd);
            assert!(matches!(b.station, Station::Closed));
            assert_eq!(xp(&b), 0);
            l.tick_actor(&mut w, &mut b, AIM.feet, false);
            l = reload(&l);
            assert!(l.change(&mut w, SITE, Block::Furnace));
            assert!(l.change(&mut w, SITE, Block::Air));
            l.tick_actor(&mut w, &mut b, AIM.feet, false);
            assert_eq!(xp(&b), u32::from(left));
            assert!(l.encounter.view(AIM.feet).rewards.is_empty());
            assert!(l.furnace_xp.is_empty());
            record(
                "smelt_take",
                format!("{route}/{room}"),
                json!({"taken":taken,"spilled":drops,"taken_xp":xp(&a),"break_xp":xp(&b),"orbs":orbs.len()}),
            );
        }
    }
}

#[test]
fn partial_claims_keep_legacy_lapis_dye_and_its_remaining_credit_separate() {
    let (mut life, mut world, mut first, mut second) = start(Stack::one(21), Stack::one(263));
    let dye = Stack::dye(4).unwrap();
    life.forge(SITE).output = Some(Stack { count: 10, ..dye });
    life.furnace_xp.insert(SITE, 40);
    life = reload(&life);
    first.pack.cursor = Some(Stack { count: 59, ..dye });
    click(
        &mut life,
        &mut world,
        &mut first,
        Command::TakeOutput(Slot::SmeltResult),
    );
    assert_eq!(first.pack.cursor, Some(Stack { count: 64, ..dye }));
    assert_eq!(xp(&first), 1);
    assert_eq!(life.furnace_xp.get(&SITE), Some(&20));
    click(
        &mut life,
        &mut world,
        &mut second,
        Command::QuickMove(Slot::SmeltResult),
    );
    assert_eq!(second.pack.items.belt[0], Some(Stack { count: 5, ..dye }));
    assert_eq!(xp(&second), 1);
    assert!(life.furnace_xp.is_empty());
    advance(&mut life, &mut world, 200);
    assert_eq!(life.forge(SITE).output, Some(Stack::one(775)));
}

#[test]
fn a_legacy_stack_has_no_retroactive_payout_even_if_new_items_are_appended() {
    let (mut l, mut w, mut a, mut b) = start(stack(14, 2), Stack::one(263));
    advance(&mut l, &mut w, 199);
    l.forge(SITE).output = Some(stack(266, 3));
    let old = serde_json::to_value(&l).unwrap();
    assert!(old.get("furnace_xp").is_none());
    l = serde_json::from_value(old).unwrap();
    advance(&mut l, &mut w, 201);
    assert_eq!(l.forge(SITE).output, Some(stack(266, 5)));
    for cmd in [
        Command::SwapBelt(Slot::SmeltResult, 255),
        Command::MoveStack(Slot::SmeltResult, Slot::Fuel),
    ] {
        click(&mut l, &mut w, &mut a, cmd);
    }
    a.pack.cursor = Some(stack(266, 61));
    click(
        &mut l,
        &mut w,
        &mut a,
        Command::TakeOutput(Slot::SmeltResult),
    );
    assert_eq!(a.pack.cursor, Some(stack(266, 64)));
    assert_eq!(xp(&a), 0);
    l = reload(&l);
    click(
        &mut l,
        &mut w,
        &mut b,
        Command::QuickMove(Slot::SmeltResult),
    );
    assert_eq!(b.pack.items.belt[0], Some(stack(266, 2)));
    assert_eq!(xp(&b), 2);
    assert!(l.furnace_xp.is_empty());
}

#[test]
fn every_pair_of_hot_inputs_distinguishes_replacement_top_up_and_stale_drag() {
    let inputs: Vec<_> = SMELTING
        .iter()
        .flat_map(|&(input, product)| {
            let stack = input.stack;
            let count = match stack.id {
                17 | 151..=153 => 10,
                18 => 12,
                _ => 1,
            };
            (0..count).map(move |offset| {
                (
                    Stack {
                        meta: stack.meta + offset,
                        ..stack
                    },
                    product,
                )
            })
        })
        .collect();
    // Four charcoal groups, twelve ordinary leaves and two azalea entries.
    assert_eq!(inputs.len(), 163);
    assert!(inputs.iter().all(|(input, _)| input.valid()));
    for route in ["left", "right", "drag", "key", "quick", "spread"] {
        // A secondary click is a single deposit. Only an explicit
        // whole-stack gesture can change an already occupied input.
        let merge_only = matches!(route, "right" | "spread" | "quick");
        let (mut reset, mut kept, mut rejected) = (0, 0, 0);
        for &(old, product) in &inputs {
            let (mut hot, mut w, _, second) = start(old, Stack::one(263));
            advance(&mut hot, &mut w, 199);
            let stop = hot.forge(SITE).burn_left;
            assert_eq!(hot.forge(SITE).cook_ticks, 199);
            for &(new, next_product) in &inputs {
                let (mut l, mut b) = (hot.clone(), second.clone());
                let slot = Slot::SmeltInput;
                let cursor = matches!(route, "left" | "right" | "spread");
                if cursor {
                    b.pack.cursor = Some(new);
                } else {
                    b.pack.items.belt[0] = Some(new);
                }
                let cmd = match route {
                    "left" | "right" => Command::Click(slot, route == "right"),
                    "drag" => Command::MoveStack(Slot::Belt(0), slot),
                    "key" => Command::SwapBelt(slot, 0),
                    "quick" => Command::QuickMove(Slot::Belt(0)),
                    _ => {
                        let mut sweep = Spread::default();
                        // The host rechecks a drag preview made when the slot was empty.
                        assert!(sweep.visit(slot, new, None));
                        Command::Spread(sweep)
                    }
                };
                click(&mut l, &mut w, &mut b, cmd);
                let mergeable = old == new && crate::item(old.id).unwrap().limit > 1;
                let ignored = !mergeable && merge_only;
                let topped = mergeable && route != "key";
                let carried = if cursor {
                    b.pack.cursor
                } else {
                    b.pack.items.belt[0]
                };
                assert_eq!(
                    carried,
                    if ignored {
                        Some(new)
                    } else if topped {
                        None
                    } else {
                        Some(old)
                    }
                );
                let f = l.forge(SITE);
                assert_eq!(
                    f.input,
                    Some(if ignored {
                        old
                    } else if topped {
                        Stack { count: 2, ..new }
                    } else {
                        new
                    })
                );
                assert_eq!(f.burn_left, stop);
                // Species share one recipe within each of the four wood
                // families. A different family changes recipe even when
                // both products are charcoal. Quarry variants are exact.
                // Ordinary leaf variants share their ingredient. The two
                // kinds of azalea have their own exact recipes.
                let shared = matches!(old.id, 17 | 18 | 151..=153);
                let changed = !ignored && (old.id != new.id || !shared && old.meta != new.meta);
                if !ignored && !changed {
                    assert_eq!(product, next_product, "{route} {old:?} to {new:?}");
                }
                assert_eq!(
                    f.cook_ticks,
                    if changed { 0 } else { 199 },
                    "{route} {old:?} to {new:?}"
                );
                l = reload(&l);
                advance(&mut l, &mut w, 1);
                let f = l.forge(SITE);
                assert_eq!(f.burn_left, stop - 1);
                assert_eq!(f.cook_ticks, u16::from(changed));
                assert_eq!(f.output, (!changed).then_some(product));
                assert_eq!(f.input, (changed || topped).then_some(new));
                if changed {
                    assert!(l.furnace_xp.is_empty());
                    reset += 1;
                } else if ignored {
                    rejected += 1;
                } else {
                    kept += 1;
                }
            }
        }
        // Equipment cannot top up. Replacements keep
        // progress for identical inputs and within each shared recipe.
        let pairs = inputs.len().pow(2);
        let stackable = inputs.len() - 40;
        let compatible = inputs.len() + 4 * 10 * 9 + 12 * 11;
        assert_eq!(
            (reset, kept, rejected),
            if merge_only {
                (0, stackable, pairs - stackable)
            } else {
                (pairs - compatible, compatible, 0)
            }
        );
        record(
            "smelt_swap",
            route,
            json!({"pairs":inputs.len().pow(2),"reset":reset,"kept":kept,"rejected":rejected,"prior_ticks":199}),
        );
    }
}

#[test]
fn fractions_survive_an_empty_slot_but_do_not_pass_to_a_replacement_station() {
    for replace in [false, true] {
        let (mut l, mut w, mut first, mut second) = start(Stack::one(15), Stack::one(263));
        advance(&mut l, &mut w, 200);
        let take = Command::QuickMove(Slot::SmeltResult);
        click(&mut l, &mut w, &mut first, take);
        assert_eq!(first.pack.items.belt[0], Some(Stack::one(265)));
        assert_eq!(xp(&first), 0);
        click(&mut l, &mut w, &mut first, Command::Close);
        if replace {
            assert!(l.change(&mut w, SITE, Block::Air));
            assert!(l.encounter.view(AIM.feet).rewards.is_empty());
            assert!(l.change(&mut w, SITE, Block::Furnace));
            click(&mut l, &mut w, &mut second, take);
            assert!(matches!(second.station, Station::Closed));
            click(&mut l, &mut w, &mut second, Command::Use);
            second.pack.cursor = Some(Stack::one(263));
            click(
                &mut l,
                &mut w,
                &mut second,
                Command::Click(Slot::Fuel, false),
            );
        }
        l = reload(&l);
        second = reload(&second);
        second.pack.cursor = Some(Stack::one(337));
        click(
            &mut l,
            &mut w,
            &mut second,
            Command::Click(Slot::SmeltInput, false),
        );
        advance(&mut l, &mut w, 200);
        let far = Aim {
            feet: [15.5, 112., 13.5],
            ..AIM
        };
        l.act(&mut w, &mut second, far, false, Some(take));
        assert_eq!(xp(&second), 0);
        assert!(matches!(second.station, Station::Closed));
        assert_eq!(l.forge(SITE).output, Some(Stack::one(336)));
        click(&mut l, &mut w, &mut second, Command::Use);
        click(&mut l, &mut w, &mut second, take);
        assert_eq!(xp(&second), u32::from(!replace));
    }
}

#[test]
fn copper_armor_smelts_to_a_nugget_with_each_input_gesture() {
    use Command::*;
    use Slot::*;
    let armor = Stack::one(513);
    let nugget = Stack::one(606);
    assert_eq!(Furnace::result_for(armor), Some(nugget));
    let mut sweep = crate::life::Spread::default();
    assert!(sweep.visit(SmeltInput, armor, None));
    for cmd in [
        Click(SmeltInput, false),
        Click(SmeltInput, true),
        QuickMove(Belt(0)),
        QuickMove(Bag(0)),
        SwapBelt(SmeltInput, 0),
        MoveStack(Bag(0), SmeltInput),
        Spread(sweep),
    ] {
        let (mut l, mut w, mut a, _) = start(armor, Stack::one(263));
        click(&mut l, &mut w, &mut a, Click(SmeltInput, false));
        assert_eq!(a.pack.cursor.take(), Some(armor));
        let slot = match cmd {
            QuickMove(Belt(_)) | SwapBelt(..) => &mut a.pack.items.belt[0],
            QuickMove(Bag(_)) | MoveStack(..) => &mut a.pack.items.bag[0],
            _ => &mut a.pack.cursor,
        };
        *slot = Some(armor);
        click(&mut l, &mut w, &mut a, cmd);
        assert_eq!(l.forge(SITE).input, Some(armor), "{cmd:?}");
        advance(&mut l, &mut w, 200);
        assert_eq!(l.forge(SITE).output, Some(nugget));
        click(&mut l, &mut w, &mut a, TakeOutput(SmeltResult));
        assert_eq!(a.pack.cursor, Some(nugget));
    }
}

#[test]
fn only_the_first_collector_gets_the_scrap_and_its_experience() {
    let (mut l, mut w, mut a, mut b) = start(Stack::one(4103), Stack::one(263));
    advance(&mut l, &mut w, 200);
    for actor in [&mut a, &mut b] {
        click(&mut l, &mut w, actor, Command::QuickMove(Slot::SmeltResult));
    }
    assert_eq!(a.pack.items.belt[0], Some(Stack::one(647)));
    assert_eq!(xp(&a), 2);
    assert_eq!(b.pack.items.belt[0], None);
    assert_eq!(xp(&b), 0);
}

#[test]
fn metal_nautilus_plates_return_one_nugget_in_both_furnaces() {
    for (id, nugget) in [(526, 606), (527, 452), (528, 371)] {
        let plate = Stack::one(id);
        for block in [Block::Furnace, Block::BlastFurnace] {
            let product = Stack::one(nugget);
            assert_eq!(Furnace::result_at(block, plate), Some(product));
            assert_eq!(value(product, 1), 2);
            for durable in [529, 530] {
                assert_eq!(Furnace::result_at(block, Stack::one(durable)), None);
            }
        }
        assert_eq!(Furnace::result_at(Block::Smoker, plate), None);
    }
}

#[test]
fn specialized_partition_checks_every_smelting_key_and_variant() {
    let mut totals = [0; 3];
    for &(ingredient, product) in SMELTING {
        let id = ingredient.stack.id;
        let variants = match id {
            17 | 151..=153 => 0..10,
            18 => 0..12,
            _ => ingredient.stack.meta..ingredient.stack.meta + 1,
        };
        for meta in variants {
            let input = Stack {
                meta,
                ..ingredient.stack
            };
            assert_eq!(Furnace::result_for(input), Some(product));
            let expected = match (id, meta) {
                (
                    14..=16
                    | 21
                    | 56
                    | 73
                    | 142
                    | 143
                    | 218
                    | 256..=258
                    | 267
                    | 283..=286
                    | 292
                    | 294
                    | 302..=309
                    | 314..=317
                    | 417..=418
                    | 513
                    | 526..=528
                    | 535..=537
                    | 722
                    | 725..=728
                    | 761..=764
                    | 604
                    | 645
                    | 646
                    | 4103..=4110,
                    _,
                )
                | (162, 5) => 0,
                (319 | 349 | 363 | 365 | 411 | 423 | 516 | crate::orchard::POTATO | 4279, 0) => 1,
                _ => 2,
            };
            totals[expected] += 1;
            for (kind, block) in [Block::BlastFurnace, Block::Smoker].into_iter().enumerate() {
                let mut f = Furnace {
                    input: Some(input),
                    fuel: Some(Stack::one(263)),
                    ..Default::default()
                };
                assert_eq!(
                    f.product_at(block),
                    (kind == expected).then_some(product),
                    "{block:?} {input:?}"
                );
                let time = 100;
                assert_eq!(f.recipe_ticks(block), time);
                for _ in 1..time {
                    f.tick_at(block);
                }
                assert_eq!(f.output, None);
                f.tick_at(block);
                if kind == expected {
                    assert_eq!(
                        (f.input, f.fuel, f.output, f.burn_left),
                        (None, None, Some(product), 801 - time)
                    );
                    assert!(value(product, 1) > 0);
                } else {
                    assert_eq!(
                        (f.input, f.fuel, f.burn_left),
                        (Some(input), Some(Stack::one(263)), 0)
                    );
                }
            }
        }
    }
    assert_eq!(totals, [62, 9, 92]);
}

#[test]
fn spear_recycling_discards_wear_and_enchantments_only_for_valid_equipment() {
    use crate::enchant::{Enchantments, LUNGE};
    for (id, nugget) in [(535, 606), (536, 452), (537, 371)] {
        let mut worn = Stack::one(id);
        let limit = u64::from(crate::item(id).unwrap().wear);
        worn.meta = limit - 1;
        let mut ranks = Enchantments::default();
        ranks.add(LUNGE, 1);
        worn.enchant(ranks);
        assert!(worn.valid());
        assert_eq!(worn.spells().level(LUNGE), 1);
        assert_eq!(Furnace::result_at(Block::Smoker, worn), None);
        for block in [Block::Furnace, Block::BlastFurnace] {
            assert_eq!(Furnace::result_at(block, worn), Some(Stack::one(nugget)));
            for invalid in [
                Stack {
                    meta: limit,
                    ..Stack::one(id)
                },
                Stack { count: 2, ..worn },
                Stack::one(538),
                Stack::one(539),
            ] {
                assert_eq!(Furnace::result_at(block, invalid), None);
            }
        }
    }
}

#[test]
fn recycling_accepts_wear_and_rejects_invalid_inputs_in_both_furnaces() {
    let mut metals = [0; 3];
    for &(ingredient, product) in SMELTING {
        let metal = match product.id {
            371 => 0,
            452 => 1,
            606 => 2,
            _ => continue,
        };
        metals[metal] += 1;
        let mut input = ingredient.stack;
        let limit = u64::from(crate::item(input.id).unwrap().wear);
        if limit > 0 {
            input.meta = limit - 1;
            let mut ranks = crate::enchant::Enchantments::default();
            ranks.add(34, 2);
            input.enchant(ranks);
            if input.trimmable() {
                input = input.with_trim(crate::trim::BOLT, Stack::one(775)).unwrap();
            }
            assert_eq!(input.spells().level(34), 2);
        }
        assert!(input.valid(), "{input:?}");
        for block in [Block::Furnace, Block::BlastFurnace] {
            assert_eq!(Furnace::result_at(block, input), Some(product), "{input:?}");
            for invalid in [
                Stack { count: 2, ..input },
                Stack {
                    meta: limit.max(1),
                    ..ingredient.stack
                },
            ] {
                assert!(!invalid.valid(), "{invalid:?}");
                assert_eq!(Furnace::result_at(block, invalid), None);
            }
        }
        assert_eq!(product, Stack::one(product.id));
        assert_eq!(value(product, 1), 2);
        assert_eq!(Furnace::result_at(Block::Smoker, input), None);
    }
    assert_eq!(metals, [12, 16, 12]);
    for input in [
        Stack::one(278),
        Stack::one(650),
        Stack {
            meta: 2,
            ..Stack::one(14)
        },
        Stack {
            meta: 1,
            ..Stack::one(365)
        },
    ] {
        for block in [Block::BlastFurnace, Block::Smoker] {
            assert_eq!(Furnace::result_at(block, input), None);
        }
    }
}

#[test]
fn unloaded_furnaces_preserve_the_last_cooking_tick_and_earned_credit() {
    for block in [Block::Furnace, Block::SmokerEast] {
        let (mut l, mut w, mut a, mut b) = start_at(block, stack(365, 3), Stack::one(263));
        let time = Furnace::cook_time(block);
        advance(&mut l, &mut w, usize::from(time * 3 - 1));
        let hot = l.furnace_at(SITE).unwrap();
        assert_eq!(hot.output, Some(stack(366, 2)));
        assert_eq!(hot.cook_ticks, time - 1);
        let remaining = hot.burn_left;
        w.unload(rustcraft_voxel::ChunkPos::at(SITE[0], SITE[2]));
        l = reload(&l);

        // Enough time to finish cooking and extinguish the fire if ticking.
        advance(&mut l, &mut w, usize::from(remaining) + 1);
        assert!(w.loaded_block(SITE).is_none());
        let paused = l.furnace_at(SITE).unwrap();
        assert_eq!(paused.input, Some(Stack::one(365)));
        assert_eq!(paused.output, Some(stack(366, 2)));
        assert_eq!((paused.cook_ticks, paused.burn_left), (time - 1, remaining));
        assert_eq!(l.furnace_xp[&SITE], 14);

        assert_eq!(at(&mut w, SITE), block.furnace_state(true));
        advance(&mut l, &mut w, 1);
        assert_eq!(l.furnace_xp[&SITE], 21);
        for actor in [&mut a, &mut b] {
            click(&mut l, &mut w, actor, Command::QuickMove(Slot::SmeltResult));
        }
        assert_eq!(a.pack.items.belt[0], Some(stack(366, 3)));
        assert_eq!(b.pack.items, crate::Inventory::default());
        assert_eq!((xp(&a), xp(&b), l.furnace_xp[&SITE]), (1, 0, 1));
    }
}

#[test]
fn specialized_pause_reload_credit_and_replacement() {
    for (block, input, output, count, points) in [
        (Block::BlastFurnaceWest, 4103, 647, 1, 2),
        (Block::SmokerEast, 365, 366, 3, 1),
        (Block::SmokerEast, 411, 412, 3, 1),
        (Block::SmokerEast, 423, 424, 3, 1),
    ] {
        let (mut l, mut w, mut a, mut b) = start_at(block, stack(input, count), Stack::one(263));
        advance(&mut l, &mut w, 99);
        assert!(l.furnace_xp.is_empty());
        let hot = block.furnace_state(true);
        assert_eq!(at(&mut w, SITE), hot);
        w.unload(rustcraft_voxel::ChunkPos::at(SITE[0], SITE[2]));
        l = reload(&l);
        advance(&mut l, &mut w, 3);
        assert_eq!(
            (l.forge(SITE).cook_ticks, l.forge(SITE).burn_left),
            (99, 702)
        );
        assert_eq!(at(&mut w, SITE), hot);
        advance(&mut l, &mut w, usize::from(count) * 100 - 99);
        assert_eq!(l.forge(SITE).output, Some(stack(output, count)));
        assert_eq!(l.furnace_xp[&SITE], value(Stack::one(output), count));
        click(
            &mut l,
            &mut w,
            &mut a,
            Command::QuickMove(Slot::SmeltResult),
        );
        assert_eq!(xp(&a), points);
        assert_eq!(
            l.furnace_xp.get(&SITE).copied().unwrap_or(0),
            u16::from(count == 3)
        );
        advance(&mut l, &mut w, 801 - usize::from(count) * 100);
        assert_eq!(at(&mut w, SITE), block);
        assert!(l.change(&mut w, SITE, Block::Furnace));
        assert!(l.furnace_at(SITE).is_none());
        assert!(l.furnace_xp.is_empty());
        assert!(!l.validate_station(&mut w, &mut b, AIM.feet));
    }
}

#[test]
fn specialized_output_pressure_and_interruption() {
    for (block, input, next, output) in [
        (Block::BlastFurnace, 218, 604, 605),
        (Block::Smoker, 349, 516, 350),
    ] {
        let mut f = Furnace {
            input: Some(Stack::one(input)),
            fuel: Some(Stack::one(263)),
            ..Default::default()
        };
        for held in [stack(output, 64), Stack::one(1)] {
            f.output = Some(held);
            f.tick_at(block);
            assert_eq!((f.output, f.burn_left, f.cook_ticks), (Some(held), 0, 0));
        }
        f.output = None;
        for _ in 0..99 {
            f.tick_at(block);
        }
        f.burn_left = 1;
        f.tick_at(block);
        assert_eq!(f.cook_ticks, 97);
        let old = f.input.replace(Stack::one(next));
        f.input_changed(old);
        assert_eq!((f.cook_ticks, f.output), (0, None));
    }
}

#[test]
fn specialized_items_are_craftable_directional_and_drop_only_cold_with_a_pick() {
    use crate::{CraftGrid, creative, placement};
    for (block, id, key, recipe) in [
        (
            Block::BlastFurnace,
            4294,
            "blast_furnace",
            [265, 265, 265, 265, 61, 265, 129, 129, 129],
        ),
        (
            Block::Smoker,
            4295,
            "smoker",
            [0, 17, 0, 151, 61, 152, 0, 153, 0],
        ),
    ] {
        let item = Stack::one(id);
        let mut grid = CraftGrid::default();
        for (slot, ingredient) in recipe.into_iter().enumerate() {
            if ingredient != 0 {
                let meta = if (151..=153).contains(&ingredient) {
                    11
                } else {
                    0
                };
                grid.slots[slot] = Some(Stack {
                    meta,
                    ..Stack::one(ingredient)
                });
            }
        }
        assert_eq!(grid.result(true), Some(item));
        assert_eq!(grid.result(false), None);
        grid.slots[1] = Some(Stack::one(5));
        assert_eq!(grid.result(true), None);
        assert!(creative::search(key).any(|(_, s, _)| s == stack(id, 64)));
        assert!(item.valid());
        assert!(!Stack { meta: 1, ..item }.valid());
        assert_eq!(placement::block(item), Some(block));
        for front in [[0, 0, -1], [1, 0, 0], [0, 0, 1], [-1, 0, 0]] {
            let cold = block.facing(front.map(|n| -n as f32));
            let hot = cold.furnace_state(true);
            assert_eq!(cold.furnace_front(), Some(front));
            assert_eq!(hot.furnace_front(), Some(front));
            assert_eq!((cold.emission(), hot.emission()), (0, 13));
            assert_eq!(hot.furnace_state(false), cold);
            assert_eq!(placement::pick(hot), Some(item));
            let hand = crate::mining::harvest_state(hot, 0, false, true).unwrap();
            let pick = crate::mining::harvest_state(hot, 270, false, true).unwrap();
            assert_eq!((hand.ticks, hand.drop), (350, None));
            assert_eq!((pick.ticks, pick.drop), (53, Some(item)));
        }
    }
}

#[test]
fn specialized_quick_move_routes_inputs_and_break_spills_each_slot_once() {
    for (block, wrong, input, output, batch) in [
        (Block::BlastFurnaceSouth, 365, 645, 266, 1),
        (Block::SmokerSouth, 645, 365, 366, 3),
    ] {
        let (mut l, mut w, mut a, mut b) = start_at(block, Stack::one(wrong), stack(263, 2));
        click(&mut l, &mut w, &mut a, Command::QuickMove(Slot::SmeltInput));
        assert_eq!(a.pack.items.belt[0], Some(Stack::one(wrong)));
        click(&mut l, &mut w, &mut a, Command::QuickMove(Slot::Belt(0)));
        assert!(l.forge(SITE).input.is_none());
        assert_eq!(a.pack.items.bag[0], Some(Stack::one(wrong)));
        a.pack.items.belt[0] = Some(stack(input, batch + 1));
        click(&mut l, &mut w, &mut a, Command::QuickMove(Slot::Belt(0)));
        assert_eq!(l.forge(SITE).input, Some(stack(input, batch + 1)));
        advance(&mut l, &mut w, 100 * usize::from(batch) + 1);
        assert!(l.change(&mut w, SITE, Block::Air));
        l.reconcile_cell(&mut w, SITE);
        for expected in [Stack::one(input), Stack::one(263), stack(output, batch)] {
            assert_eq!(
                l.entities
                    .iter()
                    .filter(|e| matches!(e.body, Body::Drop(s) if s==expected))
                    .count(),
                1
            );
        }
        assert_eq!(l.encounter.view(AIM.feet).rewards.len(), 1);
        click(
            &mut l,
            &mut w,
            &mut b,
            Command::QuickMove(Slot::SmeltResult),
        );
        assert!(matches!(b.station, Station::Closed));
        assert_eq!(xp(&b), 0);
    }
}

#[test]
fn empty_bucket_is_one_vessel_in_a_hot_furnace_and_never_a_fuel() {
    let (mut l, mut w, mut a, mut b) = start(stack(4232, 1), stack(263, 1));
    advance(&mut l, &mut w, 1);
    assert_eq!(l.forge(SITE).fuel, None);
    let buckets = stack(325, 16);
    a.pack.items.belt[0] = Some(buckets);
    click(&mut l, &mut w, &mut a, Command::QuickMove(Slot::Belt(0)));
    assert_eq!(a.pack.items.bag[0], Some(buckets));
    click(&mut l, &mut w, &mut a, Command::Click(Slot::Bag(0), false));
    let mut sweep = Spread::default();
    assert!(sweep.visit(Slot::Fuel, buckets, None));
    assert_eq!(
        Spread::CREATIVE_FILL.placement(Slot::Fuel, buckets, None),
        Some(Stack::one(325))
    );
    click(&mut l, &mut w, &mut a, Command::Click(Slot::Fuel, false));
    b.pack.cursor = Some(buckets);
    click(&mut l, &mut w, &mut b, Command::Spread(sweep));
    click(&mut l, &mut w, &mut b, Command::Click(Slot::Fuel, true));
    assert_eq!(b.pack.cursor, Some(buckets));
    assert_eq!(a.pack.cursor, Some(stack(325, 15)));
    assert_eq!(l.forge(SITE).fuel, Some(Stack::one(325)));
    let mut l = reload(&l);
    advance(&mut l, &mut w, 199);
    assert_eq!(l.forge(SITE).fuel, Some(Stack::one(326)));
    assert_eq!(l.forge(SITE).output, Some(Stack::one(19)));
    click(&mut l, &mut w, &mut a, Command::Click(Slot::Fuel, false));
    assert_eq!(a.pack.cursor, Some(stack(325, 15)));
    assert_eq!(l.forge(SITE).fuel, Some(Stack::one(326)));
}

#[test]
fn empty_bucket_transfer_caps_only_the_fuel_slot_and_preserves_old_singles() {
    let (mut l, mut w, mut a, _) = start(stack(4232, 1), stack(263, 1));
    advance(&mut l, &mut w, 1);
    let buckets = stack(325, 16);
    a.pack.items.belt[0] = Some(buckets);
    click(&mut l, &mut w, &mut a, Command::SwapBelt(Slot::Fuel, 0));
    assert_eq!(l.forge(SITE).fuel, Some(Stack::one(325)));
    assert_eq!(a.pack.items.belt[0], Some(stack(325, 15)));
    click(&mut l, &mut w, &mut a, Command::QuickMove(Slot::Fuel));
    assert_eq!(a.pack.items.belt[0], Some(buckets));
    assert_eq!(l.forge(SITE).fuel, None);
    click(
        &mut l,
        &mut w,
        &mut a,
        Command::MoveStack(Slot::Belt(0), Slot::Fuel),
    );
    assert_eq!(l.forge(SITE).fuel, Some(Stack::one(325)));
    assert_eq!(a.pack.items.belt[0], Some(stack(325, 15)));
    click(
        &mut l,
        &mut w,
        &mut a,
        Command::MoveStack(Slot::Fuel, Slot::Belt(0)),
    );
    assert_eq!(a.pack.items.belt[0], Some(buckets));
    assert_eq!(l.forge(SITE).fuel, None);
    for count in [1, 2, 16] {
        let s = stack(325, count);
        assert_eq!(reload(&s), s);
    }
    for s in [
        stack(325, 0),
        stack(325, 17),
        Stack {
            meta: 1,
            ..Stack::one(325)
        },
    ] {
        assert!(!s.valid_for_transfer());
    }
    l.forge(SITE).fuel = Some(buckets);
    let saved = serde_json::to_vec(&l).unwrap();
    assert!(serde_json::from_slice::<Life>(&saved).is_err());
}

#[test]
fn hotbar_bucket_swap_credits_only_the_fuel_that_reaches_the_pack() {
    use crate::progress::Goal;
    for available in [0, 3, 16] {
        let logs = stack(17, 16);
        let (mut l, mut w, mut a, _) = start(stack(4232, 1), logs);
        a.journal.award(Goal::Pack);
        a.pack.items.belt.fill(Some(stack(1, 64)));
        a.pack.items.bag.fill(Some(stack(1, 64)));
        if available != 0 {
            a.pack.items.bag[0] = Some(stack(17, 64 - available));
        }
        a.pack.items.belt[0] = Some(stack(325, 16));
        for _ in 0..2 {
            click(&mut l, &mut w, &mut a, Command::SwapBelt(Slot::Fuel, 0));
            assert_eq!(l.forge(SITE).fuel, Some(Stack::one(325)));
            assert_eq!(a.pack.items.belt[0], Some(stack(325, 15)));
            assert_eq!(
                a.pack.items.bag[0],
                Some(stack(if available == 0 { 1 } else { 17 }, 64))
            );
            let dropped = l
                .entities
                .iter()
                .map(|e| match &e.body {
                    Body::Drop(s) if s.id == 17 => u16::from(s.count),
                    _ => 0,
                })
                .sum::<u16>();
            assert_eq!(dropped, u16::from(16 - available));
            assert_eq!(a.journal.has(Goal::Wood), available > 0);
        }
    }
}

#[test]
fn recycling_preserves_wear_through_restart_and_burns_blast_fuel_at_double_rate() {
    for (id, nugget) in [(722, 606), (292, 452), (294, 371)] {
        let input = Stack {
            meta: u64::from(crate::item(id).unwrap().wear - 1),
            ..Stack::one(id)
        };
        let mut f = Furnace {
            input: Some(input),
            fuel: Some(Stack::one(263)),
            ..Default::default()
        };
        for _ in 0..99 {
            f.tick_at(Block::BlastFurnace);
        }
        let mut f: Furnace = reload(&f);
        assert_eq!(
            (f.input, f.cook_ticks, f.output, f.burn_left),
            (Some(input), 99, None, 702)
        );
        f.tick_at(Block::LitBlastFurnaceEast);
        assert_eq!(
            (f.input, f.cook_ticks, f.output, f.burn_left),
            (None, 0, Some(Stack::one(nugget)), 701)
        );
    }
}

#[test]
fn legacy_blast_jobs_finish_exactly_once_then_use_the_new_duration() {
    let block = Block::LitBlastFurnaceWest;
    for (id, nugget) in [(722, 606), (292, 452), (294, 371)] {
        for elapsed in [0, 1, 99, 100, 150, 199] {
            let mut f = reload(&Furnace {
                input: Some(Stack::one(id)),
                output: Some(stack(nugget, 2)),
                fuel: None,
                burn_left: 801 - elapsed,
                burn_total: 0,
                cook_ticks: elapsed,
            });
            let deadline = if elapsed >= 100 { 200 } else { 100 };
            assert_eq!(f.recipe_ticks(block), deadline);
            for _ in elapsed..deadline - 1 {
                f.tick_at(block);
            }
            assert_eq!(f.output, Some(stack(nugget, 2)));
            f = reload(&f);
            f.tick_at(block);
            assert_eq!(f.input, None);
            assert_eq!(f.output, Some(stack(nugget, 3)));
            assert_eq!((f.cook_ticks, f.burn_left), (0, 801 - deadline));
            f.input = Some(Stack::one(id));
            assert_eq!(f.recipe_ticks(block), 100);
            for _ in 0..100 {
                f.tick_at(block);
            }
            assert_eq!(f.output, Some(stack(nugget, 4)));
            assert_eq!(f.input, None);
        }
    }
}

#[test]
fn cooling_a_legacy_blast_job_preserves_the_fraction_on_reignition() {
    let block = Block::BlastFurnace;
    let mut f = Furnace {
        input: Some(Stack::one(256)),
        cook_ticks: 102,
        ..Default::default()
    };
    f.tick_at(block);
    assert_eq!((f.cook_ticks, f.recipe_ticks(block)), (100, 200));
    f.tick_at(block);
    assert_eq!((f.cook_ticks, f.recipe_ticks(block)), (49, 100));
    f = reload(&f);
    f.fuel = Some(Stack::one(263));
    for _ in 0..50 {
        f.tick_at(block);
    }
    assert_eq!(f.output, None);
    f.tick_at(block);
    assert_eq!(f.output, Some(Stack::one(452)));
}
