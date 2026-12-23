use rustcraft_survival::{
    ItemSet, Slot, Stack, creative, harvest,
    life::{Aim, Body, Command, Explorer, Life, Station},
    placement,
};
use rustcraft_voxel::{Block, Block::*, Head, World, lighting, shape};

const HEADS: [(Block, &str); 7] = [
    (CreeperHead, "creeper_head"),
    (DragonHead, "dragon_head"),
    (PiglinHead, "piglin_head"),
    (PlayerHead, "player_head"),
    (SkeletonSkull, "skeleton_skull"),
    (WitherSkeletonSkull, "wither_skeleton_skull"),
    (ZombieHead, "zombie_head"),
];
const P: [i32; 3] = [15, 116, 0];
const LEVER: [i32; 3] = [16, 116, 0];
const FLOOR: [i32; 3] = [15, 115, 0];
const WALL: [i32; 3] = [15, 116, -1];

fn aim() -> Aim {
    Aim {
        feet: [15.5, 116., 3.5],
        direction: [0., -0.3, -1.],
        slot: 0,
        hit: None,
        can_place: true,
    }
}

#[test]
fn one_portable_stack_per_head_and_no_wall_or_power_metadata() {
    assert_eq!(Stone.head(), None);
    assert_eq!(Stone.head_pose(0, false, false), None);
    for (i, (base, key)) in HEADS.into_iter().enumerate() {
        let item = Stack::one(4320 + i as u16);
        let (slot, full, _) = creative::search(key)
            .find(|(slot, _, _)| creative::key(*slot as usize) == Some(key))
            .unwrap();
        let (species, kind) = key.rsplit_once('_').unwrap();
        assert!(
            creative::search(&format!("{species}_wall_{kind}"))
                .next()
                .is_none()
        );
        assert_eq!(full, Stack { count: 64, ..item });
        assert_eq!(placement::block(full), Some(base));
        assert!(!Stack { meta: 1, ..item }.valid());
        for legacy in [ItemSet::Original, ItemSet::Chest] {
            assert!(!legacy.allows(item));
            assert_eq!(legacy.palette(slot as usize), None);
        }
        let states = Block::ALL.iter().filter(|b| b.launch_id() == item.id);
        assert_eq!(states.clone().count(), 40);
        for &state in states {
            assert_eq!((state.variant(), placement::pick(state)), (0, Some(item)));
            assert_eq!((lighting::opacity(state), state.emission()), (0, 0));
            assert!(!state.can_waterlog());
            let pose = state.head().unwrap();
            assert_eq!(pose.base, base);
            assert_eq!(
                base.head_pose(pose.rotation, pose.wall, pose.powered),
                Some(state)
            );
            let bounds = shape::at(state, [Air; 4], true).bounds().unwrap();
            assert_eq!(shape::at(state, [Air; 4], false).bounds(), Some(bounds));
            let origin = if pose.wall {
                match pose.rotation {
                    0 => [4, 4, 0],
                    4 => [8, 4, 4],
                    8 => [4, 4, 8],
                    12 => [0, 4, 4],
                    _ => panic!("diagonal wall head"),
                }
            } else {
                [4, 0, 4]
            };
            assert_eq!((bounds.min, bounds.max), (origin, origin.map(|n| n + 8)));
        }
        for tool in [0, 278, 279, 359] {
            let result = harvest(item.id, tool, false, true).unwrap();
            assert_eq!((result.ticks, result.drop), (30, Some(item)));
        }
    }
}

#[test]
fn every_heading_faces_the_placer_or_outward_from_the_clicked_side() {
    for (base, _) in HEADS {
        assert_eq!(base.head_pose(16, false, false), None);
        assert_eq!(base.attached([0, 1, 0]), None);
        for rotation in 0..16 {
            let (sin, cos) = (f32::from(rotation) * std::f32::consts::TAU / 16.).sin_cos();
            let placed = base.facing([sin, -0.3, -cos]).attached([0, -1, 0]).unwrap();
            assert_eq!(
                placed.head(),
                Some(Head {
                    base,
                    rotation,
                    wall: false,
                    powered: false
                })
            );
            if !rotation.is_multiple_of(4) {
                assert_eq!(base.head_pose(rotation, true, false), None);
            }
        }
        for (offset, rotation) in [
            ([0, 0, -1], 0),
            ([1, 0, 0], 4),
            ([0, 0, 1], 8),
            ([-1, 0, 0], 12),
        ] {
            assert_eq!(
                base.attached(offset).unwrap().head(),
                Some(Head {
                    base,
                    rotation,
                    wall: true,
                    powered: false
                })
            );
        }
    }
}

#[test]
fn floor_and_wall_survive_support_loss_power_cycle_reload_and_drop_once() {
    let mut w = World::new(43);
    for (base, _) in HEADS {
        for (support, wall) in [(FLOOR, false), (WALL, true)] {
            let mut life = Life::default();
            let mut actor = Explorer::default();
            let item = Stack::one(base.launch_id());
            actor.pack.items.belt[0] = Some(item);
            let [x, y, z] = support;
            w.set(x, y, z, Stone);
            let mut target = aim();
            target.hit = Some((support, P));
            target.can_place = false;
            assert_eq!(
                life.act(&mut w, &mut actor, target, false, Some(Command::Use))
                    .changed,
                None
            );
            assert_eq!(actor.pack.items.belt[0], Some(item));
            assert_eq!(actor.gear.armor[0], None);
            target.can_place = true;
            assert_eq!(
                life.act(&mut w, &mut actor, target, false, Some(Command::Use))
                    .changed,
                Some(P)
            );
            assert_eq!(actor.pack.items.belt[0], None);
            let state = |powered| base.head_pose(0, wall, powered).unwrap();
            assert_eq!(w.get(15, 116, 0), state(false));
            w.set(x, y, z, Air);
            life.machines.edit(&mut w, support, [0.; 3], [0, -1, 0]);
            w.set(16, 115, 0, Stone);
            w.set(16, 116, 0, Lever);
            life.machines.edit(&mut w, LEVER, [0.; 3], [0, -1, 0]);
            for (tick, powered) in [(1, true), (2, false)] {
                assert!(life.machines.interact(&mut w, LEVER, tick));
                life.machines.tick(&mut w, tick);
                let mut bytes = Vec::new();
                w.snapshot().write_to(&mut bytes).unwrap();
                w = World::from_bytes(&bytes).unwrap();
                life = serde_json::from_slice(&serde_json::to_vec(&life).unwrap()).unwrap();
                assert_eq!(w.get(15, 116, 0), state(powered));
            }
            w.set(16, 116, 0, Air);
            target.hit = Some((P, [15, 116, 1]));
            for _ in 0..30 {
                life.act(&mut w, &mut actor, target, true, None);
            }
            assert_eq!(w.get(15, 116, 0), Air);
            let drops: Vec<_> = life
                .entities
                .iter()
                .filter_map(|e| match e.body {
                    Body::Drop(s) => Some(s),
                    _ => None,
                })
                .collect();
            assert_eq!(drops, [item]);
        }
    }
}

#[test]
fn a_stack_equips_exactly_one_head_without_protection_or_wear() {
    let mut w = World::new(43);
    for (base, _) in HEADS {
        let item = Stack::one(base.launch_id());
        for action in [
            Command::Use,
            Command::QuickMove(Slot::Belt(0)),
            Command::MoveStack(Slot::Belt(0), Slot::Armor(0)),
            Command::Click(Slot::Armor(0), false),
        ] {
            let mut life = Life::default();
            let mut a = Explorer::default();
            let cursor = matches!(action, Command::Click(..));
            let full = Some(Stack { count: 64, ..item });
            if !matches!(action, Command::Use) {
                a.station = Station::Pack;
            }
            if cursor {
                a.pack.cursor = full;
            } else {
                a.pack.items.belt[0] = full;
            }
            life.act(&mut w, &mut a, aim(), false, Some(action));
            a = serde_json::from_slice(&serde_json::to_vec(&a).unwrap()).unwrap();
            assert_eq!(a.gear.armor, [Some(item), None, None, None], "{action:?}");
            assert_eq!(a.gear.armor_points(), 0);
            assert!(item.durability().is_none());
            a.station = Station::Pack;
            for blocked in [
                Command::Click(Slot::Armor(0), false),
                Command::SwapBelt(Slot::Armor(0), 0),
                Command::MoveStack(Slot::Belt(0), Slot::Armor(1)),
            ] {
                if cursor == matches!(blocked, Command::Click(..)) {
                    life.act(&mut w, &mut a, aim(), false, Some(blocked));
                }
            }
            assert_eq!(a.gear.armor, [Some(item), None, None, None]);
            assert_eq!(
                if cursor {
                    a.pack.cursor
                } else {
                    a.pack.items.belt[0]
                },
                Some(Stack { count: 63, ..item })
            );
        }
    }
}

#[test]
fn a_new_source_discovers_existing_heads_without_turning_them() {
    let mut w = World::new(43);
    w.set(16, 115, 0, Stone);
    for (base, _) in HEADS {
        for (rotation, wall) in [(14, false), (2, false), (12, true)] {
            let mut life = Life::default();
            let pose = |on| base.head_pose(rotation, wall, on).unwrap();
            // Terrain starts without a pre-registered receiver.
            w.set(15, 116, 0, pose(false));
            w.set(16, 116, 0, Lever);
            life.machines.edit(&mut w, LEVER, [0.; 3], [0, -1, 0]);
            for (tick, on) in [(1, true), (2, false)] {
                assert!(life.machines.interact(&mut w, LEVER, tick));
                life.machines.tick(&mut w, tick);
                assert_eq!(w.get(15, 116, 0), pose(on));
            }
        }
    }
}
