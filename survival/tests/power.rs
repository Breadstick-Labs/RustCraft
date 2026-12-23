use rustcraft_survival::{
    CraftGrid, ItemSet, Stack, creative, harvest,
    life::{Aim, Body, Command, Explorer, Life},
    placement,
};
use rustcraft_voxel::{
    Block,
    Block::*,
    World, lighting,
    machines::{Cell, Machines},
    shape,
};

const P: Cell = [15, 116, 0];
const E: Cell = [16, 116, 0];
const FACES: [Cell; 4] = [[0, 0, -1], [1, 0, 0], [0, 0, 1], [-1, 0, 0]];

fn put(w: &mut World, m: &mut Machines, p: Cell, b: Block) {
    w.set(p[0], p[1], p[2], b);
    m.edit(w, p, [1., 0., 0.], [0, -1, 0]);
}

fn place(
    w: &mut World,
    l: &mut Life,
    actor: &mut Explorer,
    hit: Cell,
    at: Cell,
    id: u16,
) -> Option<Cell> {
    actor.pack.items.belt[0] = Some(Stack::one(id));
    let aim = Aim {
        feet: [15.5, 116., -3.5],
        direction: [0., 0., 1.],
        slot: 0,
        hit: Some((hit, at)),
        can_place: true,
    };
    l.act(w, actor, aim, false, Some(Command::Use)).changed
}

#[test]
fn portable_keys_recipes_and_tools_keep_poses_out_of_inventory() {
    let craft = |ids: [u16; 9], table| {
        CraftGrid {
            slots: ids.map(|id| (id != 0).then(|| Stack::one(id))),
        }
        .result(table)
    };
    for (key, b) in [
        ("iron_trapdoor", IronTrapdoor),
        ("redstone_block", RedstoneBlock),
        ("redstone_lamp", RedstoneLamp),
    ] {
        let s = Stack::one(b.launch_id());
        let (slot, stack, _) = creative::search(key).next().unwrap();
        assert_eq!(creative::key(slot.into()), Some(key));
        assert_eq!((stack.id, stack.count), (s.id, 64));
        assert_eq!(placement::block(s), Some(b));
        assert!(!ItemSet::Chest.allows(s));
        assert!(!Stack { meta: 1, ..s }.valid());
        for &pose in Block::ALL.iter().filter(|pose| pose.launch_id() == s.id) {
            assert_eq!(placement::pick(pose), Some(s));
        }
        let bare = harvest(s.id, 0, false, true).unwrap();
        if b == RedstoneLamp {
            assert_eq!((bare.ticks, bare.drop), (9, Some(s)));
        } else {
            assert!(bare.drop.is_none());
            assert_eq!(harvest(s.id, 270, false, true).unwrap().drop, Some(s));
        }
    }
    assert_eq!(
        craft([265, 265, 0, 265, 265, 0, 0, 0, 0], false),
        Some(Stack::one(4275))
    );
    assert_eq!(craft([331; 9], true), Some(Stack::one(4276)));
    assert_eq!(
        craft([4276, 0, 0, 0, 0, 0, 0, 0, 0], false),
        Some(Stack {
            id: 331,
            count: 9,
            meta: 0
        })
    );
    assert_eq!(
        craft([0, 331, 0, 331, 89, 331, 0, 331, 0], true),
        Some(Stack::one(4277))
    );
    assert_eq!(craft([0, 331, 0, 331, 348, 331, 0, 331, 0], true), None);
}

#[test]
fn iron_hatches_preserve_every_pose_and_only_swing_on_power_edges() {
    let mut w = World::new(43);
    let mut m = Machines::default();
    let mut ids = std::collections::BTreeSet::new();
    for (turn, face) in FACES.into_iter().enumerate() {
        for flags in 0..16 {
            let (upper, open, powered, wet) = (
                flags & 1 != 0,
                flags & 2 != 0,
                flags & 4 != 0,
                flags & 8 != 0,
            );
            let b = Block::iron_hatch(turn, upper, open, powered, wet);
            assert!(ids.insert(b.state_id()));
            assert_eq!(b.launch_id(), 4275);
            assert_eq!(b.hatch_side(), Some(face));
            assert_eq!(
                (
                    b.is_upper_hatch(),
                    b.is_open_trapdoor(),
                    b.iron_hatch_powered(),
                    b.is_waterlogged()
                ),
                (upper, open, powered, wet)
            );
            assert_eq!(b.with_waterlogged(!wet).with_waterlogged(wet), b);
            let solid = shape::at(b, [Air; 4], true);
            assert_eq!(solid.parts(), shape::at(b, [Air; 4], false).parts());
            let bounds = solid.bounds().unwrap();
            if open {
                assert_eq!(bounds.max[1] - bounds.min[1], 16);
                let axis = if face[0] != 0 { 0 } else { 2 };
                assert_eq!(bounds.min[axis], if face[axis] > 0 { 13 } else { 0 });
            } else {
                assert_eq!(bounds.min[1], if upper { 13 } else { 0 });
                assert_eq!(bounds.max[1] - bounds.min[1], 3);
            }
            assert_eq!(shape::fixture_water(b, &solid).count(), 1);
            assert_eq!(b.downward_fluid() == Water, wet && (upper || open));
        }
        let base = IronTrapdoor
            .mounted_hatch(turn, true)
            .with_waterlogged(true);
        put(&mut w, &mut m, P, base);
        assert!(!m.interact(&mut w, P, 0));
        put(&mut w, &mut m, E, RedstoneBlock);
        m.tick(&mut w, 1);
        assert_eq!(
            w.get(15, 116, 0),
            Block::iron_hatch(turn, true, true, true, true)
        );
        assert!(!m.interact(&mut w, P, 2));
        put(&mut w, &mut m, E, Air);
        m.tick(&mut w, 2);
        assert_eq!(w.get(15, 116, 0), base);
    }
    assert_eq!(ids.len(), 64);
}

#[test]
fn weak_power_stops_at_a_cube_and_lamp_rechecks_deadline_after_save() {
    let mut w = World::new(43);
    let mut m = Machines::default();
    put(&mut w, &mut m, P, RedstoneBlock);
    put(&mut w, &mut m, E, RedstoneLamp);
    put(&mut w, &mut m, [17, 116, 0], RedstoneLamp);
    put(&mut w, &mut m, [14, 116, 0], RedstoneWire);
    put(&mut w, &mut m, [13, 116, 0], RedstoneWire);
    m.tick(&mut w, 0);
    assert_eq!(
        (m.signal(P), m.signal([14, 116, 0]), m.signal([13, 116, 0])),
        (15, 15, 14)
    );
    assert_eq!(w.get(16, 116, 0), LitRedstoneLamp);
    assert_eq!(w.get(17, 116, 0), RedstoneLamp);
    assert_eq!(lighting::opacity(LitRedstoneLamp), 15);
    assert_eq!(LitRedstoneLamp.emission(), 15);
    put(&mut w, &mut m, P, Air);
    m.tick(&mut w, 1);
    assert_eq!(m.signal([14, 116, 0]), 0);
    m = serde_json::from_slice(&serde_json::to_vec(&m).unwrap()).unwrap();
    for t in 2..=5 {
        if t == 5 {
            put(&mut w, &mut m, P, RedstoneBlock);
        }
        m.tick(&mut w, t);
        assert_eq!(w.get(16, 116, 0), LitRedstoneLamp);
    }
    put(&mut w, &mut m, P, Air);
    for t in 6..=10 {
        m.tick(&mut w, t);
        assert_eq!(w.get(16, 116, 0).emission(), if t < 10 { 15 } else { 0 });
    }
}

#[test]
fn wall_torch_switches_in_two_ticks_with_strong_power_only_through_its_top() {
    for face in FACES {
        let mut w = World::new(43);
        let mut m = Machines::default();
        let lit = RedstoneTorch.attached(face).unwrap();
        let dark = UnlitRedstoneTorch.attached(face).unwrap();
        for b in [lit, dark] {
            assert_eq!(b.support(), Some(face));
            assert_eq!(placement::pick(b), Some(Stack::one(76)));
            assert!(!b.is_solid());
            assert_eq!(
                shape::at(b, [Air; 4], false).parts(),
                shape::at(Torch.attached(face).unwrap(), [Air; 4], false).parts()
            );
        }
        let anchor = std::array::from_fn(|i| P[i] + face[i]);
        let side = std::array::from_fn(|i| P[i] - face[i]);
        let far = std::array::from_fn(|i| P[i] - 2 * face[i]);
        put(&mut w, &mut m, P, lit);
        put(&mut w, &mut m, anchor, RedstoneLamp);
        put(&mut w, &mut m, [15, 117, 0], RedstoneLamp);
        put(&mut w, &mut m, [15, 118, 0], RedstoneWire);
        put(&mut w, &mut m, side, Stone);
        put(&mut w, &mut m, far, RedstoneLamp);
        m.tick(&mut w, 0);
        assert_eq!(m.signal(anchor), 0);
        assert_eq!(m.signal(far), 0);
        assert_eq!(m.signal([15, 118, 0]), 15);
        put(&mut w, &mut m, anchor, RedstoneBlock);
        for t in 1..=6 {
            if t == 4 {
                put(&mut w, &mut m, anchor, Stone);
            }
            m.tick(&mut w, t);
            let on = !(3..6).contains(&t);
            assert_eq!(w.get(15, 116, 0), if on { lit } else { dark });
            assert_eq!(m.signal([15, 118, 0]), if on { 15 } else { 0 });
            assert_eq!(w.get(15, 116, 0).emission(), if on { 7 } else { 0 });
        }
    }
}

#[test]
fn wall_placement_respects_peer_and_anchor_and_drops_one_portable_torch() {
    let mut w = World::new(43);
    let mut l = Life::default();
    let mut a = Explorer::default();
    w.set(16, 116, 0, Stone);
    w.set(15, 117, 0, Stone);
    assert_eq!(place(&mut w, &mut l, &mut a, [15, 117, 0], P, 76), None);
    a.item_set = ItemSet::Chest;
    assert_eq!(place(&mut w, &mut l, &mut a, E, P, 76), None);
    assert_eq!(a.pack.items.belt[0], Some(Stack::one(76)));
    a.item_set = ItemSet::Current;
    assert_eq!(place(&mut w, &mut l, &mut a, E, P, 76), Some(P));
    assert_eq!(w.get(15, 116, 0), RedstoneWallTorchEast);
    assert_eq!(a.pack.items.belt[0], None);
    l.change(&mut w, E, Air);
    for _ in 0..3 {
        l.tick(&mut w, &[]);
    }
    assert_eq!(w.get(15, 116, 0), Air);
    let drops: Vec<_> = l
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
    assert_eq!(drops, vec![Stack::one(76)]);
    assert_eq!(l.machines.signal(P), 0);
}

#[test]
fn ceiling_hinge_stays_wet_without_its_initial_anchor() {
    let mut w = World::new(43);
    let mut l = Life::default();
    let mut a = Explorer::default();
    let ceiling = [15, 117, 0];
    w.set(15, 117, 0, Stone);
    w.set(15, 116, 0, Water);
    assert_eq!(place(&mut w, &mut l, &mut a, ceiling, P, 4275), Some(P));
    let hatch = w.get(15, 116, 0);
    assert!(hatch.is_upper_hatch() && hatch.is_waterlogged());
    l.change(&mut w, ceiling, Air);
    l.tick(&mut w, &[]);
    assert_eq!(w.get(15, 116, 0), hatch);
}

#[test]
fn wall_burnout_recovers_only_after_its_saved_deadline() {
    let mut w = World::new(43);
    let mut m = Machines::default();
    put(&mut w, &mut m, P, RedstoneWallTorchEast);
    for t in 0..=47 {
        if t % 6 == 0 {
            put(&mut w, &mut m, E, RedstoneBlock);
        } else if t % 6 == 3 {
            put(&mut w, &mut m, E, Stone);
        }
        m.tick(&mut w, t);
    }
    assert_eq!(w.get(15, 116, 0), UnlitRedstoneWallTorchEast);
    m = serde_json::from_slice(&serde_json::to_vec(&m).unwrap()).unwrap();
    put(&mut w, &mut m, E, Stone);
    m.tick(&mut w, 190);
    m.tick(&mut w, 203);
    assert_eq!(m.signal(P), 0);
    m.tick(&mut w, 204); // eighth falling edge at 44 + 160
    assert_eq!(m.signal(P), 15);
    assert_eq!(w.get(15, 116, 0), RedstoneWallTorchEast);
}

#[test]
fn a_moving_source_switches_loads_at_its_destination() {
    let mut w = World::new(43);
    let mut m = Machines::default();
    put(&mut w, &mut m, [14, 116, 0], StickyPiston);
    put(&mut w, &mut m, P, RedstoneBlock);
    put(&mut w, &mut m, [16, 116, 1], IronTrapdoor);
    put(&mut w, &mut m, [15, 116, 1], IronTrapdoor);
    m.tick(&mut w, 0);
    for (t, trigger) in [(1, RedstoneBlock), (2, Air)] {
        put(&mut w, &mut m, [13, 116, 0], trigger);
        m.tick(&mut w, t);
        assert_eq!(m.signal(P), if t == 1 { 0 } else { 15 });
        assert_eq!(m.signal(E), if t == 1 { 15 } else { 0 });
        assert_eq!(w.get(15, 116, 1).is_open_trapdoor(), t == 2);
        assert_eq!(w.get(16, 116, 1).is_open_trapdoor(), t == 1);
    }
}

#[test]
fn a_perpendicular_dust_connection_redirects_power_without_a_level_change() {
    let mut w = World::new(43);
    let mut m = Machines::default();
    put(&mut w, &mut m, [14, 116, 0], RedstoneBlock);
    put(&mut w, &mut m, P, RedstoneWire);
    put(&mut w, &mut m, E, RedstoneLamp);
    put(&mut w, &mut m, [15, 116, 1], IronTrapdoor);
    m.tick(&mut w, 0);
    assert_eq!(w.get(16, 116, 0), LitRedstoneLamp);
    assert_eq!(w.get(15, 116, 1), IronTrapdoor);
    put(&mut w, &mut m, [15, 116, -1], RedstoneWire);
    m.tick(&mut w, 1);
    m.tick(&mut w, 5);
    assert_eq!(m.signal(P), 15);
    assert_eq!(w.get(16, 116, 0), RedstoneLamp);
    put(&mut w, &mut m, [15, 116, -1], Air);
    m.tick(&mut w, 6);
    assert_eq!(w.get(16, 116, 0), LitRedstoneLamp);
}

#[test]
fn closing_an_open_hatch_releases_the_torch_on_its_full_face() {
    let mut w = World::new(43);
    let mut l = Life::default();
    let mut a = Explorer::default();
    let source = [17, 116, 0];
    put(&mut w, &mut l.machines, source, RedstoneBlock);
    put(&mut w, &mut l.machines, E, IronTrapdoorWest);
    l.tick(&mut w, &[]);
    assert!(w.get(16, 116, 0).is_open_trapdoor());
    assert_eq!(place(&mut w, &mut l, &mut a, E, P, 76), Some(P));
    assert_eq!(w.get(15, 116, 0), RedstoneWallTorchEast);
    put(&mut w, &mut l.machines, source, Air);
    l.tick(&mut w, &[]);
    assert_eq!(w.get(16, 116, 0), IronTrapdoorWest);
    assert_eq!(w.get(15, 116, 0), Air);
    assert_eq!(l.machines.signal(P), 0);
}

#[test]
fn water_returns_one_wall_torch_while_lava_only_clears_the_output() {
    for (fluid, drops) in [(Water, 1), (Lava, 0)] {
        let mut w = World::new(43);
        let mut l = Life::default();
        let mut a = Explorer::default();
        w.set(16, 116, 0, Stone);
        assert_eq!(place(&mut w, &mut l, &mut a, E, P, 76), Some(P));
        assert_eq!(l.machines.signal(P), 15);
        l.change(&mut w, P, fluid);
        assert_eq!(l.machines.signal(P), 0);
        assert_eq!(
            l.entities
                .iter()
                .filter(|e| matches!(e.body, Body::Drop(s) if s == Stack::one(76)))
                .count(),
            drops
        );
    }
}

#[test]
fn terrain_loads_respond_to_first_power_and_loss_across_a_seam() {
    let mut w = World::new(43);
    let mut m = Machines::default();
    let hatch = |high| Block::iron_hatch(1, true, high, high, true);
    w.set(16, 116, 0, RedstoneLamp);
    w.set(15, 117, 0, hatch(false));
    put(&mut w, &mut m, P, RedstoneBlock);
    m.tick(&mut w, 0);
    assert_eq!(w.get(16, 116, 0), LitRedstoneLamp);
    assert_eq!(w.get(15, 117, 0), hatch(true));

    // A generated power source can be mined before any circuit has run.
    let mut m = Machines::default();
    put(&mut w, &mut m, P, Air);
    m.tick(&mut w, 1);
    assert_eq!(w.get(15, 117, 0), hatch(false));
    assert_eq!(w.get(16, 116, 0), LitRedstoneLamp);
    m = serde_json::from_slice(&serde_json::to_vec(&m).unwrap()).unwrap();
    m.tick(&mut w, 5);
    assert_eq!(w.get(16, 116, 0), RedstoneLamp);
}
