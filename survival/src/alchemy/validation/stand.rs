//! Two players at the same live station. Address-based clicks may be
//! sequential within a single tick, while the recipe settles only once.
use super::{bottle, bottle_recipes, live, record};
use crate::{
    Slot, Stack,
    alchemy::{Formula, LINGERING, flask},
    life::{Aim, Command, Explorer, Life, Spread, Station},
    progress::{Goal, Mode},
};
use rustcraft_voxel::{Block, World};
use serde_json::json;

mod fuel;

const STAND: [i32; 3] = [1, 112, 1];
const AIM: Aim = Aim {
    feet: [1.5, 112., 3.5],
    direction: [0., -0.5, -0.866],
    slot: 0,
    hit: Some((STAND, [1, 112, 2])),
    can_place: false,
};
const MAIN: Slot = Slot::Brew(0);
const REAGENT: Slot = Slot::Brew(3);
fn act(l: &mut Life, w: &mut World, a: &mut Explorer, c: Command) {
    l.act(w, a, AIM, false, Some(c));
}
fn viewers(l: &mut Life, w: &mut World) -> [Explorer; 2] {
    w.set(1, 112, 1, Block::BrewingStand);
    [Mode::Survival, Mode::Creative].map(|mode| {
        let mut a = Explorer::default();
        a.owner = if mode == Mode::Survival { 1 } else { 2 };
        a.mode = mode;
        for g in [
            Goal::Pack,
            Goal::Wood,
            Goal::Bench,
            Goal::Pick,
            Goal::Furnace,
            Goal::Iron,
            Goal::Diamonds,
            Goal::Nether,
            Goal::Rod,
        ] {
            assert!(a.journal.award(g));
        }
        act(l, w, &mut a, Command::Use);
        assert!(matches!(a.station, Station::Brew(STAND)));
        a
    })
}
fn sync(l: &mut Life, w: &mut World, players: &mut [Explorer; 2]) {
    for a in players {
        assert!(l.validate_station(w, a, AIM.feet));
        let view = a.gear.stand.as_ref().unwrap();
        let real = &l.brewing[0].1;
        assert_eq!(view.fuel, real.fuel);
        assert_eq!(view.bottles, real.bottles);
        assert_eq!(view.ingredient, real.ingredient);
        assert_eq!(view.remaining, real.remaining);
    }
}

fn reload<T: serde::Serialize + serde::de::DeserializeOwned>(s: &T) -> T {
    serde_json::from_slice(&serde_json::to_vec(s).unwrap()).unwrap()
}

#[test]
fn late_compatible_swaps_share_a_batch_but_a_real_gap_cancels_it() {
    let mut w = World::new(146);
    let recipes = bottle_recipes();
    for &(input, reagent, output) in &recipes {
        let mut base = Life::default();
        let mut viewers = viewers(&mut base, &mut w);
        let stand = &mut base.brewing[0].1;
        stand.fuel.powder = Some(Stack::one(377));
        stand.bottles[0] = bottle(input);
        stand.ingredient = Some(Stack::one(reagent));
        for _ in 0..400 {
            stand.tick();
        }
        assert_eq!(stand.remaining, 1);
        sync(&mut base, &mut w, &mut viewers);
        let (replacement, _, second) = recipes
            .iter()
            .copied()
            .find(|&(m, id, _)| id == reagent && m != input)
            .unwrap_or((input, reagent, output));
        let other = if reagent == 348 { 331 } else { 348 };
        for op in [
            "extra",
            "swap",
            "remove",
            "reagent",
            "restore_bottle",
            "restore_reagent",
        ] {
            let mut l = reload(&base);
            let mut players = reload(&viewers);
            sync(&mut l, &mut w, &mut players);
            let [first, last] = &mut players;
            let mut expected = [bottle(input), None, None];
            let mut left = Some(Stack::one(reagent));
            match op {
                "extra" | "swap" => {
                    last.pack.cursor = bottle(replacement);
                    let slot = if op == "extra" { 2 } else { 0 };
                    act(
                        &mut l,
                        &mut w,
                        last,
                        Command::Click(Slot::Brew(slot), false),
                    );
                    expected[0] = bottle(output);
                    expected[usize::from(slot)] = bottle(second);
                    left = None;
                    assert_eq!(
                        last.pack.cursor,
                        if op == "extra" { None } else { bottle(input) }
                    );
                }
                "remove" | "restore_bottle" => {
                    act(&mut l, &mut w, first, Command::Click(MAIN, false));
                    assert_eq!(first.pack.cursor, bottle(input));
                    expected[0] = None;
                    if op == "restore_bottle" {
                        last.pack.cursor = bottle(replacement);
                        act(&mut l, &mut w, last, Command::Click(MAIN, false));
                        assert_eq!(last.pack.cursor, None);
                        expected[0] = bottle(replacement);
                    }
                }
                "reagent" => {
                    left = Some(Stack::one(other));
                    last.pack.cursor = left;
                    act(&mut l, &mut w, last, Command::Click(REAGENT, false));
                    assert_eq!(last.pack.cursor, Some(Stack::one(reagent)));
                }
                "restore_reagent" => {
                    act(&mut l, &mut w, first, Command::QuickMove(REAGENT));
                    assert_eq!(first.pack.items.belt[0], Some(Stack::one(reagent)));
                    last.pack.items.belt[2] = Some(Stack::one(reagent));
                    act(
                        &mut l,
                        &mut w,
                        last,
                        Command::MoveStack(Slot::Belt(2), REAGENT),
                    );
                    assert_eq!(last.pack.items.belt[2], None);
                }
                _ => unreachable!(),
            }
            sync(&mut l, &mut w, &mut players);
            let immediate = l.brewing[0].1.remaining;
            assert_eq!(immediate, u16::from(left.is_none()));
            l = reload(&l);
            players = reload(&players);
            l.tick(&mut w, &[]);
            sync(&mut l, &mut w, &mut players);
            let s = &l.brewing[0].1;
            assert_eq!(s.bottles, expected);
            assert_eq!(s.ingredient, left);
            assert_eq!(s.remaining, 0);
            record(
                "brew_edit",
                format!("{input}/{reagent}/{op}"),
                json!({
                    "immediate":immediate,"remaining":s.remaining,"replacement":replacement,
                    "bottles":s.bottles.map(|b|b.map(|s|s.meta)),
                    "ingredient":s.ingredient.map(|s|s.id),"viewers":players.len(),
                }),
            );
            if op.starts_with("restore_") {
                l.tick(&mut w, &[]);
                assert_eq!(l.brewing[0].1.remaining, 400);
                for _ in 0..400 {
                    l.tick(&mut w, &[]);
                }
                assert_eq!(l.brewing[0].1.ingredient, None);
                assert_eq!(
                    l.brewing[0].1.bottles[0],
                    bottle(if op == "restore_bottle" {
                        second
                    } else {
                        output
                    })
                );
            }
        }
    }
}

#[test]
fn only_a_real_withdrawal_of_an_active_dose_counts_for_the_potion_goal() {
    let mut w = World::new(51);
    for stack in live::stacks().into_iter().filter(|s| flask(*s)) {
        let meta = stack.meta;
        let (formula, form) = Formula::read(stack).unwrap();
        let active = formula.doses(form).next().is_some();
        let original = Some(stack);
        let replacement = bottle(if meta == 0 { 16 } else { 0 });
        for gesture in [
            "click", "quick", "forward", "reverse", "number", "internal", "full",
        ] {
            let mut l = Life::default();
            let mut players = viewers(&mut l, &mut w);
            // One duplicate must not mask the dose a player actually took.
            l.brewing[0].1.bottles = [original, original, None];
            let a = &mut players[1];
            let belt = Slot::Belt(2);
            let cmd = match gesture {
                "click" => Command::Click(MAIN, true),
                "quick" => Command::QuickMove(MAIN),
                "forward" | "reverse" | "number" => {
                    a.pack.items.belt[2] = replacement;
                    match gesture {
                        "forward" => Command::MoveStack(MAIN, belt),
                        "reverse" => Command::MoveStack(belt, MAIN),
                        _ => Command::SwapBelt(MAIN, 2),
                    }
                }
                "internal" => Command::MoveStack(MAIN, Slot::Brew(2)),
                "full" => {
                    a.pack.items.belt.fill(Some(Stack::one(1)));
                    a.pack.items.bag.fill(Some(Stack::one(1)));
                    Command::QuickMove(MAIN)
                }
                _ => unreachable!(),
            };
            act(&mut l, &mut w, a, cmd);
            let owned = a
                .pack
                .items
                .belt
                .iter()
                .chain(&a.pack.items.bag)
                .chain([&a.pack.cursor])
                .filter(|s| **s == original)
                .count();
            let took = !matches!(gesture, "internal" | "full");
            assert_eq!(owned, usize::from(took));
            assert_eq!(
                l.brewing[0]
                    .1
                    .bottles
                    .iter()
                    .filter(|b| **b == original)
                    .count()
                    + owned,
                2
            );
            sync(&mut l, &mut w, &mut players);
            let [observer, owner] = reload(&players);
            let awarded = owner.journal.has(Goal::Potion);
            assert_eq!(awarded, took && active, "{stack:?}");
            assert!(!observer.journal.has(Goal::Potion));
            let brewery = owner.journal.has(Goal::LocalBrewery);
            assert_eq!(brewery, took);
            assert!(!observer.journal.has(Goal::LocalBrewery));
            record(
                if stack.id == LINGERING {
                    "mist_pickup"
                } else {
                    "brew_pickup"
                },
                format!("{meta}/{gesture}"),
                json!({
                    "owned":owned,"awarded":awarded,"observer":observer.journal.has(Goal::Potion),
                    "local_brewery":brewery,"bystander":observer.journal.has(Goal::LocalBrewery),
                }),
            );
        }
    }
}

#[test]
fn invalid_stacks_neither_enter_the_stand_nor_alias_another_recipe_after_reload() {
    let mut w = World::new(17);
    let mut l = Life::default();
    let [mut a, _] = viewers(&mut l, &mut w);
    for (dest, stack) in [
        (
            REAGENT,
            Stack {
                meta: 1,
                ..Stack::one(374)
            },
        ),
        // Stone brews Infestation. Cobblestone remains invalid.
        (REAGENT, Stack::one(4)),
        (
            REAGENT,
            Stack {
                meta: 1,
                ..Stack::one(348)
            },
        ),
        (
            MAIN,
            Stack {
                meta: 1,
                ..Stack::one(374)
            },
        ),
        (MAIN, bottle(123).unwrap()),
        (
            MAIN,
            Stack {
                meta: 65536 + 8194,
                ..Stack::one(373)
            },
        ),
        (
            MAIN,
            Stack {
                count: 2,
                ..Stack::one(373)
            },
        ),
    ] {
        a.pack.cursor = Some(stack);
        act(&mut l, &mut w, &mut a, Command::Click(dest, false));
        assert_eq!(a.pack.cursor.take(), Some(stack));
        assert!(!Spread::default().visit(dest, stack, None));
        a.pack.items.belt[1] = Some(stack);
        for c in [
            Command::QuickMove(Slot::Belt(1)),
            Command::MoveStack(Slot::Belt(1), dest),
            Command::SwapBelt(dest, 1),
        ] {
            act(&mut l, &mut w, &mut a, c);
            assert_eq!(a.pack.items.belt[1], Some(stack));
            assert_eq!(l.brewing[0].1.bottles, [None; 3]);
            assert_eq!(l.brewing[0].1.ingredient, None);
        }
    }
    // Legacy data remains recoverable, without charging the ingredient.
    let invalid = Some(Stack {
        meta: 65536 + 8194,
        ..Stack::one(373)
    });
    l.brewing[0].1.bottles[0] = invalid;
    l.brewing[0].1.ingredient = Some(Stack::one(348));
    l = reload(&l);
    for _ in 0..401 {
        l.tick(&mut w, &[]);
    }
    assert_eq!(l.brewing[0].1.ingredient, Some(Stack::one(348)));
    act(&mut l, &mut w, &mut a, Command::Click(MAIN, false));
    assert_eq!(a.pack.cursor, invalid);
    assert!(!a.journal.has(Goal::Potion));
}

#[test]
fn an_overflowing_old_bottle_can_be_picked_up_once_after_a_restart() {
    let mut w = World::new(1234);
    w.set(1, 111, 3, Block::Stone);
    let mut l = Life::default();
    let [mut a, _] = viewers(&mut l, &mut w);
    let bottle = Stack {
        meta: u64::MAX,
        ..Stack::one(373)
    };
    l.brewing[0].1.bottles[0] = Some(bottle);
    a.pack.items.belt.fill(Some(Stack::one(4)));
    a.pack.items.bag.fill(Some(Stack::one(4)));
    act(&mut l, &mut w, &mut a, Command::Click(MAIN, false));
    assert_eq!(a.pack.cursor, Some(bottle));
    assert!(l.brewing[0].1.bottles[0].is_none());
    act(&mut l, &mut w, &mut a, Command::Close);
    assert!(a.pack.cursor.is_none());
    let drops = |l: &Life| {
        l.entities
            .iter()
            .filter(|e| matches!(e.body, crate::life::Body::Drop(s) if s == bottle))
            .count()
    };
    assert_eq!(drops(&l), 1);
    let (mut l, mut a) = reload(&(l, a));
    for _ in 0..15 {
        l.tick(&mut w, &[AIM.feet]);
        l.tick_actor(&mut w, &mut a, AIM.feet, false);
    }
    assert_eq!(drops(&l), 1);
    assert!(l.collections(&a, AIM.feet).is_empty());
    a.pack.items.bag[26] = None;
    for _ in 0..2 {
        l.tick(&mut w, &[AIM.feet]);
        l.tick_actor(&mut w, &mut a, AIM.feet, false);
    }
    assert_eq!(drops(&l), 0);
    assert_eq!(l.collections(&a, AIM.feet).len(), 1);
    assert_eq!(reload(&a).pack.items.bag[26], Some(bottle));
    assert!(!a.journal.has(Goal::Potion));
}

#[test]
fn splitting_the_reagent_preserves_progress_but_a_distinct_recipe_needs_a_fresh_batch() {
    let mut w = World::new(51);
    let mut l = Life::default();
    let mut players = viewers(&mut l, &mut w);
    let two = Some(Stack {
        count: 2,
        ..Stack::one(348)
    });
    let s = &mut l.brewing[0].1;
    s.fuel.powder = Some(Stack::one(377));
    s.bottles[0] = bottle(8194);
    s.ingredient = two;
    for _ in 0..400 {
        s.tick();
    }
    act(
        &mut l,
        &mut w,
        &mut players[0],
        Command::Click(REAGENT, true),
    );
    sync(&mut l, &mut w, &mut players);
    let one = Stack::one(348);
    assert_eq!(players[0].pack.cursor, Some(one));
    assert_eq!(l.brewing[0].1.ingredient, Some(one));
    assert_eq!(l.brewing[0].1.remaining, 1);

    let mut spread = Spread::default();
    assert!(spread.visit(REAGENT, one, Some(one)));
    act(&mut l, &mut w, &mut players[0], Command::Spread(spread));
    sync(&mut l, &mut w, &mut players);
    assert_eq!(players[0].pack.cursor, None);
    assert_eq!(l.brewing[0].1.ingredient, two);
    assert_eq!(l.brewing[0].1.remaining, 1);
    let mut control = reload(&l);
    control.tick(&mut w, &[]);
    assert_eq!(control.brewing[0].1.bottles[0], bottle(8226));
    assert_eq!(control.brewing[0].1.ingredient, Some(one));

    let replacement = Some(Stack::one(331));
    players[1].pack.cursor = replacement;
    act(
        &mut l,
        &mut w,
        &mut players[1],
        Command::Click(REAGENT, false),
    );
    sync(&mut l, &mut w, &mut players);
    assert_eq!(players[1].pack.cursor, two);
    l = reload(&l);
    for _ in 0..401 {
        l.tick(&mut w, &[]);
    }
    assert_eq!(l.brewing[0].1.remaining, 1);
    assert_eq!(l.brewing[0].1.ingredient, replacement);
    assert_eq!(l.brewing[0].1.bottles[0], bottle(8194));
    l.tick(&mut w, &[]);
    sync(&mut l, &mut w, &mut players);
    assert_eq!(l.brewing[0].1.ingredient, None);
    assert_eq!(l.brewing[0].1.bottles[0], bottle(8258));
    assert_eq!(players[1].pack.cursor, two);
}
