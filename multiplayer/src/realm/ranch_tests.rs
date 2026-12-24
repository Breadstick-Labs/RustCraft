use super::*;
use rustcraft_survival::{
    Stack,
    life::{ActionSound, Body, Creature},
    progress::Mode,
};
use rustcraft_voxel::Block;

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
fn two_shear_attempts_share_one_harvest_and_never_reach_the_block_behind() -> Result<()> {
    use Creature::*;
    for mode in [Mode::Survival, Mode::Creative] {
        for behind in [Block::FenceGate, Block::Dispenser] {
            for (species, after, fleece, product) in [
                (
                    Sheep,
                    Sheep,
                    30,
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
                if species == Sheep {
                    let red = Stack {
                        meta: 1,
                        ..Stack::one(351)
                    };
                    compete(&mut game, red)?;
                    for (id, view) in &mut views {
                        let f = frame(&game, id, view)?;
                        assert_eq!(
                            f.entities.iter().find(|e| e.id == animal).unwrap().fleece,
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
                        assert_eq!(mob.fleece, fleece);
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
