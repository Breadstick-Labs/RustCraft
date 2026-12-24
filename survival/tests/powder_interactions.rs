//! Check loose and contained snow through the live controller and Tall saves.
use rustcraft_survival::{
    Stack,
    life::{Aim, Body, Command, Creature, Explorer, Life},
    placement,
};
use rustcraft_voxel::{
    Block::{self, *},
    Generator, World,
    player::{Player, contact},
};

fn scene() -> (World, Life) {
    let mut w = World::with_generator(64, Generator::Tall);
    for x in -17..=-15 {
        for z in -1..=1 {
            for y in -64..=-48 {
                w.set(x, y, z, if y == -64 { Stone } else { Air });
            }
        }
    }
    let mut life = Life::default();
    life.rules.spawn_animals = false;
    life.rules.spawn_monsters = false;
    (w, life)
}

fn reload(w: &mut World, life: &mut Life) {
    let mut bytes = Vec::new();
    w.snapshot().write_to(&mut bytes).unwrap();
    *w = World::from_bytes(&bytes).unwrap();
    *life = serde_json::from_slice(&serde_json::to_vec(life).unwrap()).unwrap();
}

#[test]
fn reloading_a_frozen_creature_preserves_the_next_damage_pulse() {
    let (mut w, mut life) = scene();
    for x in -17..=-15 {
        for z in -1..=1 {
            for y in -63..=-61 {
                w.set(
                    x,
                    y,
                    z,
                    if x == -16 && z == 0 {
                        PowderSnow
                    } else {
                        Stone
                    },
                );
            }
        }
    }
    let feet = [-15.5, -63., 0.5];
    let observer = [[-15.5, -63., 3.5]];
    life.entity(feet, Body::Creature(Creature::Cow), 10);
    for _ in 0..179 {
        life.tick(&mut w, &observer);
    }
    assert_eq!(life.entities[0].health, 10);
    let mut uninterrupted = life.clone();
    uninterrupted.tick(&mut w, &observer);
    assert_eq!(uninterrupted.entities[0].health, 9);
    reload(&mut w, &mut life);
    life.tick(&mut w, &observer);
    assert_eq!(life.entities[0].health, 9);
    for _ in 0..40 {
        life.tick(&mut w, &observer);
    }
    assert_eq!(life.entities[0].health, 8);
}

#[test]
fn saves_without_exposure_keep_the_old_shape_and_invalid_timers_are_rejected() {
    let mut saved = serde_json::to_value(Life::default()).unwrap();
    let old = saved["alchemy"].clone();
    assert!(old.is_object() && old.get("powder").is_none());
    assert!(serde_json::from_value::<Life>(saved.clone()).is_ok());
    let mut altered = old;
    altered["powder"] = serde_json::json!({"1": 1});
    saved["alchemy"] = altered.clone();
    assert!(serde_json::from_value::<Life>(saved.clone()).is_err());
    saved["alchemy"] = serde_json::json!(["projectile_contents", altered]);
    for timer in [0, 180, u16::MAX] {
        saved["alchemy"][1]["powder"]["1"] = timer.into();
        assert!(serde_json::from_value::<Life>(saved.clone()).is_err());
    }
}

fn use_at(
    w: &mut World,
    life: &mut Life,
    actor: &mut Explorer,
    player: &Player,
) -> Option<[i32; 3]> {
    let target = placement::target(w, player, actor.pack.items.belt[0]).unwrap();
    let aim = Aim {
        feet: player.feet,
        direction: player.forward().to_array(),
        slot: 0,
        hit: Some(target.hit),
        can_place: target.clear_of(player),
    };
    life.act_from(w, actor, aim, false, Some(Command::Use), Some(player))
        .changed
}

#[test]
fn bucket_rays_do_not_wrap_through_the_tall_floor_or_ceiling() {
    let (mut w, mut life) = scene();
    let mut a = Explorer::default();
    let mut p = Player::in_world(&w);
    p.pitch = -std::f32::consts::FRAC_PI_2;
    a.pack.items.belt[0] = Some(Stack::one(652));
    // The first two heights would alias if a Tall edit were narrowed to u16.
    let markers = [
        (-63, PowderCauldronOne),
        (193, PowderCauldronFull),
        (319, PowderCauldronTwo),
    ];
    for (y, marker) in markers {
        w.set(-16, y - 1, 0, Stone);
        p.relocate([-15.5, y as f32 + 1., 0.5]);
        let pos = [-16, y, 0];
        assert_eq!(use_at(&mut w, &mut life, &mut a, &p), Some(pos));
        assert_eq!(a.pack.items.belt[0], Some(Stack::one(325)));
        reload(&mut w, &mut life);
        assert_eq!(w.get(-16, y, 0), PowderSnow);
        assert_eq!(use_at(&mut w, &mut life, &mut a, &p), Some(pos));
        assert_eq!(a.pack.items.belt[0], Some(Stack::one(652)));
        assert_eq!(w.get(-16, y, 0), Air);
        w.set(-16, y, 0, marker);
    }
    reload(&mut w, &mut life);
    for (y, marker) in markers {
        assert_eq!(w.get(-16, y, 0), marker);
    }
    p.relocate([-15.5, 320., 0.5]);
    assert_eq!(use_at(&mut w, &mut life, &mut a, &p), None);
    assert_eq!(a.pack.items.belt[0], Some(Stack::one(652)));
    p.pitch = std::f32::consts::FRAC_PI_2;
    p.relocate([-15.5, -67., 0.5]);
    assert_eq!(use_at(&mut w, &mut life, &mut a, &p), None);
    assert_eq!(a.pack.items.belt[0], Some(Stack::one(652)));
    assert_eq!(w.get(-16, -64, 0), Stone);
    assert_eq!(w.get(-16, 319, 0), PowderCauldronTwo);
}

#[test]
fn a_powder_basin_only_fills_bottles_after_fire_turns_the_snow_to_water() {
    let (mut w, mut life) = scene();
    let mut a = Explorer::default();
    let mut p = Player::in_world(&w);
    p.pitch = -std::f32::consts::FRAC_PI_2;
    p.relocate([-15.5, -62., 0.5]);
    for level in 1..=3 {
        let basin = Block::powder_cauldron(level);
        w.set(-16, -63, 0, basin);
        assert_eq!(placement::pick(basin), Some(Stack::one(380)));
        a.pack.items.belt[0] = Some(Stack::one(374));
        assert_eq!(use_at(&mut w, &mut life, &mut a, &p), None);
        assert_eq!(a.pack.items.belt[0], Some(Stack::one(374)));
        assert_eq!(w.get(-16, -63, 0), basin);
        let inside = [-15.5, -62.6875, 0.5];
        let surface = [-15.5, inside[1] + 3. * f32::from(level) / 16., 0.5];
        assert_eq!(contact(&mut w, surface).cauldron_powder, 0);
        assert_eq!(contact(&mut w, inside).cauldron_powder, level);
        a.vitals.fire_ticks = 20;
        life.tick_actor(&mut w, &mut a, inside, false);
        assert_eq!(a.vitals.fire_ticks, 0);
        reload(&mut w, &mut life);
        assert_eq!(w.get(-16, -63, 0), Block::cauldron(level - 1));
        let changed = use_at(&mut w, &mut life, &mut a, &p);
        assert_eq!(changed, (level > 1).then_some([-16, -63, 0]));
        assert_eq!(
            a.pack.items.belt[0],
            Some(Stack::one(if level > 1 { 373 } else { 374 }))
        );
        assert_eq!(w.get(-16, -63, 0), Block::cauldron(level.saturating_sub(2)));
    }
}

#[test]
fn leather_boots_only_support_loose_powder_and_only_on_short_landings() {
    for (block, start, gear, expected_y, safe) in [
        (PowderSnow, -61., 301, -62., true),
        (PowderSnow, -61., 298, -63., true),
        (PowderSnow, -52., 301, -63., true),
        (PowderCauldronFull, -61., 301, -62.6875, true),
        (PowderCauldronFull, -52., 301, -62.6875, false),
    ] {
        let (mut w, mut life) = scene();
        w.set(-16, -63, 0, block);
        let mut p = Player::in_world(&w);
        p.relocate([-15.5, start, 0.5]);
        let mut a = Explorer::default();
        a.gear.armor[usize::from(gear - 298)] = Some(Stack::one(gear));
        a.vitals.food = 12;
        for _ in 0..45 {
            for _ in 0..3 {
                a.move_player(&mut w, &mut p, [0.; 2], false, false, false);
            }
            life.tick_avatar(&mut w, &mut a, &mut p, false);
        }
        assert!(p.grounded());
        assert_eq!(p.feet[1], expected_y, "{block:?} {start} {gear}");
        assert_eq!(a.vitals.health == 20, safe, "{block:?} {start} {gear}");
        assert_eq!(a.gear.frost(), 0);
    }
}

#[test]
fn descending_fluids_wash_away_powder_without_producing_a_free_bucket() {
    for (source, delay) in [(Water, 5), (Lava, 30)] {
        let (mut w, mut life) = scene();
        w.set(-16, -63, 0, PowderSnow);
        assert!(life.change(&mut w, [-16, -62, 0], source));
        for _ in 1..delay {
            life.tick(&mut w, &[[-15.5, -63., 1.5]]);
        }
        assert_eq!(w.get(-16, -63, 0), PowderSnow);
        reload(&mut w, &mut life);
        life.tick(&mut w, &[[-15.5, -63., 1.5]]);
        let flow = w.get(-16, -63, 0);
        assert!(flow.is_fluid());
        assert_eq!(flow.is_water(), source == Water);
        assert!(
            !life
                .entities
                .iter()
                .any(|e| matches!(e.body, Body::Drop(_)))
        );
    }
}
