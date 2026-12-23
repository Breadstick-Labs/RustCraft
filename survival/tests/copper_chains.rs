//! A chain's surface belongs to the item, its direction and water to the world.
use rustcraft_survival::{
    CraftGrid, ItemSet, Stack, creative,
    environment::{Environment, Weather},
    life::{Aim, Body, Command, Explorer, FieldAction, Life},
    placement,
};
use rustcraft_voxel::{Block, CopperSound, World, machines::Instrument, shape};

fn chain(meta: u64) -> Stack {
    Stack {
        id: 254,
        meta,
        count: 1,
    }
}

fn pose(meta: u64, axis: usize, wet: bool) -> Block {
    placement::block(chain(meta))
        .unwrap()
        .with_chain_axis(axis)
        .unwrap()
        .with_waterlogged(wet)
}

#[test]
fn eight_chain_finishes_round_trip_in_creative() {
    let mut seen = std::collections::BTreeSet::new();
    for meta in 0..8 {
        let stack = chain(meta);
        assert!(stack.valid(), "{stack:?}");
        let mut slots = creative::PALETTE
            .iter()
            .enumerate()
            .filter(|&(_, &(id, m))| id == stack.id && u64::from(m) == meta);
        let slot = slots.next().unwrap().0;
        assert!(slots.next().is_none());
        let stage = ["", "exposed_", "weathered_", "oxidized_"][meta as usize % 4];
        let wax = if meta >= 4 { "waxed_" } else { "" };
        assert_eq!(
            creative::key(slot).unwrap(),
            format!("{wax}{stage}copper_chain")
        );
        assert_eq!(
            ItemSet::Current.palette(slot),
            Some(Stack { count: 64, ..stack })
        );
        assert_eq!(ItemSet::Chest.palette(slot), None);
        let saved = serde_json::to_value(stack).unwrap();
        assert_eq!(saved["meta"]["material"], meta);
        assert_eq!(serde_json::from_value::<Stack>(saved).unwrap(), stack);
        let base = Block::from_item(254, meta).unwrap();
        assert_eq!(base, pose(meta, 1, false));
        assert_eq!(base.attached([1, 1, 0]), None);
        assert_eq!(base.with_chain_axis(3), None);
        for axis in 0..3 {
            for wet in [false, true] {
                let b = pose(meta, axis, wet);
                assert!(seen.insert(b.state_id()));
                assert_eq!(Block::from_state_id(b.state_id()), Some(b));
                assert_eq!(b.chain_axis(), Some(axis));
                assert_eq!(b.support(), None);
                assert_eq!(b.emission(), 0);
                assert_eq!(
                    rustcraft_voxel::lighting::opacity(b),
                    if wet { 3 } else { 0 }
                );
                assert!(b.is_copper_chain() && b.can_waterlog());
                assert_eq!(b.is_waterlogged(), wet);
                assert_eq!(b.with_waterlogged(!wet), pose(meta, axis, !wet));
                assert_eq!(placement::pick(b), Some(stack));
                assert_eq!(b.patina(), Block::from_item(219, meta).unwrap().patina());
                assert_eq!(b.ticks_randomly(), meta < 3);
                assert_eq!(Instrument::above(b), Instrument::Harp);
                let c = b.copper().unwrap();
                assert_eq!(
                    (c.hardness, c.pick_level, c.resistance, c.map_color, c.sound),
                    (500, 1, 6, 0, CopperSound::Chain)
                );
                for collision in [false, true] {
                    let bounds = |block| shape::at(block, [Block::Air; 4], collision).bounds();
                    assert_eq!(bounds(b), bounds(Block::chain(axis, wet)));
                }
                for next in 0..8 {
                    let finish = Block::from_item(219, next).unwrap().patina().unwrap();
                    assert_eq!(b.with_patina(finish), Some(pose(next, axis, wet)));
                }
            }
        }
    }
    assert_eq!(seen.len(), 48);
    for bad in [8, 16, u64::MAX] {
        assert!(!chain(bad).valid());
        assert_eq!(placement::block(chain(bad)), None);
    }
    assert_eq!(Block::CopperBars.with_chain_axis(0), None);
}

#[test]
fn nugget_column_and_matching_wax_preserve_the_iron_only_sign_recipe() {
    let mut grid = CraftGrid::default();
    grid.slots[1] = Some(Stack::one(606));
    grid.slots[4] = Some(Stack::one(605));
    grid.slots[7] = Some(Stack::one(606));
    assert_eq!(grid.result(true), Some(chain(0)));
    grid.slots[7] = Some(Stack::one(452));
    assert_eq!(grid.result(true), None);
    for m in 0..8 {
        let mut wax = CraftGrid::default();
        wax.slots[0] = Some(chain(m));
        wax.slots[1] = Some(Stack::one(603));
        assert_eq!(wax.result(false), (m < 4).then_some(chain(m + 4)));
        let mut sign = CraftGrid::default();
        sign.slots[3..].fill(Some(Stack::one(151)));
        for material in [Stack::one(214), chain(m)] {
            sign.slots[0] = Some(material);
            sign.slots[2] = Some(material);
            assert_eq!(
                sign.result(true),
                (material.id == 214).then_some(Stack {
                    count: 6,
                    ..Stack::one(600)
                })
            );
        }
    }
}

fn aim(hit: [i32; 3], adjacent: [i32; 3]) -> Aim {
    Aim {
        feet: [0.5, 119., 2.5],
        direction: [0., 0., -1.],
        slot: 0,
        hit: Some((hit, adjacent)),
        can_place: true,
    }
}
const P: [i32; 3] = [0, 120, 0];

#[test]
fn chain_uses_the_clicked_face_stays_unanchored_and_drops_only_its_finish() {
    let mut w = World::new(18);
    for m in 0..8 {
        for axis in 0..3 {
            for sign in [-1, 1] {
                let mut anchor = P;
                anchor[axis] += sign;
                let [x, y, z] = anchor;
                for wet in [false, true] {
                    let mut life = Life::default();
                    let mut a = Explorer::default();
                    let site = if wet { Block::Water } else { Block::Air };
                    let b = pose(m, axis, wet);
                    w.set(x, y, z, Block::Stone);
                    w.set(0, 120, 0, site);
                    a.pack.items.belt[0] = Some(chain(m));
                    let mut blocked = aim(anchor, P);
                    blocked.feet = [0.5, 120., 0.5];
                    assert_eq!(
                        life.act(&mut w, &mut a, blocked, false, Some(Command::Use))
                            .changed,
                        None
                    );
                    assert_eq!(a.pack.items.belt[0], Some(chain(m)));
                    assert_eq!(w.get(0, 120, 0), site);
                    assert_eq!(
                        life.act(&mut w, &mut a, aim(anchor, P), false, Some(Command::Use))
                            .changed,
                        Some(P)
                    );
                    assert_eq!(a.pack.items.belt[0], None);
                    assert!(life.change(&mut w, anchor, Block::Air));
                    assert_eq!(w.get(0, 120, 0), b);
                    a.pack.items.belt[0] = Some(Stack::one(270));
                    for tick in 1..=75 {
                        assert_eq!(
                            life.act(&mut w, &mut a, aim(P, anchor), true, None).changed,
                            (tick == 75).then_some(P)
                        );
                    }
                    assert_eq!(w.get(0, 120, 0), site);
                    let drops: Vec<_> = life
                        .entities
                        .iter()
                        .filter_map(|e| match e.body {
                            Body::Drop(s) => Some(s),
                            _ => None,
                        })
                        .collect();
                    assert_eq!(drops, [chain(m)]);
                }
            }
        }
    }
}

#[test]
fn surface_changes_keep_the_axis_and_water_source() {
    let mut w = World::new(7);
    let mut aging = World::new(57);
    for m in 0..8 {
        for axis in 0..3 {
            for wet in [false, true] {
                let b = pose(m, axis, wet);
                let mut env = Environment::default();
                aging.set(15, 114, -1, b);
                env.tick(&mut aging, 4502, &[[15.5, 114., -0.5]]);
                assert_eq!(
                    aging.get(15, 114, -1),
                    pose(if m < 3 { m + 1 } else { m }, axis, wet)
                );
                w.set(0, 120, 0, b);
                w.set(0, 121, 0, Block::Air);
                let mut storm = Environment::default();
                storm.tick(&mut w, 0, &[]);
                storm.weather = Weather::Thunder;
                storm.tick(&mut w, 7, &[[32.5, 121., 32.5]]);
                assert_eq!(storm.lightning.unwrap().at, [0, 121, 0]);
                assert_eq!(w.get(0, 120, 0), pose(if m < 4 { 0 } else { m }, axis, wet));
                for (tool, action, next) in [
                    (603, FieldAction::Wax, m | 4),
                    if m >= 4 {
                        (258, FieldAction::RemoveWax, m - 4)
                    } else {
                        (258, FieldAction::Scrape, m.saturating_sub(1))
                    },
                ] {
                    let mut life = Life::default();
                    let mut a = Explorer::default();
                    a.pack.items.belt[0] = Some(Stack::one(tool));
                    w.set(0, 120, 0, b);
                    for set in [ItemSet::Chest, ItemSet::Current] {
                        a.item_set = set;
                        let result = life.act(
                            &mut w,
                            &mut a,
                            aim(P, [0, 120, 1]),
                            false,
                            Some(Command::Use),
                        );
                        let changed = set == ItemSet::Current && next != m;
                        assert_eq!(result.field_action, changed.then_some(action));
                        assert_eq!(
                            w.get(0, 120, 0),
                            if changed { pose(next, axis, wet) } else { b }
                        );
                        if tool == 603 {
                            assert_eq!(a.pack.items.belt[0], (!changed).then_some(Stack::one(603)));
                        } else {
                            assert_eq!(a.pack.items.belt[0].unwrap().damage(), u16::from(changed));
                        }
                    }
                }
            }
        }
    }
}

#[test]
fn only_vertical_links_suspend_signs_even_across_waxing() {
    use rustcraft_voxel::signs::Mount;
    let mut w = World::new(49);
    let below = [0, 119, 0];
    for m in 0..8 {
        for axis in 0..3 {
            for wet in [false, true] {
                let mut life = Life::default();
                let mut a = Explorer::default();
                w.set(0, 120, 0, pose(m, axis, wet));
                w.set(0, 119, 0, Block::Air);
                a.pack.items.belt[0] = Some(Stack::one(600));
                let used = life.act(&mut w, &mut a, aim(P, below), false, Some(Command::Use));
                assert_eq!(used.changed, (axis == 1).then_some(below));
                if axis == 1 {
                    assert!(life.change(&mut w, P, pose(m ^ 4, axis, wet)));
                    assert_eq!(w.get(0, 119, 0).sign().unwrap().mount, Mount::Converging);
                    assert!(life.change(&mut w, P, Block::Air));
                    assert_eq!(w.get(0, 119, 0), Block::Air);
                } else {
                    assert_eq!(a.pack.items.belt[0], Some(Stack::one(600)));
                }
            }
        }
    }
}

#[test]
fn replacing_grass_keeps_the_face_hit_by_the_player() {
    let mut w = World::new(18);
    let mut player = rustcraft_voxel::player::Player::in_world(&w);
    for (axis, feet, yaw) in [
        (0, [-2.5, 119., 0.5], std::f32::consts::FRAC_PI_2),
        (2, [0.5, 119., 2.5], 0.),
    ] {
        player.relocate(feet);
        player.yaw = yaw;
        player.pitch = 0.;
        for meta in 0..8 {
            let mut life = Life::default();
            let mut actor = Explorer::default();
            let held = Some(chain(meta));
            actor.pack.items.belt[0] = held;
            w.set(0, 120, 0, Block::TallGrass);
            let target = placement::target(&mut w, &player, held).unwrap();
            assert_eq!(target.hit, (P, P));
            let click = Aim {
                feet,
                direction: player.forward().into(),
                slot: 0,
                hit: Some(target.hit),
                can_place: target.clear_of(&player),
            };
            let placed = life.act_from(
                &mut w,
                &mut actor,
                click,
                false,
                Some(Command::Use),
                Some(&player),
            );
            assert_eq!(placed.changed, Some(P));
            assert_eq!(w.get(0, 120, 0), pose(meta, axis, false));
            assert_eq!(actor.pack.items.belt[0], None);
        }
    }
}
