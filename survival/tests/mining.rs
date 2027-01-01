use rustcraft_survival::{
    Stack, harvest,
    life::{Aim, Body, Command, Creature, Explorer, Life},
    progress::Mode,
};
use rustcraft_voxel::{Block, World, player::Player};

const STONE: [i32; 3] = [0, 114, -2];
fn aim() -> Aim {
    Aim {
        feet: [0.5, 113., 0.5],
        direction: [0., 0., -1.],
        slot: 0,
        hit: Some((STONE, [0, 114, -1])),
        can_place: false,
    }
}

#[test]
fn stone_uses_material_speed_and_separate_environmental_penalties() {
    for (tool, ticks) in [(0, 150), (270, 23), (274, 12), (257, 8), (278, 6), (285, 4)] {
        let info = harvest(1, tool, false, true).unwrap();
        assert_eq!(info.ticks, ticks);
        assert_eq!(info.drop.is_some(), tool != 0);
    }
    assert_eq!(harvest(1, 278, true, true).unwrap().ticks, 29);
    assert_eq!(harvest(1, 278, false, false).unwrap().ticks, 29);
    assert_eq!(harvest(1, 278, true, false).unwrap().ticks, 141);
    assert_eq!(harvest(49, 278, false, true).unwrap().ticks, 188);
    assert_eq!(harvest(35, 359, false, true).unwrap().ticks, 5);
}

#[test]
fn plant_cuts_pay_for_hardness_only_when_the_break_completes() {
    for (block, tool, ticks, wear) in [
        (Block::Bamboo, 267, 1, 2),
        (Block::BambooShoot, 761, 1, 2),
        (Block::Vines, 359, 3, 1),
        (Block::GlowLichen, 359, 3, 1),
        (Block::Pumpkin, 267, 20, 2),
    ] {
        let mut actor = Explorer::default();
        actor.pack.items.belt[0] = Some(Stack::one(tool));
        let mut life = Life::default();
        let mut world = World::new(7);
        world.set(0, 114, -2, block);
        for t in 1..=ticks {
            let out = life.act(&mut world, &mut actor, aim(), true, None);
            let done = t == ticks;
            assert_eq!(out.changed, done.then_some(STONE), "{block:?} {t}");
            assert_eq!(
                actor.pack.items.belt[0].unwrap().damage(),
                if done { wear } else { 0 },
                "{block:?} {t}"
            );
        }
    }
}

#[test]
fn held_breaks_and_previews_agree_at_fractional_damage_boundaries() {
    for (material, tool, duration, drops) in [
        (4, 0, 201, false),
        (4, 270, 30, true),
        (30, 0, 401, false),
        (49, 270, 2501, false),
        (56, 285, 26, false),
        (67, 0, 201, false),
        (235, 257, 8, true),
    ] {
        let result = harvest(material, tool, false, true).unwrap();
        assert_eq!(result.ticks, duration, "{material} with {tool}");
        assert_eq!(result.drop.is_some(), drops);
        let mut life = Life::default();
        let mut actor = Explorer::default();
        let mut world = World::new(7);
        world.set(0, 114, -2, Block::from_launch_id(material).unwrap());
        actor.pack.items.belt[0] = (tool != 0).then(|| Stack::one(tool));
        for t in 1..=duration {
            let out = life.act(&mut world, &mut actor, aim(), true, None);
            assert_eq!(out.changed, (t == duration).then_some(STONE));
            if t < duration {
                assert!((0.0..1.0).contains(&actor.progress));
            }
        }
        assert_eq!(actor.progress, 0.);
        assert_eq!(
            life.entities
                .iter()
                .any(|e| matches!(e.body, Body::Drop(_))),
            drops
        );
    }
}

#[test]
fn plates_and_brewing_stands_drop_without_a_pick() {
    for (id, product) in [(70, 70), (117, 379)] {
        let bare = harvest(id, 0, false, true).unwrap();
        assert_eq!(bare.ticks, 15);
        assert_eq!(bare.drop, Some(Stack::one(product)));
        assert_eq!(harvest(id, 270, false, true).unwrap().ticks, 8);
    }
}

#[test]
fn changing_environment_preserves_work_and_switching_slots_does_not() {
    let mut life = Life::default();
    let mut actor = Explorer::default();
    let mut world = World::new(7);
    world.set(0, 114, -2, Block::Stone);
    actor.pack.items.belt[0] = Some(Stack::one(274));
    actor.pack.items.belt[1] = actor.pack.items.belt[0];
    life.act(&mut world, &mut actor, aim(), true, None);
    let first = actor.progress;
    let mut player = Player::new(7);
    player.relocate(aim().feet);
    assert!(!player.grounded());
    life.act_from(&mut world, &mut actor, aim(), true, None, Some(&player));
    assert!((actor.progress / first - 1.2).abs() < 0.001);
    world.set(0, 114, 0, Block::Water);
    life.act_from(&mut world, &mut actor, aim(), true, None, Some(&player));
    assert!((actor.progress / first - 1.24).abs() < 0.001);
    world.set(0, 114, 0, Block::Air);
    life.act(&mut world, &mut actor, Aim { slot: 1, ..aim() }, true, None);
    assert_eq!(actor.progress, first);
    life.act(&mut world, &mut actor, aim(), false, None);
    assert_eq!(actor.progress, 0.);
}

#[test]
fn held_mining_pauses_after_break_and_fresh_click_starts_immediately() {
    let mut life = Life::default();
    let mut actor = Explorer::default();
    let mut world = World::new(7);
    world.set(0, 114, -2, Block::Stone);
    actor.pack.items.belt[0] = Some(Stack::one(278));
    for i in 1..=6 {
        let out = life.act(&mut world, &mut actor, aim(), true, None);
        assert_eq!(out.changed.is_some(), i == 6);
    }
    assert_eq!(actor.pack.items.belt[0].unwrap().damage(), 1);
    world.set(0, 114, -2, Block::Stone);
    for _ in 0..5 {
        life.act(&mut world, &mut actor, aim(), true, None);
        assert_eq!(actor.mining_cell(), None);
    }
    life.act(&mut world, &mut actor, aim(), true, None);
    assert_eq!(actor.mining_cell(), Some(STONE));
    actor.mode = Mode::Creative;
    let click = Some(Command::Attack);
    assert_eq!(
        life.act(&mut world, &mut actor, aim(), true, click).changed,
        Some(STONE)
    );
    world.set(0, 114, -2, Block::Stone);
    assert_eq!(
        life.act(&mut world, &mut actor, aim(), true, None).changed,
        None
    );
    assert_eq!(
        life.act(&mut world, &mut actor, aim(), true, click).changed,
        Some(STONE)
    );
    assert_eq!(actor.pack.items.belt[0].unwrap().damage(), 1);
}

#[test]
fn one_swing_cannot_damage_an_entity_and_the_block_behind_it() {
    for mode in [Mode::Survival, Mode::Creative] {
        let mut life = Life::default();
        let mut actor = Explorer::default();
        actor.mode = mode;
        let mut world = World::new(7);
        world.set(0, 114, -2, Block::Stone);
        life.entity([0.5, 113., -0.35], Body::Creature(Creature::Zombie), 20);
        actor.pack.items.belt[0] = Some(Stack::one(261));
        // A bow swung by hand deals 0.94 to a zombie. A second charged hit
        // reveals the first wound even though the display rounds health up.
        for (tick, command, health) in [
            (0, Some(Command::Attack), 20),
            (0, None, 20),
            (0, Some(Command::Attack), 20),
            (24, Some(Command::Attack), 19),
        ] {
            life.time = tick;
            let out = life.act(&mut world, &mut actor, aim(), true, command);
            assert!(out.changed.is_none());
            assert_eq!(actor.mining_cell(), None);
            assert_eq!(life.entities[0].health, health);
            assert_eq!(world.get(0, 114, -2), Block::Stone);
        }
        assert_eq!(actor.pack.items.belt[0].unwrap().damage(), 0);
        // Let immunity expire before checking occlusion.
        life.time += 24;
        life.entities[0].at[2] = -2.45;
        life.act(&mut world, &mut actor, aim(), true, Some(Command::Attack));
        assert_eq!(life.entities[0].health, 19);
        assert_eq!(world.get(0, 114, -2) == Block::Air, mode == Mode::Creative);
    }
}

fn with_rank(id: u16, spell: u8, rank: u8) -> Stack {
    let mut stack = Stack::one(id);
    let roll = (0..2048)
        .filter_map(|s| rustcraft_survival::enchant::roll(id, 30, s))
        .find(|effects| effects.level(spell) == rank)
        .expect("available enchantment");
    stack.enchant(roll);
    stack
}

#[test]
fn a_real_eye_ray_applies_affinity_only_to_the_water_penalty() {
    let helmet = with_rank(310, 6, 1);
    for (grounded, slot, ticks) in [
        (true, None, 29),
        (false, None, 141),
        (true, Some(0), 6),
        (false, Some(0), 29),
        (true, Some(1), 29),
    ] {
        let mut w = World::new(7);
        let mut life = Life::default();
        let mut a = Explorer::default();
        let mut p = Player::new(7);
        p.relocate(aim().feet);
        p.yaw = 0.;
        p.pitch = 0.;
        a.pack.items.belt[0] = Some(Stack::one(278));
        if let Some(slot) = slot {
            a.gear.armor[slot] = Some(helmet);
        }
        w.set(0, 112, 0, Block::Stone);
        w.set(0, 113, 0, Block::Water);
        w.set(0, 114, 0, Block::Water);
        w.set(0, 114, -1, Block::Air);
        w.set(0, 114, -2, Block::Stone);
        if grounded {
            p.step(&mut w, Default::default(), false, 0.05);
        }
        assert_eq!(p.grounded(), grounded);
        assert!(w.medium(p.eye().to_array()).is_water());
        for t in 1..=ticks {
            let target =
                rustcraft_survival::placement::target(&mut w, &p, a.pack.items.belt[0]).unwrap();
            assert_eq!(target.hit.0, STONE);
            let action = Aim {
                hit: Some(target.hit),
                direction: p.forward().into(),
                ..aim()
            };
            let out = life.act_from(&mut w, &mut a, action, true, None, Some(&p));
            assert_eq!(out.changed, (t == ticks).then_some(STONE));
        }
        assert_eq!(a.pack.items.belt[0].unwrap().damage(), 1);
        assert!(matches!(life.entities[0].body, Body::Drop(s) if s == Stack::one(4)));
    }
}

#[test]
fn only_transient_changes_keep_work_and_closing_or_losing_aim_clears_it() {
    let mut world = World::new(7);
    let mut life = Life::default();
    let mut a = Explorer::default();
    for (before, after, continues) in [
        (Block::Furnace, Block::LitFurnace, true),
        (Block::Furnace, Block::FurnaceEast, false),
        (Block::IronDoor, Block::OpenIronDoor, true),
        (Block::Trapdoor, Block::OpenTrapdoor, true),
        (Block::Tideglass, Block::Tideglass9, true),
        (Block::Lever, Block::OnLever, true),
        (Block::StoneButton, Block::DownButton, true),
        (Block::StonePlate, Block::DownStonePlate, true),
        (Block::WoodPlate, Block::DownWoodPlate, true),
        (Block::PoweredRail, Block::ActiveRail, true),
        (Block::DetectorRail, Block::ActiveDetectorRail, true),
        (Block::Wool, Block::BlueWool, false),
        (Block::Slab, Block::BrickSlab, false),
    ] {
        life.close(&mut a, aim().feet);
        assert!(a.mining_cell().is_none());
        world.set(0, 114, -2, before);
        life.act(&mut world, &mut a, aim(), true, None);
        let first = a.progress;
        world.set(0, 114, -2, after);
        life.act(&mut world, &mut a, aim(), true, None);
        assert_eq!(
            a.progress,
            first * if continues { 2. } else { 1. },
            "{before:?}"
        );
    }
    for (target, cmd) in [
        (Aim { hit: None, ..aim() }, None),
        (Aim { slot: 9, ..aim() }, None),
        (aim(), Some(Command::Use)),
    ] {
        life.act(&mut world, &mut a, aim(), true, None);
        assert!(a.progress > 0.);
        life.act(&mut world, &mut a, target, true, cmd);
        assert!(a.mining_cell().is_none() && a.progress == 0.);
    }
    assert!(life.entities.is_empty());
}

#[test]
fn upper_half_never_removes_a_stranger_and_an_unregistered_pair_drops_once() {
    let mut w = World::new(7);
    let mut life = Life::default();
    let mut a = Explorer::default();
    a.pack.items.belt[0] = Some(Stack::one(278));
    w.set(0, 114, -2, Block::UpperIronDoor);
    for under in [Block::Stone, Block::WoodDoor, Block::UpperIronDoor] {
        w.set(0, 113, -2, under);
        for mode in [Mode::Creative, Mode::Survival] {
            a.mode = mode;
            let out = life.act(&mut w, &mut a, aim(), true, None);
            assert!(out.changed.is_none() && a.mining_cell().is_none());
            assert_eq!(w.get(0, 113, -2), under);
        }
    }
    w.set(0, 113, -2, Block::IronDoor);
    for t in 1..=19 {
        let out = life.act(&mut w, &mut a, aim(), true, None);
        assert_eq!(out.changed, (t == 19).then_some([0, 113, -2]));
    }
    for y in [113, 114] {
        assert_eq!(w.get(0, y, -2), Block::Air);
    }
    assert_eq!(life.entities.len(), 1);
    assert!(matches!(life.entities[0].body, Body::Drop(s) if s == Stack::one(330)));
    assert_eq!(a.pack.items.belt[0].unwrap().damage(), 1);
}

#[test]
fn iron_doors_and_ender_chests_prefer_a_pick_but_also_drop_by_hand() {
    let silk = with_rank(258, 33, 1);
    for block in [Block::IronDoor, Block::UpperIronDoor, Block::EnderChest] {
        let time = |tool| harvest(block.launch_id(), tool, false, true).unwrap().ticks;
        assert!(time(278) < time(0));
        assert_eq!(time(258), time(0));
        for held in [
            None,
            Some(Stack::one(258)),
            Some(Stack::one(278)),
            Some(silk),
        ] {
            let (mut life, mut a) = (Life::default(), Explorer::default());
            let mut private = [None; 27];
            private[7] = Some(Stack::one(264));
            a.restore_ender_slots(private);
            a.pack.items.belt[0] = held;
            let mut w = World::with_generator(7, rustcraft_voxel::Generator::Void);
            w.set(0, 114, -2, block);
            if let Some(([x, y, z], other)) = block.door_partner(STONE) {
                w.set(x, y, z, other);
            }
            assert!((0..time(0)).any(|_| {
                life.act(&mut w, &mut a, aim(), true, None)
                    .changed
                    .is_some()
            }));
            assert_eq!(w.get(0, 114, -2), Block::Air);
            if let Some(([x, y, z], _)) = block.door_partner(STONE) {
                assert_eq!(w.get(x, y, z), Block::Air);
            }
            let expected = match block {
                Block::EnderChest if held == Some(silk) => Stack::one(240),
                Block::EnderChest => Stack {
                    count: 8,
                    ..Stack::one(49)
                },
                _ => Stack::one(330),
            };
            assert_eq!(life.entities.len(), 1, "{block:?} {held:?}");
            assert!(matches!(life.entities[0].body, Body::Drop(s) if s == expected));
            assert_eq!(a.ender_slots(), &private);
        }
    }
}

#[test]
fn shearing_preserves_variant_and_spends_the_last_use_only_on_success() {
    let mut w = World::new(7);
    let mut life = Life::default();
    let mut a = Explorer::default();
    a.pack.items.belt[0] = Some(Stack {
        meta: 237,
        ..Stack::one(359)
    });
    for b in [Block::Bedrock, Block::Fire, Block::Fern] {
        w.set(0, 114, -2, b);
        life.act(&mut w, &mut a, aim(), true, None);
        assert_eq!(a.pack.items.belt[0].is_none(), b == Block::Fern);
    }
    assert_eq!(life.entities.len(), 1);
    assert!(matches!(
        life.entities[0].body,
        Body::Drop(Stack {
            id: 31,
            meta: 2,
            count: 1
        })
    ));
}

#[test]
fn silk_never_releases_a_silverfish_or_bypasses_a_pick_tier() {
    let mut w = World::new(7);
    for (b, id, enchanted, drop, fish) in [
        (Block::InfestedStone, 278, true, Some(1), false),
        (Block::InfestedStone, 278, false, None, true),
        (Block::DiamondOre, 270, true, None, false),
        (Block::DiamondOre, 278, true, Some(56), false),
    ] {
        let mut life = Life::default();
        let mut a = Explorer::default();
        a.pack.items.belt[0] = Some(if enchanted {
            with_rank(id, 33, 1)
        } else {
            Stack::one(id)
        });
        w.set(0, 114, -2, b);
        assert!((0..=300).any(|_| {
            life.act(&mut w, &mut a, aim(), true, None)
                .changed
                .is_some()
        }));
        let items: Vec<_> = life
            .entities
            .iter()
            .filter_map(|e| {
                if let Body::Drop(s) = e.body {
                    Some(s)
                } else {
                    None
                }
            })
            .collect();
        assert_eq!(items, drop.map(Stack::one).into_iter().collect::<Vec<_>>());
        assert_eq!(life.entities.len(), items.len() + usize::from(fish));
        assert_eq!(
            life.entities
                .iter()
                .any(|e| matches!(e.body, Body::Creature(Creature::Silverfish))),
            fish
        );
        assert!(life.encounter.view(aim().feet).rewards.is_empty());
    }
}

#[test]
fn ore_lights_on_use_or_contact_without_blocking_placement_or_powering_a_wire() {
    for (dark, lit) in [
        (Block::RedstoneOre, Block::GlowingOre),
        (Block::DeepslateRedstoneOre, Block::DeepslateGlowingOre),
    ] {
        let mut w = World::new(77);
        let mut life = Life::default();
        let mut a = Explorer::default();
        a.pack.items.belt[0] = Some(Stack::one(4));
        w.set(0, 114, -2, dark);
        w.set(0, 114, -1, Block::Air);
        let out = life.act(
            &mut w,
            &mut a,
            Aim {
                can_place: true,
                ..aim()
            },
            false,
            Some(Command::Use),
        );
        assert_eq!(out.changed, Some([0, 114, -1]));
        assert_eq!(w.get(0, 114, -1), Block::Cobblestone);
        assert_eq!(w.get(0, 114, -2), lit);
        assert!(life.take_changes().contains(&STONE));
        let mut data = Vec::new();
        w.snapshot().write_to(&mut data).unwrap();
        let mut w = World::from_bytes(&data).unwrap();
        assert_eq!(w.get(0, 114, -2).emission(), 9);
        assert!((1..=20000).any(|time| {
            life.environment
                .tick_phase(&mut w, time, 6000, &[aim().feet]);
            w.get(0, 114, -2) == dark
        }));
        let mut player = Player::new(77);
        player.relocate([0.5, 115., -1.5]);
        player.step(&mut w, Default::default(), false, 0.05);
        assert!(player.grounded());
        player.sneaking = true;
        life.tick_players(&mut w, [(&a, &player)]);
        assert_eq!(w.get(0, 114, -2), dark);
        player.sneaking = false;
        life.tick_players(&mut w, [(&a, &player)]);
        assert_eq!(w.get(0, 114, -2), lit);
        assert_eq!(life.machines.signal(STONE), 0);
    }
}

#[test]
fn melee_tools_protect_creative_blocks_and_missed_spear_jabs_never_mine() {
    for id in [
        267, 268, 272, 276, 283, 663, 761, 531, 678, 533, 534, 535, 536, 537, 538, 539, 722,
    ] {
        for mode in [Mode::Creative, Mode::Survival] {
            let mut actor = Explorer::default();
            actor.mode = mode;
            actor.pack.items.belt[0] = Some(Stack::one(id));
            let mut world = World::new(7);
            world.set(0, 114, -2, Block::Dirt);
            let mut life = Life::default();
            let ticks = if mode == Mode::Creative {
                1
            } else {
                harvest(3, id, false, true).unwrap().ticks
            };
            let blocked = (533..=539).contains(&id) || mode == Mode::Creative && id != 722;
            for tick in 1..=ticks {
                let out = life.act(&mut world, &mut actor, aim(), true, None);
                let done = !blocked && tick == ticks;
                assert_eq!(out.changed, done.then_some(STONE), "{id} {mode:?}");
                let wear = if done && mode == Mode::Survival {
                    if id == 722 { 1 } else { 2 }
                } else {
                    0
                };
                assert_eq!(
                    actor.pack.items.belt[0].unwrap().damage(),
                    wear,
                    "{id} {mode:?}"
                );
            }
            assert_eq!(
                world.get(0, 114, -2),
                if blocked { Block::Dirt } else { Block::Air }
            );
        }
    }
}

#[test]
fn successful_melee_spends_only_the_appropriate_cost_and_ignores_repeat_contact() {
    // Health after one and two full hits, including the fraction carried by armor.
    for (id, cost, first, second) in [
        (290, 2, 20, 19),
        (291, 2, 20, 19),
        (292, 2, 20, 19),
        (293, 2, 20, 19),
        (294, 2, 20, 19),
        (667, 2, 20, 19),
        (722, 2, 20, 19),
        (258, 2, 12, 3),
        (267, 1, 15, 9),
        (359, 0, 20, 19),
        (261, 0, 20, 19),
    ] {
        for mode in [Mode::Survival, Mode::Hardcore, Mode::Creative] {
            let mut life = Life::default();
            let mut actor = Explorer::default();
            actor.mode = mode;
            let mut world = World::new(7);
            world.set(0, 114, -2, Block::Stone);
            life.entity([0.5, 113., -0.35], Body::Creature(Creature::Zombie), 20);
            actor.pack.items.belt[0] = Some(Stack::one(id));
            let cost = if mode == Mode::Creative { 0 } else { cost };
            for (tick, health, wear) in [(0, first, cost), (0, first, cost), (24, second, 2 * cost)]
            {
                life.time = tick;
                life.act(&mut world, &mut actor, aim(), false, Some(Command::Attack));
                assert_eq!(life.entities[0].health, health, "{id} {mode:?} tick {tick}");
                assert_eq!(
                    actor.pack.items.belt[0].unwrap().damage(),
                    wear,
                    "{id} {mode:?} tick {tick}"
                );
            }
        }
    }
}

#[test]
fn unbreaking_checks_each_point_on_both_stripping_and_melee() {
    use rustcraft_survival::life::FieldAction;
    let tool = with_rank(258, 34, 3);
    let mut world = World::new(7);
    let mut hit_costs = [0; 3];
    let mut strip_costs = [0; 2];
    for time in 0..128 {
        let mut life = Life::default();
        life.time = time;
        let mut actor = Explorer::default();
        actor.pack.items.belt[0] = Some(tool);
        world.set(0, 114, -2, Block::Log);
        let change = life.act(&mut world, &mut actor, aim(), false, Some(Command::Use));
        assert_eq!(change.field_action, Some(FieldAction::Strip));
        let after = actor.pack.items.belt[0].unwrap();
        assert_eq!(after.spells(), tool.spells());
        strip_costs[usize::from(after.damage())] += 1;
        life.entity([0.5, 113., -0.35], Body::Creature(Creature::Zombie), 20);
        actor.pack.items.belt[0] = Some(tool);
        life.act(&mut world, &mut actor, aim(), false, Some(Command::Attack));
        assert!(life.entities[0].health < 20);
        let hit = actor.pack.items.belt[0].unwrap();
        assert_eq!(hit.spells(), tool.spells());
        hit_costs[usize::from(hit.damage())] += 1;
    }
    assert!(strip_costs.iter().all(|&n| n > 0), "{strip_costs:?}");
    assert!(hit_costs.iter().all(|&n| n > 0), "{hit_costs:?}");
}

#[test]
fn infested_masonry_only_yields_the_matching_clean_host_with_silk_touch() {
    use Block::*;
    use rustcraft_survival::{Difficulty, placement};
    let mut world = World::new(7);
    let silk = with_rank(279, 33, 1);
    for (material, id, clean, ticks) in [
        (InfestedStone, 97, Stone, [23, 12, 6, 4, 3, 2]),
        (
            InfestedChiseledStoneBricks,
            4240,
            ChiseledStoneBricks,
            [23, 12, 6, 4, 3, 2],
        ),
        (InfestedCobblestone, 4241, Cobblestone, [30, 15, 8, 5, 4, 3]),
        (
            InfestedCrackedStoneBricks,
            4242,
            CrackedStoneBricks,
            [23, 12, 6, 4, 3, 2],
        ),
        (InfestedDeepslate, 4243, Deepslate, [45, 23, 12, 8, 6, 4]),
        (InfestedDeepslateX, 4243, DeepslateX, [45, 23, 12, 8, 6, 4]),
        (InfestedDeepslateZ, 4243, DeepslateZ, [45, 23, 12, 8, 6, 4]),
        (
            InfestedMossyStoneBricks,
            4244,
            MossyStoneBricks,
            [23, 12, 6, 4, 3, 2],
        ),
        (InfestedStoneBricks, 4245, StoneBricks, [23, 12, 6, 4, 3, 2]),
    ] {
        assert_eq!(material.infested_host(), Some(clean));
        assert_eq!(clean.infested(), Some(material));
        assert_eq!(placement::pick(material), Some(Stack::one(id)));
        let portable = placement::block(Stack::one(id)).unwrap();
        assert_eq!(portable, Block::from_launch_id(id).unwrap());
        if id != 97 {
            let full = Stack {
                count: 64,
                ..Stack::one(id)
            };
            assert!(full.valid());
            assert_eq!(Block::from_item(id, 1), None);
            assert!(!Stack { meta: 1, ..full }.valid());
            assert!(!Stack { count: 65, ..full }.valid());
        }
        for (tool, expected) in [0, 270, 274, 257, 278, 285].into_iter().zip(ticks) {
            let rate = harvest(id, tool, false, true).unwrap();
            assert_eq!(rate.ticks, expected, "{material:?} tool {tool}");
            assert_eq!(rate.drop, None);
        }
        for (mode, difficulty, tool, fish) in [
            (Mode::Survival, Difficulty::Normal, None, true),
            (
                Mode::Hardcore,
                Difficulty::Hard,
                Some(Stack::one(278)),
                true,
            ),
            (Mode::Survival, Difficulty::Peaceful, None, false),
            (Mode::Creative, Difficulty::Normal, None, false),
            (Mode::Survival, Difficulty::Normal, Some(silk), false),
        ] {
            let mut life = Life::default();
            life.rules.difficulty = difficulty;
            life.rules.spawn_monsters = false;
            let mut actor = Explorer::default();
            actor.mode = mode;
            actor.pack.items.belt[0] = tool;
            world.set(0, 114, -2, material);
            let ticks = if mode == Mode::Creative {
                1
            } else if mode == Mode::Hardcore {
                ticks[4]
            } else {
                ticks[0]
            };
            for t in 1..=ticks {
                let result = life.act(&mut world, &mut actor, aim(), true, None);
                assert_eq!(
                    result.changed,
                    (t == ticks).then_some(STONE),
                    "{mode:?} {material:?} at {t}"
                );
            }
            assert_eq!(world.get(0, 114, -2), Air);
            if fish {
                assert_eq!(life.entities.len(), 1);
                assert!(matches!(
                    life.entities[0].body,
                    Body::Creature(Creature::Silverfish)
                ));
            } else if tool == Some(silk) {
                assert_eq!(life.entities.len(), 1);
                assert!(
                    matches!(life.entities[0].body, Body::Drop(s) if Some(s) == placement::pick(clean))
                );
            } else {
                assert!(life.entities.is_empty());
            }
        }
    }
}
