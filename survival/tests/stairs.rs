//! The stack is portable. Orientation, water and neighbor turns stay in the world.
use rustcraft_survival::{
    CraftGrid, Inventory, Stack, creative, labels,
    life::{Aim, Body, Command, Explorer, Life},
    placement,
    progress::Mode,
};
use rustcraft_voxel::{
    Block, World, lighting,
    machines::Instrument,
    player::{Player, body_contact},
    shape,
};

const DIRECTIONS: [[i32; 3]; 4] = [[0, 0, -1], [1, 0, 0], [0, 0, 1], [-1, 0, 0]];
const PLACE: [i32; 3] = [16, 116, 0];

fn stack(id: u16, meta: u64) -> Stack {
    Stack { id, meta, count: 1 }
}

fn materials() -> impl Iterator<Item = Stack> {
    [
        (53, 1),
        (67, 1),
        (108, 1),
        (109, 1),
        (114, 1),
        (140, 7),
        (141, 14),
        (146, 16),
        (148, 16),
        (165, 10),
        (170, 10),
        (176, 3),
        (225, 8),
        (245, 1),
        (4118, 1),
        (4119, 1),
        (4120, 1),
        (4129, 1),
        (4130, 1),
        (4131, 1),
        (4142, 1),
        (4143, 1),
        (4144, 1),
        (4151, 1),
        (4157, 1),
        (4161, 1),
        (4220, 1),
    ]
    .into_iter()
    .flat_map(|(id, n)| (0..n).map(move |m| stack(id, m)))
}

fn point(player: &mut Player, at: [f32; 3]) {
    let eye = player.eye().to_array();
    let [dx, dy, dz] = std::array::from_fn(|i| at[i] - eye[i]);
    player.yaw = dx.atan2(-dz);
    player.pitch = dy.atan2(dx.hypot(dz));
}

fn aim(p: &Player, target: placement::Target) -> Aim {
    Aim {
        feet: p.feet,
        direction: p.forward().into(),
        hit: Some(target.hit),
        can_place: target.clear_of(p),
        slot: 0,
    }
}

#[test]
fn stair_registry_preserves_old_ids_and_never_exposes_physical_states_as_stacks() {
    let mut w = World::new(65);
    for (id, limit) in [
        (140, 7),
        (141, 14),
        (146, 16),
        (148, 16),
        (165, 10),
        (170, 10),
        (176, 3),
        (225, 8),
        (245, 1),
        (4118, 1),
        (4119, 1),
        (4120, 1),
        (4129, 1),
        (4130, 1),
        (4131, 1),
        (4142, 1),
        (4143, 1),
        (4144, 1),
        (4151, 1),
        (4157, 1),
        (4161, 1),
        (4220, 1),
    ] {
        for m in [limit, 15, 16, 255, u64::MAX]
            .into_iter()
            .filter(|&m| m >= limit)
        {
            assert!(!stack(id, m).valid());
            assert_eq!(placement::block(stack(id, m)), None);
            assert_eq!(stack(id, m).fuel_ticks(), 0);
        }
    }
    let mut saved = std::collections::BTreeSet::new();
    for (i, s) in materials().enumerate() {
        let b = placement::block(s).unwrap();
        let profile = b.stair().unwrap();
        let wooden = matches!(s.id, 53 | 141);
        assert_eq!(profile.item(), b);
        assert_eq!(
            s.fuel_ticks(),
            if wooden && !b.nether_wood() {
                300
            } else if s.id == 148 {
                100
            } else {
                0
            }
        );
        let label = labels::name(Some(s));
        assert_eq!(
            creative::search(&label)
                .filter(|(_, item, _)| item.id == s.id && item.meta == s.meta)
                .count(),
            1
        );
        assert_eq!(
            creative::PALETTE
                .iter()
                .filter(|&&(id, m)| id == s.id && u64::from(m) == s.meta)
                .count(),
            1
        );
        if i < 5 {
            assert_eq!(b.state_id(), s.id);
            for (j, turn) in [0, 1, 3].into_iter().enumerate() {
                assert_eq!(
                    profile.block(turn, false, false).state_id() as usize,
                    172 + i * 3 + j
                );
            }
        }
        for turn in 0..4 {
            for upper in [false, true] {
                for wet in [false, true] {
                    let placed = profile.block(turn, upper, wet);
                    assert!(saved.insert(placed.state_id()));
                    assert_eq!(placed.stair().unwrap().item(), b);
                    assert_eq!(placement::pick(placed), Some(s));
                    assert_eq!(
                        placed.with_waterlogged(!wet),
                        profile.block(turn, upper, !wet)
                    );
                    assert_eq!(lighting::opacity(placed), if wet { 3 } else { 0 });
                    assert_eq!(
                        Instrument::above(placed),
                        if wooden {
                            Instrument::Bass
                        } else if matches!(s.id, 225 | 4157 | 4161) {
                            Instrument::above(profile.source())
                        } else if s.id == 148 {
                            Instrument::Guitar
                        } else {
                            Instrument::Drum
                        }
                    );
                    for part in [
                        Block::Rail,
                        Block::PoweredRail,
                        Block::DetectorRail,
                        Block::RedstoneWire,
                    ] {
                        assert_eq!(shape::supports_trail(placed, part), upper);
                    }
                    let id = i32::from(placed.state_id());
                    w.set(id % 16, 116, id / 16, placed);
                }
            }
        }
    }
    assert_eq!(saved.len(), 103 * 16);
    let mut bytes = Vec::new();
    w.snapshot().write_to(&mut bytes).unwrap();
    let mut w = World::from_bytes(&bytes).unwrap();
    for id in saved {
        let k = i32::from(id);
        assert_eq!(w.get(k % 16, 116, k / 16).state_id(), id);
    }
}

#[test]
fn mirrored_workbench_grids_choose_one_recipe_and_reject_mixed_masonry() {
    for mirrored in [false, true] {
        let shape = if mirrored {
            [2, 5, 4, 8, 7, 6]
        } else {
            [0, 3, 4, 6, 7, 8]
        };
        for s in materials() {
            if s.id == 53 {
                continue;
            }
            let source =
                placement::pick(placement::block(s).unwrap().stair().unwrap().source()).unwrap();
            let mut grid = CraftGrid::default();
            for slot in shape {
                grid.slots[slot] = Some(source);
            }
            assert_eq!(grid.result(false), None);
            assert_eq!(grid.result(true), Some(Stack { count: 4, ..s }));
            grid.slots[4] = None;
            assert_eq!(grid.result(true), None);
            for slot in shape {
                grid.slots[slot] = Some(source);
            }
            grid.slots[4] = Some(stack(98, 2));
            assert_eq!(grid.result(true), None);
        }
        for i in 0..729 {
            for planks in [true, false] {
                let mut combination = i;
                let mut grid = CraftGrid::default();
                for slot in shape {
                    let kind = combination % 3;
                    combination /= 3;
                    grid.slots[slot] = Some(if planks {
                        stack(5, kind)
                    } else {
                        Stack::one([24, 130, 132][kind as usize])
                    });
                }
                let output = if !planks {
                    stack(140, 3)
                } else if i % 364 == 0 {
                    stack(141, i / 364)
                } else {
                    Stack::one(53)
                };
                assert_eq!(
                    grid.collect(true, &mut Inventory::default()),
                    Some(Stack { count: 4, ..output })
                );
                assert_eq!(grid.slots, [None; 9]);
            }
        }
    }
}

#[test]
fn both_heights_preview_and_commit_the_same_stair_in_every_play_mode() {
    let mut w = World::new(65);
    let mut p = Player::in_world(&w);
    let mut life = Life::default();
    let mut actor = Explorer::default();
    for (face, d) in DIRECTIONS.into_iter().enumerate() {
        let wall = std::array::from_fn(|i| PLACE[i] + d[i]);
        w.set(wall[0], wall[1], wall[2], Block::Stone);
        for s in materials() {
            let stair = placement::block(s).unwrap().stair().unwrap();
            for mode in [Mode::Survival, Mode::Hardcore, Mode::Creative] {
                actor.mode = mode;
                for (height, upper) in [(0.25, false), (0.5, false), (0.75, true)] {
                    p.relocate([16.5 - d[0] as f32 * 2., 115., 0.5 - d[2] as f32 * 2.]);
                    p.sneaking = height != 0.25;
                    point(
                        &mut p,
                        [
                            16.5 + d[0] as f32 * 0.5,
                            116. + height,
                            0.5 + d[2] as f32 * 0.5,
                        ],
                    );
                    for old in [Block::Air, Block::Water, Block::FlowingWater] {
                        w.set(16, 116, 0, old);
                        actor.pack.items.belt[0] = Some(s);
                        let target = placement::target(&mut w, &p, Some(s)).unwrap();
                        assert_eq!(target.hit, (wall, PLACE));
                        let expected = stair.block(face as u8, upper, old == Block::Water);
                        let mask = expected.stair().unwrap().octants([Block::Air; 4]);
                        assert_eq!(target.stair_preview(&p), Some((PLACE, mask)));
                        let result = life.act_from(
                            &mut w,
                            &mut actor,
                            aim(&p, target),
                            false,
                            Some(Command::Use),
                            Some(&p),
                        );
                        assert_eq!(result.changed, Some(PLACE), "{s:?} {face} {mode:?} {old:?}");
                        assert_eq!(w.get(16, 116, 0), expected);
                        assert_eq!(
                            actor.pack.items.belt[0],
                            (mode == Mode::Creative).then_some(s)
                        );
                    }
                }
            }
        }
        w.set(wall[0], wall[1], wall[2], Block::Air);
    }
}

#[test]
fn every_stair_returns_one_matching_material_and_leaves_only_its_source() {
    let mut w = World::new(65);
    for &b in Block::ALL {
        let Some(stair) = b.stair() else {
            continue;
        };
        let mut l = Life::default();
        let mut a = Explorer::default();
        let held = placement::pick(b).unwrap();
        let wood = matches!(held.id, 53 | 141);
        let target = Aim {
            feet: [16.5, 116., 2.5],
            slot: 0,
            can_place: true,
            direction: [0., 0., -1.],
            hit: Some((PLACE, [16, 116, 1])),
        };
        w.set(16, 116, 0, b);
        a.pack.items.belt[0] = Some(Stack::one(if wood {
            279
        } else if held.id == 4161 {
            277
        } else if held.id == 148 {
            359
        } else {
            278
        }));
        let expected = match stair.source() {
            b if b.launch_id() == 35 => 5,
            b if b.launch_id() == 251 => 7,
            Block::PackedIceBricks => 2,
            Block::SnowBricks
            | Block::QuartzBlock
            | Block::RedSandstone
            | Block::Calcite
            | Block::PolishedCalcite
            | Block::PolishedCalciteBricks => 3,
            Block::Blackstone
            | Block::PolishedBlackstoneBricks
            | Block::Tuff
            | Block::PolishedTuff
            | Block::TuffBricks => 6,
            b if b.launch_id() == 161 => 6,
            b if b.launch_id() == 167 => 14,
            Block::Sandstone => 3,
            Block::Stone
            | Block::StoneBricks
            | Block::MudBricks
            | Block::Prismarine
            | Block::PrismarineBricks
            | Block::DarkPrismarine
            | Block::Cinnabar
            | Block::PolishedCinnabar
            | Block::CinnabarBricks
            | Block::Sulfur
            | Block::PolishedSulfur
            | Block::SulfurBricks
            | Block::PurpurBlock
            | Block::ResinBricks
            | Block::MossyStoneBricks
            | Block::MossyCobblestone => 6,
            Block::EndStoneBricks => 12,
            b if b.launch_id() == 220 => 12,
            _ => 8,
        };
        for i in 1..=expected {
            l.act(&mut w, &mut a, target, true, None);
            if i < expected {
                assert_eq!(w.get(16, 116, 0), b);
            }
        }
        assert_eq!(
            w.get(16, 116, 0),
            if stair.wet { Block::Water } else { Block::Air },
            "{b:?}"
        );
        let drops: Vec<_> = l
            .entities
            .iter()
            .filter_map(|e| match e.body {
                Body::Drop(s) => Some(s),
                _ => None,
            })
            .collect();
        assert_eq!(drops, [held], "{b:?}");
    }
}

#[test]
fn mixed_material_corners_rejoin_after_neighbor_removal_and_keep_water_in_empty_octants() {
    let mut w = World::new(12);
    for &b in Block::ALL {
        let Some(stair) = b.stair() else {
            continue;
        };
        w.set(16, 116, 0, b);
        let f = usize::from(stair.facing);
        let half = [3, 10, 12, 5];
        for (end, outer) in [(f, true), (f ^ 2, false)] {
            let [dx, _, dz] = DIRECTIONS[end];
            for dir in [(f + 1) % 4, (f + 3) % 4] {
                let step = Block::MossyStoneBrickStairs.stair().unwrap();
                let other = step.block(dir as u8, stair.upper, !stair.wet);
                let expected = if outer {
                    half[f] & half[dir]
                } else {
                    half[f] | half[dir]
                };
                for (neighbor, quarters) in [
                    (other, expected),
                    (Block::Air, half[f]),
                    (other, expected),
                    (step.block(dir as u8, !stair.upper, stair.wet), half[f]),
                ] {
                    w.set(16 + dx, 116, dz, neighbor);
                    let sides = shape::horizontal(PLACE, |[x, y, z]| w.get(x, y, z));
                    assert_eq!(stair.quadrants(sides), quarters);
                    let mask = stair.octants(sides);
                    for (face, offset) in DIRECTIONS.iter().enumerate() {
                        assert_eq!(
                            shape::full_face_with(b, offset.map(|d| -d), sides),
                            quarters & half[face] == half[face]
                        );
                    }
                    for k in 0..8 {
                        let sample = [
                            16.25 + (k & 1) as f32 * 0.5,
                            116.25 + (k >> 2) as f32 * 0.5,
                            0.25 + ((k >> 1) & 1) as f32 * 0.5,
                        ];
                        let water = stair.wet && mask & (1 << k) == 0;
                        assert_eq!(w.medium(sample).is_water(), water, "{b:?} {sample:?}");
                        assert_eq!(
                            body_contact(sample, 0.1, 0.1, |[x, y, z]| w.get(x, y, z)).water,
                            water
                        );
                    }
                }
                w.set(16 + dx, 116, dz, Block::Air);
            }
        }
        w.set(16, 116, 0, Block::Air);
    }
}
