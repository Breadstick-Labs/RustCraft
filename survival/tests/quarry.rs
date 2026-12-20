//! Exercise portable stacks separately from the 601 placed poses.
use rustcraft_survival::{
    CraftGrid, Furnace, ItemSet, Stack, creative, labels, placement, stonecutting,
};
use rustcraft_voxel::{Block, World, lighting, shape};
use std::collections::HashSet;

fn pile(id: u16, meta: u64) -> Stack {
    Stack {
        meta,
        ..Stack::one(id)
    }
}

fn all() -> impl Iterator<Item = Stack> {
    creative::PALETTE
        .iter()
        .map(|&(id, meta)| pile(id, u64::from(meta)))
        .filter(|s| s.is_quarry())
}

#[test]
fn quarry_stacks_keep_all_poses_and_reject_technical_metadata() {
    let mut names = HashSet::new();
    let mut stacks = HashSet::new();
    let mut physical = 0;
    let mut states = 0;
    let mut counts = [0; 5];
    for s in all() {
        assert!(s.valid());
        assert!(ItemSet::Current.allows(s));
        assert!(!ItemSet::Walls.allows(s));
        assert!(!ItemSet::Fish.allows(s));
        assert!(!ItemSet::Timber.allows(s));
        assert!(names.insert(labels::name(Some(s))));
        assert!(stacks.insert((s.id, s.meta)));
        let stored = serde_json::to_value(s).unwrap();
        assert_eq!(stored["meta"]["material"], s.meta);
        assert_eq!(serde_json::from_value::<Stack>(stored.clone()).unwrap(), s);
        let mut invalid = stored;
        invalid["meta"]["material"] = 16.into();
        assert!(serde_json::from_value::<Stack>(invalid).is_err());
        for meta in [16, 255, u64::MAX] {
            let bad = Stack { meta, ..s };
            assert!(!bad.valid());
            assert!(placement::block(bad).is_none());
            assert!(stonecutting::choices(bad).next().is_none());
        }
        if s.id == 560 {
            assert_eq!(placement::block(s), None);
            continue;
        }
        physical += 1;
        let item = placement::block(s).unwrap();
        assert_eq!(placement::pick(item), Some(s));
        let matching = Block::ALL
            .iter()
            .copied()
            .filter(|b| b.launch_id() == s.id && u64::from(b.variant()) == s.meta);
        let expected = match s.id {
            164 | 169 | 175 => {
                counts[0] += 1;
                5
            }
            165 | 170 | 176 => {
                counts[1] += 1;
                16
            }
            166 | 173 | 177 => {
                counts[2] += 1;
                2
            }
            178 => {
                counts[3] += 1;
                24
            }
            179 => 2,
            _ if item.stone_pillar().is_some() => {
                counts[4] += 1;
                3
            }
            _ => 1,
        };
        let mut n = 0;
        for block in matching {
            n += 1;
            assert_eq!(placement::pick(block), Some(s), "{block:?}");
            assert_eq!(Block::from_state_id(block.state_id()), Some(block));
            assert_eq!(block.quarry_source(), item.quarry_source());
            let partial = block.is_wall()
                || block.stair().is_some()
                || block.is_lower_slab()
                || block.is_upper_slab()
                || matches!(s.id, 178 | 179);
            let opacity = if block.is_waterlogged() {
                3
            } else if partial {
                0
            } else {
                15
            };
            assert_eq!(lighting::opacity(block), opacity, "{block:?}");
            if block.can_waterlog() {
                for wet in [false, true] {
                    let pose = block.with_waterlogged(wet);
                    assert_eq!(pose.is_waterlogged(), wet, "{pose:?}");
                    assert_eq!(pose.with_waterlogged(block.is_waterlogged()), block);
                    assert_eq!(pose.quarry_source(), item.quarry_source());
                    assert_eq!(placement::pick(pose), Some(s));
                }
            }
        }
        assert_eq!(n, expected, "{item:?}");
        states += n;
    }
    assert_eq!((stacks.len(), physical, states), (110, 109, 601));
    assert_eq!(counts, [24, 23, 17, 1, 5]);
    for id in 161..=179 {
        let len = stacks.iter().filter(|p| p.0 == id).count();
        if len > 0 {
            assert!(!pile(id, len as u64).valid());
        }
    }
    assert!(!pile(560, 1).valid());
}

#[test]
fn mounted_buttons_inside_the_face_and_rotatable_stone_keep_their_axes() {
    for item in [
        Block::QuartzPillar,
        Block::Basalt,
        Block::PolishedBasalt,
        Block::CalcitePillar,
        Block::Deepslate,
    ] {
        for axis in 0..3 {
            for sign in [-1, 1] {
                let mut offset = [0; 3];
                offset[axis] = sign;
                let b = item.attached(offset).unwrap();
                assert_eq!(b.stone_pillar(), Some((item, axis)));
                assert_eq!(placement::pick(b), placement::pick(item));
            }
        }
    }
    let mut buttons = HashSet::new();
    for facing in [[0., 0., -1.], [0., 0., 1.], [1., 0., 0.], [-1., 0., 0.]] {
        for offset in [
            [0, -1, 0],
            [0, 1, 0],
            [0, 0, 1],
            [0, 0, -1],
            [1, 0, 0],
            [-1, 0, 0],
        ] {
            let b = Block::PolishedBlackstoneButton
                .facing(facing)
                .attached(offset)
                .unwrap();
            buttons.insert(b);
            assert_eq!(b.support(), Some(offset));
            let form = shape::at(b, [Block::Air; 4], false);
            let bounds = &form.parts()[0];
            let axis = offset.iter().position(|&d| d != 0).unwrap();
            if offset[axis] < 0 {
                assert_eq!(bounds.min[axis], 0);
            } else {
                assert_eq!(bounds.max[axis], 16);
            }
            assert_eq!(bounds.max[axis] - bounds.min[axis], 2);
            assert!(shape::at(b, [Block::Air; 4], true).parts().is_empty());
        }
    }
    assert_eq!(buttons.len(), 12);
}

#[test]
fn all_placed_quarry_forms_round_trip_across_negative_chunk_edges() {
    use rustcraft_voxel::Generator;
    let dir = tempfile::tempdir().unwrap();
    for generator in [
        Generator::MasonVillages,
        Generator::Quarry,
        Generator::QuarryWilderness,
        Generator::NetherQuarry,
    ] {
        let mut w = World::with_generator(210, generator);
        let mut states = Vec::new();
        for (i, b) in Block::ALL
            .iter()
            .copied()
            .filter(|b| b.is_quarry())
            .enumerate()
        {
            let p = (i as i32 % 32 - 17, 113, i as i32 / 32 - 17);
            w.set(p.0, p.1, p.2, b);
            states.push((p, b));
        }
        let f = dir.path().join("quarry.rcvox");
        w.save(&f).unwrap();
        let mut reloaded = World::load(&f).unwrap();
        assert_eq!(reloaded.generator(), generator);
        assert_eq!(states.len(), 601);
        for ((x, y, z), b) in states {
            assert_eq!(reloaded.get(x, y, z), b);
        }
    }
}

#[test]
fn slab_and_stair_ingredients_are_not_interchangeable_with_all_cutter_sources() {
    let mut grid = CraftGrid::default();
    let mut result = |cells: &[(usize, Stack)]| {
        grid.slots = [None; 9];
        for &(i, s) in cells {
            grid.slots[i] = Some(s);
        }
        grid.result(true)
    };
    let q = pile(162, 0);
    let ch = pile(162, 1);
    let pillar = pile(162, 2);
    assert_eq!(
        result(&[(6, q), (7, ch), (8, pillar)]),
        Some(Stack {
            count: 6,
            ..pile(164, 6)
        })
    );
    assert!(result(&[(6, q), (7, ch), (8, pile(162, 3))]).is_none());
    assert!(stonecutting::choices(ch).next().is_none());
    let rock = pile(163, 1);
    let carved = pile(163, 2);
    let cut = pile(163, 3);
    assert!(result(&[(6, rock), (7, carved), (8, cut)]).is_none());
    assert_eq!(
        result(&[
            (0, rock),
            (3, rock),
            (4, carved),
            (6, carved),
            (7, cut),
            (8, rock)
        ]),
        Some(Stack {
            count: 4,
            ..pile(165, 8)
        })
    );
    assert_eq!(Furnace::result_for(pile(163, 0)), Some(Stack::one(20)));
    assert_eq!(Furnace::result_for(pile(162, 5)), Some(Stack::one(560)));
    let tnt = (0..9)
        .map(|i| {
            (
                i,
                match i {
                    1 | 5 => Stack::one(12),
                    3 | 7 => Stack::one(163),
                    _ => Stack::one(289),
                },
            )
        })
        .collect::<Vec<_>>();
    assert_eq!(result(&tnt), Some(Stack::one(46)));
    let pick = [
        (0, Stack::one(4)),
        (1, pile(167, 1)),
        (2, pile(174, 3)),
        (4, Stack::one(280)),
        (7, Stack::one(280)),
    ];
    assert_eq!(result(&pick), Some(Stack::one(274)));
}
#[test]
fn blackstone_controls_keep_mount_and_material_through_each_power_edge_and_reload() {
    use rustcraft_voxel::machines::{Machines, PressureBody};
    let mut seen = 0;
    let p = [15, 111, -16];
    for b in Block::ALL.iter().copied().filter(|b| b.launch_id() == 178) {
        let offset = b.support().unwrap();
        let normal = offset.iter().position(|&a| a != 0).unwrap();
        let form = shape::at(b, [Block::Air; 4], false);
        let bounds = &form.parts()[0];
        if bounds.max[normal] - bounds.min[normal] != 2 {
            continue;
        }
        seen += 1;
        let mut w = World::new(140);
        let mut m = Machines::default();
        let q: [i32; 3] = std::array::from_fn(|i| p[i] + offset[i]);
        w.set(q[0], q[1], q[2], Block::Stone);
        w.set(p[0], p[1], p[2], b);
        m.edit(&mut w, p, [1., 0., 0.], offset);
        assert_eq!(m.mounted_controls(&mut w, q), vec![p]);
        for t in 0..=21 {
            if matches!(t, 0 | 1 | 19) {
                assert!(m.interact(&mut w, p, t));
            }
            m.tick(&mut w, t);
            if t == 9 {
                m = serde_json::from_slice(&serde_json::to_vec(&m).unwrap()).unwrap();
            }
            let current = w.get(p[0], p[1], p[2]);
            assert_eq!(current.launch_id(), 178);
            assert_eq!(current.support(), Some(offset));
            assert_eq!(current == b, t >= 20);
            let geometry = shape::at(current, [Block::Air; 4], false);
            let btn = &geometry.parts()[0];
            assert_eq!(
                btn.max[normal] - btn.min[normal],
                if t >= 20 { 2 } else { 1 }
            );
            assert_eq!(m.signal(p), if t >= 20 { 0 } else { 15 });
        }
    }
    assert_eq!(seen, 12);
    for (body, weight) in [
        (PressureBody::Loose, false),
        (PressureBody::Cart, false),
        (PressureBody::Boat, false),
        (
            PressureBody::Creature {
                radius: 0.2,
                height: 0.4,
            },
            true,
        ),
        (PressureBody::Player, true),
    ] {
        let mut w = World::new(140);
        let mut m = Machines::default();
        w.set(15, 110, -16, Block::Stone);
        w.set(15, 111, -16, Block::PolishedBlackstonePressurePlate);
        m.edit(&mut w, p, [1., 0., 0.], [0, -1, 0]);
        m.press(&w, [15.5, 111., -15.5], body, 0);
        for t in 0..=21 {
            m.tick(&mut w, t);
            if t == 11 {
                m = serde_json::from_slice(&serde_json::to_vec(&m).unwrap()).unwrap();
            }
            let on = weight && t < 20;
            assert_eq!(m.signal(p), if on { 15 } else { 0 });
            assert_eq!(
                w.get(15, 111, -16),
                if on {
                    Block::DownPolishedBlackstonePressurePlate
                } else {
                    Block::PolishedBlackstonePressurePlate
                }
            );
        }
    }
}
