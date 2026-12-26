use super::{AQUATIC, BREATHING, BrewingStand, dose, launch, mix};
use crate::{ITEMS, Stack, item, validation::record};
use serde_json::json;
use std::collections::BTreeMap;

fn bottle(meta: u16) -> Option<Stack> {
    Some(Stack {
        meta: u64::from(meta),
        ..Stack::one(373)
    })
}

// 373 holds both drinking and splash bottles. The full delivery graph,
// including conversions to lingering potions, is checked separately.
fn bottle_recipes() -> Vec<(u16, u16, u16)> {
    let mut recipes = Vec::new();
    for stack in live::stacks().into_iter().filter(|s| s.id == 373) {
        for def in ITEMS {
            if let Some(product) = super::brew(stack, def.id)
                && product.id == 373
            {
                recipes.push((stack.meta as u16, def.id, product.meta as u16));
            }
        }
    }
    recipes
}

#[test]
fn every_registered_conversion_survives_a_restart_and_spends_one_ingredient() {
    for (input, reagent, output) in bottle_recipes() {
        let count = item(reagent).unwrap().limit.min(2);
        let mut stand = BrewingStand {
            fuel: crate::alchemy::BrewFuel {
                powder: Some(Stack::one(377)),
                charges: 0,
            },
            bottles: [bottle(input), None, bottle(input)],
            ingredient: Some(Stack {
                count,
                ..Stack::one(reagent)
            }),
            ..Default::default()
        };
        let before = stand.bottles;
        stand.tick();
        assert_eq!(stand.remaining, 400);
        let mut interrupted = stand.clone();
        interrupted.ingredient = None;
        interrupted.tick();
        assert_eq!(interrupted.remaining, 0);
        assert_eq!(interrupted.bottles, before);
        let mut ticks = 0;
        while stand.remaining > 0 {
            assert_eq!(stand.bottles, before);
            assert_eq!(stand.ingredient.unwrap().count, count);
            if ticks == 200 {
                stand = serde_json::from_slice(&serde_json::to_vec(&stand).unwrap()).unwrap();
            }
            stand.tick();
            ticks += 1;
            assert!(ticks <= 400, "{input} with {reagent} did not finish");
        }
        assert_eq!(ticks, 400);
        assert_eq!(stand.bottles, [bottle(output), None, bottle(output)]);
        assert_eq!(
            stand.ingredient,
            (count == 2).then_some(Stack::one(reagent))
        );
        record(
            "brew",
            format!("{input}/{reagent}"),
            json!({
              "name":item(reagent).unwrap().name,"input":input,"ingredient":reagent,
              "output":stand.bottles[0].unwrap().meta,"ticks":ticks,
              "remaining":stand.ingredient.map_or(0, |s| s.count),"interrupted":interrupted.remaining
            }),
        );
    }
}

#[test]
fn historical_recipes_and_doses_remain_separate_from_live_brewing() {
    let transitions: BTreeMap<_, _> = launch::BREWS
        .iter()
        .chain(AQUATIC)
        .map(|&(a, b, c)| ((a, b), c))
        .collect();
    assert_eq!(transitions.len(), launch::BREWS.len() + AQUATIC.len());
    for &(meta, code, ticks, amplifier) in launch::EFFECTS.iter().chain(BREATHING) {
        let observed = dose(meta);
        assert_eq!(observed.is_none(), code == 0);
        if let Some(effect) = observed {
            assert_eq!((effect.ticks, effect.amplifier), (ticks, amplifier));
            assert_eq!(effect.splash, meta & 0x4000 != 0);
        }
        let mut accepted = vec![];
        for def in ITEMS {
            let product = mix(meta, def.id);
            assert_eq!(product, transitions.get(&(meta, def.id)).copied());
            let mut stand = BrewingStand {
                fuel: crate::alchemy::BrewFuel {
                    powder: Some(Stack::one(377)),
                    charges: 0,
                },
                bottles: [None, bottle(meta), None],
                ingredient: Some(Stack::one(def.id)),
                ..Default::default()
            };
            stand.tick();
            let live = super::brew(bottle(meta).unwrap(), def.id);
            assert_eq!(stand.remaining > 0, live.is_some());
            assert_eq!(stand.ingredient, Some(Stack::one(def.id)));
            if product.is_some() {
                accepted.push(def.id);
            }
        }
        record(
            "bottle",
            meta,
            json!({"dose":observed,"ingredients":accepted}),
        );
    }
}

#[test]
fn every_timed_drink_expires_in_each_mode_across_reload() {
    use crate::{
        life::{Aim, Command, Explorer, Life},
        progress::Mode,
    };
    use rustcraft_voxel::World;
    let mut w = World::new(79);
    let aim = Aim {
        feet: [0.5, 116., 0.5],
        direction: [0., 0., -1.],
        hit: None,
        slot: 0,
        can_place: false,
    };
    for &(meta, _, measured, _) in launch::EFFECTS.iter().chain(BREATHING) {
        let Some(effect) = live_dose(meta).filter(|d| !d.splash && d.ticks > 1) else {
            continue;
        };
        let ticks = match meta {
            8257 | 8260 => 1800, // Extended Regeneration and Poison
            8228 => 432,         // Poison II
            _ => measured,
        };
        assert_eq!(effect.ticks, ticks);
        for mode in [Mode::Survival, Mode::Hardcore, Mode::Creative] {
            let mut a = Explorer::default();
            a.mode = mode;
            a.pack.items.belt[0] = bottle(meta);
            let mut life = Life::default();
            life.act(&mut w, &mut a, aim, false, Some(Command::Use));
            assert!(a.gear.effects.is_empty());
            for _ in 0..32 {
                life.time += 1;
                life.act(&mut w, &mut a, aim, false, None);
            }
            let applied = life.time;
            assert_eq!(a.gear.effects, [effect]);
            assert_eq!(
                a.pack.items.belt[0],
                if mode == Mode::Creative {
                    bottle(meta)
                } else {
                    Some(Stack::one(374))
                }
            );
            for tick in 1..=ticks {
                life.time += 1;
                life.tick_actor(&mut w, &mut a, aim.feet, false);
                if tick == ticks / 2 {
                    a = serde_json::from_slice(&serde_json::to_vec(&a).unwrap()).unwrap();
                }
                if tick < ticks {
                    assert_eq!(a.gear.effects[0].ticks, ticks - tick);
                }
                if mode == Mode::Creative {
                    assert_eq!(a.vitals.health, 20);
                }
            }
            assert!(a.gear.effects.is_empty());
            assert_eq!(a.gear.speed(), 1.);
            record(
                "timed_drink",
                format!("{mode:?}/{meta}"),
                json!({
                    "measured_ticks":measured,"ticks":life.time - applied,"remaining":a.gear.effects.len(),"saved":true,
                    "health":a.vitals.health,"speed_after":a.gear.speed()
                }),
            );
        }
    }
}

#[test]
fn creative_and_survival_see_the_same_stand_without_clicking() {
    use crate::{
        life::{Explorer, Life, Station},
        progress::Mode,
    };
    use rustcraft_voxel::{Block, World};
    let mut w = World::new(91);
    let pos = [0, 116, -2];
    w.set(0, 116, -2, Block::BrewingStand);
    for (input, reagent, output) in bottle_recipes() {
        let mut life = Life::default();
        life.brewing.push((
            pos,
            BrewingStand {
                fuel: crate::alchemy::BrewFuel {
                    powder: Some(Stack::one(377)),
                    charges: 0,
                },
                bottles: [bottle(input), None, None],
                ingredient: Some(Stack::one(reagent)),
                ..Default::default()
            },
        ));
        let mut actors = [Explorer::default(), Explorer::default()];
        actors[0].mode = Mode::Creative;
        for a in &mut actors {
            a.station = Station::Brew(pos);
        }
        for step in 1..=401 {
            life.time += 1;
            life.brewing[0].1.tick();
            if step == 220 {
                life = serde_json::from_slice(&serde_json::to_vec(&life).unwrap()).unwrap();
                actors = serde_json::from_slice(&serde_json::to_vec(&actors).unwrap()).unwrap();
            }
            for a in &mut actors {
                life.tick_actor(&mut w, a, [0.5, 116., 0.5], false);
                let view = a.gear.stand.as_ref().unwrap();
                assert_eq!(view.remaining, 401 - step);
                assert_eq!(
                    view.bottles[0],
                    bottle(if step == 401 { output } else { input })
                );
                assert_eq!(view.ingredient.is_none(), step == 401);
            }
        }
        life.brewing.clear();
        for a in &mut actors {
            life.tick_actor(&mut w, a, [0.5, 116., 0.5], false);
            assert!(a.gear.stand.is_none());
        }
        assert!(life.brewing.is_empty());
        record(
            "brew_view",
            format!("{input}/{reagent}"),
            json!({"output":output,"finished":life.time,"viewers":actors.len()}),
        );
    }
}

fn live_dose(meta: u16) -> Option<super::Dose> {
    let (formula, form) = super::Formula::read(bottle(meta)?)?;
    formula.doses(form).next()
}

mod drinks;
mod live;
mod stand;
