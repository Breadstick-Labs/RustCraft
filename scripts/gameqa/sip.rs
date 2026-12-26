//! Finish a real drink on a starvation pulse through the host's action path.
use super::*;
use rustcraft_survival::{Difficulty, life::meal_ticks};
use serde_json::{from_value, json, to_value};

#[test]
fn final_sip_before_starvation_and_rescue() {
    const CHARM: u16 = 705;
    for left in [0, 1] {
        for drink in [335, 677] {
            let mut g = Game::new(37);
            g.life.rules.difficulty = Difficulty::Hard;
            g.actor.gear.offhand = stack(CHARM, 1);
            g.actor.pack.items.belt[0] = stack(drink, 1);
            g.actor.vitals.health = 1;
            g.actor.vitals.food = 0;
            let duration = meal_ticks(drink);
            let mut save = to_value(&g.actor).unwrap();
            save["vitals"]["health_gap"] = json!(0.5);
            save["vitals"]["food_timer"] = json!(79 - duration);
            save["gear"]["absorption"] = json!({
                "points": 4, "ticks": 0, "regular_ticks": 1 + duration + left,
            });
            g.actor = from_value(save).unwrap();
            g.reload();
            g.press(0, Command::Use);
            assert!(g.actor.interaction.eating());
            g.wait(duration - 1);
            assert_eq!(g.actor.gear.absorption_ticks() as u64, left + 1);
            assert_eq!(g.actor.vitals.exact_health(), 0.5);
            assert_eq!(g.actor.gear.offhand, stack(CHARM, 1));
            assert_eq!(g.actor.pack.items.belt[0], stack(drink, 1));
            assert_eq!(g.actor.journal.used.get(&drink), None);
            g.life.tick_players(&mut g.world, [(&g.actor, &g.player)]);
            g.life
                .tick_avatar_for_action(&mut g.world, &mut g.actor, &mut g.player, false);
            let aim = Aim {
                feet: g.player.feet,
                direction: g.player.forward().into(),
                slot: 0,
                hit: None,
                can_place: false,
            };
            g.life.act_from(
                &mut g.world,
                &mut g.actor,
                aim,
                false,
                Some(Command::EndMeal),
                Some(&g.player),
            );
            g.reload();
            // Milk strips the last heart before damage. An ominous bottle
            // leaves it intact unless the timer has already expired.
            let covered = left == 1 && drink == 677;
            assert_eq!(
                g.actor.vitals.exact_health(),
                if covered { 0.5 } else { 1. }
            );
            assert_eq!(g.actor.journal.deaths, 0);
            assert_eq!(g.actor.journal.used[&drink], 1);
            assert_eq!(
                g.actor.journal.used.get(&CHARM).copied().unwrap_or(0),
                u32::from(!covered)
            );
            g.inventory(&[(drink == 335).then_some(Stack::one(325))]);
            assert_eq!(g.actor.gear.offhand, covered.then_some(Stack::one(CHARM)));
            let gear = &g.actor.gear;
            assert_eq!(
                (
                    gear.absorption_level(),
                    gear.absorption(),
                    gear.absorption_ticks()
                ),
                if covered { (1, 3, 1) } else { (2, 8, 100) }
            );
            let view = g.life.elixir_view(g.player.feet, &[], &g.actor, []);
            assert_eq!(view.bad_omen.is_some(), covered);
            assert_eq!(to_value(&g.actor.vitals).unwrap()["food_timer"], 0);
        }
    }
}

#[test]
fn apple_after_rescue() {
    let points = |g: &Game| {
        to_value(&g.actor.gear).unwrap()["absorption"]["points"]
            .as_f64()
            .unwrap()
    };
    for spend in [false, true] {
        let mut g = Game::new(37);
        g.life.rules.difficulty = Difficulty::Normal;
        g.actor.vitals.health = 4;
        g.actor.gear.offhand = stack(705, 1);
        g.life
            .entity([8.5, 116., 5.75], Body::Creature(Creature::Creeper), 20);
        g.wait(31);
        assert_eq!(g.actor.gear.offhand, None);
        assert_eq!(g.actor.gear.absorption_level(), 2);
        assert_eq!(g.actor.gear.absorption_ticks(), 99);
        g.reload();
        g.actor.pack.items.belt[0] = stack(322, 1);
        g.actor.pack.items.belt[1] = stack(335, 1);
        g.press(0, Command::Eat);
        g.wait(31);
        assert_eq!(g.actor.pack.items.belt[0], stack(322, 1));
        g.wait(1);
        assert_eq!(g.actor.pack.items.belt[0], None);
        assert_eq!(g.actor.gear.absorption_level(), 2);
        assert_eq!(g.actor.gear.absorption_ticks(), 66);
        assert_eq!(points(&g), 8.);
        assert_eq!(
            to_value(&g.actor.gear).unwrap()["absorption"]["regular_ticks"],
            2400
        );
        g.actor.gear.armor = [310, 311, 312, 313].map(|id| stack(id, 1));
        g.actor.hurt(1, 0, true);
        assert!((points(&g) - 7.79).abs() < 0.001);
        g.wait(11);
        if spend {
            g.actor.hurt(4, 0, false);
            assert!((points(&g) - 3.79).abs() < 0.001);
        }
        g.reload();
        g.wait(54);
        assert_eq!(g.actor.gear.absorption_level(), 2);
        assert_eq!(g.actor.gear.absorption_ticks(), 1);
        g.reload();
        g.wait(1);
        assert_eq!(g.actor.gear.absorption_level(), 1);
        assert_eq!(g.actor.gear.absorption_ticks(), 2334);
        let expected = if spend { 3.79 } else { 4. };
        assert!((points(&g) - expected).abs() < 0.001);
        g.reload();
        g.press(1, Command::Eat);
        g.wait(32);
        assert_eq!(g.actor.gear.absorption_level(), 0);
        assert_eq!(g.actor.gear.absorption(), 0);
        assert_eq!(g.actor.pack.items.belt[1], stack(325, 1));
    }
}
