use super::*;
use rustcraft_survival::{
    life::Creature::Sniffer,
    orchard::{PITCHER_POD, TORCHFLOWER_SEEDS},
};
use rustcraft_voxel::{Generator, player::Player};

fn tick(
    w: &mut World,
    life: &mut Life,
    actor: &mut Explorer,
    player: &mut Player,
    cmd: Option<Command>,
) {
    life.tick_players(w, [(&*actor, &*player)]);
    life.tick_avatar(w, actor, player, false);
    assert!(actor.vitals.health > 0);
    if let Some(command) = cmd {
        let target = placement::target(w, player, actor.pack.items.belt[player.slot]).unwrap();
        let aim = Aim {
            feet: player.feet,
            direction: player.forward().into(),
            slot: player.slot,
            hit: Some(target.hit),
            can_place: target.clear_of(player),
        };
        life.act_from(w, actor, aim, false, Some(command), Some(player));
    }
}

#[test]
fn warm_ruin_egg_yields_a_plantable_seed_in_survival() {
    for (generator, ruin) in [
        (Generator::Trials, [-1134, 55, -3494]),
        (Generator::Watersheds, [-824, 55, 1765]),
    ] {
        egg_to_seed(generator, ruin);
    }
}

fn egg_to_seed(generator: Generator, ruin: [i32; 3]) {
    let mut w = World::with_generator(3905553, generator);
    let mut life = Life::default();
    life.rules.spawn_animals = false;
    life.rules.spawn_monsters = false;
    let mut actor = Explorer::default();
    assert_eq!(actor.mode, Mode::Survival);
    actor.pack.items.belt[0] = Some(Stack::one(679)); // brush
    actor.pack.items.belt[1] = Some(Stack::one(290)); // wooden hoe
    let mut player = Player::in_world(&w);
    let [x, y, z] = ruin;
    player.relocate([x as f32 + 0.5, y as f32 + 1., z as f32 + 0.5]);
    player.pitch = -1.55;
    assert_eq!(w.block_state(ruin), WarmRuinSand);
    for i in 0..96 {
        let action = if i == 0 {
            Command::Use
        } else {
            Command::RepeatUse
        };
        tick(&mut w, &mut life, &mut actor, &mut player, Some(action));
    }
    assert_eq!(w.block_state(ruin), Sand);
    assert!(matches!(drops(&life).as_slice(), [(_, egg)] if *egg == Stack::one(4375)));
    for _ in 0..10 {
        tick(&mut w, &mut life, &mut actor, &mut player, None);
    }
    assert!(drops(&life).is_empty());
    assert_eq!(actor.pack.items.belt[2], Some(Stack::one(4375)));

    // Supply a walled moss pen and relocate the same player between sites.
    for x in 1..=15 {
        for z in 1..=15 {
            w.set(x, 199, z, MossBlock);
            if matches!(x, 1 | 15) || matches!(z, 1 | 15) {
                for y in 200..203 {
                    w.set(x, y, z, Stone);
                }
            }
        }
    }
    player.relocate([8.5, 200., 10.5]);
    player.yaw = 0.;
    player.pitch = -0.68;
    player.slot = 2;
    tick(
        &mut w,
        &mut life,
        &mut actor,
        &mut player,
        Some(Command::Use),
    );
    assert_eq!(w.get(8, 200, 8), SnifferEgg);
    assert_eq!(actor.pack.items.belt[2], None);

    player.relocate([8.5, 203., 15.5]);
    // A partial crack survives a world and simulation reload. Run every
    // active tick, including the snifflet's 48,000 ticks of growth.
    for elapsed in 1..=3 * 4299 {
        tick(&mut w, &mut life, &mut actor, &mut player, None);
        if w.get(8, 200, 8) == Air {
            assert!(elapsed >= 12_000);
            break;
        }
        if elapsed == 6000 {
            reload(&mut w, &mut life);
            assert_eq!(w.get(8, 200, 8), Block::sniffer_egg(1));
        }
        if elapsed == 11_999 {
            assert_eq!(w.get(8, 200, 8), Block::sniffer_egg(2));
        }
    }
    assert_eq!(w.get(8, 200, 8), Air);
    let [young] = life.entities.as_slice() else {
        panic!("expected one hatchling")
    };
    assert!(matches!(young.body, Body::Young(Sniffer)));
    let id = young.id;

    // The hatch tick includes the first age increment. Allow room for
    // the animal to move away from a wall before growing and finding soil.
    for age in 2..=50_000 {
        tick(&mut w, &mut life, &mut actor, &mut player, None);
        if age < 48_000 {
            assert_eq!(life.entities.len(), 1);
            assert!(matches!(life.entities[0].body, Body::Young(Sniffer)));
        } else if life
            .entities
            .iter()
            .any(|e| matches!(e.body, Body::Drop(_)))
        {
            break;
        }
    }
    assert!(
        life.entities
            .iter()
            .any(|e| e.id == id && matches!(e.body, Body::Creature(Sniffer)))
    );
    let [([x, _, z], seed)] = drops(&life)[..] else {
        panic!("expected one dig")
    };
    let crop = match seed.id {
        PITCHER_POD => PitcherCrop,
        TORCHFLOWER_SEEDS => TorchflowerCrop,
        _ => panic!("unexpected seed {seed:?}"),
    };
    assert_eq!(seed, Stack::one(seed.id));
    player.relocate([x, 200., z]);
    for _ in 0..10 {
        tick(&mut w, &mut life, &mut actor, &mut player, None);
    }
    assert!(drops(&life).is_empty());
    assert_eq!(actor.pack.items.belt[2], Some(Stack::one(seed.id)));

    // Supply a plot outside the pen. Till and plant from the same belt.
    w.set(8, 199, 17, Dirt);
    w.set(8, 199, 19, Stone);
    player.relocate([8.5, 200., 19.5]);
    for slot in [1, 2] {
        player.slot = slot;
        tick(
            &mut w,
            &mut life,
            &mut actor,
            &mut player,
            Some(Command::Use),
        );
    }
    assert_eq!(w.get(8, 199, 17), Farmland);
    assert_eq!(w.get(8, 200, 17), crop);
    assert_eq!(actor.pack.items.belt[2], None);
}
