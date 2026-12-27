use super::*;
use rustcraft_survival::{
    encounter::RaidView,
    fish::{COOKED_SALMON, RAW_SALMON},
};

fn fishing_post() -> Game {
    let mut g = Game::new(39);
    g.world.set(9, 116, 6, Block::BarrelDown);
    g.life
        .entity([8.5, 116., 6.5], Body::Creature(Creature::Villager), 20);
    g.player.pitch = -0.3;
    g
}

#[test]
fn apprentice_refuses_five_salmon_then_cooks_six() {
    const STRING: u16 = 287;
    const EMERALD: u16 = 388;
    let mut g = fishing_post();
    // The first resident buys string. Leave the second sale slot free
    // for the earnings and the sixth fish on the ground until pickup.
    g.actor.pack.items.belt[..4].copy_from_slice(&[
        stack(STRING, 60),
        None,
        stack(STRING, 40),
        stack(RAW_SALMON, 5),
    ]);
    g.life.drop_stack(g.player.feet, Stack::one(RAW_SALMON));
    let sale = |g: &mut Game| {
        let resident = g
            .life
            .villager_target(&mut g.world, &g.player, None)
            .unwrap();
        let view =
            g.life
                .village_view(g.player.feet, g.actor.owner, &g.life.visible(g.player.feet));
        assert!(view.valid());
        view.market_offer(resident, 1, g.actor.pack.items.belt[1])
    };
    g.wait(1);
    for slot in [0, 0, 0, 2] {
        g.press(slot, Command::Use);
    }
    assert_eq!(g.actor.pack.items.belt[1], stack(EMERALD, 4));
    assert_eq!(sale(&mut g), None);
    g.press(2, Command::Use);
    assert_eq!(g.actor.journal.used[&STRING], 5);
    let order = sale(&mut g).unwrap();
    assert!(!order.sold_out);
    assert_eq!(order.cost, Stack::one(EMERALD));
    assert_eq!(order.ingredient, stack(RAW_SALMON, 6));
    assert_eq!(Some(order.goods), stack(COOKED_SALMON, 6));

    let before = g.actor.pack.items.clone();
    let used = g.actor.journal.used.clone();
    assert_eq!(before.belt[1], stack(EMERALD, 5));
    assert_eq!(before.belt[3], stack(RAW_SALMON, 5));
    g.press(1, Command::Use);
    assert_eq!(g.actor.pack.items, before);
    assert_eq!(g.actor.journal.used, used);

    g.reload();
    assert_eq!(g.world.get(9, 116, 6), Block::BarrelDown);
    g.wait(3); // The loose salmon becomes collectible on tick ten.
    g.inventory(&[None, stack(EMERALD, 5), None, stack(RAW_SALMON, 6)]);
    assert_eq!(sale(&mut g), Some(order));
    g.press(1, Command::Use);
    g.inventory(&[stack(COOKED_SALMON, 6), stack(EMERALD, 4)]);
    g.reload();
    g.inventory(&[stack(COOKED_SALMON, 6), stack(EMERALD, 4)]);
    assert_eq!(g.actor.journal.used[&EMERALD], 1);
    assert_eq!(g.actor.journal.used[&RAW_SALMON], 1);
}

#[test]
fn last_chance_milk_before_raid_admission() {
    const MILK: u16 = 335;
    const BOTTLE: u16 = 677;
    let meter = |g: &Game| {
        g.life
            .encounter_view(&g.world, g.player.feet, &g.actor)
            .raid
    };
    for finish in [false, true] {
        let mut g = fishing_post();
        g.life.rules.spawn_monsters = true;
        g.actor.pack.items.belt[0] = Some(Stack {
            meta: 3,
            ..Stack::one(BOTTLE)
        });
        g.actor.pack.items.belt[1] = stack(MILK, 1);
        g.press(0, Command::Eat);
        g.wait(32);
        assert_eq!(g.notice(), Some(Feedback::FinishedBottle));
        assert_eq!(g.life.viewer_effects(&g.actor).bad_omen, Some((4, 120_000)));
        g.inventory(&[None, stack(MILK, 1)]);
        // The claimed post turns Bad Omen into a 600-tick raid countdown.
        g.wait(1);
        assert_eq!(g.life.viewer_effects(&g.actor).bad_omen, None);
        g.wait(566);
        g.press(1, Command::Eat);
        g.wait(30);
        assert!(g.actor.interaction.eating());
        if finish {
            g.wait(1);
        } else {
            g.press(1, Command::EndMeal);
        }
        g.wait(1);
        // Both paths have spent 599 ticks. Only the uninterrupted drink
        // can cancel admission before the next world step.
        assert!(!g.actor.interaction.eating());
        if finish {
            assert_eq!(g.notice(), Some(Feedback::Drank));
        }
        let expected = [None, stack(if finish { 325 } else { MILK }, 1)];
        g.inventory(&expected);
        assert_eq!(meter(&g), None);
        g.reload();
        assert_eq!(g.world.get(9, 116, 6), Block::BarrelDown);
        assert_eq!(meter(&g), None);
        g.wait(1);
        assert_eq!(meter(&g), (!finish).then_some(RaidView::Ongoing(0)));
        g.wait(1);
        if finish {
            assert_eq!(meter(&g), None);
        } else {
            assert!(matches!(meter(&g), Some(RaidView::Ongoing(n)) if n > 0));
        }
        g.inventory(&expected);
        assert_eq!(g.actor.journal.used[&BOTTLE], 1);
        assert_eq!(
            g.actor.journal.used.get(&MILK).copied().unwrap_or_default(),
            u32::from(finish)
        );
    }
}
