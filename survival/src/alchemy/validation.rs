use super::{BrewingStand, dose, launch, mix};
use crate::{ITEMS, Stack, item, validation::record};
use serde_json::json;
use std::collections::BTreeMap;

fn bottle(meta: u16) -> Option<Stack> {
    Some(Stack {
        meta: u64::from(meta),
        ..Stack::one(373)
    })
}

#[test]
fn every_registered_conversion_survives_a_restart_and_spends_one_ingredient() {
    for &(input, reagent, output) in launch::BREWS {
        let mut stand = BrewingStand {
            bottles: [bottle(input), None, bottle(input)],
            ingredient: Some(Stack {
                count: 2,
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
            assert_eq!(stand.ingredient.unwrap().count, 2);
            if ticks == 200 {
                stand = serde_json::from_slice(&serde_json::to_vec(&stand).unwrap()).unwrap();
            }
            stand.tick();
            ticks += 1;
            assert!(ticks <= 400, "{input} with {reagent} did not finish");
        }
        assert_eq!(ticks, 400);
        assert_eq!(stand.bottles, [bottle(output), None, bottle(output)]);
        assert_eq!(stand.ingredient, Some(Stack::one(reagent)));
        record(
            "brew",
            format!("{input}/{reagent}"),
            json!({
              "name":item(reagent).unwrap().name,"input":input,"ingredient":reagent,
              "output":stand.bottles[0].unwrap().meta,"ticks":ticks,
              "remaining":stand.ingredient.unwrap().count,"interrupted":interrupted.remaining
            }),
        );
    }
}

#[test]
fn each_bottle_accepts_exactly_its_registered_ingredients() {
    let transitions: BTreeMap<_, _> = launch::BREWS.iter().map(|&(a, b, c)| ((a, b), c)).collect();
    assert_eq!(transitions.len(), launch::BREWS.len());
    for &(meta, code, ticks, amplifier) in launch::EFFECTS {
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
                bottles: [None, bottle(meta), None],
                ingredient: Some(Stack::one(def.id)),
                ..Default::default()
            };
            stand.tick();
            assert_eq!(stand.remaining > 0, product.is_some());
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
