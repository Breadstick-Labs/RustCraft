use super::*;

#[test]
fn downward_spill_stays_on_the_accessible_side_of_the_floor() {
    let p = [15, 110, 15];
    let switch = [15, 111, 15];
    let mut world = World::new(915);
    for x in 12..=18 {
        for z in 12..=20 {
            for y in 106..=114 {
                world.set(x, y, z, if y == 109 { Block::Stone } else { Block::Air });
            }
        }
    }
    for stack in [
        Stack {
            id: 35,
            meta: 11,
            count: 1,
        },
        Stack {
            id: 373,
            meta: 8193,
            count: 1,
        },
    ] {
        let mut life = Life::default();
        life.rules.spawn_animals = false;
        life.rules.spawn_monsters = false;
        for (pos, b) in [(p, Block::Dispenser), (switch, Block::Lever)] {
            world.set(pos[0], pos[1], pos[2], b);
            life.machines
                .edit(&mut world, pos, [0., -1., 0.], [0, -1, 0]);
        }
        assert!(life.machines.load_dispenser(
            &mut world,
            p,
            stack.id,
            stack.meta,
            crate::item(stack.id).unwrap().limit
        ));
        life.machines.interact(&mut world, switch, 0);
        let mut actor = Explorer::default();
        let mut player = Player::in_world(&world);
        player.relocate([15.5, 110., 18.5]);
        player.yaw = 0.;
        for t in 1..=40 {
            life.tick_players(&mut world, [(&actor, &player)]);
            if t == 5 {
                for _ in 0..2 {
                    life = serde_json::from_slice(&serde_json::to_vec(&life).unwrap()).unwrap();
                }
            }
            player.step(&mut world, [0., 1.].into(), false, 0.05);
            life.tick_avatar(&mut world, &mut actor, &mut player, true);
            let held = actor
                .pack
                .items
                .belt
                .iter()
                .chain(&actor.pack.items.bag)
                .flatten()
                .filter(|&&s| s == stack)
                .count();
            let drops = life
                .entities
                .iter()
                .filter(|e| matches!(e.body,Body::Drop(s) if s==stack))
                .count();
            assert_eq!(held + drops, usize::from(t >= 5));
            assert_eq!(held, usize::from(t >= 14));
        }
        assert_eq!(world.get(15, 109, 15), Block::Stone);
    }
}

#[test]
fn only_a_blocked_downward_outlet_redirects_the_new_stack() {
    let mut world = World::new(915);
    let q = [15, 109, 15];
    let down = [0, -1, 0];
    for b in [Block::Air, Block::Water, Block::Rail] {
        world.set(15, 109, 15, b);
        assert_eq!(loose_outlet(&mut world, q, down), center(q));
    }
    world.set(15, 111, 15, Block::Air);
    for b in [Block::Stone, Block::Chest, Block::Slab] {
        world.set(15, 109, 15, b);
        assert_eq!(loose_outlet(&mut world, q, down), center([15, 111, 15]));
        for dir in [[1, 0, 0], [0, 1, 0], [0, 0, 0]] {
            assert_eq!(loose_outlet(&mut world, q, dir), center(q));
        }
    }
    world.set(15, 111, 15, Block::Stone);
    assert_eq!(loose_outlet(&mut world, q, down), center([15, 110, 15]));
}

#[test]
fn dispenser_hatches_only_the_selected_species_in_front_and_consumes_one_egg() {
    let mut world = World::new(915);
    // Skip the opening tick's natural spawns.
    let mut life = Life {
        time: 10,
        ..Life::default()
    };
    let p = [15, 110, 15];
    let switch = [15, 111, 15];
    for (pos, b) in [(p, Block::Dispenser), (switch, Block::Lever)] {
        world.set(pos[0], pos[1], pos[2], b);
        life.machines
            .edit(&mut world, pos, [0., 0., -1.], [0, -1, 0]);
    }
    for z in 13..=17 {
        world.set(15, 109, z, Block::Stone);
    }
    assert!(life.machines.load_dispenser(&mut world, p, 383, 91, 64));
    life.machines.interact(&mut world, switch, 0);
    for _ in 0..5 {
        life.tick(&mut world, &[[15.5, 110., 18.5]]);
    }
    assert_eq!(life.entities.len(), 1);
    let sheep = &life.entities[0];
    assert!(matches!(sheep.body, Body::Creature(Creature::Sheep)));
    assert_eq!(cell(sheep.at), [15, 110, 14]);
    life.machines.interact(&mut world, switch, 0);
    for _ in 0..5 {
        life.tick(&mut world, &[[15.5, 110., 18.5]]);
    }
    life.machines.interact(&mut world, switch, 0);
    for _ in 0..5 {
        life.tick(&mut world, &[[15.5, 110., 18.5]]);
    }
    assert_eq!(life.entities.len(), 1);
}

const DEVICE: Cell = [15, 110, 16];
const TARGET: Cell = [15, 110, 15];
const SWITCH: Cell = [15, 111, 16];

fn egg_outlet(meta: u64, count: u8) -> (Life, World) {
    let (mut life, mut w) = (Life::default(), World::new(915));
    for (p, b) in [(DEVICE, Block::Dispenser), (SWITCH, Block::Lever)] {
        w.set(p[0], p[1], p[2], b);
        life.machines.edit(&mut w, p, [0., 0., -1.], [0, -1, 0]);
    }
    for x in 13..=17 {
        for z in 12..=17 {
            w.set(x, 109, z, Block::Stone);
        }
    }
    for _ in 0..count {
        assert!(life.machines.load_dispenser(&mut w, DEVICE, 383, meta, 64));
    }
    (life, w)
}

fn toggle_egg_outlet(life: &mut Life, w: &mut World) {
    assert!(life.machines.interact(w, SWITCH, life.time));
    for _ in 0..5 {
        life.time += 1;
        life.step_machines(w, &[]);
    }
}

#[test]
fn failed_hatches_keep_the_first_slot_and_retry_exactly_one_egg_after_reload() {
    for (kind, count, blocked) in [
        (Creature::Sheep, 1, true),
        (Creature::Horse, 2, true),
        (Creature::Wither, 2, false),
    ] {
        let meta = u64::from(kind.egg().unwrap().meta);
        let (mut life, mut w) = egg_outlet(meta, count);
        assert!(life.machines.load_dispenser(&mut w, DEVICE, 4, 0, 64));
        if blocked {
            w.set(TARGET[0], TARGET[1], TARGET[2], Block::Stone);
        } else {
            life.rules.difficulty = Difficulty::Peaceful;
        }
        toggle_egg_outlet(&mut life, &mut w);
        assert!(
            life.machines
                .audible_devices(life.time, center(DEVICE))
                .any(|event| event.sound == rustcraft_voxel::machines::DeviceSound::Dispense)
        );
        life = serde_json::from_slice(&serde_json::to_vec(&life).unwrap()).unwrap();
        assert!(life.entities.is_empty(), "{kind:?}");
        assert!(
            life.machines
                .dispenser_stacks(DEVICE)
                .eq([(383, meta, count), (4, 0, 1)])
        );

        w.set(TARGET[0], TARGET[1], TARGET[2], Block::Air);
        life.rules.difficulty = Difficulty::Normal;
        toggle_egg_outlet(&mut life, &mut w);
        toggle_egg_outlet(&mut life, &mut w);
        assert_eq!(life.entities.len(), 1, "{kind:?}");
        assert!(matches!(life.entities[0].body, Body::Creature(k) if k == kind));
        let mut remaining = life.machines.dispenser_stacks(DEVICE);
        if count > 1 {
            assert_eq!(remaining.next(), Some((383, meta, count - 1)));
        }
        assert!(remaining.eq([(4, 0, 1)]));
    }
}

#[test]
fn a_replacement_dispenser_cannot_claim_the_previous_egg_pulse() {
    let (mut life, mut w) = egg_outlet(91, 2);
    assert!(life.machines.interact(&mut w, SWITCH, 0));
    for tick in 1..=5 {
        life.machines.tick(&mut w, tick);
    }
    assert!(matches!(
        life.machines.clone().take_effects().as_slice(),
        [Effect::Dispense {
            at: TARGET,
            item: 383,
            meta: 91,
            ..
        }]
    ));
    // Replace the dispenser after the circuit has fired but before Life
    // processes its effects. Even an identical front slot has a new owner.
    w.set(DEVICE[0], DEVICE[1], DEVICE[2], Block::Dispenser);
    life.machines
        .edit(&mut w, DEVICE, [0., 0., -1.], [0, -1, 0]);
    assert!(life.machines.load_dispenser(&mut w, DEVICE, 383, 91, 64));
    life.time = 6;
    life.step_machines(&mut w, &[]);
    assert!(life.machines.dispenser_stacks(DEVICE).eq([(383, 91, 1)]));
    assert_eq!(life.entities.len(), 1);
    assert!(matches!(
        life.entities[0].body,
        Body::Drop(Stack {
            id: 383,
            meta: 91,
            count: 2
        })
    ));
    assert!(life.machines.take_spills().is_empty());
}

#[test]
fn dragon_eggs_wait_for_monster_permission_but_can_summon_on_peaceful() {
    let meta = u64::from(crate::eggs::DRAGON);
    let (mut life, mut w) = egg_outlet(meta, 1);
    life.rules.difficulty = Difficulty::Peaceful;
    life.rules.spawn_monsters = false;
    toggle_egg_outlet(&mut life, &mut w);
    assert!(life.encounter.summons.is_empty());
    assert!(life.entities.is_empty());
    assert!(life.machines.dispenser_stacks(DEVICE).eq([(383, meta, 1)]));
    life.rules.spawn_monsters = true;
    toggle_egg_outlet(&mut life, &mut w);
    toggle_egg_outlet(&mut life, &mut w);
    assert_eq!(life.encounter.summons.len(), 1);
    assert!(life.machines.stored_stacks().next().is_none());
}

fn pulse_containers(target: Block, loads: &[(u16, u8)]) -> (Life, Block) {
    let mut world = World::new(915);
    let mut life = Life::default();
    for (p, b) in [(DEVICE, Block::Dispenser), (SWITCH, Block::Lever)] {
        world.set(p[0], p[1], p[2], b);
        life.machines.edit(&mut world, p, [0., 0., -1.], [0, -1, 0]);
    }
    world.set(TARGET[0], TARGET[1], TARGET[2], target);
    let mut actor = Explorer::default();
    let aim = Aim {
        feet: [15.5, 110., 18.5],
        direction: [0., 0., -1.],
        hit: Some((DEVICE, [15, 110, 17])),
        slot: 0,
        can_place: false,
    };
    for &(id, count) in loads {
        actor.pack.items.belt[0] = Some(Stack {
            count,
            ..Stack::one(id)
        });
        for left in (0..count).rev() {
            assert!(life.load_device(&mut world, &mut actor, aim));
            assert_eq!(actor.pack.items.belt[0].map_or(0, |s| s.count), left);
        }
    }
    assert!(life.machines.interact(&mut world, SWITCH, 0));
    // Save with a pulse pending, then again with the lever still on.
    for tick in 1..=10 {
        life.time += 1;
        life.step_machines(&mut world, &[]);
        if matches!(tick, 2 | 6) {
            life = serde_json::from_slice(&serde_json::to_vec(&life).unwrap()).unwrap();
        }
    }
    (life, at(&mut world, TARGET))
}

#[test]
fn bucket_pulse_pays_one_and_returns_the_container_within_stack_limits() {
    for (target, filled) in [
        (Block::Water, 326),
        (Block::Lava, 327),
        (Block::PowderSnow, 652),
    ] {
        let (life, face) = pulse_containers(target, &[(325, 16)]);
        assert_eq!(face, Block::Air);
        assert_eq!(
            life.machines.dispenser_stacks(DEVICE).collect::<Vec<_>>(),
            [(325, 0, 15), (filled, 0, 1)]
        );
        assert!(life.entities.is_empty());
    }

    for count in [15, 16] {
        let (life, face) = pulse_containers(Block::Air, &[(326, 1), (325, count)]);
        assert_eq!(face, Block::Water);
        let mut expected = vec![(325, 0, 16)];
        if count == 16 {
            expected.push((325, 0, 1));
        }
        assert_eq!(
            life.machines.dispenser_stacks(DEVICE).collect::<Vec<_>>(),
            expected
        );
        assert!(life.entities.is_empty());
    }
}

#[test]
fn bucket_pulse_ejects_one_accessible_result_when_all_slots_stay_occupied() {
    for (target, face, id, outlet) in [
        (Block::Water, Block::Air, 326, TARGET),
        (Block::WetOakFence, Block::Fence, 326, SWITCH),
        (Block::Stone, Block::Stone, 325, SWITCH),
        (Block::Air, Block::Air, 325, TARGET),
    ] {
        let (life, after) = pulse_containers(target, &[(325, 16); 9]);
        assert_eq!(after, face);
        let mut expected = [(325, 0, 16); 9];
        expected[0].2 -= 1;
        assert_eq!(
            life.machines.dispenser_stacks(DEVICE).collect::<Vec<_>>(),
            expected
        );
        assert_eq!(life.entities.len(), 1);
        assert!(matches!(life.entities[0].body, Body::Drop(s) if s == Stack::one(id)));
        assert_eq!(life.entities[0].at, center(outlet), "{target:?}");
    }
}

#[test]
fn bottle_pulse_reads_the_fluid_without_draining_or_replacing_it() {
    for target in [
        Block::Water,
        Block::FlowingWater,
        Block::WaterFlow7,
        Block::FallingWater,
        Block::BubbleColumn,
        Block::BubbleColumnDown,
        Block::Kelp,
        Block::WetOakFence,
    ] {
        let (life, face) = pulse_containers(target, &[(374, 2)]);
        assert_eq!(face, target);
        assert_eq!(
            life.machines.dispenser_stacks(DEVICE).collect::<Vec<_>>(),
            [(374, 0, 1), (373, 0, 1)],
            "{target:?}"
        );
        assert!(life.entities.is_empty());
    }

    // One paid glass frees a slot even if every other slot is occupied.
    let mut loads = [(373, 1); 9];
    loads[0] = (374, 1);
    let (life, face) = pulse_containers(Block::Water, &loads);
    assert_eq!(face, Block::Water);
    assert_eq!(
        life.machines.dispenser_stacks(DEVICE).collect::<Vec<_>>(),
        [(373, 0, 1); 9]
    );
    assert!(life.entities.is_empty());
}

#[test]
fn bottle_pulse_spills_exactly_one_result_with_no_free_slot() {
    for (target, face, id, outlet) in [
        (Block::Water, Block::Water, 373, TARGET),
        (Block::WetOakFence, Block::WetOakFence, 373, SWITCH),
        (Block::Beehive5, Block::Beehive, 620, SWITCH),
        (Block::Stone, Block::Stone, 374, SWITCH),
        (Block::Air, Block::Air, 374, TARGET),
    ] {
        let (life, after) = pulse_containers(target, &[(374, 64); 9]);
        assert_eq!(after, face);
        let mut expected = [(374, 0, 64); 9];
        expected[0].2 -= 1;
        assert_eq!(
            life.machines.dispenser_stacks(DEVICE).collect::<Vec<_>>(),
            expected
        );
        assert_eq!(life.entities.len(), 1);
        assert!(matches!(life.entities[0].body, Body::Drop(s) if s == Stack::one(id)));
        assert_eq!(life.entities[0].at, center(outlet), "{target:?}");
    }
}

#[test]
fn bottle_pulse_ejects_unchanged_glass_when_neither_water_nor_honey_is_available() {
    for target in [Block::CauldronFull, Block::Lava, Block::BeeNest4] {
        let (life, face) = pulse_containers(target, &[(374, 1)]);
        assert_eq!(face, target);
        assert_eq!(life.machines.dispenser_stacks(DEVICE).count(), 0);
        assert_eq!(life.entities.len(), 1);
        assert!(matches!(life.entities[0].body, Body::Drop(s) if s == Stack::one(374)));
    }
}

#[test]
fn a_full_dispenser_can_spill_to_the_only_open_side() {
    let mut w = World::new(915);
    for p in [
        [7, 116, 8],
        [9, 116, 8],
        [8, 116, 7],
        [8, 116, 8],
        [8, 115, 8],
        [8, 117, 8],
    ] {
        w.set(p[0], p[1], p[2], Block::Stone);
    }
    w.set(8, 116, 9, Block::Air);
    assert_eq!(
        container_outlet(&mut w, [7, 116, 8], [-1, 0, 0]),
        center([8, 116, 9])
    );
}

#[test]
fn a_single_assigned_egg_in_the_dispenser_hatches_only_once() {
    for egg in crate::eggs::all().filter(|egg| egg.meta >= 132) {
        let mut w = World::new(915);
        let mut l = Life {
            time: 10,
            ..Life::default()
        };
        let device = [15, 110, 15];
        let lever = [15, 111, 15];
        for (p, b) in [(device, Block::Dispenser), (lever, Block::Lever)] {
            w.set(p[0], p[1], p[2], b);
            l.machines.edit(&mut w, p, [0., 0., -1.], [0, -1, 0]);
        }
        for x in 12..=18 {
            for z in 11..=17 {
                w.set(x, 109, z, Block::Stone);
            }
        }
        assert!(
            l.machines
                .load_dispenser(&mut w, device, 383, egg.meta.into(), 1)
        );
        for _ in 0..3 {
            l.machines.interact(&mut w, lever, 0);
            for _ in 0..5 {
                l.tick(&mut w, &[[15.5, 110., 18.5]]);
            }
            assert_eq!(l.entities.len(), 1, "{}", egg.name);
            match l.entities[0].body {
                Body::Young(k)
                    if matches!(
                        k,
                        Creature::Piglin
                            | Creature::Hoglin
                            | Creature::Zoglin
                            | Creature::Husk
                            | Creature::Frostbite
                            | Creature::Drowned
                    ) =>
                {
                    assert_eq!(k, egg.kind);
                    assert_eq!(l.entities[0].health, k.max_hp());
                }
                Body::Young(Creature::Frog) => {
                    assert!(egg.tadpole());
                    assert_eq!(l.entities[0].health, 6);
                }
                Body::Creature(k) => {
                    assert!(!egg.tadpole());
                    assert_eq!(k, egg.kind);
                }
                _ => panic!("wrong dispenser hatch for {}", egg.name),
            }
            l = serde_json::from_slice(&serde_json::to_vec(&l).unwrap()).unwrap();
        }
    }
}

#[test]
fn summoned_dragon_is_dispensed_once_without_starting_a_fight() {
    let mut w = World::new(915);
    let mut l = Life {
        time: 10,
        ..Life::default()
    };
    let device = [15, 110, 15];
    let lever = [15, 111, 15];
    for (p, b) in [(device, Block::Dispenser), (lever, Block::Lever)] {
        w.set(p[0], p[1], p[2], b);
        l.machines.edit(&mut w, p, [0., 0., -1.], [0, -1, 0]);
    }
    for x in 12..=18 {
        for z in 11..=17 {
            w.set(x, 109, z, Block::Stone);
        }
    }
    assert!(
        l.machines
            .load_dispenser(&mut w, device, 383, crate::eggs::DRAGON.into(), 1)
    );
    for _ in 0..3 {
        l.machines.interact(&mut w, lever, 0);
        for _ in 0..5 {
            l.tick(&mut w, &[[15.5, 110., 18.5]]);
        }
        assert!(l.encounter.dragon.is_none());
        assert_eq!(l.encounter.summons.len(), 1);
        assert_eq!(l.encounter.summons[0].crystals, 0);
    }
}
