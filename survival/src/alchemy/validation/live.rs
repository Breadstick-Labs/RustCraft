use super::{AQUATIC, BREATHING, bottle, dose, launch, record};
use crate::{
    CraftGrid, ITEMS, Inventory, Stack,
    alchemy::{Delivery::*, *},
    labels,
};
use serde_json::json;
use std::collections::BTreeSet;

fn key(s: Stack) -> (u16, u64) {
    (s.id, s.meta)
}

pub(super) fn stacks() -> Vec<Stack> {
    let mut stacks: Vec<_> = Formula::all()
        .flat_map(|f| [Drink, Splash, Lingering, Tipped].map(|form| f.stack(form)))
        .collect();
    for &(meta, ..) in launch::EFFECTS.iter().chain(BREATHING) {
        let s = bottle(meta).unwrap();
        if !stacks.contains(&s) {
            stacks.push(s);
        }
    }
    stacks
}

#[test]
fn exact_metadata_accepted_including_historical_aliases() {
    let all = stacks();
    let keys: BTreeSet<_> = all.iter().copied().map(key).collect();
    assert_eq!(keys.len(), 216);
    let mut names = BTreeSet::new();
    for stack in all {
        let (formula, form) = Formula::read(stack).unwrap();
        let canonical = formula.stack(form);
        let title = labels::name(Some(stack));
        let measured = if stack.id == 373 {
            dose(stack.meta as u16)
        } else {
            None
        };
        let doses = formula.doses(form).collect::<Vec<_>>();
        if canonical == stack {
            assert!(names.insert(title.clone()), "{title}");
        }
        assert!(stack.valid());
        assert_eq!(stack.spells().0, 0);
        let protected = stack.id != 373 || matches!(stack.meta >> 12, 1 | 5);
        let save = serde_json::to_value(stack).unwrap();
        assert_eq!(save["meta"]["elixir_item"].is_number(), protected);
        assert_eq!(serde_json::from_value::<Stack>(save).unwrap(), stack);
        assert_eq!(flask(stack), form != Tipped);
        record(
            "elixir",
            format!("{}/{}", stack.id, stack.meta),
            json!({
                "index":formula.index(),"form":format!("{form:?}"),"canonical": key(canonical),
                "label":title,"measured":measured,"live":doses,"protected":protected
            }),
        );
    }
    assert_eq!(names.len(), 196);
    for id in [373, LINGERING, TIPPED] {
        for meta in (0..=u64::from(u16::MAX)).chain([65536, 65536 + 8195, u64::MAX]) {
            let stack = Stack {
                meta,
                ..Stack::one(id)
            };
            let known = keys.contains(&key(stack));
            assert_eq!(Formula::read(stack).is_some(), known, "{stack:?}");
            assert_eq!(stack.valid(), known);
        }
    }
    for (id, meta) in [
        (373, 0),
        (373, 4096),
        (373, 8205),
        (LINGERING, 49),
        (SPECTRAL, 1),
        (TIPPED, 65536),
    ] {
        let bad = json!({"id":id, "count":1,"meta":{"elixir_item":meta}});
        assert!(serde_json::from_value::<Stack>(bad).is_err());
    }
}

#[test]
fn the_live_stand_brews_every_reachable_variant_and_resumes_each_recipe() {
    let mut registered = BTreeSet::new();
    let mut edges = Vec::new();
    for stack in stacks() {
        for def in ITEMS {
            let ingredient = Stack::one(def.id);
            let mut stand = BrewingStand {
                fuel: crate::alchemy::BrewFuel {
                    powder: Some(Stack::one(377)),
                    charges: 0,
                },
                bottles: [Some(stack), None, Some(stack)],
                ingredient: Some(ingredient),
                ..Default::default()
            };
            let result = brew(stack, def.id);
            stand.tick();
            assert_eq!(
                stand.remaining > 0,
                result.is_some(),
                "{stack:?} + {ingredient:?}"
            );
            let Some(product) = result else {
                assert_eq!(stand.ingredient, Some(ingredient));
                continue;
            };
            assert!(flask(product));
            assert_eq!(stand.remaining, 400);
            assert_eq!(stand.brewable_bottles(), 2);
            for tick in 1..=400 {
                if tick == 200 {
                    stand = serde_json::from_slice(&serde_json::to_vec(&stand).unwrap()).unwrap();
                }
                assert_eq!(stand.bottles[0], Some(stack));
                assert_eq!(stand.ingredient, Some(ingredient));
                assert_eq!(stand.step(), None);
                assert_eq!(stand.remaining, 400 - tick);
            }
            assert_eq!(stand.bottles, [result, None, result]);
            assert_eq!(stand.fuel.charges, 19);
            assert_eq!(stand.fuel.powder, None);
            assert_eq!(
                stand.ingredient,
                (def.id == BREATH).then_some(Stack::one(374))
            );
            edges.push((key(stack), key(product)));
            registered.insert(def.id);
            record(
                "elixir_brew",
                format!("{}/{}/{}", stack.id, stack.meta, def.id),
                json!({"result":key(product),"returned":stand.ingredient.map(key),"ticks":400,"charges":stand.fuel.charges}),
            );
        }
    }
    for def in ITEMS {
        assert_eq!(
            ingredient(Stack::one(def.id)),
            registered.contains(&def.id),
            "{}",
            def.id
        );
    }
    assert_eq!(edges.len(), 334);
    let mut reached = BTreeSet::from([(373, 0)]);
    loop {
        let before = reached.len();
        for &(a, b) in &edges {
            if reached.contains(&a) {
                reached.insert(b);
            }
        }
        if reached.len() == before {
            break;
        }
    }
    assert_eq!(reached.len(), 141);
    for stack in stacks() {
        let (formula, form) = Formula::read(stack).unwrap();
        assert_eq!(
            reached.contains(&key(stack)),
            stack == formula.stack(form)
                && form != Tipped
                && !matches!(formula.kind(), Kind::Uncraftable | Kind::Luck)
        );
    }
    assert_eq!(brew(bottle(64).unwrap(), 289), bottle(20482));
}

#[test]
fn supplied_luck_cannot_change_containers_or_spend_a_reagent() {
    let luck = Formula::find(Kind::Luck, Grade::Base).unwrap();
    for stack in [luck.stack(Drink), luck.stack(Splash), luck.stack(Lingering)] {
        for reagent in [289, BREATH, 331, 348] {
            assert_eq!(brew(stack, reagent), None);
            let mut stand = BrewingStand {
                fuel: crate::alchemy::BrewFuel {
                    powder: Some(Stack::one(377)),
                    charges: 0,
                },
                bottles: [Some(stack), None, None],
                ingredient: Some(Stack::one(reagent)),
                ..Default::default()
            };
            stand.tick();
            assert_eq!(stand.remaining, 0);
            assert_eq!(stand.fuel.powder, Some(Stack::one(377)));
            assert_eq!(stand.bottles[0], Some(stack));
            assert_eq!(stand.ingredient, Some(Stack::one(reagent)));
        }
    }
}

#[test]
fn stacked_breath_releases_one_bottle_for_the_entire_batch() {
    let mut stand = BrewingStand {
        fuel: crate::alchemy::BrewFuel {
            powder: Some(Stack::one(377)),
            charges: 0,
        },
        bottles: [bottle(16384), bottle(8193), bottle(16385)],
        ingredient: Some(Stack {
            count: 2,
            ..Stack::one(BREATH)
        }),
        ..Default::default()
    };
    for _ in 0..400 {
        assert_eq!(stand.step(), None);
    }
    assert_eq!(stand.step(), Some(Stack::one(374)));
    assert_eq!(stand.ingredient, Some(Stack::one(BREATH)));
    assert_eq!(stand.bottles[0], Some(Stack::one(LINGERING)));
    assert_eq!(stand.bottles[1], bottle(8193));
    assert_eq!(stand.bottles[2].map(key), Some((LINGERING, 29)));
    assert_eq!(stand.step(), None);
    assert_eq!(stand.remaining, 0);
}

#[test]
fn arrow_recipes_keep_every_grade_and_require_the_right_center() {
    for f in Formula::all() {
        let mut grid = CraftGrid {
            slots: [Some(Stack::one(262)); 9],
        };
        for form in [Drink, Splash, Tipped] {
            grid.slots[4] = Some(f.stack(form));
            assert_eq!(grid.result(true), None);
        }
        grid.slots[4] = Some(f.stack(Lingering));
        assert_eq!(grid.result(false), None);
        let mut inv = Inventory::default();
        let arrow = Stack {
            count: 8,
            ..f.stack(Tipped)
        };
        assert_eq!(grid.collect(true, &mut inv), Some(arrow));
        assert_eq!(inv.belt[0], Some(arrow));
        assert_eq!(grid.slots, [None; 9]);
        record(
            "elixir_arrow",
            f.index(),
            json!({"made":arrow,"input":f.stack(Lingering)}),
        );
    }
}

#[test]
fn old_metadata_cannot_override_the_live_formula_or_start_a_retired_recipe() {
    for form in [Drink, Splash, Lingering] {
        let flask = |kind| Formula::find(kind, Grade::Base).unwrap().stack(form);
        assert_eq!(
            brew(flask(Kind::Water), ICE_BALL),
            Some(flask(Kind::Mundane))
        );
        assert_eq!(brew(flask(Kind::Water), 376), Some(flask(Kind::Weakness)));
        assert_eq!(brew(flask(Kind::Awkward), 376), None);
    }
    for stack in stacks() {
        let (formula, form) = Formula::read(stack).unwrap();
        let canonical = formula.stack(form);
        if canonical != stack {
            for def in ITEMS {
                assert_eq!(brew(stack, def.id), brew(canonical, def.id));
            }
        }
    }
    assert_eq!(brew(bottle(8192).unwrap(), 289), bottle(20482));
    assert_eq!(brew(bottle(0).unwrap(), 353), bottle(64));

    let mut retired = 0;
    for &(meta, ingredient, _) in launch::BREWS.iter().chain(AQUATIC) {
        let input = bottle(meta).unwrap();
        if brew(input, ingredient).is_some() {
            continue;
        }
        retired += 1;
        let old = BrewingStand {
            bottles: [Some(input), None, None],
            ingredient: Some(Stack::one(ingredient)),
            fuel: BrewFuel {
                powder: None,
                charges: 19,
            },
            remaining: 1,
            active_ingredient: Some(ingredient),
        };
        let mut saved = serde_json::to_value(&old).unwrap();
        let mut restored: BrewingStand = serde_json::from_value(saved.clone()).unwrap();
        let idle = BrewingStand {
            remaining: 0,
            active_ingredient: None,
            ..old
        };
        assert_eq!(restored, idle);
        restored.tick();
        assert_eq!(restored, idle);
        saved["brewing_stand"]["remaining"] = json!(401);
        assert!(serde_json::from_value::<BrewingStand>(saved).is_err());
    }
    assert_eq!(retired, 53);
}
