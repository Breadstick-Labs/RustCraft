//! Hit the actual block shape through the player, mob and dispenser flight paths.
use super::*;
use crate::enchant::{Enchantments, FLAME};

const START: Point = [5.5, 116.2, 7.5];
const VELOCITY: Point = [0., 0., -3.5];
const WATCH: [Point; 1] = [[7.5, 116., 6.5]];

fn flame_bow(life: &mut Life) {
    let id = life.launch_projectile(START, VELOCITY, 262, Some(3));
    let mut bow = Stack::one(261);
    let mut spells = Enchantments::default();
    spells.add(FLAME, 1);
    bow.enchant(spells);
    let arrow = life.entities.last_mut().unwrap();
    life.arrow_flights.entry(id).or_default().bow = arrows::flight::BowShot::capture(bow, arrow);
}

#[test]
fn flame_lights_only_the_first_dry_fixture_and_keeps_the_shaft_lodged() {
    for (before, after) in [
        (Block::FourCandle, Block::LitFourCandle),
        (Block::BlueCandleCake, Block::LitBlueCandleCake),
        (Block::WetRedCandle, Block::WetRedCandle),
        (Block::LitRedCandle, Block::LitRedCandle),
        (Block::Campfire.with_campfire_lit(false), Block::Campfire),
        (
            Block::SoulCampfire.with_campfire_lit(false),
            Block::SoulCampfire,
        ),
        (Block::WetCampfire, Block::WetCampfire),
    ] {
        let (mut life, mut w, _) = setup();
        life.rules.mob_griefing = false;
        w.set(5, 116, 4, before);
        w.set(5, 116, 3, Block::Tnt);
        flame_bow(&mut life);
        life.tick(&mut w, &WATCH);
        assert_eq!(at(&mut w, TARGET), after, "{before:?}");
        assert_eq!(life.lodged_arrows.len(), 1, "{before:?}");
        assert_eq!(life.lodged_arrows[0].support, TARGET);
        assert_eq!(w.get(5, 116, 3), Block::Tnt);
    }
}

#[test]
fn the_arrow_stops_or_cools_before_the_tnt_and_only_a_live_hit_starts_one_fuse() {
    for (obstacle, hot, primed) in [
        (Block::Air, true, true),
        (Block::Water, true, false),
        (Block::Glass, true, false),
        (Block::Air, false, false),
        (Block::Fire, false, true),
    ] {
        let (mut life, mut w, _) = setup();
        life.rules.mob_griefing = false;
        w.set(5, 116, 4, Block::Tnt);
        w.set(5, 116, 6, obstacle);
        if hot {
            flame_bow(&mut life);
        } else {
            life.launch_projectile(START, VELOCITY, 262, None);
        }
        life.tick(&mut w, &WATCH);
        assert_eq!(
            at(&mut w, TARGET),
            if primed { Block::Air } else { Block::Tnt },
            "{obstacle:?}"
        );
        assert!(
            life.machines
                .primed(life.time)
                .eq(primed.then_some((TARGET, 80)))
        );
        life.tick(&mut w, &WATCH);
        assert!(
            life.machines
                .primed(life.time)
                .eq(primed.then_some((TARGET, 79)))
        );
    }
}

#[test]
fn an_exposed_lead_knot_stops_a_hot_shaft_before_the_tnt() {
    let (mut life, mut w, _) = setup();
    w.set(5, 116, 4, Block::Tnt);
    w.set(5, 116, 6, Block::Fence);
    life.leads = serde_json::from_value(serde_json::json!([{
        "subject":{"Mob":99}, "holder":{"Fence":[5,116,6]},
        "last":[7.,116.,6.], "paid":true
    }]))
    .unwrap();
    flame_bow(&mut life);
    // Between the edge of the loop (5/16) and the post (6/16).
    life.entities.last_mut().unwrap().at = [5.34, 116.8125, 7.5];
    life.step_machines(&mut w, &WATCH);
    assert!(life.leads.is_empty());
    assert_eq!(at(&mut w, TARGET), Block::Tnt);
    assert_eq!(life.machines.primed(life.time).count(), 0);
    assert!(life.lodged_arrows.is_empty());
}

#[test]
fn mob_arrows_and_blaze_shots_can_light_candles_when_griefing_is_off() {
    for arrow in [true, false] {
        for allow in [false, true] {
            for (before, lit) in [
                (Block::BlueCandleCake, Block::LitBlueCandleCake),
                (Block::RedCandle, Block::LitRedCandle),
                (
                    Block::SoulCampfire.with_campfire_lit(false),
                    Block::SoulCampfire,
                ),
                (Block::UnstableTnt, Block::Air),
            ] {
                let (mut life, mut w, _) = setup();
                life.rules.mob_griefing = allow;
                life.rules.difficulty = Difficulty::Normal;
                w.set(5, 116, 4, before);
                if arrow {
                    life.entity(
                        START,
                        Body::Missile {
                            arrow,
                            velocity: VELOCITY,
                        },
                        1,
                    );
                    life.entities.last_mut().unwrap().form = Form::Arrow { fire_ticks: 100 };
                    life.arrow_flights.entry(life.next_id).or_default().source =
                        Some((99, Creature::Skeleton));
                } else {
                    life.entity(
                        START,
                        Body::Shot {
                            kind: ShotKind::SmallFireball,
                            velocity: VELOCITY,
                        },
                        1,
                    );
                    life.arrow_flights.entry(life.next_id).or_default().source =
                        Some((99, Creature::Blaze));
                }
                life.tick(&mut w, &WATCH);
                let expected = if allow || before.ignite_candle().is_some() {
                    lit
                } else {
                    before
                };
                assert_eq!(
                    at(&mut w, TARGET),
                    expected,
                    "{before:?} arrow={arrow} allow={allow}"
                );
                assert_eq!(
                    w.get(5, 116, 5) == Block::Fire,
                    !arrow && allow,
                    "{before:?}"
                );
            }
        }
    }
}

#[test]
fn a_fire_charge_lights_an_inset_wick_and_the_air_outside_the_candle_cell() {
    let (mut life, mut w, _) = setup();
    life.rules.mob_griefing = false;
    life.rules.difficulty = Difficulty::Peaceful;
    w.set(5, 116, 4, Block::RedCandle);
    life.entity(
        START,
        Body::Shot {
            kind: ShotKind::SmallFireball,
            velocity: VELOCITY,
        },
        1,
    );
    life.arrow_flights
        .entry(life.next_id)
        .or_default()
        .mechanical_fire = true;
    life.step_spells(&mut w, &[wildlife::Observer::at(WATCH[0])]);
    assert_eq!(at(&mut w, TARGET), Block::LitRedCandle);
    assert_eq!(w.get(5, 116, 5), Block::Fire);
}

#[test]
fn a_fire_charge_uses_the_near_face_without_loading_across_a_fence() {
    let (mut life, mut w, _) = setup();
    let outer = rustcraft_voxel::ChunkPos::at(16, 7);
    w.set(15, 116, 7, Block::Fence);
    w.unload(outer);
    life.entity(
        [14.25, 116.5, 7.5],
        Body::Shot {
            kind: ShotKind::SmallFireball,
            velocity: [2., 0., 0.],
        },
        1,
    );
    life.arrow_flights
        .entry(life.next_id)
        .or_default()
        .mechanical_fire = true;
    life.step_spells(&mut w, &[wildlife::Observer::at(WATCH[0])]);
    assert_eq!(w.get(15, 116, 7), Block::Fence);
    assert_eq!(w.get(14, 116, 7), Block::Fire);
    assert!(w.loaded(outer).is_none());
}
