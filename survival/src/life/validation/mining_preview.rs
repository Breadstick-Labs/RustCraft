use crate::life::{Aim, Block, Cell, Explorer, Life, Player, Stack, World};
use crate::{
    alchemy::{Dose, Effect},
    life::{Body, Creature, wildlife::Observer},
};

const CELL: Cell = [0, 114, -2];
const AIM: Aim = Aim {
    feet: [0.5, 113., 0.5],
    direction: [0., 0., -1.],
    slot: 0,
    hit: Some((CELL, [0, 114, -1])),
    can_place: false,
};

fn enchanted(id: u16, effect: u8) -> Stack {
    let mut item = Stack::one(id);
    let mut spells = item.spells();
    spells.add(effect, 1);
    item.enchant(spells);
    item
}

#[test]
fn preview_and_first_host_swing_agree_across_equipment_and_environment() {
    let mut world = World::new(7);
    world.set(0, 114, -2, Block::Stone);
    let mut player = Player::new(7);
    player.relocate(AIM.feet);
    player.yaw = 0.;
    let mut first_swing = |wet, grounded, affinity, haste, hand| {
        let mut actor = Explorer::default();
        actor.pack.items.belt[0] = hand;
        for y in 114..=115 {
            world.set(0, y, 0, if wet { Block::Water } else { Block::Air });
        }
        if affinity {
            actor.gear.armor[0] = Some(enchanted(310, 6));
        }
        if haste {
            actor.gear.effects.push(Dose {
                effect: Effect::Haste,
                ticks: 100,
                amplifier: 1,
                splash: false,
            });
        }
        let preview = actor
            .mining_increment(&mut world, &player, CELL, grounded, false)
            .unwrap();
        assert_eq!(actor.progress, 0.);
        assert_eq!(actor.pack.items.belt[0], hand);
        // The fixture controller is airborne. Scripted actions are grounded.
        Life::default().act_from(
            &mut world,
            &mut actor,
            AIM,
            true,
            None,
            (!grounded).then_some(&player),
        );
        assert_eq!(actor.progress, preview);
        preview
    };
    let tool = enchanted(278, 32);
    let pick = Some(tool);
    let dry = first_swing(false, true, false, false, pick);
    let mut book = Stack::one(403);
    book.enchant(tool.spells());
    let bare = first_swing(false, true, false, false, None);
    assert_eq!(bare, first_swing(false, true, false, false, Some(book)));
    assert!(dry > first_swing(false, true, false, false, Some(Stack::one(278))));
    assert!(dry > bare);
    assert!(dry < first_swing(false, true, false, true, pick));
    assert!(dry > first_swing(true, true, false, false, pick));
    assert!(dry > first_swing(false, false, false, false, pick));
    assert_eq!(dry, first_swing(true, true, true, false, pick));
}

#[test]
fn fatigue_preview_includes_fractional_work_carried_between_ticks() {
    let mut world = World::new(7);
    world.set(0, 114, -2, Block::Dirt);
    let mut player = Player::new(7);
    player.relocate(AIM.feet);
    let mut actor = Explorer::default();
    let mut life = Life::default();
    life.entity([8., 113., 0.], Body::Creature(Creature::ElderGuardian), 80);
    let elder = life.entities.last().unwrap();
    life.time = 1200 - elder.id % 1200;
    life.afflictions
        .aura(elder, life.time, &[Observer::new(&actor, &player)]);
    assert!(life.mining_fatigue(actor.owner) > 0);
    let preview = actor
        .mining_increment(&mut world, &player, CELL, true, true)
        .unwrap();
    // A bare hand earns 6.75 units per tick under fatigue. Only whole
    // units appear in authoritative progress until the fourth tick.
    for _ in 0..4 {
        life.act(&mut world, &mut actor, AIM, true, None);
    }
    assert_eq!(actor.progress, 4. * preview);
    assert!((preview - 0.027 / 15.).abs() < f32::EPSILON);
}

#[test]
fn invalid_special_and_instant_blocks_have_no_predicted_cracks() {
    let mut world = World::new(7);
    let mut player = Player::new(7);
    player.relocate(AIM.feet);
    let mut actor = Explorer::default();
    let preview = |world: &mut World, actor: &Explorer| {
        actor.mining_increment(world, &player, CELL, true, false)
    };
    assert_eq!(preview(&mut world, &actor), None);
    assert_eq!(world.loaded_count(), 0);
    for block in [
        Block::Bedrock,
        Block::Air,
        Block::Water,
        Block::PistonHeadEast,
        Block::Fire,
    ] {
        world.set(0, 114, -2, block);
        assert_eq!(preview(&mut world, &actor), None, "{block:?}");
    }
    world.set(0, 114, -2, Block::Dirt);
    let mut shovel = Stack::one(277);
    let mut spells = shovel.spells();
    spells.add(32, 5);
    shovel.enchant(spells);
    actor.pack.items.belt[0] = Some(shovel);
    assert_eq!(preview(&mut world, &actor), None);
    actor.pack.items.belt[0] = None;
    assert!(preview(&mut world, &actor).is_some());
    actor.pack.items.belt[0] = Some(Stack::one(536));
    assert_eq!(
        preview(&mut world, &actor),
        None,
        "a missed spear jab cannot mine"
    );
    actor.pack.items.belt[0] = None;
    actor.mode = crate::progress::Mode::Creative;
    assert_eq!(preview(&mut world, &actor), None);
}
