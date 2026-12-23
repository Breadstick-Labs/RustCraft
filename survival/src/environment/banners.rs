use super::*;
use crate::{
    CraftGrid, Inventory, ItemSet, creative,
    life::{Aim, Command, Explorer, Life},
    mining::harvest_state,
    placement,
};
use rustcraft_voxel::{Banner, Block::*, lighting, machines::Instrument, shape};

const COLORS: [&str; 16] = [
    "white",
    "orange",
    "magenta",
    "light_blue",
    "yellow",
    "lime",
    "pink",
    "gray",
    "light_gray",
    "cyan",
    "purple",
    "blue",
    "brown",
    "green",
    "red",
    "black",
];
const P: Cell = [15, 116, 0];
const FLOOR: Cell = [0, -1, 0];

#[test]
fn each_color_uses_six_matching_wool_and_one_stick() {
    for (i, color) in COLORS.iter().enumerate() {
        let item = Stack::one(4257 + i as u16);
        let full = Stack { count: 16, ..item };
        let index = 1490 + i;
        assert_eq!(creative::key(index).unwrap(), format!("{color}_banner"));
        assert_eq!(creative::search(&format!("{color}_wall_banner")).count(), 0);
        assert_eq!(ItemSet::Current.palette(index), Some(full));
        assert_eq!(ItemSet::Chest.palette(index), None);
        assert_eq!(item.fuel_ticks(), 300);
        // A blank banner has no pattern to wash off.
        for level in 0..=3 {
            assert!(
                crate::life::equipment::cauldron_hint(Block::cauldron(level), item, "Use")
                    .is_none()
            );
        }
        assert_eq!(
            serde_json::from_value::<Stack>(serde_json::to_value(full).unwrap()).unwrap(),
            full
        );
        for wrong in [Stack { count: 17, ..item }, Stack { meta: 1, ..item }] {
            assert!(placement::block(wrong).is_none());
            assert!(!ItemSet::Current.allows(wrong));
            assert!(serde_json::from_value::<Stack>(serde_json::to_value(wrong).unwrap()).is_err());
        }
        let wool = Stack {
            meta: i as u64,
            ..Stack::one(35)
        };
        let mut grid = CraftGrid::default();
        grid.slots[..6].fill(Some(wool));
        grid.slots[7] = Some(Stack::one(280));
        assert_eq!(grid.result(false), None);
        grid.slots[2] = Some(Stack {
            meta: wool.meta ^ 1,
            ..wool
        });
        assert_eq!(grid.result(true), None);
        grid.slots[2] = Some(wool);
        assert_eq!(grid.collect(true, &mut Inventory::default()), Some(item));
        assert_eq!(grid.slots, [None; 9]);
    }
}

#[test]
fn all_twenty_mounts_per_color_keep_one_anchor_one_cell_and_one_drop() {
    let mut world = World::new(58);
    let mut poses = std::collections::HashSet::new();
    for color in 0..16 {
        let stack = Stack::one(4257 + u16::from(color));
        for i in 0..20 {
            let wall = i >= 16;
            let rotation = if wall { (i - 16) * 4 } else { i };
            let expected = Banner {
                color,
                wall,
                rotation,
            };
            let offset = if wall {
                [[0, 0, -1], [1, 0, 0], [0, 0, 1], [-1, 0, 0]][usize::from(i - 16)]
            } else {
                FLOOR
            };
            let anchor = add(P, offset);
            let [x, y, z] = anchor;
            let overlap_y = if wall { 115 } else { 117 };
            world.set(15, overlap_y, 0, Stone);
            world.set(x, y, z, Stone);
            let angle = f32::from(rotation) * std::f32::consts::TAU / 16.;
            let aim = Aim {
                hit: Some((anchor, P)),
                direction: [angle.sin(), -0.3, -angle.cos()],
                feet: [15.5, 115., -2.5],
                slot: 0,
                can_place: true,
            };
            let mut actor = Explorer::default();
            actor.pack.items.belt[0] = Some(stack);
            let mut life = Life::default();
            assert_eq!(
                life.act(&mut world, &mut actor, aim, false, Some(Command::Use))
                    .changed,
                Some(P)
            );
            assert_eq!(actor.pack.items.belt[0], None);
            assert_eq!(world.get(15, overlap_y, 0), Stone);
            let b = get(&mut world, P);
            assert_eq!(expected.block(), Some(b));
            assert!(poses.insert(b));
            assert_eq!(b.banner(), Some(expected));
            assert_eq!(b.support(), Some(offset));
            assert_eq!(placement::pick(b), Some(stack));
            assert!(!b.is_solid() && !b.can_waterlog() && !flammable(b));
            assert!(!washable(b) && !admits_lava(b));
            assert_eq!(lighting::opacity(b), 0);
            assert_eq!(Instrument::above(b), Instrument::Bass);
            assert!(shape::at(b, [Air; 4], true).parts().is_empty());
            let bounds = shape::at(b, [Air; 4], false).bounds().unwrap();
            if wall {
                let axis = offset.iter().position(|&d| d != 0).unwrap();
                assert_eq!(bounds.max[axis] - bounds.min[axis], 2);
                assert_eq!(bounds.min[axis], if offset[axis] > 0 { 14 } else { 0 });
                assert_eq!(expected.normal(), offset.map(|d| -d as f32));
            } else {
                assert_eq!((bounds.min, bounds.max), ([4, 0, 4], [12, 16, 12]));
            }
            for (tool, ticks) in [(0, 30), (271, 15), (279, 4)] {
                let harvest = harvest_state(b, tool, false, true).unwrap();
                assert_eq!((harvest.ticks, harvest.drop), (ticks, Some(stack)));
            }
            let env = &mut life.environment;
            assert!(env.set(&mut world, 5, anchor, Air));
            env.tick(&mut world, 6, &[aim.feet]);
            env.tick(&mut world, 7, &[aim.feet]);
            assert_eq!(get(&mut world, P), Air);
            assert_eq!(env.detached, [(P, stack)]);
            world.set(15, overlap_y, 0, Air);
        }
    }
    assert_eq!(poses.len(), 320);
    assert_eq!(
        Block::ALL.iter().filter(|b| b.is_banner()).count(),
        poses.len()
    );
}

#[test]
fn reject_invalid_angles_ceiling_and_non_solid_anchors() {
    let base = Banner {
        color: 0,
        wall: false,
        rotation: 0,
    };
    assert_eq!(base.block(), Some(WhiteBanner));
    assert_eq!(Banner { color: 16, ..base }.block(), None);
    assert_eq!(
        Banner {
            rotation: 16,
            ..base
        }
        .block(),
        None
    );
    assert_eq!(
        Banner {
            rotation: 3,
            wall: true,
            ..base
        }
        .block(),
        None
    );
    let mut world = World::new(28);
    for offset in SIDES.into_iter().chain([FLOOR, [0, 1, 0]]) {
        let p = add(P, offset);
        let [x, y, z] = p;
        world.set(x, y, z, if offset[1] == 1 { Stone } else { Water });
        assert_eq!(
            placement::prepare(&mut world, BlackBanner, (p, P), [0., 0., 1.], [0.5; 3]),
            None
        );
    }
}

#[test]
fn lava_can_light_adjacent_air_without_consuming_the_banner() {
    let mut world = World::new(65);
    let roll = (1..1000)
        .find(|t| Environment::fire_roll(&world, *t, P) % 12 < 2)
        .unwrap();
    for &b in Block::ALL.iter().filter(|b| b.is_banner()) {
        let anchor = b.support().unwrap();
        let [x, y, z] = add(P, anchor);
        let side = if anchor == [1, 0, 0] { 14 } else { 16 };
        let mut env = Environment::default();
        world.set(x, y, z, Stone);
        world.set(15, 116, 0, b);
        world.set(side, 116, 0, Air);
        env.update(&mut world, roll, P, FarmOccupants::default());
        assert_eq!(world.get(15, 117, 0), Air);
        for source in [Lava, FlowingLava] {
            world.set(side, 116, 0, source);
            env.update(&mut world, roll, P, FarmOccupants::default());
            assert_eq!(world.get(15, 117, 0), Fire);
            assert_eq!(get(&mut world, P), b);
            world.set(15, 117, 0, Air);
        }
        world.set(side, 116, 0, Air);
        world.set(x, y, z, Air);
    }
}

#[test]
fn map_ink_matches_oak_regardless_of_the_fabric_color_or_pose() {
    let mut world = World::new(64);
    let mut atlas = rustcraft_voxel::maps::Atlas::default();
    let mut id = 0;
    let mut ink = |b| {
        world.set(-12, 118, 4, b);
        let view = atlas.survey(&world, &mut id, [-12, 4]);
        view[view.len() / 2]
    };
    let wood = ink(Beehive);
    assert_ne!(wood, ink(Stone));
    for &b in Block::ALL.iter().filter(|b| b.is_banner()) {
        assert_eq!(ink(b), wood);
    }
}
