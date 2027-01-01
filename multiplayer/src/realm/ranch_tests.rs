use super::*;
use rustcraft_survival::{
    Stack,
    life::{ActionSound, Body, Creature},
    progress::Mode,
};
use rustcraft_voxel::Block;

mod allay;
mod armadillo;
mod armor;
mod barter;
mod bastion;
mod cadence;
mod camel;
mod cats;
mod caves;
mod copper;
mod copper_plate;
mod cubes;
mod cure_job;
mod deck;
mod endermen;
mod endermites;
mod flight;
mod fortress;
mod foxes;
mod harness;
mod hearts;
mod mounted_loot;
mod ocean;
mod pandas;
mod parrots;
mod phantoms;
mod piglets;
mod polar;
mod silverfish;
mod sniffer;
mod spiders;
mod strider;
mod sulfur;
mod tether;
mod trader_drink;
mod village_guard;
mod voices;
mod wither;
mod worn_trim;

const FIRST: Id = [1; 32];
const SECOND: Id = [2; 32];
const BEHIND: [i32; 3] = [0, 116, -3];

fn join(game: &mut Realm) -> Result<[(Id, Baseline); 2]> {
    Ok([
        (FIRST, game.join(FIRST, "Farmer".into(), 2)?.1),
        (SECOND, game.join(SECOND, "Visitor".into(), 2)?.1),
    ])
}

fn pen(game: &mut Realm, species: Creature, behind: Block) -> u64 {
    for id in [FIRST, SECOND] {
        game.online
            .get_mut(&id)
            .unwrap()
            .player
            .relocate([0.5, 116., 0.5]);
    }
    let layer = game.layers.get_mut(&Dimension::Overworld).unwrap();
    let (life, w) = (&mut layer.life, &mut layer.world);
    life.rules.spawn_animals = false;
    life.rules.spawn_monsters = false;
    for x in -2..=2 {
        for z in -4..=1 {
            w.set(x, 115, z, Block::Stone);
            for y in 116..=120 {
                w.set(x, y, z, Block::Air);
            }
        }
    }
    life.change(w, BEHIND, behind);
    life.machines.edit(w, BEHIND, [0., 0., -1.], [0, -1, 0]);
    let sheep = species == Creature::Sheep;
    life.entity(
        [0.5, 116., -1.5],
        Body::Creature(species),
        if sheep { 8 } else { 10 },
    );
    life.entities.last().unwrap().id
}

fn press(game: &mut Realm, id: &Id, cmd: Command) -> Result<()> {
    game.input(
        id,
        Input {
            pitch: -0.4,
            command: Some(cmd),
            ..Default::default()
        },
    )
}

fn frame(game: &Realm, id: &Id, baseline: &mut Baseline) -> Result<Frame> {
    let f = game.frame(id, baseline)?;
    Ok(postcard::from_bytes(&postcard::to_allocvec(&f)?)?)
}

#[test]
fn a_group_achievement_grant_checks_every_target_before_paying_anyone() -> Result<()> {
    use rustcraft_survival::life::{AchievementEdit, AchievementSelection};
    let dir = tempfile::tempdir()?;
    let mut game = Realm::open(dir.path(), "Awards", None)?;
    join(&mut game)?;
    let change = AchievementEdit {
        grant: true,
        selection: AchievementSelection::Everything,
    };
    let before = game.explorers[&FIRST].journal.completed();
    game.explorers.get_mut(&SECOND).unwrap().vitals.health = 0;
    let denied = game
        .edit_achievements(&[FIRST, SECOND], change)
        .unwrap_err();
    assert!(denied.to_string().contains("respawn"));
    assert_eq!(game.explorers[&FIRST].journal.completed(), before);
    assert_eq!(game.explorers[&FIRST].gear.levels, 0);
    assert!(game.edit_achievements(&[FIRST, [3; 32]], change).is_err());
    assert_eq!(game.explorers[&FIRST].journal.completed(), before);
    Ok(())
}

#[test]
fn a_held_spyglass_uses_the_hosts_ray_on_later_look_samples() -> Result<()> {
    use super::rest_tests::received;
    use rustcraft_survival::progress::Goal;
    let dir = tempfile::tempdir()?;
    let mut game = Realm::open(dir.path(), "Lookout", None)?;
    let [(_, mut viewer), (_, mut bystander)] = join(&mut game)?;
    pen(&mut game, Creature::Ghast, Block::Air);
    game.online
        .get_mut(&SECOND)
        .unwrap()
        .player
        .relocate([2.5, 116., 0.5]);
    let layer = game.layers.get_mut(&Dimension::Overworld).unwrap();
    layer.life.entities.last_mut().unwrap().at[2] = -11.5;
    for z in -13..=-3 {
        for y in 116..=120 {
            layer.world.set(0, y, z, Block::Air);
        }
    }
    game.explorers.get_mut(&FIRST).unwrap().pack.items.belt[0] = Some(Stack::one(840));
    // On the release tick the target comes into view too late. The next
    // press stays active when the viewer turns without sending another Use.
    for (away, command, earns) in [
        (false, None, false),
        (true, Some(Command::Use), false),
        (false, Some(Command::ReleaseWeapon), false),
        (false, None, false),
        (true, Some(Command::Use), false),
        (false, None, true),
    ] {
        let input = Input {
            yaw: if away { std::f32::consts::PI } else { 0. },
            command,
            ..Default::default()
        };
        game.input(
            &FIRST,
            postcard::from_bytes(&postcard::to_allocvec(&input)?)?,
        )?;
        // Holding a button with an empty hand never identifies an entity.
        game.input(
            &SECOND,
            Input {
                command: Some(Command::Use),
                ..Default::default()
            },
        )?;
        game.step();
        let view = received(&game, &FIRST, &mut viewer)?;
        let other = received(&game, &SECOND, &mut bystander)?;
        assert_eq!(view.explorer.journal.has(Goal::SpyGhast), earns);
        assert!(!other.explorer.journal.has(Goal::SpyGhast));
    }
    Ok(())
}

#[test]
fn breeding_credit_reaches_the_feeder_in_the_end_on_the_birth_tick() -> Result<()> {
    farm_trip(true)?;
    farm_trip(false)
}

fn farm_trip(connected: bool) -> Result<()> {
    use rustcraft_survival::progress::Goal;
    let dir = tempfile::tempdir()?;
    let mut game = Realm::open(dir.path(), "Home farm", None)?;
    game.mode = Mode::Survival;
    let [(_, mut farmer), (_, mut visitor)] = join(&mut game)?;
    pen(&mut game, Creature::Cow, Block::Air);
    for x in [0.5, 2.] {
        if x > 1. {
            game.layers
                .get_mut(&Dimension::Overworld)
                .unwrap()
                .life
                .entity([x, 116., -1.5], Body::Creature(Creature::Cow), 10);
            game.online
                .get_mut(&FIRST)
                .unwrap()
                .player
                .relocate([x, 116., 0.5]);
        }
        game.explorers.get_mut(&FIRST).unwrap().pack.items.belt[0] = Some(Stack::one(296));
        press(&mut game, &FIRST, Command::Use)?;
        game.step();
        assert!(game.explorers[&FIRST].pack.items.belt[0].is_none());
    }
    game.layers
        .get_mut(&Dimension::Overworld)
        .unwrap()
        .world
        .set(-2, 116, 0, Block::EndPortal);
    game.online
        .get_mut(&FIRST)
        .unwrap()
        .player
        .relocate([-1.5, 116., 0.5]);
    game.step();
    assert_eq!(game.explorers[&FIRST].journey.dimension, Dimension::End);
    if !connected {
        game.leave(&FIRST);
    }
    for _ in 0..80 {
        game.step();
        if game.layers[&Dimension::Overworld]
            .life
            .entities
            .iter()
            .any(|e| matches!(e.body, Body::Young(Creature::Cow)))
        {
            if !connected {
                let (_, baseline) = game.join(FIRST, "Farmer".into(), 2)?;
                farmer = baseline;
                game.step();
            }
            let frame_far = frame(&game, &FIRST, &mut farmer)?;
            assert_eq!(frame_far.explorer.journey.dimension, Dimension::End);
            assert_eq!(frame_far.explorer.journal.has(Goal::Breed), connected);
            assert_eq!(
                frame_far.explorer.journal.count(Goal::BreedAll),
                u32::from(connected)
            );
            let frame_near = frame(&game, &SECOND, &mut visitor)?;
            assert!(!frame_near.explorer.journal.has(Goal::Breed));
            assert_eq!(frame_near.explorer.journal.count(Goal::BreedAll), 0);
            return Ok(());
        }
        assert!(!game.explorers[&FIRST].journal.has(Goal::Breed));
    }
    panic!("the fed pair did not breed");
}

#[test]
fn offhand_stays_with_its_owner_across_restart_and_drops_once() -> Result<()> {
    use rustcraft_survival::Slot;
    let dir = tempfile::tempdir()?;
    let mut game = Realm::open(dir.path(), "42", None)?;
    let mut views = join(&mut game)?;
    pen(&mut game, Creature::Sheep, Block::Air);
    for (id, item) in [(FIRST, 700), (SECOND, 272)] {
        game.explorers.get_mut(&id).unwrap().pack.items.belt[4] = Some(Stack::one(item));
        press(&mut game, &id, Command::Inventory)?;
    }
    game.step();
    for (id, _) in &views {
        press(&mut game, id, Command::SwapBelt(Slot::Offhand, 4))?;
    }
    game.step();
    for restart in [false, true] {
        if restart {
            game.checkpoint().write()?;
            drop(game);
            game = Realm::open(dir.path(), "restored", None)?;
            views = join(&mut game)?;
        }
        for (id, view) in &mut views {
            let f = frame(&game, id, view)?;
            let item = if *id == FIRST { 700 } else { 272 };
            assert_eq!(f.explorer.gear.offhand, Some(Stack::one(item)));
            assert_eq!(f.explorer.pack.items.belt[4], None);
        }
    }
    let feet = game.online[&FIRST].player.feet;
    let actor = game.explorers.get_mut(&FIRST).unwrap();
    assert!(
        game.layers
            .get_mut(&Dimension::Overworld)
            .unwrap()
            .life
            .hit_player(actor, feet, 40, false)
    );
    assert_eq!(actor.vitals.health, 0);
    for _ in 0..2 {
        game.step();
        let f = frame(&game, &FIRST, &mut views[0].1)?;
        assert_eq!(f.explorer.gear.offhand, None);
        assert_eq!(drops(&f).iter().filter(|s| s.id == 700).count(), 1);
        assert_eq!(game.explorers[&SECOND].gear.offhand, Some(Stack::one(272)));
    }
    Ok(())
}

fn drops(f: &Frame) -> Vec<Stack> {
    f.entities
        .iter()
        .filter_map(|e| match e.body {
            Body::Drop(s) => Some(s),
            _ => None,
        })
        .collect()
}

// Enqueue the higher ID first. The host resolves these in player order.
fn compete(game: &mut Realm, item: Stack) -> Result<()> {
    for id in [SECOND, FIRST] {
        game.explorers.get_mut(&id).unwrap().pack.items.belt[0] = Some(item);
        press(game, &id, Command::Use)?;
    }
    game.step();
    Ok(())
}

// The winner hears the cue locally and the other player hears that same
// action via the peer gesture. A failed second press and a reload stay quiet.
fn check_sound(f: &Frame, id: &Id, sound: Option<ActionSound>) {
    let own = f
        .interaction
        .gesture(f.simulation_clock)
        .sound
        .map(|(_, s)| s);
    let other = f.peers.iter().find_map(|p| p.gesture.sound.map(|(_, s)| s));
    if *id == FIRST {
        assert_eq!((own, other), (sound, None));
    } else {
        assert_eq!((own, other), (None, sound));
    }
}

fn check_cost(f: &Frame, id: &Id, mode: Mode, item: Stack) {
    let used = *id == FIRST;
    assert_eq!(
        f.explorer.pack.items.belt[0],
        if used && mode == Mode::Survival {
            None
        } else {
            Some(item)
        }
    );
    assert_eq!(
        f.explorer.journal.used.get(&item.id).copied().unwrap_or(0),
        u32::from(used)
    );
}

#[test]
fn two_players_dyeing_a_lamb_pay_once_and_keep_the_color_after_restart() -> Result<()> {
    for mode in [Mode::Survival, Mode::Creative] {
        let dir = tempfile::tempdir()?;
        let mut game = Realm::open(dir.path(), "77", None)?;
        game.mode = mode;
        let mut views = join(&mut game)?;
        let lamb = pen(&mut game, Creature::Sheep, Block::Air);
        let life = &mut game.layers.get_mut(&Dimension::Overworld).unwrap().life;
        let e = life.entities.last_mut().unwrap();
        e.body = Body::Young(Creature::Sheep);
        e.paint(14);
        e.at[2] = -2.25;
        let white = Stack::dye(15).unwrap();
        compete(&mut game, white)?;
        for restored in [false, true] {
            if restored {
                game.checkpoint().write()?;
                drop(game);
                game = Realm::open(dir.path(), "restored", None)?;
                game.mode = mode;
                views = join(&mut game)?;
                press(&mut game, &SECOND, Command::Use)?;
                game.step();
            }
            for (id, view) in &mut views {
                let f = frame(&game, id, view)?;
                let sheep = f.entities.iter().find(|e| e.id == lamb).unwrap();
                assert!(matches!(sheep.body, Body::Young(Creature::Sheep)));
                assert_eq!(sheep.form.coat(), 0);
                check_cost(&f, id, mode, white);
                check_sound(&f, id, (!restored).then_some(ActionSound::Brush));
            }
        }
    }
    Ok(())
}

#[test]
fn one_golden_dandelion_locks_a_calf_for_both_viewers_through_a_restart() -> Result<()> {
    use rustcraft_survival::life::MobSignal;
    let dir = tempfile::tempdir()?;
    let mut game = Realm::open(dir.path(), "77", None)?;
    game.mode = Mode::Survival;
    let mut views = join(&mut game)?;
    let calf = pen(&mut game, Creature::Cow, Block::Air);
    let e = game
        .layers
        .get_mut(&Dimension::Overworld)
        .unwrap()
        .life
        .entities
        .last_mut()
        .unwrap();
    e.body = Body::Young(Creature::Cow);
    e.at[2] = -2.25;
    let flower = Stack {
        meta: 4,
        ..Stack::one(250)
    };
    compete(&mut game, flower)?;
    for restored in [false, true] {
        if restored {
            game.checkpoint().write()?;
            drop(game);
            game = Realm::open(dir.path(), "restored", None)?;
            views = join(&mut game)?;
            press(&mut game, &SECOND, Command::Use)?;
            game.step();
            game.step();
        }
        let life = &game.layers[&Dimension::Overworld].life;
        let e = life.entities.iter().find(|e| e.id == calf).unwrap();
        // The host saves the age. A visible copy carries the current signal.
        assert_eq!(serde_json::to_value(e)?["age"], 0);
        for (id, view) in &mut views {
            let f = frame(&game, id, view)?;
            let child = f.entities.iter().find(|e| e.id == calf).unwrap();
            assert!(matches!(child.body, Body::Young(Creature::Cow)));
            assert_eq!(child.mob_signal() == MobSignal::Affection, !restored);
            check_cost(&f, id, Mode::Survival, flower);
        }
    }
    Ok(())
}

#[test]
fn two_shear_attempts_share_one_harvest_and_never_reach_the_block_behind() -> Result<()> {
    use Creature::*;
    for mode in [Mode::Survival, Mode::Creative] {
        for behind in [Block::FenceGate, Block::Dispenser] {
            for (species, after, dye, product) in [
                (Pig, Pig, 0, Stack::one(329)),
                (
                    Sheep,
                    Sheep,
                    14,
                    Stack {
                        id: 35,
                        meta: 14,
                        count: 3,
                    },
                ),
                (
                    Mooshroom,
                    Cow,
                    0,
                    Stack {
                        id: 40,
                        meta: 0,
                        count: 5,
                    },
                ),
            ] {
                let dir = tempfile::tempdir()?;
                let mut game = Realm::open(dir.path(), "77", None)?;
                game.mode = mode;
                let mut views = join(&mut game)?;
                let animal = pen(&mut game, species, behind);
                if species == Pig {
                    game.explorers.get_mut(&FIRST).unwrap().pack.items.belt[0] =
                        Some(Stack::one(329));
                    press(&mut game, &FIRST, Command::Use)?;
                    game.step();
                } else if species == Sheep {
                    let red = Stack {
                        meta: 1,
                        ..Stack::one(351)
                    };
                    compete(&mut game, red)?;
                    for (id, view) in &mut views {
                        let f = frame(&game, id, view)?;
                        assert_eq!(
                            f.entities
                                .iter()
                                .find(|e| e.id == animal)
                                .unwrap()
                                .form
                                .coat(),
                            14
                        );
                        check_cost(&f, id, mode, red);
                        check_sound(&f, id, Some(ActionSound::Brush));
                    }
                }
                let last = Stack {
                    meta: 237,
                    ..Stack::one(359)
                };
                compete(&mut game, last)?;
                for restored in [false, true] {
                    if restored {
                        game.checkpoint().write()?;
                        drop(game);
                        game = Realm::open(dir.path(), "77", None)?;
                        game.mode = mode;
                        views = join(&mut game)?;
                        press(&mut game, &SECOND, Command::RepeatUse)?;
                        game.step();
                    }
                    for (id, view) in &mut views {
                        let f = frame(&game, id, view)?;
                        let mob = f.entities.iter().find(|e| e.id == animal).unwrap();
                        assert!(matches!(mob.body, Body::Creature(k) if k == after));
                        assert_eq!(mob.health, if species == Sheep { 8 } else { 10 });
                        assert_eq!(mob.form.coat(), dye);
                        assert_eq!(mob.form.shorn(), species == Sheep);
                        assert_eq!(drops(&f), [product]);
                        check_cost(&f, id, mode, last);
                        check_sound(&f, id, (!restored).then_some(ActionSound::Shear));
                    }
                }
                let layer = game.layers.get_mut(&Dimension::Overworld).unwrap();
                assert_eq!(layer.world.get(0, 116, -3).launch_id(), behind.launch_id());
                if behind == Block::FenceGate {
                    assert_eq!(layer.world.get(0, 116, -3), behind);
                } else {
                    layer.world.set(0, 116, -3, Block::Air);
                    layer
                        .life
                        .machines
                        .edit(&mut layer.world, BEHIND, [0.; 3], [0, -1, 0]);
                    assert!(layer.life.machines.take_spills().is_empty());
                }
            }
        }
    }
    Ok(())
}

#[test]
fn one_overflow_stew_survives_a_restart_and_goes_to_the_other_player() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut game = Realm::open(dir.path(), "77", None)?;
    let mut views = join(&mut game)?;
    pen(&mut game, Creature::Mooshroom, Block::Dispenser);
    let items = &mut game.explorers.get_mut(&FIRST).unwrap().pack.items;
    items.belt.fill(Some(Stack::one(1)));
    items.bag.fill(Some(Stack::one(1)));
    items.belt[0] = Some(Stack {
        count: 2,
        ..Stack::one(281)
    });
    press(&mut game, &FIRST, Command::Use)?;
    game.step();
    for (id, view) in &mut views {
        let f = frame(&game, id, view)?;
        assert_eq!(drops(&f), [Stack::one(282)]);
        check_sound(&f, id, Some(ActionSound::FillBowl));
    }
    game.checkpoint().write()?;
    drop(game);
    let mut game = Realm::open(dir.path(), "77", None)?;
    let mut views = join(&mut game)?;
    game.online
        .get_mut(&SECOND)
        .unwrap()
        .player
        .relocate([0.5, 116., -1.]);
    for _ in 0..14 {
        game.step();
    }
    for (id, view) in &mut views {
        let f = frame(&game, id, view)?;
        assert!(drops(&f).is_empty());
        let first = *id == FIRST;
        assert_eq!(
            f.explorer.pack.items.belt[0],
            Some(Stack::one(if first { 281 } else { 282 }))
        );
        assert_eq!(
            f.explorer.journal.used.get(&281).copied().unwrap_or(0),
            u32::from(first)
        );
    }
    Ok(())
}

#[test]
fn two_viewers_receive_the_same_fuse_and_see_it_cool_after_both_retreat() -> Result<()> {
    use rustcraft_survival::life::MobSignal;
    let dir = tempfile::tempdir()?;
    let mut game = Realm::open(dir.path(), "77", None)?;
    game.mode = Mode::Survival;
    let mut views = join(&mut game)?;
    let mob = pen(&mut game, Creature::Creeper, Block::Stone);
    for (positions, ticks, expected) in [
        // The first tick acquires the target. Growth follows the previous decision.
        (vec![[0.5, 116., 0.5]], 6, MobSignal::Fuse(5)),
        (
            vec![[0.5, 116., 0.5], [0.5, 116., 8.5]],
            6,
            MobSignal::Fuse(11),
        ),
        // One final increment on retreat, then the fuse cools each tick.
        (vec![[0.5, 116., 8.5]], 6, MobSignal::Fuse(7)),
        (vec![[0.5, 116., 8.5]], 6, MobSignal::Fuse(1)),
        (vec![[0.5, 116., 8.5]], 1, MobSignal::Rest),
    ] {
        let layer = game.layers.get_mut(&Dimension::Overworld).unwrap();
        for _ in 0..ticks {
            layer.life.tick(&mut layer.world, &positions);
        }
        for (id, view) in &mut views {
            let f = frame(&game, id, view)?;
            let e = f.entities.iter().find(|e| e.id == mob).unwrap();
            assert_eq!(e.mob_signal(), expected);
        }
    }
    Ok(())
}

#[test]
fn thrown_egg_and_chick_match_on_both_clients_across_restart() -> Result<()> {
    // At the player's 1.5-block launch speed the egg reaches the near
    // face of this wall on tick 8. Seed 17 hatches one chick on that tick.
    const WALL: i32 = -10;
    for (meta, coat) in [(0, 0), (1, 2), (2, 1)] {
        let dir = tempfile::tempdir()?;
        let mut game = Realm::open(dir.path(), "17", None)?;
        let mut views = join(&mut game)?;
        for (id, x) in [(FIRST, 0.5), (SECOND, 2.5)] {
            game.online
                .get_mut(&id)
                .unwrap()
                .player
                .relocate([x, 116., 0.5]);
        }
        let layer = game.layers.get_mut(&Dimension::Overworld).unwrap();
        layer.life.rules.spawn_animals = false;
        layer.life.rules.spawn_monsters = false;
        for x in -1..=3 {
            for z in WALL..=1 {
                layer.world.set(x, 115, z, Block::Stone);
                for y in 116..=120 {
                    layer
                        .world
                        .set(x, y, z, if z == WALL { Block::Stone } else { Block::Air });
                }
            }
        }
        let egg = Stack {
            meta,
            ..Stack::one(344)
        };
        game.explorers.get_mut(&FIRST).unwrap().pack.items.belt[0] =
            Some(Stack { count: 2, ..egg });
        game.input(
            &FIRST,
            Input {
                command: Some(Command::Use),
                ..Default::default()
            },
        )?;
        game.step();
        game.step();
        for (id, view) in &mut views {
            let host = game.frame(id, view)?;
            let f = Frame::from_scene(host.decode_scene()?).unwrap();
            let shot = f
                .entities
                .iter()
                .position(|e| matches!(e.body, Body::Thrown { item: 344, .. }))
                .unwrap();
            assert_eq!(f.entities[shot].form.egg_color(), meta as u8);
            if *id == FIRST {
                assert_eq!(f.explorer.pack.items.belt[0], Some(egg));
            }
            let mut malformed = host.decode_scene()?;
            malformed.frame.entities[shot].form = rustcraft_survival::life::Form::Egg { color: 3 };
            assert!(Frame::from_scene(malformed).is_none());
        }
        game.checkpoint().write()?;
        drop(game);
        let mut game = Realm::open(dir.path(), "17", None)?;
        let mut views = join(&mut game)?;
        for _ in 0..5 {
            game.step();
        }
        for (id, view) in &mut views {
            let f = frame(&game, id, view)?;
            assert_eq!(f.simulation_clock, 7);
            let shot = f
                .entities
                .iter()
                .find(|e| matches!(e.body, Body::Thrown { item: 344, .. }))
                .unwrap();
            assert_eq!(shot.form.egg_color(), meta as u8);
            assert!((-9.0..-8.0).contains(&shot.at[2]));
        }
        game.step();
        for (id, view) in &mut views {
            let host = game.frame(id, view)?;
            let f = Frame::from_scene(host.decode_scene()?).unwrap();
            assert!(
                !f.entities
                    .iter()
                    .any(|e| matches!(e.body, Body::Thrown { item: 344, .. }))
            );
            let chicks: Vec<_> = f
                .entities
                .iter()
                .filter(|e| matches!(e.body, Body::Young(Creature::Chicken)))
                .map(|e| e.form.coat())
                .collect();
            assert_eq!(chicks, [coat], "tick {} egg {meta}", f.simulation_clock);
            if *id == FIRST {
                assert_eq!(f.explorer.pack.items.belt[0], Some(egg));
            }
        }
    }
    Ok(())
}

#[test]
fn struck_mount_keeps_only_its_original_rider_across_a_host_restart() -> Result<()> {
    use rustcraft_survival::{environment::Lightning, life::Ride};
    let dir = tempfile::tempdir()?;
    let mut game = Realm::open(dir.path(), "77", None)?;
    let mut views = join(&mut game)?;
    let pig = pen(&mut game, Creature::Pig, Block::Air);
    game.explorers.get_mut(&FIRST).unwrap().pack.items.belt[0] = Some(Stack::one(329));
    press(&mut game, &FIRST, Command::Use)?;
    game.step();
    press(&mut game, &FIRST, Command::Use)?;
    game.step();
    for (id, view) in &mut views {
        let f = frame(&game, id, view)?;
        assert!(f.entities.iter().any(|e| e.id == pig && e.saddled()));
        assert_eq!(
            matches!(f.explorer.mount, Some(Ride::Pig(n)) if n == pig),
            *id == FIRST
        );
    }
    let life = &mut game.layers.get_mut(&Dimension::Overworld).unwrap().life;
    life.rules.spawn_monsters = true;
    life.environment.lightning = Some(Lightning {
        at: [0, 116, -2],
        tick: life.time + 1,
    });
    game.step();
    for restart in [false, true] {
        if restart {
            game.checkpoint().write()?;
            drop(game);
            game = Realm::open(dir.path(), "restored", None)?;
            views = join(&mut game)?;
            game.step();
        }
        for (id, view) in &mut views {
            let f = frame(&game, id, view)?;
            let e = f.entities.iter().find(|e| e.id == pig).unwrap();
            assert!(matches!(e.body, Body::Creature(Creature::Pigman)));
            assert_eq!(
                matches!(f.explorer.mount, Some(Ride::Pig(n)) if n == pig),
                *id == FIRST
            );
            if *id == FIRST {
                assert_eq!(f.player.feet, [e.at[0], e.at[1] + 2., e.at[2]]);
            }
            assert!(!drops(&f).iter().any(|s| s.id == 329));
        }
    }
    press(&mut game, &FIRST, Command::Dismount)?;
    game.step();
    assert!(game.explorers[&FIRST].mount.is_none());
    Ok(())
}

#[test]
fn regional_rabbit_birth_matches_for_both_feeders_after_restart() -> Result<()> {
    // On seed 42 the first pair's tick-51 birth uses the local coat.
    let dir = tempfile::tempdir()?;
    let mut game = Realm::open(dir.path(), "42", None)?;
    let mut views = join(&mut game)?;
    pen(&mut game, Creature::Rabbit, Block::Air);
    let life = &mut game.layers.get_mut(&Dimension::Overworld).unwrap().life;
    life.entities.last_mut().unwrap().health = 3;
    life.entity([1.5, 116., -1.5], Body::Creature(Creature::Rabbit), 3);
    life.entities.last_mut().unwrap().paint(2);
    for (id, x) in [(FIRST, 0.5), (SECOND, 1.5)] {
        game.online
            .get_mut(&id)
            .unwrap()
            .player
            .relocate([x, 116., 0.5]);
        game.explorers.get_mut(&id).unwrap().pack.items.belt[0] = Some(Stack::one(37));
        game.input(
            &id,
            Input {
                pitch: -0.58,
                command: Some(Command::Use),
                ..Default::default()
            },
        )?;
    }
    game.step();
    for (id, view) in &mut views {
        let f = frame(&game, id, view)?;
        assert!(f.explorer.pack.items.belt[0].is_none());
        assert_eq!(f.courting.len(), 2);
    }
    for _ in 0..50 {
        game.step();
    }
    let mut expected = None;
    for restart in [false, true] {
        if restart {
            game.checkpoint().write()?;
            drop(game);
            game = Realm::open(dir.path(), "restored", None)?;
            views = join(&mut game)?;
        }
        for (id, view) in &mut views {
            let f = frame(&game, id, view)?;
            let kit = f
                .entities
                .iter()
                .find(|e| matches!(e.body, Body::Young(Creature::Rabbit)))
                .unwrap();
            assert!(!matches!(kit.form.coat(), 0 | 2));
            let seen = (kit.id, kit.form.coat(), kit.at);
            assert_eq!(*expected.get_or_insert(seen), seen);
        }
    }
    Ok(())
}

fn name_animal(game: &mut Realm, view: &mut Baseline, id: u64, name: &str) -> Result<()> {
    use rustcraft_survival::{Slot, stonecutting};
    let layer = game.layers.get_mut(&Dimension::Overworld).unwrap();
    layer.world.set(1, 116, 0, Block::Anvil);
    let farmer = game.explorers.get_mut(&FIRST).unwrap();
    farmer.pack.items = Default::default();
    farmer.gear.levels = 2;
    farmer.pack.items.belt[1] = Some(Stack::one(421));
    game.input(
        &FIRST,
        Input {
            yaw: std::f32::consts::FRAC_PI_2,
            pitch: -0.81,
            command: Some(Command::Use),
            ..Default::default()
        },
    )?;
    game.step();
    press(game, &FIRST, Command::QuickMove(Slot::Belt(1)))?;
    game.step();
    let offer = frame(game, &FIRST, view)?
        .explorer
        .tag_offer(name)
        .unwrap()
        .command(stonecutting::Target::Slot(Slot::Belt(0)));
    for cmd in [offer, Command::Close] {
        press(game, &FIRST, cmd)?;
        game.step();
    }
    // The animal may have wandered while we were at the anvil.
    use_on_animal(game, view, id)
}

fn use_on_animal(game: &mut Realm, view: &mut Baseline, id: u64) -> Result<()> {
    let scene = frame(game, &FIRST, view)?;
    let target = scene.entities.iter().find(|e| e.id == id).unwrap();
    let [x, y, z] = target.at;
    let height = if matches!(target.body, Body::Young(Creature::Frog | Creature::Axolotl)) {
        0.1
    } else {
        0.3
    };
    let eye = game.online[&FIRST].player.eye();
    let (dx, dz) = (x - eye.x, z - eye.z);
    game.input(
        &FIRST,
        Input {
            yaw: dx.atan2(-dz),
            pitch: (y + height - eye.y).atan2(dx.hypot(dz)),
            command: Some(Command::Use),
            ..Default::default()
        },
    )?;
    game.step();
    Ok(())
}

#[test]
fn both_viewers_see_toast_and_the_same_undercoat_after_renaming() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut game = Realm::open(dir.path(), "42", None)?;
    let mut views = join(&mut game)?;
    let id = pen(&mut game, Creature::Rabbit, Block::Air);
    let layer = game.layers.get_mut(&Dimension::Overworld).unwrap();
    let rabbit = layer.life.entities.last_mut().unwrap();
    rabbit.health = 3;
    rabbit.paint(2);
    name_animal(&mut game, &mut views[0].1, id, "Toast")?;
    for (step, name, coat) in [(0, "Toast", 6), (1, "Toast", 6), (2, "toast", 2)] {
        if step == 1 {
            game.checkpoint().write()?;
            drop(game);
            game = Realm::open(dir.path(), "restored", None)?;
            views = join(&mut game)?;
        } else if step == 2 {
            name_animal(&mut game, &mut views[0].1, id, name)?;
        }
        for (who, view) in &mut views {
            let f = Frame::from_scene(game.frame(who, view)?.decode_scene()?).unwrap();
            assert_eq!(f.village.name_for(id), Some(name));
            assert_eq!(
                f.entities.iter().find(|e| e.id == id).unwrap().form.coat(),
                coat
            );
        }
    }
    Ok(())
}

#[test]
fn rainbow_wool_clock_and_tag_reach_both_players_across_restart() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut game = Realm::open(dir.path(), "42", None)?;
    let mut views = join(&mut game)?;
    let id = pen(&mut game, Creature::Sheep, Block::Air);
    let layer = game.layers.get_mut(&Dimension::Overworld).unwrap();
    layer.life.entities.last_mut().unwrap().paint(14);
    name_animal(&mut game, &mut views[0].1, id, "jeb_")?;
    let mut clock = None;
    for (restart, shorn) in [(false, false), (false, true), (true, true)] {
        if restart {
            game.checkpoint().write()?;
            drop(game);
            game = Realm::open(dir.path(), "restored", None)?;
            views = join(&mut game)?;
        } else if shorn {
            game.explorers.get_mut(&FIRST).unwrap().pack.items.belt[0] = Some(Stack::one(359));
            press(&mut game, &FIRST, Command::Use)?;
            game.step();
            clock = clock.map(|t| (t + 1) % 400);
        }
        for (who, view) in &mut views {
            let packet = game.frame(who, view)?;
            let f = Frame::from_scene(packet.decode_scene()?).unwrap();
            assert_eq!(f.village.name_for(id), Some("jeb_"));
            let sheep = f.entities.iter().find(|e| e.id == id).unwrap();
            assert_eq!(
                sheep.form,
                rustcraft_survival::life::Form::Wool { dye: 14, shorn }
            );
            let seen = sheep.rainbow_wool_tick().unwrap();
            assert_eq!(*clock.get_or_insert(seen), seen);
        }
    }
    Ok(())
}

#[test]
fn the_command_only_rabbit_is_shared_and_keeps_its_attack_after_restart() -> Result<()> {
    use crate::operators::{Action, Operators};
    use rustcraft_survival::Difficulty;
    let dir = tempfile::tempdir()?;
    let mut ops = Operators::open(dir.path(), Default::default())?;
    ops.joined(FIRST, "Farmer".into());
    ops.joined(SECOND, "Visitor".into());
    let command = "/logic summon rabbit killer";
    assert!(ops.run(Some(SECOND), command, 0).is_err());
    assert!(ops.run(None, "logic summon rabbit killer", 0).is_err());
    ops.run(None, "op Farmer", 0)?;
    let (Action::Logic(who, edit), _) = ops.run(Some(FIRST), command, 100)? else {
        panic!()
    };
    let mut game = Realm::open_with_rules(dir.path(), "42", None, Mode::Creative, true)?;
    let mut views = join(&mut game)?;
    let ordinary = pen(&mut game, Creature::Rabbit, Block::Air);
    let life = &mut game.layers.get_mut(&Dimension::Overworld).unwrap().life;
    life.entities.last_mut().unwrap().health = 3;
    life.rules.spawn_animals = true;
    life.rules.difficulty = Difficulty::Normal;
    game.online.get_mut(&FIRST).unwrap().player.yaw = 0.;
    game.online.get_mut(&FIRST).unwrap().player.pitch = -0.68;
    assert!(game.edit_logic(who, edit).is_err()); // occupied by the ordinary rabbit
    game.online.get_mut(&FIRST).unwrap().player.pitch = -0.50;
    game.online
        .get_mut(&SECOND)
        .unwrap()
        .player
        .relocate([0.5, 116., -2.5]);
    assert!(game.edit_logic(who, edit).is_err()); // occupied by a player
    game.online
        .get_mut(&SECOND)
        .unwrap()
        .player
        .relocate([0.5, 116., 0.5]);
    game.explorers.get_mut(&FIRST).unwrap().mode = Mode::Survival;
    assert!(game.edit_logic(who, edit).is_err());
    game.explorers.get_mut(&FIRST).unwrap().mode = Mode::Creative;
    game.edit_logic(who, edit)?;
    let mut expected = None;
    for restart in [false, true] {
        if restart {
            game.checkpoint().write()?;
            drop(game);
            game = Realm::open(dir.path(), "restored", None)?;
            views = join(&mut game)?;
        }
        for (id, view) in &mut views {
            let f = Frame::from_scene(game.frame(id, view)?.decode_scene()?).unwrap();
            let mut rabbits = f
                .entities
                .iter()
                .filter(|e| matches!(e.body, Body::Creature(Creature::Rabbit)));
            assert_eq!(rabbits.clone().count(), 2);
            let killer = rabbits.find(|e| e.id != ordinary).unwrap();
            assert_eq!(*expected.get_or_insert(killer.id), killer.id);
            assert_eq!((killer.health, killer.form.coat()), (3, 7));
            assert_eq!(f.village.name_for(killer.id), Some("The Killer Bunny"));
        }
    }
    game.explorers.get_mut(&SECOND).unwrap().mode = Mode::Survival;
    for _ in 0..60 {
        game.step();
        if game.explorers[&SECOND].vitals.health < 20 {
            break;
        }
    }
    assert_eq!(game.explorers[&FIRST].vitals.health, 20);
    assert_eq!(game.explorers[&SECOND].vitals.health, 12);
    Ok(())
}

#[test]
fn both_observers_keep_each_authored_goat_kids_horns_after_restart() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut game = Realm::open(dir.path(), "42", None)?;
    let mut views = join(&mut game)?;
    let adult = pen(&mut game, Creature::Goat, Block::Air);
    let life = &mut game.layers.get_mut(&Dimension::Overworld).unwrap().life;
    let mut expected = Vec::new();
    for horns in 0..4 {
        life.entity(
            [horns as f32 - 1.5, 116., -3.5],
            Body::Young(Creature::Goat),
            10,
        );
        let kid = life.entities.last_mut().unwrap();
        kid.form = rustcraft_survival::life::Form::breed(Creature::Goat, horns, horns % 2);
        expected.push((kid.id, kid.form));
    }
    for restart in [false, true] {
        if restart {
            game.checkpoint().write()?;
            drop(game);
            game = Realm::open(dir.path(), "restored", None)?;
            views = join(&mut game)?;
        }
        game.step();
        for (id, view) in &mut views {
            let f = Frame::from_scene(game.frame(id, view)?.decode_scene()?).unwrap();
            for &(kid, horns) in &expected {
                let e = f.entities.iter().find(|e| e.id == kid).unwrap();
                assert!(matches!(e.body, Body::Young(Creature::Goat)));
                assert_eq!(e.form, horns);
            }
            assert!(
                f.entities
                    .iter()
                    .any(|e| e.id == adult && matches!(e.body, Body::Creature(Creature::Goat)))
            );
        }
    }
    Ok(())
}

#[test]
fn chicken_jockey_scene_round_trips_two_observers_and_one_host_restart() -> Result<()> {
    use rustcraft_survival::life::Jockey;
    use serde_json::json;
    let dir = tempfile::tempdir()?;
    let mut game = Realm::open(dir.path(), "42", None)?;
    let mut views = join(&mut game)?;
    let mount = pen(&mut game, Creature::Chicken, Block::Air);
    let life = &mut game.layers.get_mut(&Dimension::Overworld).unwrap().life;
    life.entities.last_mut().unwrap().health = 4;
    life.entity([0.5, 116.5125, -1.5], Body::Young(Creature::Zombie), 20);
    let rider = life.entities.last().unwrap().id;
    let pair = Jockey { mount, rider };
    // A deterministic disk fixture keeps natural rarity out of the peer test.
    let mut disk = serde_json::to_value(&*life)?;
    disk["jockeys"] = json!([pair]);
    disk["recovery"] =
        json!({"patients":{}, "grateful":{}, "dizzy":{}, "cages":[], "jockey_chickens":[mount]});
    *life = serde_json::from_value(disk)?;
    assert!(life.valid_horses());

    for restart in [false, true] {
        if restart {
            game.checkpoint().write()?;
            drop(game);
            game = Realm::open(dir.path(), "restored", None)?;
            views = join(&mut game)?;
        }
        for (id, view) in &mut views {
            let f = game.frame(id, view)?;
            let scene = f.decode_scene()?;
            assert!(scene.frame.horses.valid(
                &scene.frame.entities,
                &scene.frame.explorer,
                scene.frame.peers.len()
            ));
            let full = Frame::from_scene(scene).expect("valid seat");
            assert_eq!(full.horses.jockeys, [pair]);
            let legacy = postcard::to_allocvec(&(&full.horses.animals, &full.horses.rear))?;
            let current = postcard::to_allocvec(&full.horses)?;
            assert_eq!(current.len() - legacy.len(), 3);
            for broken in [
                Jockey {
                    mount,
                    rider: mount,
                },
                Jockey {
                    mount: rider,
                    rider: mount,
                },
                Jockey { mount: 0, rider },
            ] {
                let mut scene = f.decode_scene()?;
                scene.frame.horses.jockeys[0] = broken;
                assert!(Frame::from_scene(scene).is_none());
            }
            let mut duplicate = f.decode_scene()?;
            duplicate.frame.horses.jockeys.push(pair);
            assert!(Frame::from_scene(duplicate).is_none());
            for missing in [mount, rider] {
                let mut partial = f.decode_scene()?;
                partial.frame.entities.retain(|e| e.id != missing);
                assert!(Frame::from_scene(partial).is_none());
            }
        }
    }
    let index = dir.path().join("level.rcnet");
    let intact = std::fs::read(&index)?;
    let life = &mut game.layers.get_mut(&Dimension::Overworld).unwrap().life;
    life.entities.retain(|e| e.id != rider);
    let broken = serde_json::to_value(&*life)?;
    assert!(game.checkpoint().write().is_err());
    drop(game);
    assert_eq!(std::fs::read(&index)?, intact);
    let saved = Realm::open(dir.path(), "intact", None)?;
    assert!(saved.layers[&Dimension::Overworld].life.valid_horses());
    drop(saved);

    // Corrupt the stored relationship independently of the guarded writer.
    let mut root: serde_json::Value = serde_json::from_slice(&intact[1..])?;
    root["life"] = broken;
    let mut damaged = vec![intact[0]];
    serde_json::to_writer(&mut damaged, &root)?;
    std::fs::write(&index, damaged)?;
    assert!(Realm::open(dir.path(), "broken", None).is_err());
    Ok(())
}

#[test]
fn curing_a_seated_patient_preserves_both_peer_views_and_private_gratitude() -> Result<()> {
    use rustcraft_survival::life::Jockey;
    use serde_json::json;
    let dir = tempfile::tempdir()?;
    let mut game = Realm::open(dir.path(), "42", None)?;
    let mut views = join(&mut game)?;
    let owner = game.explorers[&FIRST].owner;
    let mount = pen(&mut game, Creature::Chicken, Block::Air);
    let life = &mut game.layers.get_mut(&Dimension::Overworld).unwrap().life;
    life.entities.last_mut().unwrap().health = 4;
    life.entity([0.5, 116.575, -1.5], Body::Young(Creature::Zombie), 20);
    let child = life.entities.last_mut().unwrap();
    child.form = rustcraft_survival::life::Form::Infected(
        rustcraft_survival::life::villagers::Outfit::from_code(1, true),
    );
    assert!(child.zombie_villager().is_some());
    let rider = child.id;
    let pair = Jockey { mount, rider };
    let mut disk = serde_json::to_value(&*life)?;
    disk["jockeys"] = json!([pair]);
    disk["recovery"] = json!({
        "patients": {(rider.to_string()): {
            "cure": {"owner": owner, "left": 1},
            "gear": {"items": [null, null, null, null, null], "taken": 0, "remainder": 0}
        }},
        "grateful": {}, "dizzy": {}, "cages": [], "jockey_chickens": [mount]
    });
    *life = serde_json::from_value(disk)?;
    assert!(life.valid_horses());

    for restart in [false, true] {
        if restart {
            game.checkpoint().write()?;
            drop(game);
            game = Realm::open(dir.path(), "restored", None)?;
            views = join(&mut game)?;
        }
        game.step();
        for (id, view) in &mut views {
            let f = Frame::from_scene(game.frame(id, view)?.decode_scene()?).unwrap();
            assert_eq!(f.horses.jockeys, [pair]);
            assert_eq!(f.village.grateful.contains(&rider), *id == FIRST);
            let child = f.entities.iter().find(|e| e.id == rider).unwrap();
            assert!(matches!(child.body, Body::Young(Creature::Villager)));
            let hen = f.entities.iter().find(|e| e.id == mount).unwrap();
            assert_eq!(child.at, [hen.at[0], hen.at[1] + 0.7, hen.at[2]]);
        }
    }
    Ok(())
}

#[test]
fn jockey_links_use_one_count_and_two_variable_width_entity_ids() -> Result<()> {
    use rustcraft_survival::life::{Jockey, horses::HorseView};
    let mut view = HorseView::default();
    let old = postcard::to_allocvec(&(&view.animals, &view.rear))?.len();
    assert_eq!(postcard::to_allocvec(&view)?.len() - old, 1);
    view.jockeys.push(Jockey {
        mount: u64::MAX - 1,
        rider: u64::MAX,
    });
    assert_eq!(postcard::to_allocvec(&view)?.len() - old, 21);
    Ok(())
}

#[test]
fn both_observers_see_one_named_amphibian_after_restarting_with_its_bucket() -> Result<()> {
    use Creature::{Axolotl, Frog};
    use rustcraft_survival::labels::{self, tooltip};
    let coats = ["Leucistic", "Wild", "Gold", "Cyan", "Blue"];
    let axolotls = (0..5).flat_map(|coat| {
        [
            (Body::Young(Axolotl), 8, coat, 524),
            (Body::Creature(Axolotl), 7, coat, 524),
        ]
    });
    for (body, hp, coat, item) in std::iter::once((Body::Young(Frog), 3, 0, 525)).chain(axolotls) {
        let dir = tempfile::tempdir()?;
        let mut game = Realm::open(dir.path(), "42", None)?;
        game.mode = Mode::Survival;
        let mut views = join(&mut game)?;
        let old = pen(&mut game, Axolotl, Block::Air);
        let layer = game.layers.get_mut(&Dimension::Overworld).unwrap();
        let e = layer.life.entities.last_mut().unwrap();
        e.body = body;
        e.health = hp;
        e.paint(coat);
        name_animal(&mut game, &mut views[0].1, old, "Ripple")?;
        let young = matches!(body, Body::Young(_));
        for (who, view) in &mut views {
            let f = Frame::from_scene(game.frame(who, view)?.decode_scene()?).unwrap();
            assert_eq!(f.village.name_for(old), Some("Ripple"), "{body:?}");
            let e = f.entities.iter().find(|e| e.id == old).unwrap();
            assert_eq!((e.health, e.form.coat()), (hp, coat));
            if young {
                let resident = game.layers[&Dimension::Overworld]
                    .life
                    .entities
                    .iter()
                    .find(|actor| actor.id == old)
                    .unwrap();
                assert_eq!(serde_json::to_value(resident)?["age"], 5);
                assert!(serde_json::to_value(e)?.get("age").is_none());
            }
        }
        game.explorers.get_mut(&FIRST).unwrap().pack.items.belt[0] = Some(Stack::one(326));
        use_on_animal(&mut game, &mut views[0].1, old)?;
        let packed = game.explorers[&FIRST].pack.items.belt[0].unwrap();
        assert!(packed.id == item && packed.has_payload());
        game.checkpoint().write()?;
        drop(game);
        let mut game = Realm::open(dir.path(), "restored", None)?;
        let mut views = join(&mut game)?;
        // Try to release into the player's own cell. Both views must keep
        // showing the same bucket while no living animal is present.
        for blocked in [false, true] {
            if blocked {
                game.input(
                    &FIRST,
                    Input {
                        pitch: -1.5,
                        command: Some(Command::Use),
                        ..Default::default()
                    },
                )?;
                game.step();
            }
            for (who, view) in &mut views {
                let f = Frame::from_scene(game.frame(who, view)?.decode_scene()?).unwrap();
                assert!(f.village.names.is_empty());
                assert!(!f.entities.iter().any(|e| e.id == old));
                let held = if *who == FIRST {
                    assert_eq!(f.explorer.pack.items.belt[0], Some(packed));
                    f.explorer.pack.items.belt[0]
                } else {
                    assert!(!f.explorer.pack.items.belt.contains(&Some(packed)));
                    // The observer can see the animal's appearance but must
                    // never receive the private ticket for its name.
                    assert_ne!(f.peers[0].held, Some(packed));
                    assert_eq!(f.peers[0].held, Some(packed.public_cargo()));
                    f.peers[0].held
                };
                if item == 524 {
                    let prefix = if young { "Young " } else { "" };
                    let label = format!("Bucket of {prefix}{} Axolotl", coats[coat as usize]);
                    assert_eq!(labels::name(held), label);
                    assert_eq!(
                        tooltip::describe(held.unwrap(), Default::default()).lines[0].1,
                        label
                    );
                }
            }
        }
        game.input(
            &FIRST,
            Input {
                pitch: -0.64,
                command: Some(Command::Use),
                ..Default::default()
            },
        )?;
        game.step();
        let mut released = None;
        for (who, view) in &mut views {
            let f = Frame::from_scene(game.frame(who, view)?.decode_scene()?).unwrap();
            let [(id, name)] = f.village.names.as_slice() else {
                panic!("expected one name after releasing {body:?}")
            };
            assert_ne!(*id, old);
            assert_eq!(name, "Ripple");
            assert_eq!(*released.get_or_insert(*id), *id);
            let e = f.entities.iter().find(|e| e.id == *id).unwrap();
            assert!(
                matches!((body,e.body), (Body::Young(a), Body::Young(b)) | (Body::Creature(a),Body::Creature(b)) if a==b)
            );
            assert_eq!((e.health, e.form.coat()), (hp, coat));
            if young {
                // Only the capture tick advanced age after the name was applied.
                let resident = game.layers[&Dimension::Overworld]
                    .life
                    .entities
                    .iter()
                    .find(|actor| actor.id == *id)
                    .unwrap();
                assert_eq!(serde_json::to_value(resident)?["age"], 6);
                assert!(serde_json::to_value(e)?.get("age").is_none());
            }
            let held = if *who == FIRST {
                f.explorer.pack.items.belt[0]
            } else {
                f.peers[0].held
            };
            assert_eq!(held, Some(Stack::one(325)));
        }
    }
    Ok(())
}

#[test]
fn zombie_horse_jockey_shares_both_rider_ages_and_rejects_conflicting_passengers() -> Result<()> {
    use rustcraft_survival::life::{Jockey, Weapon};
    let dir = tempfile::tempdir()?;
    let mut game = Realm::open(dir.path(), "42", None)?;
    let mut views = join(&mut game)?;
    let mut pairs = vec![];
    for young in [false, true] {
        let mount = pen(&mut game, Creature::ZombieHorse, Block::Air);
        let l = &mut game.layers.get_mut(&Dimension::Overworld).unwrap().life;
        let e = l.entities.last_mut().unwrap();
        e.at[0] = if young { -1. } else { 1. };
        let [x, y, z] = e.at;
        let k = Creature::Zombie;
        l.entity(
            [x, y + if young { 1.13125 } else { 0.61875 }, z],
            if young {
                Body::Young(k)
            } else {
                Body::Creature(k)
            },
            20,
        );
        let e = l.entities.last_mut().unwrap();
        e.kit = e.kit.with_weapon(Weapon::IronSpear);
        pairs.push(Jockey { mount, rider: e.id });
        let mut disk = serde_json::to_value(&*l)?;
        disk["jockeys"] = serde_json::json!(pairs);
        *l = serde_json::from_value(disk)?;
        assert!(l.valid_horses());
    }
    for restart in [false, true] {
        if restart {
            game.checkpoint().write()?;
            drop(game);
            game = Realm::open(dir.path(), "restored", None)?;
            views = join(&mut game)?;
        }
        for (id, view) in &mut views {
            let f = game.frame(id, view)?;
            let full = Frame::from_scene(f.decode_scene()?).unwrap();
            assert_eq!(full.horses.jockeys, pairs);
            for (i, pair) in pairs.iter().enumerate() {
                let e = full.entities.iter().find(|e| e.id == pair.rider).unwrap();
                assert_eq!(e.weapon(), Weapon::IronSpear);
                assert_eq!(matches!(e.body, Body::Young(Creature::Zombie)), i == 1);
                for fault in 0..3 {
                    let mut bad = f.decode_scene()?;
                    let frame = &mut bad.frame;
                    let r = frame
                        .entities
                        .iter_mut()
                        .find(|e| e.id == pair.rider)
                        .unwrap();
                    match fault {
                        0 => r.body = Body::Creature(Creature::Husk),
                        1 => r.kit = r.kit.with_weapon(Weapon::Bare),
                        _ => {
                            frame
                                .horses
                                .animals
                                .iter_mut()
                                .find(|h| h.id == pair.mount)
                                .unwrap()
                                .rider = Some(1)
                        }
                    }
                    assert!(Frame::from_scene(bad).is_none());
                }
            }
        }
    }
    Ok(())
}

#[test]
fn camel_jockey_observers_keep_both_seats_in_order_after_restart() -> Result<()> {
    use rustcraft_survival::life::{Jockey, Weapon};
    let dir = tempfile::tempdir()?;
    let mut game = Realm::open(dir.path(), "42", None)?;
    let mut views = join(&mut game)?;
    let mount = pen(&mut game, Creature::CamelHusk, Block::Air);
    let l = &mut game.layers.get_mut(&Dimension::Overworld).unwrap().life;
    let [x, y, z] = l.entities.last().unwrap().at;
    l.entity([x, y + 1.3, z + 0.5], Body::Creature(Creature::Husk), 20);
    let front = l.entities.last_mut().unwrap();
    front.kit = front.kit.with_weapon(Weapon::IronSpear);
    let first = Jockey {
        mount,
        rider: front.id,
    };
    l.entity([x, y + 1.3, z - 0.7], Body::Creature(Creature::Parched), 16);
    let rear = Jockey {
        mount,
        rider: l.entities.last().unwrap().id,
    };
    let mut data = serde_json::to_value(&*l)?;
    data["jockeys"] = serde_json::json!([first, rear]);
    *l = serde_json::from_value(data)?;
    assert!(l.valid_horses());
    for restart in [false, true] {
        if restart {
            game.checkpoint().write()?;
            drop(game);
            game = Realm::open(dir.path(), "restored", None)?;
            views = join(&mut game)?;
        }
        for (id, view) in &mut views {
            let f = game.frame(id, view)?;
            let shown = Frame::from_scene(f.decode_scene()?).unwrap();
            assert_eq!(shown.horses.jockeys, [first, rear]);
            for invalid in [
                vec![rear, first],
                vec![rear],
                vec![first, first],
                vec![first, rear, rear],
            ] {
                let mut bad = f.decode_scene()?;
                bad.frame.horses.jockeys = invalid;
                assert!(Frame::from_scene(bad).is_none());
            }
        }
    }
    Ok(())
}

#[test]
fn offhand_swap_updates_both_views_without_sharing_counts() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut game = Realm::open(dir.path(), "42", None)?;
    let _views = join(&mut game)?;
    pen(&mut game, Creature::Sheep, Block::Air);
    let actor = game.explorers.get_mut(&FIRST).unwrap();
    let torches = Stack {
        count: 17,
        ..Stack::one(50)
    };
    let pick = Stack::one(278);
    actor.pack.items.belt[0] = Some(torches);
    actor.gear.offhand = Some(pick);
    press(&mut game, &FIRST, Command::SwapHands)?;
    game.step();
    let owner = frame(&game, &FIRST, &mut Default::default())?.explorer;
    assert_eq!(owner.gear.offhand, Some(torches));
    assert_eq!(owner.pack.items.belt[0], Some(pick));
    let observer = frame(&game, &SECOND, &mut Default::default())?;
    assert_eq!(observer.peers[0].held, Some(pick));
    assert_eq!(observer.peers[0].offhand.unwrap().stack, Stack::one(50));
    Ok(())
}
