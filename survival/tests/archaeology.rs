use rustcraft_survival::{
    CraftGrid, Stack, creative, harvest,
    life::{Aim, Body, Command, Explorer, Life, brush_loot},
    placement,
    progress::{Goal, Mode},
};
use rustcraft_voxel::{Block, Block::*, World};

const BRUSHABLE: [Block; 8] = [
    SuspiciousSand,
    SuspiciousGravel,
    DesertWellSand,
    WarmRuinSand,
    ColdRuinGravel,
    TrailGravel,
    RareTrailGravel,
    DesertPyramidSand,
];
const CELL: [i32; 3] = [15, 116, 0];
const AIM: Aim = Aim {
    feet: [18.5, 115., 0.5],
    direction: [-1., 0., 0.],
    slot: 0,
    hit: Some((CELL, [16, 116, 0])),
    can_place: false,
};

fn setup(block: Block) -> (World, Life, Explorer) {
    setup_seed(43, block)
}

fn setup_seed(seed: u64, block: Block) -> (World, Life, Explorer) {
    let mut world = World::new(seed);
    let mut life = Life::default();
    life.rules.spawn_animals = false;
    life.rules.spawn_monsters = false;
    world.set(15, 115, 0, Stone);
    life.change(&mut world, CELL, block);
    let mut actor = Explorer::default();
    actor.pack.items.belt[0] = Some(Stack::one(679));
    (world, life, actor)
}

fn drops(life: &Life) -> Vec<([f32; 3], Stack)> {
    life.entities
        .iter()
        .filter_map(|e| match e.body {
            Body::Drop(s) => Some((e.at, s)),
            _ => None,
        })
        .collect()
}

fn reload(world: &mut World, life: &mut Life) {
    let mut bytes = Vec::new();
    world.snapshot().write_to(&mut bytes).unwrap();
    *world = World::from_bytes(&bytes).unwrap();
    *life = serde_json::from_slice(&serde_json::to_vec(life).unwrap()).unwrap();
}

fn hold(world: &mut World, life: &mut Life, a: &mut Explorer, n: usize) {
    for i in 0..n {
        life.tick(world, &[AIM.feet]);
        life.act(
            world,
            a,
            AIM,
            false,
            Some(if i == 0 {
                Command::Use
            } else {
                Command::RepeatUse
            }),
        );
    }
}

#[test]
fn brush_recipe_and_portability() {
    let mut grid = CraftGrid::default();
    for (slot, id) in [(1, 288), (4, 605), (7, 280)] {
        grid.slots[slot] = Some(Stack::one(id));
    }
    assert_eq!(grid.result(false), None);
    assert_eq!(grid.result(true), Some(Stack::one(679)));
    assert_eq!(Stack::one(679).durability().unwrap().remaining, 64);
    grid.slots.swap(1, 7);
    assert_ne!(grid.result(true), Some(Stack::one(679)));
    for (key, id) in [
        ("suspicious_sand", 4335),
        ("suspicious_gravel", 4336),
        ("brush", 679),
        ("arms_up_pottery_sherd", 680),
        ("brewer_pottery_sherd", 681),
        ("suspicious_stew", 682),
    ] {
        let stack = Stack::one(id);
        assert!(stack.valid());
        assert_eq!(
            creative::search("")
                .filter(|(i, s, _)| s.id == id && creative::key(usize::from(*i)) == Some(key))
                .count(),
            1
        );
    }
    assert_eq!(DesertWellSand.launch_id(), 4335);
    assert_eq!(DesertWellSand.dusted(), Some(0));
    assert_eq!(TestOptionalFailed.state_id(), 11657);
    assert_eq!(WarmRuinSand.state_id(), 11658);
    assert_eq!(WarmRuinSand3West.state_id(), 11676);
    assert_eq!(WarmRuinSand.launch_id(), 4335);
    assert_eq!(CakeSix.state_id(), 11677);
    assert_eq!(ColdRuinGravel.state_id(), 11678);
    assert_eq!(ColdRuinGravel3West.state_id(), 11696);
    assert_eq!(ColdRuinGravel.launch_id(), 4336);
    assert_eq!(WarmRuinSand.with_dust(4, [0, 1, 0]), None);
    assert_eq!(WarmRuinSand.with_dust(1, [1, 1, 0]), None);
    let mut poses = 0;
    for &b in Block::ALL {
        let Some(stage) = b.dusted() else { continue };
        poses += 1;
        let item = Stack::one(b.launch_id());
        assert_eq!(placement::pick(b), Some(item));
        let placed = placement::block(item).unwrap();
        assert!(!placed.is_well_sand());
        assert!(!placed.is_warm_ruin_sand());
        assert!(!placed.is_cold_ruin_gravel());
        assert!(!placed.is_trail_gravel() && !placed.is_rare_trail_gravel());
        assert!(!placed.is_pyramid_sand());
        assert_eq!(placed.dusted(), Some(0));
        assert_eq!(brush_loot(43, CELL, placed), None);
        assert_eq!(
            b.with_dust(stage, b.brush_face().unwrap_or([1, 0, 0])),
            Some(b)
        );
        assert_eq!(harvest(item.id, 277, false, true).unwrap().drop, None);
        assert!(!Stack { meta: 1, ..item }.valid());
    }
    assert_eq!(poses, 8 + 6 * 19);
}

#[test]
fn ocean_ruin_sherds_append_guarded_stacks_to_creative() {
    assert_eq!(creative::key(1639), Some("ominous_banner"));
    for (slot, id, key) in [
        (1640, 693, "angler_pottery_sherd"),
        (1641, 694, "shelter_pottery_sherd"),
        (1642, 695, "snort_pottery_sherd"),
        (1643, 696, "blade_pottery_sherd"),
        (1644, 697, "explorer_pottery_sherd"),
        (1645, 698, "mourner_pottery_sherd"),
        (1646, 699, "plenty_pottery_sherd"),
    ] {
        let stack = Stack {
            count: 64,
            ..Stack::one(id)
        };
        assert_eq!(creative::key(slot), Some(key));
        assert_eq!(creative::stack(slot), Some(stack));
        assert!(placement::block(stack).is_none());
        let mut data = serde_json::to_value(stack).unwrap();
        assert_eq!(data["meta"]["material"], 0);
        assert_eq!(
            serde_json::from_value::<Stack>(data.clone()).unwrap(),
            stack
        );
        data["meta"]["material"] = 1.into();
        assert!(serde_json::from_value::<Stack>(data).is_err());
        assert!(!Stack { count: 65, ..stack }.valid());
    }
}

#[test]
fn ocean_ruin_tickets_keep_their_prize_across_every_pose() {
    // One seed for each consecutive residue of the cell roll modulo 15.
    let seeds = [6, 4, 2, 16, 10, 48, 13, 18, 17, 0, 1, 20, 9, 21, 36];
    let tickets = [
        263, 263, 388, 388, 296, 296, 290, 290, 371, 371, 693, 694, 4375, 695, 258,
    ];
    let cold = [
        263, 263, 388, 388, 296, 296, 290, 290, 371, 371, 696, 697, 698, 699, 258,
    ];
    for ((seed, id), cold_id) in seeds.into_iter().zip(tickets).zip(cold) {
        let expected = Stack::one(id);
        assert!(expected.valid());
        for &block in &Block::ALL[WarmRuinSand as usize..=WarmRuinSand3West as usize] {
            assert!(block.is_warm_ruin_sand() && !block.is_well_sand());
            assert_eq!(brush_loot(seed, CELL, block), Some(expected));
        }
        let cold_expected = Stack::one(cold_id);
        assert!(cold_expected.valid());
        for &block in &Block::ALL[ColdRuinGravel as usize..=ColdRuinGravel3West as usize] {
            assert!(block.is_cold_ruin_gravel() && !block.is_warm_ruin_sand());
            assert_eq!(brush_loot(seed, CELL, block), Some(cold_expected));
        }
        for blank in [
            SuspiciousSand,
            SuspiciousSand2,
            SuspiciousGravel3,
            Sand,
            Gravel,
        ] {
            assert_eq!(brush_loot(seed, CELL, blank), None);
        }
    }
    assert_eq!(brush_loot(9, CELL, DesertWellSand), Some(Stack::one(280)));
}

#[test]
fn two_diggers_share_one_clock_one_face_and_one_payout_across_reload() {
    shared_dig(43, DesertWellSand, Stack::one(388));
    shared_dig(9, WarmRuinSand, Stack::one(4375));
    shared_dig(9, ColdRuinGravel, Stack::one(698));
    shared_dig(2, RareTrailGravel, Stack::one(2278));
    shared_dig(56, TrailGravel, Stack::checked(160, 2, 1).unwrap());
    shared_dig(18, DesertPyramidSand, Stack::one(740));
}

fn shared_dig(seed: u64, source: Block, prize: Stack) {
    let (mut w, mut life, mut a) = setup_seed(seed, source);
    let mut other = Explorer::default();
    other.owner = a.owner + 1;
    other.pack.items.belt[0] = Some(Stack::one(679));
    let opposite = Aim {
        feet: [12.5, 115., 0.5],
        direction: [1., 0., 0.],
        hit: Some((CELL, [14, 116, 0])),
        ..AIM
    };
    assert_eq!(brush_loot(w.seed(), CELL, source), Some(prize));
    for i in 1..=96 {
        life.tick(&mut w, &[AIM.feet, opposite.feet]);
        let command = if i == 1 || i == 42 {
            Command::Use
        } else {
            Command::RepeatUse
        };
        // Let the opposite face win the race on every tick after reload.
        let mut players = [(&mut a, AIM), (&mut other, opposite)];
        if i > 41 {
            players.reverse();
        }
        for (player, aim) in players {
            life.act(&mut w, player, aim, false, Some(command));
        }
        if i == 41 {
            reload(&mut w, &mut life);
        }
        let block = w.get(15, 116, 0);
        assert_eq!(a.journal.count(Goal::SalvageSherd), u32::from(i >= 6));
        assert_eq!(other.journal.count(Goal::SalvageSherd), 0);
        if i < 96 {
            let stage = match i {
                1..=5 => 0,
                6..=25 => 1,
                26..=55 => 2,
                _ => 3,
            };
            assert_eq!(block.dusted(), Some(stage), "tick {i}");
            assert_eq!(block.brush_face(), (i >= 6).then_some([1, 0, 0]));
            assert_eq!(brush_loot(w.seed(), CELL, block), Some(prize));
            assert!(drops(&life).is_empty());
            assert_eq!(a.pack.items.belt[0], Some(Stack::one(679)));
            assert_eq!(other.pack.items.belt[0], Some(Stack::one(679)));
        }
    }
    assert_eq!(w.get(15, 116, 0), source.brush_host().unwrap());
    assert_eq!(a.pack.items.belt[0], Some(Stack::one(679)));
    assert_eq!(other.pack.items.belt[0].unwrap().damage(), 1);
    reload(&mut w, &mut life);
    life.act(&mut w, &mut other, opposite, false, Some(Command::Use));
    assert_eq!(drops(&life), vec![([16.5, 116.3, 0.5], prize)]);
}

#[test]
fn uncovering_loot_credits_the_first_stroke_once_even_when_the_dust_resets() {
    for block in [DesertWellSand, SuspiciousSand, SuspiciousGravel] {
        let (mut w, mut life, mut a) = setup(block);
        let mut b = Explorer::default();
        b.owner = a.owner + 1;
        b.pack.items.belt[0] = Some(Stack::one(679));
        b.received_item(Stack::one(680));
        hold(&mut w, &mut life, &mut a, 5);
        assert_eq!(a.journal.count(Goal::SalvageSherd), 0);
        hold(&mut w, &mut life, &mut b, 1);
        assert_eq!(b.journal.has(Goal::SalvageSherd), block == DesertWellSand);
        for _ in 0..40 {
            life.tick(&mut w, &[AIM.feet]);
        }
        assert_eq!(w.get(15, 116, 0), block);
        reload(&mut w, &mut life);
        hold(&mut w, &mut life, &mut a, 96);
        assert_eq!(a.journal.count(Goal::SalvageSherd), 0);
        assert_eq!(drops(&life).len(), usize::from(block == DesertWellSand));
        life.change(&mut w, CELL, DesertWellSand);
        hold(&mut w, &mut life, &mut a, 6);
        assert_eq!(a.journal.count(Goal::SalvageSherd), 1);
    }
}

#[test]
fn abandoned_excavations_decay_and_picked_blocks_are_empty() {
    for block in BRUSHABLE {
        let (mut w, mut life, mut a) = setup(block);
        hold(&mut w, &mut life, &mut a, 70);
        reload(&mut w, &mut life);
        for i in 1..=48 {
            life.tick(&mut w, &[AIM.feet]);
            let expected = match i {
                1..=39 => 3,
                40..=43 => 2,
                44..=47 => 1,
                _ => 0,
            };
            assert_eq!(w.get(15, 116, 0).dusted(), Some(expected));
        }
        assert_eq!(w.get(15, 116, 0), block);
        assert!(drops(&life).is_empty());
        assert_eq!(a.pack.items.belt[0], Some(Stack::one(679)));
        hold(&mut w, &mut life, &mut a, 95);
        let picked = placement::pick(w.get(15, 116, 0)).unwrap();
        life.change(&mut w, CELL, Air);
        life.change(&mut w, CELL, placement::block(picked).unwrap());
        reload(&mut w, &mut life);
        a.mode = Mode::Creative;
        hold(&mut w, &mut life, &mut a, 1);
        assert_eq!(w.get(15, 116, 0).dusted(), Some(0));
        hold(&mut w, &mut life, &mut a, 95);
        assert_eq!(w.get(15, 116, 0), block.brush_host().unwrap());
        assert_eq!(a.pack.items.belt[0], Some(Stack::one(679)));
        assert!(drops(&life).is_empty());
    }
}

#[test]
fn no_payout_for_breaking_falling_or_pushing_partial_digs() {
    for block in BRUSHABLE {
        for destruction in ["break", "fall", "piston"] {
            let (mut w, mut life, mut a) = setup(block);
            hold(&mut w, &mut life, &mut a, 60);
            assert_eq!(w.get(15, 116, 0).dusted(), Some(3));
            match destruction {
                "break" => {
                    let mut shovel = Stack::one(277);
                    shovel.enchant(rustcraft_survival::enchant::Enchantments(1 << 42));
                    assert_eq!(shovel.spells().level(33), 1);
                    a.pack.items.belt[0] = Some(shovel);
                    for _ in 0..10 {
                        life.act(&mut w, &mut a, AIM, true, None);
                    }
                }
                "fall" => {
                    w.set(15, 105, 0, Stone);
                    life.change(&mut w, [15, 115, 0], Air);
                    for _ in 0..4 {
                        life.tick(&mut w, &[AIM.feet]);
                    }
                    assert_eq!(w.get(15, 116, 0), Air);
                    reload(&mut w, &mut life);
                }
                _ => {
                    let lever = [13, 116, 0];
                    w.set(13, 115, 0, Stone);
                    for (p, b) in [([14, 116, 0], Piston), (lever, Lever)] {
                        w.set(p[0], p[1], p[2], b);
                        life.machines.edit(&mut w, p, [1., 0., 0.], [0, -1, 0]);
                    }
                    assert!(life.machines.interact(&mut w, lever, 0));
                }
            }
            for _ in 0..50 {
                life.tick(&mut w, &[AIM.feet]);
            }
            if destruction == "piston" {
                assert!(w.get(15, 116, 0).is_piston_head());
            } else {
                assert_eq!(w.get(15, 116, 0), Air);
            }
            assert_eq!(w.get(16, 116, 0), Air);
            assert_eq!(w.get(15, 106, 0), Air);
            assert!(drops(&life).is_empty(), "{block:?} {destruction}");
        }
    }
}

#[test]
fn well_table_and_stew_survive_transfer_without_rerolling() {
    use rustcraft_survival::alchemy::Effect;
    let mut ids = std::collections::BTreeSet::new();
    for seed in 0..512 {
        let loot = brush_loot(seed, CELL, DesertWellSand).unwrap();
        assert!(loot.valid());
        assert_eq!(loot.count, 1);
        assert_eq!(Some(loot), brush_loot(seed, CELL, DesertWellSand3Down));
        ids.insert(loot.id);
    }
    assert_eq!(
        ids.into_iter().collect::<Vec<_>>(),
        [280, 336, 388, 680, 681, 682]
    );
    let (mut w, mut life, _) = setup(Stone);
    for (meta, effect) in [
        (1, Effect::JumpBoost),
        (2, Effect::NightVision),
        (3, Effect::Poison),
        (4, Effect::Weakness),
    ] {
        let mut a = Explorer::default();
        let stew = Stack {
            meta,
            ..Stack::one(682)
        };
        a.pack.items.belt[0] = serde_json::from_slice(&serde_json::to_vec(&stew).unwrap()).unwrap();
        assert_eq!(a.pack.items.belt[0], Some(stew));
        assert_eq!(a.vitals.food, 20);
        life.act(&mut w, &mut a, AIM, false, Some(Command::Eat));
        for _ in 0..32 {
            life.time += 1;
            life.act(&mut w, &mut a, AIM, false, None);
        }
        assert_eq!(a.pack.items.belt[0], Some(Stack::one(281)));
        assert_eq!(a.gear.active(effect), Some(0));
    }
}

#[test]
fn invalid_repeat_out_of_reach_last_use_and_support_removal() {
    let (mut w, mut life, mut a) = setup(DesertWellSand);
    for (cmd, aim) in [
        (Command::RepeatUse, AIM),
        (
            Command::Use,
            Aim {
                feet: [1., 115., 0.],
                ..AIM
            },
        ),
        (
            Command::Use,
            Aim {
                hit: Some((CELL, CELL)),
                ..AIM
            },
        ),
    ] {
        for _ in 0..6 {
            life.tick(&mut w, &[AIM.feet]);
            life.act(&mut w, &mut a, aim, false, Some(cmd));
        }
        assert_eq!(w.get(15, 116, 0), DesertWellSand);
    }
    a.pack.items.belt[0] = Some(Stack {
        meta: 63,
        ..Stack::one(679)
    });
    hold(&mut w, &mut life, &mut a, 95);
    life.tick(&mut w, &[AIM.feet]);
    life.change(&mut w, [15, 115, 0], Air);
    life.act(&mut w, &mut a, AIM, false, Some(Command::RepeatUse));
    assert!(drops(&life).is_empty());
    assert_eq!(a.pack.items.belt[0].unwrap().damage(), 63);
    life.change(&mut w, [15, 115, 0], Stone);
    hold(&mut w, &mut life, &mut a, 1);
    assert_eq!(w.get(15, 116, 0), Sand);
    assert_eq!(a.pack.items.belt[0], None);
    assert_eq!(drops(&life).len(), 1);
}

#[test]
fn ocean_ruin_brushing_reveals_the_saved_item_only_once() {
    use rustcraft_voxel::{
        ChunkPos, Generator,
        player::Player,
        structures::{Kind, sites_in},
    };
    let seed = 3905553;
    // Reachable top faces in both temperatures, including a second warm site.
    for (generator, cell @ [x, y, z], reward, source) in [
        (Generator::Trials, [997, 54, 1629], 693, WarmRuinSand),
        (Generator::Trials, [1000, 55, 1617], 695, WarmRuinSand),
        (Generator::Trials, [-1134, 55, -3494], 4375, WarmRuinSand),
        (Generator::Trials, [-901, 52, 1374], 696, ColdRuinGravel),
        (Generator::Trials, [-905, 52, 1362], 263, ColdRuinGravel),
        (Generator::Watersheds, [372, 34, -1214], 693, WarmRuinSand),
        (Generator::Watersheds, [-824, 55, 1765], 4375, WarmRuinSand),
        (Generator::Watersheds, [185, 48, 191], 698, ColdRuinGravel),
    ] {
        let (kind, host, blank) = if source == ColdRuinGravel {
            (Kind::ColdOceanRuins, Gravel, SuspiciousGravel)
        } else {
            (Kind::WarmOceanRuins, Sand, SuspiciousSand)
        };
        let mut w = World::with_generator(seed, generator);
        assert!(
            sites_in(w.generator(), seed, ChunkPos::at(x, z))
                .iter()
                .any(|s| s.kind == kind)
        );
        assert_eq!(w.block_state(cell), source);
        if generator == Generator::Trials {
            let mut legacy = World::with_generator(seed, Generator::CopperVeins);
            assert_eq!(legacy.block_state(cell), host);
        } else {
            let mut empty = World::with_generator(seed, Generator::WatershedsWilderness);
            assert_ne!(empty.block_state(cell), source);
        }
        assert!(w.get(x, y + 1, z).is_water() && w.get(x, y + 2, z).is_water());
        let mut life = Life::default();
        life.rules.spawn_animals = false;
        life.rules.spawn_monsters = false;
        let mut actor = Explorer::default();
        actor.pack.items.belt[0] = Some(Stack::one(679));
        let mut player = Player::in_world(&w);
        player.relocate([x as f32 + 0.5, (y + 1) as f32, z as f32 + 0.5]);
        player.pitch = -1.55;
        for ticks in 0..96 {
            life.tick(&mut w, &[player.feet]);
            let state = w.block_state(cell);
            assert_eq!(brush_loot(seed, cell, state), Some(Stack::one(reward)));
            if ticks >= 6 {
                assert_eq!(state.brush_face(), Some([0, 1, 0]));
            }
            let hit = placement::target(&mut w, &player, actor.pack.items.belt[0])
                .unwrap()
                .hit;
            assert_eq!(hit, (cell, [x, y + 1, z]));
            let aim = Aim {
                feet: player.feet,
                direction: player.forward().into(),
                hit: Some(hit),
                ..AIM
            };
            let action = if ticks == 0 || ticks == 48 {
                Command::Use
            } else {
                Command::RepeatUse
            };
            life.act(&mut w, &mut actor, aim, false, Some(action));
            if ticks == 47 {
                reload(&mut w, &mut life);
                assert_eq!(w.block_state(cell), source.with_dust(2, [0, 1, 0]).unwrap());
                assert!(drops(&life).is_empty());
            }
        }
        assert_eq!(w.block_state(cell), host);
        assert_eq!(actor.pack.items.belt[0].unwrap().damage(), 1);
        assert_eq!(
            drops(&life),
            vec![(
                [player.feet[0], (y + 1) as f32 + 0.3, player.feet[2]],
                Stack::one(reward)
            )]
        );
        let placed = placement::block(placement::pick(source).unwrap()).unwrap();
        assert!(life.change(&mut w, cell, placed));
        reload(&mut w, &mut life);
        assert_eq!(w.block_state(cell), blank);
        assert_eq!(brush_loot(seed, cell, w.block_state(cell)), None);
        assert_eq!(drops(&life).len(), 1);
    }
}

#[test]
fn brush_generated_well_through_water_with_a_mid_dig_reload() {
    use rustcraft_voxel::{
        ChunkPos, Generator,
        player::Player,
        structures::{Kind, preview, preview_at, sites_in},
    };
    let current = preview(Kind::DesertWell);
    let site = sites_in(Generator::Trials, current.seed, ChunkPos::at(808, -696))
        .into_iter()
        .find(|s| s.kind == Kind::DesertWell)
        .unwrap();
    let old = preview_at(current.seed, site);
    for (generator, view) in [(Generator::Trials, old), (Generator::Watersheds, current)] {
        let [x, y, z] = view.origin;
        assert!(view.blocks.contains(&([0, -1, 0], DesertWellSand)));
        let mut w = World::with_generator(view.seed, generator);
        assert_eq!(w.get(x, y - 1, z), DesertWellSand);
        assert!(w.get(x, y, z).is_water());
        if generator == Generator::Trials {
            let mut legacy = World::with_generator(view.seed, Generator::Tall);
            assert_eq!(legacy.get(x, y - 1, z), Sand);
        } else {
            let mut empty = World::with_generator(view.seed, Generator::WatershedsWilderness);
            assert_ne!(empty.get(x, y - 1, z), DesertWellSand);
        }
        let mut player = Player::new(view.seed);
        player.feet = [x as f32 + 0.5, y as f32, z as f32 + 0.5];
        player.pitch = -1.55;
        let mut life = Life::default();
        life.rules.spawn_animals = false;
        life.rules.spawn_monsters = false;
        let mut actor = Explorer::default();
        actor.pack.items.belt[0] = Some(Stack::one(679));
        let cell = [x, y - 1, z];
        let prize = brush_loot(view.seed, cell, DesertWellSand).unwrap();
        for i in 0..96 {
            life.tick(&mut w, &[player.feet]);
            let target = placement::target(&mut w, &player, actor.pack.items.belt[0]).unwrap();
            assert_eq!(target.hit, (cell, [x, y, z]));
            let aim = Aim {
                feet: player.feet,
                direction: player.forward().into(),
                hit: Some(target.hit),
                ..AIM
            };
            let command = if i == 0 || i == 48 {
                Command::Use
            } else {
                Command::RepeatUse
            };
            life.act(&mut w, &mut actor, aim, false, Some(command));
            if i == 47 {
                reload(&mut w, &mut life);
            }
        }
        assert_eq!(w.get(x, y - 1, z), Sand);
        assert_eq!(actor.pack.items.belt[0].unwrap().damage(), 1);
        assert_eq!(
            drops(&life),
            vec![([player.feet[0], y as f32 + 0.3, player.feet[2]], prize)]
        );
    }
}

#[path = "archaeology/egg_to_seed.rs"]
mod egg_to_seed;

#[test]
fn trail_and_pyramid_tickets_are_stable_at_every_stage_and_face() {
    let check = |seed, base: Block, award| {
        let stack = brush_loot(seed, CELL, base).unwrap();
        assert_eq!(stack, award);
        assert!(stack.valid_for_transfer());
        for &pose in &Block::ALL[base as usize..base as usize + 19] {
            assert_eq!(brush_loot(seed, CELL, pose), Some(award));
        }
    };
    for (seed, id) in [8, 4, 20, 37, 1, 24, 0, 12, 14, 6, 18, 2]
        .into_iter()
        .zip([731, 732, 734, 736, 737, 738, 742, 759, 750, 753, 749, 2278])
    {
        check(seed, RareTrailGravel, Stack::one(id));
    }
    for (seed, id) in [1, 6, 18, 27, 8, 4, 0, 2]
        .into_iter()
        .zip([730, 739, 740, 743, 264, 46, 289, 388])
    {
        check(seed, DesertPyramidSand, Stack::one(id));
    }
    let seeds = [
        6, 4, 28, 16, 10, 48, 308, 71, 17, 0, 31, 103, 41, 21, 36, 61, 7, 2, 98, 53, 63, 30, 18,
        38, 5, 3, 20, 9, 56, 88, 11, 12, 100, 19, 15, 132, 13, 133, 24, 8, 1, 51, 131, 50, 91,
    ];
    let mut common = std::collections::BTreeMap::new();
    for seed in seeds {
        let award = brush_loot(seed, CELL, TrailGravel).unwrap();
        check(seed, TrailGravel, award);
        *common.entry((award.id, award.meta)).or_insert(0) += 1;
    }
    assert_eq!(common.len(), 31);
    assert_eq!(common.values().filter(|&&n| n == 2).count(), 14);
    for (key, count) in [
        ((351, 4), 2),
        ((721, 0), 2),
        ((4215, 0), 2),
        ((600, 0), 1),
        ((600, 1), 1),
        ((160, 6), 1),
        ((684, 0), 1),
    ] {
        assert_eq!(common[&key], count);
    }
}

#[test]
fn accepted_fields_digs_match_studio_and_never_restore_a_looted_cell() {
    use rustcraft_voxel::{
        Generator,
        structures::{Kind, preview},
    };
    for (kind, sources) in [
        (Kind::TrailRuins, &[TrailGravel, RareTrailGravel][..]),
        (Kind::DesertPyramid, &[DesertPyramidSand][..]),
    ] {
        let view = preview(kind);
        let mut w = World::with_generator(view.seed, Generator::Fields);
        let mut edits = Vec::new();
        for &source in sources {
            let mut count = 0;
            for &(offset, b) in &view.blocks {
                if b != source {
                    continue;
                }
                let cell = std::array::from_fn(|i| view.origin[i] + offset[i]);
                assert_eq!(w.block_state(cell), source);
                assert!(brush_loot(w.seed(), cell, source).unwrap().valid());
                if count == 0 {
                    let host = source.brush_host().unwrap();
                    assert!(w.set(cell[0], cell[1], cell[2], host));
                    edits.push((cell, host));
                }
                count += 1;
            }
            let limit = match source {
                TrailGravel => 1..=26,
                RareTrailGravel => 1..=9,
                _ => 6..=8,
            };
            assert!(limit.contains(&count), "{kind:?} {source:?} {count}");
        }
        let mut saved = Vec::new();
        w.snapshot().write_to(&mut saved).unwrap();
        let mut restored = World::from_bytes(&saved).unwrap();
        for (p, b) in edits {
            assert_eq!(restored.block_state(p), b);
            assert_eq!(brush_loot(view.seed, p, b), None);
        }
    }
}
