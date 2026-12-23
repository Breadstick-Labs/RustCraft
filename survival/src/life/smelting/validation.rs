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
    let mut w = World::new(92);
    let mut l = Life::default();
    l.rules.spawn_animals = false;
    l.rules.spawn_monsters = false;
    w.set(15, 111, 4, Block::Stone);
    assert!(l.change(&mut w, SITE, Block::Furnace));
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
        .chain([7]); // baked potato
    assert_eq!(SMELTING.len(), rates.clone().count());
    for (&(input, output), rate) in SMELTING.iter().zip(rates) {
        // Horse armor cannot stack. Feed each piece as the prior one
        // completes, without idling the furnace between inputs.
        let single = matches!(input.stack.id, 418 | 513);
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
                Stack::one(if input.stack.id == 418 { 371 } else { 606 })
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
    assert_eq!(inputs.len(), 121);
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
                let mergeable = old == new && !matches!(old.id, 418 | 513);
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
        // Two kinds of horse armor cannot top up. Replacements keep
        // progress for identical inputs and within each shared recipe.
        let pairs = inputs.len().pow(2);
        let stackable = inputs.len() - 2;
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
fn copper_armor_never_starts_an_unknown_recipe_for_a_previous_visitor() {
    use crate::ItemSet;
    use Command::*;
    use Slot::*;
    let armor = Stack::one(513);
    let nugget = Stack::one(606);
    let old = ItemSet::GlowSquid;
    assert!(old.allows(armor) && !old.allows(nugget));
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
        let (mut l, mut w, mut a, mut b) = start(armor, Stack::one(263));
        a.item_set = old;
        // Taking back a supported input always remains possible.
        click(&mut l, &mut w, &mut a, Click(SmeltInput, false));
        assert_eq!(a.pack.cursor.take(), Some(armor));
        let slot = match cmd {
            QuickMove(Belt(_)) | SwapBelt(..) => &mut a.pack.items.belt[0],
            QuickMove(Bag(_)) | MoveStack(..) => &mut a.pack.items.bag[0],
            _ => &mut a.pack.cursor,
        };
        *slot = Some(armor);
        let before = serde_json::to_vec(&a.pack).unwrap();
        click(&mut l, &mut w, &mut a, cmd);
        assert_eq!(l.forge(SITE).input, None, "{cmd:?}");
        assert_eq!(serde_json::to_vec(&a.pack).unwrap(), before, "{cmd:?}");
        std::mem::swap(&mut a.pack, &mut b.pack);
        click(&mut l, &mut w, &mut b, cmd);
        assert_eq!(l.forge(SITE).input, Some(armor), "{cmd:?}");
        advance(&mut l, &mut w, 200);
        assert_eq!(l.forge(SITE).output, Some(nugget));
        click(&mut l, &mut w, &mut b, TakeOutput(SmeltResult));
        assert_eq!(b.pack.cursor, Some(nugget));
    }
}

#[test]
fn legacy_viewers_cannot_claim_scrap_or_its_experience() {
    use crate::ItemSet;
    let (mut l, mut w, mut a, mut b) = start(Stack::one(4103), Stack::one(263));
    advance(&mut l, &mut w, 200);
    for items in [ItemSet::Original, ItemSet::Copper, ItemSet::Chest] {
        a.item_set = items;
        for cmd in [
            Command::Click(Slot::SmeltResult, false),
            Command::Click(Slot::SmeltResult, true),
            Command::TakeOutput(Slot::SmeltResult),
            Command::SwapBelt(Slot::SmeltResult, 0),
            Command::QuickMove(Slot::SmeltResult),
        ] {
            click(&mut l, &mut w, &mut a, cmd);
            assert_eq!(a.pack.cursor, None);
            assert!(
                a.pack
                    .items
                    .belt
                    .iter()
                    .chain(&a.pack.items.bag)
                    .all(Option::is_none)
            );
            assert_eq!(xp(&a), 0);
            assert_eq!(l.forge(SITE).output, Some(Stack::one(647)));
        }
    }
    click(
        &mut l,
        &mut w,
        &mut b,
        Command::QuickMove(Slot::SmeltResult),
    );
    assert_eq!(b.pack.items.belt[0], Some(Stack::one(647)));
    assert_eq!(xp(&b), 2);
}
