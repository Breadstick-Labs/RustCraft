use super::*;
use crate::alchemy::Dose;
use rustcraft_voxel::{Block, structures::preview};
use serde_json::{from_value, json, to_value};

fn reload(a: &Explorer) -> Explorer {
    from_value(to_value(a).unwrap()).unwrap()
}

#[test]
fn tours_are_disjoint_save_all_distinct_stops_and_pay_once() {
    let mut a = Explorer::default();
    for &h in Habitat::ALL {
        let count = SURFACE.iter().chain(NETHER).filter(|&&it| it == h).count();
        assert_eq!(
            count,
            usize::from(!matches!(
                h,
                Habitat::TheEnd
                    | Habitat::EndHighlands
                    | Habitat::EndMidlands
                    | Habitat::EndBarrens
                    | Habitat::SmallEndIslands
                    | Habitat::TheVoid
            )),
            "{h:?}"
        );
    }
    for (goal, route) in [(Goal::OverworldTour, SURFACE), (Goal::NetherTour, NETHER)] {
        for (i, &habitat) in route.iter().rev().enumerate() {
            assert!(!a.journal.has(goal));
            a.visit(habitat);
            a = reload(&a);
            a.visit(habitat);
            assert_eq!(a.journal.count(goal), i as u32 + 1);
        }
        assert!(a.journal.has(goal));
    }
    let mut expected = Explorer::default();
    expected.gear.gain(1000);
    assert_eq!(
        (a.gear.levels, a.gear.progress),
        (expected.gear.levels, expected.gear.progress)
    );
}

#[test]
fn real_sites_use_all_three_axes_and_the_player_clock_without_loading_columns() {
    let life = Life::default();
    for (kind, goal) in [
        (Kind::Stronghold, Goal::Stronghold),
        (Kind::TrialChambers, Goal::TrialChambers),
        (Kind::NetherFortress, Goal::Fortress),
        (Kind::BastionRemnant, Goal::Bastion),
        (Kind::EndCity, Goal::EndCity),
    ] {
        let site = preview(kind);
        let w = World::with_generator(site.seed, kind.generator());
        let start = w.loaded_count();
        let [x, y, z] = site.origin.map(|v| v as f32 + 0.5);
        let mut a = Explorer::default();
        a.journal.ticks = 19;
        life.explore(&w, &mut a, [x, y, z], Descent::default(), None);
        assert!(!a.journal.has(goal));
        a.journal.ticks += 1;
        for feet in [
            [x, y + 64., z],
            [x + site.radius as f32 + 1., y, z],
            [x, y - 64., z],
        ] {
            life.explore(&w, &mut a, feet, Descent::default(), None);
            assert!(!a.journal.has(goal), "{kind:?} {feet:?}");
        }
        life.explore(&w, &mut a, [x, y, z], Descent::default(), None);
        assert!(a.journal.has(goal), "{kind:?}");
        assert_eq!(w.loaded_count(), start);
    }
}

#[test]
fn a_honey_slide_is_caught_between_avatar_ticks_and_is_distinct_from_a_landing() {
    // Honey faces are inset by 1/16. A body overlapping the footprint
    // lands on top, while one just touching the side slides.
    for (x, slides) in [
        (8.0625 - 0.29, true),
        (8.9375 + 0.29, true),
        (7.8, false),
        (8.5, false),
        (9.3, false),
    ] {
        let mut w = World::new(32);
        for y in 112..=117 {
            w.set(8, y, 8, Block::HoneyBlock);
        }
        let mut l = Life {
            time: 40,
            ..Default::default()
        };
        let mut a = Explorer::default();
        let mut p = Player::new(32);
        p.relocate([x, 126., 8.5]);
        for _ in 0..20 {
            p.step(&mut w, Default::default(), false, 0.05);
        }
        if slides {
            let mut earlier = p;
            l.time = 39;
            l.tick_avatar(&mut w, &mut a, &mut earlier, true);
            assert!(!a.journal.has(Goal::HoneySlide));
            l.time = 40;
        }
        l.tick_avatar(&mut w, &mut a, &mut p, true);
        assert_eq!(a.journal.has(Goal::HoneySlide), slides, "{x}");
        assert!(!p.take_descent().honey_slide);
    }
}

#[test]
fn powder_requires_the_surface_and_equipped_leather_boots() {
    let mut w = World::new(77);
    w.set(0, 115, 0, Block::PowderSnow);
    let life = Life::default();
    let mut a = Explorer::default();
    a.pack.items.belt[0] = Some(crate::Stack::one(301));
    life.explore(&w, &mut a, [0.5, 116., 0.5], Descent::default(), None);
    assert!(!a.journal.has(Goal::PowderWalk));
    a.gear.armor[3] = a.pack.items.belt[0].take();
    life.explore(&w, &mut a, [0.5, 117., 0.5], Descent::default(), None);
    assert!(!a.journal.has(Goal::PowderWalk));
    life.explore(&w, &mut a, [0.5, 116., 0.5], Descent::default(), None);
    assert!(a.journal.has(Goal::PowderWalk));
}

#[test]
fn powder_walk_needs_ground_contact_and_uses_the_closest_support() {
    use rustcraft_voxel::player::Motion;

    let mut w = World::new(77);
    w.set(0, 115, 0, Block::PowderSnow);
    let mut life = Life::default();
    for (x, y, beside, grounded, expected) in [
        (0.5, 115.5, Block::Air, false, false),
        (0.5, 116., Block::Air, false, false),
        (1.1, 116., Block::Stone, true, false),
        (1.0, 116., Block::Stone, true, false),
        (0.9, 116., Block::Stone, true, true),
        (1.1, 116., Block::Air, true, true),
    ] {
        w.set(1, 115, 0, beside);
        let mut p = Player::new(77);
        p.relocate([x, y, 0.5]);
        if grounded {
            p.step_with_motion(
                &mut w,
                Default::default(),
                false,
                0.05,
                Motion {
                    leather_boots: true,
                    ..Default::default()
                },
            );
        }
        assert_eq!(p.grounded(), grounded);
        let mut a = Explorer::default();
        a.gear.armor[3] = Some(crate::Stack::one(301));
        a.journal.ticks = 19;
        life.tick_avatar(&mut w, &mut a, &mut p, false);
        assert_eq!(
            a.journal.has(Goal::PowderWalk),
            expected,
            "{x} {y} {beside:?}"
        );
    }
}

#[test]
fn gateway_contact_includes_the_body_and_a_sweep_between_ticks() {
    let mut w = World::with_generator(70, Generator::End);
    w.set(0, 115, 0, Block::EndGateway);
    let mut life = Life::default();
    for (feet, expected) in [
        ([1.5, 115., 0.5], false),
        ([1.15, 115., 0.5], true),
        ([0.5, 113., 0.5], false),
        ([0.5, 114., 0.5], true),
    ] {
        let mut a = Explorer::default();
        life.tick_actor(&mut w, &mut a, feet, false);
        assert_eq!(a.journal.has(Goal::Gateway), expected, "{feet:?}");
    }
    let mut a = Explorer::default();
    let mut p = Player::new(70);
    p.relocate([-0.5, 115., 0.5]);
    p.knockback(&mut w, [2., 0., 0.].into());
    assert!(p.feet[0] > 1.4);
    life.tick_avatar(&mut w, &mut a, &mut p, true);
    assert!(a.journal.has(Goal::Gateway));
    assert!(!p.take_descent().gateway);
}

#[test]
fn levitation_is_one_continuous_effect_and_lava_one_continuous_mount() {
    let w = World::new(7);
    let life = Life::default();
    let mut a = Explorer::default();
    a.journal.ticks = 7;
    for (y, active, done) in [
        (10., true, false),
        (40., false, false),
        (60., true, false),
        (109.99, true, false),
        (110., true, true),
    ] {
        if active {
            a.levitate(200);
        } else {
            a.gear.effects.clear();
        }
        life.explore(&w, &mut a, [0., y, 0.], Descent::default(), None);
        assert_eq!(a.journal.has(Goal::Levitate), done);
        a.gear.assert_xp(if done { 50 } else { 0 });
        a.reset_fall();
        a = reload(&a);
    }
    for (mount, x, z, done) in [
        (Some(1), -50., 0., false),
        (None, -20., 0., false),
        (Some(1), 0., 0., false),
        (Some(2), 55., 0., false),
        (Some(2), 85., 39.99, false),
        (Some(2), 85., 40., true),
    ] {
        a.ride_lava(mount, [x, x * 2., z]);
        assert_eq!(a.journal.has(Goal::StriderLava), done);
        a = reload(&a);
    }
}

#[test]
fn fall_needs_both_height_bounds_full_distance_and_a_living_finish() {
    for (top, end, wet, done) in [
        (318., -62., true, false),
        (321., -58., true, false),
        (319., -59., true, false),
        (319., -60., true, true),
        (320., -59., true, true),
        (320., -60., false, false),
    ] {
        let mut a = Explorer {
            last_height: Some(top),
            ..Default::default()
        };
        let mut level = World::with_generator(4, Generator::Fields);
        for y in -64..=-56 {
            level.set(
                0,
                y,
                0,
                if y == end as i32 && wet {
                    Block::Water
                } else if y < end as i32 {
                    Block::Stone
                } else {
                    Block::Air
                },
            );
        }
        Life::default().tick_survival(
            &mut level,
            &mut a,
            [0.5, end, 0.5],
            Descent {
                interrupted: wet,
                wet,
                ..Default::default()
            },
            true,
        );
        assert_eq!(a.journal.has(Goal::HighFall), done, "{top} {end} {wet}");
    }
}

#[test]
fn a_creative_landing_counts_only_after_a_real_fall_on_foot() {
    let p = Player::from_pose([0.5, -61., 0.5], 0., 0., 0);
    for flying in [false, true] {
        let mut a = Explorer {
            mode: crate::progress::Mode::Creative,
            flying,
            last_height: Some(320.),
            ..Default::default()
        };
        a.creative_fall(
            Some(&p),
            Descent {
                touchdown: Some((-61., false)),
                ..Default::default()
            },
        );
        assert_eq!(a.journal.has(Goal::HighFall), !flying);
        assert_eq!(a.vitals.health, 20);
        assert_eq!(a.last_height, None);
    }
}

#[test]
fn wind_launch_is_measured_at_the_start_of_descent() {
    let mut life = Life::default();
    let mut w = World::new(4);
    for (launch, height, done) in [
        (None, 8., false),
        (Some(110.), 7.09, false),
        (Some(110.), 7.1, true),
    ] {
        let mut a = Explorer {
            last_height: Some(110.),
            ..Default::default()
        };
        a.launched(launch);
        life.tick_survival(
            &mut w,
            &mut a,
            [0.5, 110. + height, 0.5],
            Descent::default(),
            false,
        );
        assert!(!a.journal.has(Goal::WindJump));
        life.tick_survival(
            &mut w,
            &mut a,
            [0.5, 109.9 + height, 0.5],
            Descent::default(),
            true,
        );
        assert_eq!(a.journal.has(Goal::WindJump), done);
    }
}

#[test]
fn a_short_charge_cannot_claim_a_second_ascent_even_across_a_reload() {
    let mut life = Life::default();
    let mut w = World::new(4);
    for save in [false, true] {
        let mut a = Explorer {
            last_height: Some(110.),
            ..Default::default()
        };
        a.launched(Some(110.));
        for y in [112., 111.9] {
            life.tick_actor(&mut w, &mut a, [0.5, y, 0.5], true);
        }
        assert!(!a.journal.has(Goal::WindJump));
        if save {
            a = reload(&a);
        }
        for y in [115., 117.2, 117.] {
            life.tick_actor(&mut w, &mut a, [0.5, y, 0.5], true);
        }
        assert!(!a.journal.has(Goal::WindJump));
        assert_eq!(a.wind_height, Some(110.), "landing protection persists");
    }
}

fn grant(actor: &mut Explorer, effect: Effect) {
    actor.apply(Dose {
        effect,
        ticks: 100,
        amplifier: 0,
        splash: false,
    });
}

fn all_potions(l: &Life) -> Explorer {
    use Effect::*;
    let mut a = Explorer::default();
    for effect in [
        Strength,
        NightVision,
        Regeneration,
        Poison,
        WaterBreathing,
        JumpBoost,
        Invisibility,
        Slowness,
        FireResistance,
        SlowFalling,
        Freezing,
        Infested,
        Oozing,
        Weaving,
        WindCharged,
        Resistance,
        Speed,
        Weakness,
    ] {
        assert!(!a.journal.has(Goal::AllPotions));
        grant(&mut a, effect);
        l.effect_goals(&mut a);
    }
    assert!(a.journal.has(Goal::AllPotions));
    a
}

#[test]
fn a_single_world_effect_rechecks_a_revoked_potion_challenge() {
    let base = all_potions(&Life::default());
    for source in 0..7 {
        let mut l = Life::default();
        let mut a = reload(&base);
        let owner = a.owner;
        assert!(a.journal.revoke(Goal::AllPotions, None));
        l.effect_goals(&mut a);
        assert!(!a.journal.has(Goal::AllPotions));
        let drink = |l: &mut Life, a: &mut Explorer| {
            a.pack.items.belt[0] = Some(crate::Stack::one(677));
            l.drink_omen(
                a,
                crate::life::Aim {
                    feet: [0., 100., 0.],
                    direction: [0., 0., -1.],
                    slot: 0,
                    hit: None,
                    can_place: false,
                },
            );
        };
        match source {
            0 => drink(&mut l, &mut a),
            1 => l.flowers.players.expose(owner, 0, 40),
            2 => l.flowers.struck_players.expose(owner, 0, 40),
            3 => l.flowers.skull_players.expose(owner, 0, 40),
            _ => {
                let mut relics = to_value(&l.relics).unwrap();
                let (key, value) = match source {
                    4 => (
                        "omens",
                        json!({"bad_until":[0,0,0,0,0],"trial_until":90000}),
                    ),
                    5 => (
                        "raid_omens",
                        json!({"entry":[0,64,0],"amplifier":1,"remaining":200}),
                    ),
                    _ => ("heroes", json!([800, 0, 0, 0, 0])),
                };
                relics[key] = json!({"0":value});
                l.relics = from_value(relics).unwrap();
            }
        }
        l.effect_goals(&mut a);
        assert!(a.journal.has(Goal::AllPotions), "source {source}");
        assert!(!a.journal.has(Goal::AllEffects));
        if source == 0 {
            assert!(a.journal.revoke(Goal::AllPotions, None));
            l.time += 1;
            l.effect_goals(&mut a);
            assert!(!a.journal.has(Goal::AllPotions));
            // A one-tick refresh above 65535 must survive the checkpoint.
            a = reload(&a);
            drink(&mut l, &mut a);
            l.effect_goals(&mut a);
            assert!(a.journal.has(Goal::AllPotions));
        }
    }
}

#[test]
fn simultaneous_effects_include_independent_player_and_world_timers() {
    use Effect::*;
    let mut l = Life::default();
    let mut a = all_potions(&l);
    a.gear.effects.retain(|d| d.effect != NightVision);
    for effect in [
        Glowing,
        Hunger,
        Nausea,
        Wither,
        Haste,
        ConduitPower,
        Levitation,
        DolphinsGrace,
    ] {
        grant(&mut a, effect);
    }
    a.gear.golden_hearts(false);
    l.relics = from_value(json!({
        "waves":[],"claims":[],"vaults":[],
        "omens":{"0":{"bad_until":[0,0,80,0,0],"trial_until":50}},
        "raid_omens":{"0":{"entry":[0,64,0],"amplifier":1,"remaining":200}},
        "heroes":{"0":[800,0,0,0,0]}
    }))
    .unwrap();
    l.afflictions =
        from_value(json!({"0":{"dim":100,"tired":100,"blind":100,"shield":0}})).unwrap();
    l.shell_breath.insert(a.owner, 10);
    assert!(a.gear.active(NightVision).is_some());
    l.effect_goals(&mut a);
    assert!(
        !a.journal.has(Goal::AllEffects),
        "conduit bonuses do not replace a potion"
    );
    grant(&mut a, NightVision);
    l.time = 10;
    l.effect_goals(&mut a);
    assert!(!a.journal.has(Goal::AllEffects), "expired shell breath");
    l.shell_breath.insert(a.owner, 11);
    // Stew uses a gear dose. Rose contact, a Wither skeleton strike and
    // a Wither skull have separate clocks belonging to the same player.
    for source in 0..3 {
        let mut level: Life = from_value(to_value(&l).unwrap()).unwrap();
        let mut actor = reload(&a);
        actor.gear.effects.retain(|d| d.effect != Wither);
        let timer = |life: &mut Life, owner, duration| {
            match source {
                0 => &mut life.flowers.players,
                1 => &mut life.flowers.struck_players,
                _ => &mut life.flowers.skull_players,
            }
            .expose(owner, 0, duration)
        };
        timer(&mut level, actor.owner, 10);
        timer(&mut level, 61, 11);
        level.effect_goals(&mut actor);
        assert!(
            !actor.journal.has(Goal::AllEffects),
            "expired source {source}"
        );
        timer(&mut level, actor.owner, 11);
        // The first tame changes the ID used to look up all world timers.
        level.assign_solo_owner(60);
        // The end of the shared tick also checks for late guest events.
        level.assign_solo_owner(60);
        level.effect_goals(&mut actor);
        assert!(!actor.journal.has(Goal::AllEffects));
        actor.owner = 60;
        level.effect_goals(&mut actor);
        assert!(
            actor.journal.has(Goal::AllEffects),
            "active source {source}"
        );
    }
    l.effect_goals(&mut a);
    assert!(a.journal.has(Goal::AllEffects));
    l.effect_goals(&mut a);
    let mut expected = Explorer::default();
    expected.gear.gain(1100);
    assert_eq!(
        (a.gear.levels, a.gear.progress),
        (expected.gear.levels, expected.gear.progress)
    );

    // Revoking only the potion challenge keeps the larger effect award.
    // Drinking the missing potion again must still count and pay just 100.
    assert!(a.journal.revoke(Goal::AllPotions, None));
    a = reload(&a);
    l.effect_goals(&mut a);
    assert!(!a.journal.has(Goal::AllPotions));
    crate::alchemy::age_effects(&mut a.gear.effects);
    l.effect_goals(&mut a);
    assert!(!a.journal.has(Goal::AllPotions));
    a.gear.effects.retain(|d| d.effect != NightVision);
    l.effect_goals(&mut a);
    assert!(!a.journal.has(Goal::AllPotions));
    grant(&mut a, NightVision);
    l.effect_goals(&mut a);
    assert!(a.journal.has(Goal::AllPotions));
    assert!(a.journal.has(Goal::AllEffects));
    expected.gear.gain(100);
    assert_eq!(
        (a.gear.levels, a.gear.progress),
        (expected.gear.levels, expected.gear.progress)
    );

    assert!(a.journal.revoke(Goal::AllEffects, None));
    a = reload(&a);
    l.effect_goals(&mut a);
    grant(&mut a, NightVision); // Unchanged duration and amplifier.
    l.effect_goals(&mut a);
    assert!(!a.journal.has(Goal::AllEffects));
    grant(&mut a, Strength); // Refresh the dose that aged by one tick.
    l.effect_goals(&mut a);
    assert!(a.journal.has(Goal::AllEffects));
    expected.gear.gain(1000);
    l.effect_goals(&mut a);
    assert_eq!(
        (a.gear.levels, a.gear.progress),
        (expected.gear.levels, expected.gear.progress)
    );
}
