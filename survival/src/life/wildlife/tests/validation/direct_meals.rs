//! Aimed Eat and Drink bypass ordinary Use. Hold over every registered
//! block state and every ordinary adult, young animal and split body.
//! Keep the target still so that only the interaction clock advances.
use super::*;
use crate::{ITEMS, alchemy, life::Station};
use std::collections::{BTreeMap, BTreeSet};

fn servings() -> Vec<Stack> {
    let mut result = ITEMS
        .iter()
        .filter(|s| consumable(s.id))
        .map(|s| Stack::one(s.id))
        .collect::<Vec<_>>();
    let mut seen = BTreeSet::from([0u16]);
    let mut pending = vec![0];
    while let Some(input) = pending.pop() {
        for ingredient in ITEMS {
            if let Some(out) = alchemy::mix(input, ingredient.id)
                && seen.insert(out)
            {
                pending.push(out);
            }
        }
    }
    assert_eq!(seen.len(), 73);
    seen.extend(
        alchemy::Formula::all().map(|formula| formula.stack(alchemy::Delivery::Drink).meta as u16),
    );
    assert_eq!(seen.iter().filter(|meta| **meta & 0x4000 == 0).count(), 55);
    for meta in seen {
        if meta & 0x4000 == 0 {
            result.push(Stack {
                meta: meta.into(),
                ..Stack::one(373)
            });
        }
    }
    assert_eq!(result.len(), 97);
    for id in [
        411, 412, 413, 423, 424, 650, 656, 657, 659, 660, 661, 677, 682, 685, 686, 701, 720,
    ] {
        assert!(result.contains(&Stack::one(id)));
    }
    assert!(result.contains(&Stack::one(620)));
    assert!(result.contains(&Stack::one(199)));
    result
}

const SITE: Cell = [0, Y, -2];

fn check_target(
    world: &mut World,
    name: String,
    block: Block,
    body: Option<(Body, bool)>,
    servings: &[Stack],
) {
    let mut life = Life::default();
    let [x, y, z] = SITE;
    world.set(x, y, z, block);
    let mut aim = Aim {
        feet: point(0, 2),
        direction: [0., -0.27, -0.96286],
        slot: 0,
        hit: (block != Block::Air).then_some((SITE, [x, y, z + 1])),
        can_place: true,
    };
    if let Some((body, equipped)) = body {
        // A station behind the creature would accept the stack on Use.
        let target = point(0, -1);
        let kind = match body {
            Body::Creature(kind) | Body::Young(kind) => kind,
            _ => unreachable!(),
        };
        life.entity(target, body, kind.max_hp());
        if equipped {
            let id = life.entities[0].id;
            match kind {
                Pig => {
                    life.saddles.insert(id, None);
                }
                Sheep => {
                    life.entities[0].form = Form::Wool {
                        dye: 14,
                        shorn: true,
                    };
                }
                Wolf => {
                    life.environment.owner.insert(id, 13);
                    life.entities[0].health = 8;
                }
                _ => unreachable!(),
            }
        }
        // At three blocks the lower ray crosses 0.12 above the feet.
        // The adult control passes over a juvenile bee's 0.25-high body.
        aim.direction = if HATCHED.contains(&kind) {
            // Aim below the top of a turtle hatchling.
            [0., -0.46, -0.8879189]
        } else if kind.fish() || matches!(body, Body::Young(Bee)) {
            [0., -0.4472136, -0.8944272]
        } else {
            [0., -0.4, -0.9165151]
        };
        assert_eq!(life.animal_target(world, aim, None), Some(0), "{name}");
    }
    let snapshot = |l: &Life| {
        serde_json::to_value((
            &l.entities,
            &l.saddles,
            &l.environment.love,
            &l.environment.owner,
        ))
        .unwrap()
    };
    let before = snapshot(&life);
    let mut results = BTreeMap::new();
    let mut cancelled = 0;
    for &serving in servings {
        let key = format!("{}:{}", serving.id, serving.meta);
        let duration = match serving.id {
            620 => 40,
            656 => 16,
            _ => 32,
        };
        for release in [duration - 1, duration] {
            let mut actor = Explorer {
                owner: 13,
                ..Default::default()
            };
            actor.vitals.food = 0;
            actor.vitals.saturation = 0.;
            actor.pack.items.belt[0] = Some(serving);
            for tick in 0..=release {
                life.time += 1;
                let command = if tick == 0 {
                    Some(Command::Eat)
                } else {
                    (tick == release).then_some(Command::EndMeal)
                };
                let outcome = life.act(world, &mut actor, aim, false, command);
                assert!(outcome.changed.is_none(), "{name} {key} at {tick}");
                if let Some(point) = outcome.teleport {
                    assert_eq!((serving.id, tick), (650, duration), "{name} {key}");
                    assert!((point[0] - aim.feet[0]).abs() <= 8.);
                    assert!((point[2] - aim.feet[2]).abs() <= 8.);
                }
                assert_eq!(
                    actor.interaction.eating(),
                    tick < release,
                    "{name} {key} at {tick}"
                );
                if tick < duration {
                    assert_eq!(actor.pack.items.belt[0], Some(serving));
                    assert_eq!(actor.vitals.food, 0);
                    assert!(actor.journal.used.is_empty());
                }
            }
            assert_eq!(actor.station, Station::Closed);
            assert!(actor.mount.is_none());
            if release < duration {
                cancelled += 1;
                continue;
            }
            let left = actor.pack.items.belt[0];
            let container = match serving.id {
                282 | 413 | 682 | 686 => Some(281),
                335 => Some(325),
                373 | 620 => Some(374),
                _ => None,
            };
            assert_eq!(left, container.map(Stack::one), "{name} {key}");
            assert_eq!(actor.journal.used.get(&serving.id), Some(&1));
            let gain = food::nutrition(serving.id).map_or(0, |p| p.0);
            assert_eq!(actor.vitals.food, gain, "{name} {key}");
            let output = (
                actor.vitals.food,
                left.map(|s| s.id),
                actor.journal.used[&serving.id],
            );
            assert!(results.insert(key.clone(), output).is_none());
        }
    }
    assert_eq!(snapshot(&life), before);
    assert_eq!(world.loaded_cell([x, y, z]), Some(block));
    assert_eq!(world.get(x, y, z), block.effective());
    assert!(life.take_changes().is_empty());
    record(
        "direct_meal",
        name,
        json!({"cancelled":cancelled,"completed":results.len(),"servings":results}),
    );
}

#[test]
fn a_direct_meal_never_uses_the_target() {
    let servings = servings();
    // Give browser replays the exact save format, including tagged metadata.
    for serving in &servings {
        let saved = serde_json::to_value(serving).unwrap();
        assert_eq!(
            serde_json::from_value::<Stack>(saved.clone()).unwrap(),
            *serving
        );
        record(
            "serving_stack",
            format!("{}:{}", serving.id, serving.meta),
            saved,
        );
    }
    let (_, mut world) = arena();
    for &block in Block::ALL {
        check_target(
            &mut world,
            format!("state/{}", block.state_id()),
            block,
            None,
            &servings,
        );
    }
}

#[test]
fn direct_meals_leave_every_living_target_intact() {
    let (_, mut world) = arena();
    let servings = servings();
    for kind in body_kinds() {
        for form in ["adult", "young", "equipped"] {
            let body =
                if form == "adult" || (form == "equipped" && matches!(kind, Pig | Sheep | Wolf)) {
                    Body::Creature(kind)
                } else if form == "young" && has_young_body(kind) {
                    Body::Young(kind)
                } else {
                    continue;
                };
            check_target(
                &mut world,
                format!("body/{kind:?}/{form}"),
                Block::Dispenser,
                Some((body, form == "equipped")),
                &servings,
            );
        }
    }
}
