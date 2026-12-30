use rustcraft_survival::{
    Stack,
    life::{Aim, Body, Command, Creature, Explorer, Life},
    progress::{Goal, Mode},
};
use rustcraft_voxel::{Block, World};

const FEET: [f32; 3] = [0.5, 112., 0.5];

fn aim(slot: usize) -> Aim {
    Aim {
        feet: FEET,
        direction: [1., 0., 0.],
        slot,
        hit: None,
        can_place: false,
    }
}

fn command(
    life: &mut Life,
    world: &mut World,
    player: &mut Explorer,
    slot: usize,
    command: Command,
) {
    life.act(world, player, aim(slot), false, Some(command));
}

fn arrows(life: &Life) -> Vec<f32> {
    life.entities
        .iter()
        .filter_map(|e| match e.body {
            Body::Thrown {
                item: 262,
                velocity,
            } => Some(velocity[0]),
            _ => None,
        })
        .collect()
}

#[test]
fn bow_consumes_on_release_only_and_preserves_flying_arrows_through_reload() {
    let mut life = Life::default();
    let mut world = World::new(771);
    let mut archer = Explorer::default();
    archer.pack.items.belt[0] = Some(Stack::one(261));
    archer.pack.items.bag[3] = Some(Stack {
        count: 3,
        ..Stack::one(262)
    });
    for ticks in [1, 10, 20] {
        command(&mut life, &mut world, &mut archer, 0, Command::Use);
        for _ in 0..ticks {
            life.tick(&mut world, &[FEET]);
        }
        command(
            &mut life,
            &mut world,
            &mut archer,
            0,
            Command::ReleaseWeapon,
        );
        command(
            &mut life,
            &mut world,
            &mut archer,
            0,
            Command::ReleaseWeapon,
        );
        if ticks == 1 {
            assert!(arrows(&life).is_empty());
        }
        if ticks == 10 {
            assert_eq!(arrows(&life), vec![1.25]);
        }
    }
    assert!(arrows(&life).contains(&3.));
    assert_eq!(archer.pack.items.belt[0].unwrap().damage(), 2);
    assert_eq!(archer.pack.items.bag[3].unwrap().count, 1);
    command(&mut life, &mut world, &mut archer, 0, Command::Use);
    for _ in 0..20 {
        life.tick(&mut world, &[FEET]);
    }
    let mut restored: Explorer =
        serde_json::from_slice(&serde_json::to_vec(&archer).unwrap()).unwrap();
    command(
        &mut life,
        &mut world,
        &mut restored,
        0,
        Command::ReleaseWeapon,
    );
    assert_eq!(restored.pack.items.bag[3].unwrap().count, 1);
    life.act(&mut world, &mut archer, aim(1), false, None);
    command(
        &mut life,
        &mut world,
        &mut archer,
        0,
        Command::ReleaseWeapon,
    );
    assert_eq!(archer.pack.items.bag[3].unwrap().count, 1);
    let restored: Life = serde_json::from_slice(&serde_json::to_vec(&life).unwrap()).unwrap();
    assert_eq!(arrows(&restored), arrows(&life));
}

#[test]
fn physical_arrows_can_be_recovered_and_creative_arrows_cannot_duplicate_stacks() {
    for mode in [Mode::Survival, Mode::Creative] {
        let mut life = Life::default();
        let mut world = World::new(77);
        for y in 110..=116 {
            for x in 0..4 {
                world.set(x, y, 0, Block::Air);
            }
            world.set(4, y, 0, Block::Stone);
        }
        let mut archer = Explorer::default();
        archer.mode = mode;
        archer.pack.items.belt[0] = Some(Stack::one(261));
        archer.pack.items.belt[2] = Some(Stack::one(262));
        command(&mut life, &mut world, &mut archer, 0, Command::Use);
        for _ in 0..20 {
            life.tick(&mut world, &[FEET]);
        }
        command(
            &mut life,
            &mut world,
            &mut archer,
            0,
            Command::ReleaseWeapon,
        );
        for _ in 0..14 {
            life.tick(&mut world, &[FEET]);
        }
        let embedded = life.visible(FEET);
        let arrows: Vec<_> = embedded
            .iter()
            .filter(|e| matches!(e.body, Body::Thrown { item: 262, .. }))
            .collect();
        assert_eq!(arrows.len(), 1);
        let pickup = arrows[0].at;
        assert_eq!(pickup[0], 4.);
        assert!(
            !embedded
                .iter()
                .any(|e| matches!(e.body,Body::Drop(s) if s.id==262))
        );
        life.tick_actor(&mut world, &mut archer, pickup, false);
        assert!(!life.visible(FEET).iter().any(|e| e.id == arrows[0].id));
        if mode == Mode::Survival {
            assert!(archer.pack.items.belt.iter().flatten().any(|s| s.id == 262));
        } else {
            assert_eq!(archer.pack.items.belt[2].unwrap().count, 1);
            assert_eq!(archer.pack.items.belt[0].unwrap().damage(), 0);
        }
    }
}

#[test]
fn creative_swords_protect_blocks_but_still_damage_creatures() {
    let mut actor = Explorer::default();
    actor.mode = Mode::Creative;
    let mut life = Life::default();
    let mut world = World::new(123);
    let cell = [3, 113, 0];
    world.set(3, 113, 0, Block::Stone);
    let target = Aim {
        hit: Some((cell, [2, 113, 0])),
        ..aim(0)
    };
    for sword in [268, 272, 267, 283, 276] {
        actor.pack.items.belt[0] = Some(Stack::one(sword));
        for cmd in [Some(Command::Attack), None] {
            let out = life.act(&mut world, &mut actor, target, true, cmd);
            assert_eq!(out.changed, None);
            assert_eq!(world.get(3, 113, 0), Block::Stone);
        }
    }
    actor.pack.items.belt[0] = None;
    assert_eq!(
        life.act(&mut world, &mut actor, target, true, None).changed,
        Some(cell)
    );

    actor.pack.items.belt[0] = Some(Stack::one(267));
    life.act(&mut world, &mut actor, aim(0), false, None);
    life.time += 12; // Ready the newly equipped sword.
    life.entity([2.5, 113., 0.5], Body::Creature(Creature::Cow), 20);
    command(&mut life, &mut world, &mut actor, 0, Command::Attack);
    assert_eq!(life.entities[0].health, 14);
}

#[test]
fn sword_guards_until_released_and_monsters_recover_between_accepted_hits() {
    let mut actor = Explorer::default();
    let mut life = Life::default();
    let mut world = World::new(123);
    actor.pack.items.belt[0] = Some(Stack::one(267));
    command(&mut life, &mut world, &mut actor, 0, Command::Use);
    actor.hurt(6, 0, true);
    assert_eq!(actor.vitals.health, 17);
    command(&mut life, &mut world, &mut actor, 0, Command::ReleaseWeapon);
    assert!(!actor.blocking());
    let target = [2.5, 113., 0.5];
    life.entity(target, Body::Creature(Creature::Cow), 20);
    command(&mut life, &mut world, &mut actor, 0, Command::Attack);
    command(&mut life, &mut world, &mut actor, 0, Command::Attack);
    assert_eq!(life.entities[0].health, 14);
    assert!(life.entities[0].at[0] > target[0]);
    life.tick_actor(&mut world, &mut actor, [0.5, 113., 0.5], false);
    life.tick_actor(&mut world, &mut actor, FEET, false);
    assert!(actor.melee_damage(6) > 6);
}

#[test]
fn returning_a_fireball_kills_its_ghast_and_leaves_a_collectible_reward() {
    let mut actor = Explorer::default();
    let mut life = Life::default();
    let mut world = World::new(22);
    let mut path = vec![];
    let mut goal = Some(Goal::Nether);
    while let Some(g) = goal {
        path.push(g);
        goal = g.parent();
    }
    for g in path.into_iter().rev() {
        actor.journal.award(g);
    }
    life.entity([3.8, 113., 0.5], Body::Creature(Creature::Ghast), 10);
    life.throw_item([2., 113.62, 0.5], [-1., 0., 0.], 51, None);
    command(&mut life, &mut world, &mut actor, 0, Command::Attack);
    life.tick(&mut world, &[FEET]);
    life.tick_actor(&mut world, &mut actor, FEET, false);
    assert!(actor.journal.has(Goal::ReturnFire));
    let orbs = life.encounter.view(FEET).rewards;
    assert_eq!(orbs.len(), 1);
    assert!(
        life.entities
            .iter()
            .any(|e| matches!(e.body,Body::Drop(s) if s.id==370))
    );
    // Measure the orb separately from any reward for the kill. Five
    // points can cross a level boundary and reset the progress counter.
    let mut expected = actor.gear.clone();
    expected.gain(5);
    life.tick_actor(&mut world, &mut actor, orbs[0], false);
    assert_eq!(
        (actor.gear.levels, actor.gear.progress),
        (expected.levels, expected.progress)
    );
    assert!(life.encounter.view(FEET).rewards.is_empty());
}

#[test]
fn a_bow_requires_a_usable_arrow_on_press_and_release() {
    use rustcraft_survival::alchemy::TIPPED;
    for unusable in [
        None,
        Some(Stack {
            id: TIPPED,
            meta: u64::MAX,
            count: 1,
        }),
    ] {
        let mut life = Life::default();
        let mut world = World::new(771);
        let mut archer = Explorer::default();
        archer.pack.items.belt[0] = Some(Stack::one(261));
        archer.pack.items.bag[0] = unusable;
        let speed = archer.movement_speed(false);
        command(&mut life, &mut world, &mut archer, 0, Command::Use);
        assert_eq!(archer.movement_speed(false), speed);
        for _ in 0..20 {
            life.tick(&mut world, &[FEET]);
        }
        // An arrow picked up during an empty hold cannot retroactively charge it.
        archer.pack.items.bag[26] = Some(Stack::one(262));
        command(
            &mut life,
            &mut world,
            &mut archer,
            0,
            Command::ReleaseWeapon,
        );
        assert!(arrows(&life).is_empty());
        assert_eq!(archer.pack.items.bag[26], Some(Stack::one(262)));

        command(&mut life, &mut world, &mut archer, 0, Command::Use);
        assert!(archer.movement_speed(false) < speed);
        archer.pack.items.bag[26] = None;
        for _ in 0..20 {
            life.tick(&mut world, &[FEET]);
        }
        command(
            &mut life,
            &mut world,
            &mut archer,
            0,
            Command::ReleaseWeapon,
        );
        assert!(arrows(&life).is_empty());
        assert_eq!(archer.pack.items.bag[0], unusable);
        assert_eq!(archer.pack.items.belt[0], Some(Stack::one(261)));
        assert_eq!(archer.movement_speed(false), speed);
    }
}

#[test]
fn the_last_point_launches_one_arrow_and_creative_needs_no_ammo_or_wear() {
    let bow = Stack {
        id: 261,
        meta: 383,
        count: 1,
    };
    assert_eq!(bow.durability().unwrap().remaining, 1);
    for mode in [Mode::Survival, Mode::Creative] {
        let mut life = Life::default();
        let mut world = World::new(771);
        let mut archer = Explorer::default();
        archer.mode = mode;
        archer.pack.items.belt[0] = Some(bow);
        archer.pack.items.belt[8] = (mode == Mode::Survival).then_some(Stack::one(262));
        let speed = archer.movement_speed(false);
        command(&mut life, &mut world, &mut archer, 0, Command::Use);
        assert!(archer.movement_speed(false) < speed);
        for _ in 0..20 {
            life.tick(&mut world, &[FEET]);
        }
        for _ in 0..2 {
            command(
                &mut life,
                &mut world,
                &mut archer,
                0,
                Command::ReleaseWeapon,
            );
        }
        assert_eq!(arrows(&life), vec![3.]);
        assert_eq!(archer.pack.items.belt[8], None);
        assert_eq!(
            archer.pack.items.belt[0],
            (mode == Mode::Creative).then_some(bow)
        );
    }
}

#[test]
fn stone_sword_speed_limits_damage_after_swings_and_victim_immunity_end() {
    let mut actor = Explorer::default();
    let mut life = Life::default();
    let mut world = World::new(123);
    actor.pack.items.belt[0] = Some(Stack::one(272));
    let target = [2.5, 113., 0.5];
    life.entity(target, Body::Creature(Creature::Cow), 20);
    for (tick, health) in [(10, 15), (20, 11), (32, 6)] {
        life.time = tick;
        life.entities[0].at = target;
        actor.swing = 0;
        command(&mut life, &mut world, &mut actor, 0, Command::Attack);
        assert_eq!(actor.swing, 6);
        assert_eq!(life.entities[0].health, health);
    }
    assert_eq!(actor.pack.items.belt[0].unwrap().damage(), 3);
}

#[test]
fn charge_belongs_to_the_attacker_and_resets_on_misses_and_equipment_changes() {
    let mut actor = Explorer::default();
    let mut life = Life::default();
    let mut world = World::new(123);
    let target = [2.5, 113., 0.5];
    actor.pack.items.belt[0] = Some(Stack::one(272));
    actor.pack.items.belt[1] = Some(Stack::one(275));

    // No target means no wear, but the attack still spent charge.
    command(&mut life, &mut world, &mut actor, 0, Command::Attack);
    assert_eq!(actor.pack.items.belt[0].unwrap().damage(), 0);
    for (tick, slot, damage) in [(6, 0, 2), (18, 0, 5), (24, 0, 2), (80, 1, 2), (105, 1, 9)] {
        life.time = tick;
        life.entity(target, Body::Creature(Creature::Cow), 20);
        command(&mut life, &mut world, &mut actor, slot, Command::Attack);
        let victim = life.entities.last_mut().unwrap();
        assert_eq!(victim.health, 20 - damage, "tick {tick}");
        victim.at[2] += 10.;
    }
    // Selecting an item in advance gives the new weapon time to recharge.
    life.act(&mut world, &mut actor, aim(0), false, None);
    life.time += 12;
    life.entity(target, Body::Creature(Creature::Cow), 20);
    command(&mut life, &mut world, &mut actor, 0, Command::Attack);
    assert_eq!(life.entities.last().unwrap().health, 15);
}

#[test]
fn creative_sword_attack_neither_breaks_wood_nor_uses_a_chest() {
    use rustcraft_survival::life::Station;
    let mut actor = Explorer::default();
    actor.mode = Mode::Creative;
    let mut life = Life::default();
    let mut world = World::new(123);
    let cell = [3, 113, 0];
    let target = Aim {
        hit: Some((cell, [2, 113, 0])),
        ..aim(2)
    };
    for block in [Block::Log, Block::Planks, Block::Chest] {
        world.set(3, 113, 0, block);
        for sword in [268, 272, 267, 283, 276] {
            actor.pack.items.belt[2] = Some(Stack::one(sword));
            for tick in 0..80 {
                let attack = (tick == 0).then_some(Command::Attack);
                let out = life.act(&mut world, &mut actor, target, true, attack);
                assert_eq!(out.changed, None);
                assert_eq!(world.get(3, 113, 0), block);
                assert_eq!(actor.station, Station::Closed);
            }
            assert_eq!(actor.pack.items.belt[2], Some(Stack::one(sword)));
        }
    }
    life.act(&mut world, &mut actor, target, false, Some(Command::Use));
    assert_eq!(actor.station, Station::Chest(cell));
}

#[test]
fn survival_swords_mine_wood_at_hand_speed_and_take_wear() {
    for block in [Block::Log, Block::Planks] {
        let mine = |tool: Option<u16>| {
            let mut actor = Explorer::default();
            actor.mode = Mode::Survival;
            actor.pack.items.belt[0] = tool.map(Stack::one);
            let mut life = Life::default();
            let mut world = World::new(123);
            world.set(3, 113, 0, block);
            let target = Aim {
                hit: Some(([3, 113, 0], [2, 113, 0])),
                ..aim(0)
            };
            life.act(&mut world, &mut actor, target, true, Some(Command::Attack));
            life.act(&mut world, &mut actor, target, false, None);
            assert_eq!(world.get(3, 113, 0), block);
            for tick in 1..=400 {
                life.act(&mut world, &mut actor, target, true, None);
                if world.get(3, 113, 0) == Block::Air {
                    return (tick, actor.pack.items.belt[0].map(|s| s.meta));
                }
            }
            panic!("failed to mine {block:?} with {tool:?}");
        };
        let hand = mine(None).0;
        assert!(mine(Some(258)).0 < hand);
        for sword in [268, 272, 267, 283, 276] {
            assert_eq!(mine(Some(sword)), (hand, Some(2)));
        }
    }
}
