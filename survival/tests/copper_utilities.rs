//! Exercise real recipes, attachments, saves and finish transitions without
//! any assumptions about the internal state ID encoding.
use rustcraft_survival::{CraftGrid, Inventory, ItemSet, Stack, creative, item, placement};
use rustcraft_voxel::{Block, World, machines::Instrument};

fn stack(id: u16, meta: u64, count: u8) -> Stack {
    Stack { id, meta, count }
}

#[test]
fn copper_torch_consumes_a_nugget_and_either_fuel_in_any_column() {
    let four = stack(223, 0, 4);
    for meta in [0, 1] {
        for x in 0..3 {
            let mut g = CraftGrid::default();
            for (j, s) in [stack(606, 0, 2), stack(263, meta, 2), stack(280, 0, 2)]
                .into_iter()
                .enumerate()
            {
                g.slots[j * 3 + x] = Some(s);
            }
            let original = g.slots;
            assert_eq!(g.result(true), Some(four));
            assert_eq!(g.result(false), None);
            let mut player = Inventory::default();
            assert_eq!(g.collect(true, &mut player), Some(four));
            assert_eq!(
                g.slots,
                original.map(|s| s.map(|s| Stack { count: 1, ..s }))
            );
            assert_eq!(g.collect(true, &mut player), Some(four));
            assert_eq!(g.slots, [None; 9]);
            assert_eq!(g.collect(true, &mut player), None);
            let total = player
                .belt
                .iter()
                .chain(&player.bag)
                .flatten()
                .filter(|s| s.id == 223)
                .map(|s| u16::from(s.count))
                .sum::<u16>();
            assert_eq!(total, 8);

            g.slots = original;
            g.slots[x] = None;
            assert_eq!(g.result(true), Some(stack(50, 0, 4))); // ordinary torch
            g.slots = original;
            g.slots.swap(x, x + 6);
            assert_ne!(g.result(true), Some(four));
            g.slots = original;
            g.slots[(x + 1) % 3] = Some(Stack::one(263));
            assert_ne!(g.result(true), Some(four));
            g.slots = original;
            g.slots[x + 3] = Some(Stack::one(280));
            assert_ne!(g.result(true), Some(four));
        }
    }
}

#[test]
fn copper_torch_uses_the_same_five_supports_as_ordinary_torches() {
    let mut world = World::new(2);
    let mut seen = std::collections::BTreeSet::new();
    let held = Stack::one(223);
    assert!(held.valid());
    assert!(!stack(223, 1, 1).valid());
    let torch = placement::block(held).unwrap();
    let mut cells = vec![];
    for dir in [[0, -1, 0], [1, 0, 0], [-1, 0, 0], [0, 0, 1], [0, 0, -1]] {
        let ordinary = Block::Torch.attached(dir).unwrap();
        let pose = torch.attached(dir).unwrap();
        assert!(seen.insert(pose.state_id()));
        assert_eq!(pose.support(), Some(dir));
        assert_eq!(pose.support(), ordinary.support());
        assert_eq!(pose.is_solid(), ordinary.is_solid());
        assert_eq!(pose.emission(), 14);
        assert!(!pose.can_waterlog() && !pose.can_oxidize());
        assert_eq!(Instrument::above(pose), Instrument::Harp);
        assert_eq!(placement::pick(pose), Some(held));
        for x in [-17, -16, -1, 0, 15, 16] {
            let z = seen.len() as i32 * 3;
            world.set(x, 117, z, pose);
            cells.push((x, z, pose));
        }
    }
    assert_eq!(torch.attached([0, 1, 0]), None);
    let tmp = tempfile::tempdir().unwrap();
    let file = tmp.path().join("torch.rcvox");
    world.save(&file).unwrap();
    let mut w = World::load(&file).unwrap();
    for (x, z, b) in cells {
        assert_eq!(w.get(x, 117, z), b);
    }
}

#[test]
fn copper_rods_retain_a_harp_for_every_storm_pose() {
    let poses: Vec<_> = Block::ALL.iter().filter(|b| b.launch_id() == 221).collect();
    assert_eq!(poses.len(), 192);
    for v in 0..8 {
        let s = stack(221, v, 1);
        assert!(s.valid());
        let mut states = std::collections::BTreeSet::new();
        for &b in poses
            .iter()
            .copied()
            .filter(|b| u64::from(b.variant()) == v)
        {
            assert!(states.insert(b.state_id()));
            assert_eq!(Block::from_state_id(b.state_id()), Some(b));
            assert_eq!(placement::pick(b), Some(s));
            assert!(b.can_waterlog());
            assert_eq!(b.emission(), 0);
            assert_eq!(Instrument::above(b), Instrument::Harp);
            let p = b.patina().unwrap();
            assert_eq!((u64::from(p.stage), p.waxed), (v % 4, v >= 4));
            assert_eq!(p, b.with_waterlogged(!b.is_waterlogged()).patina().unwrap());
        }
        assert_eq!(states.len(), 24);
    }
    assert!(!stack(221, 8, 1).valid());
}

#[test]
fn copper_utilities_keep_portable_ids_distinct_and_hide_from_prior_tiers() {
    for (id, n) in [(221, 8), (222, 1), (223, 1), (603, 1)] {
        assert!(item(id).is_some());
        for v in 0..n {
            let s = stack(id, v, 1);
            assert!(s.valid() && ItemSet::Current.allows(s));
            assert!(!ItemSet::GlowSquid.allows(s));
            assert_eq!(
                creative::PALETTE
                    .iter()
                    .filter(|&&(i, m)| i == id && u64::from(m) == v)
                    .count(),
                1
            );
            let bytes = serde_json::to_vec(&s).unwrap();
            assert_eq!(serde_json::from_slice::<Stack>(&bytes).unwrap(), s);
            assert_eq!(placement::block(s).is_some(), id != 603);
        }
        for bad in [n, n + 1, 255, u64::MAX] {
            assert!(!stack(id, bad, 1).valid());
            assert!(placement::block(stack(id, bad, 1)).is_none());
        }
    }
}

#[test]
fn copper_wax_uses_one_comb_and_preserves_only_matching_finishes() {
    for material in [219, 221] {
        for v in 0..8 {
            for a in 0..9 {
                for b in 0..9 {
                    if a == b {
                        continue;
                    }
                    let mut g = CraftGrid::default();
                    g.slots[a] = Some(stack(603, 0, 2));
                    g.slots[b] = Some(stack(material, v, 2));
                    let expected = (v < 4).then(|| stack(material, v + 4, 1));
                    assert_eq!(g.result(true), expected);
                    assert_eq!(
                        g.result(false),
                        expected.filter(|_| [0, 1, 3, 4].contains(&a) && [0, 1, 3, 4].contains(&b))
                    );
                    let before = g.slots;
                    let mut inv = Inventory::default();
                    assert_eq!(g.collect(true, &mut inv), expected);
                    assert_eq!(
                        g.slots,
                        if expected.is_some() {
                            before.map(|s| s.map(|s| Stack { count: 1, ..s }))
                        } else {
                            before
                        }
                    );
                }
            }
        }
    }
    for unsupported in [
        stack(218, 0, 1),
        stack(218, 1, 1),
        stack(218, 2, 1),
        Stack::one(223),
        Stack::one(604),
    ] {
        let mut g = CraftGrid::default();
        g.slots[0] = Some(unsupported);
        g.slots[1] = Some(Stack::one(603));
        assert_eq!(g.result(true), None);
    }
}

#[test]
fn copper_rods_and_comb_blocks_use_distinct_recipes_without_reverse_comb_output() {
    for x in 0..3 {
        let mut g = CraftGrid::default();
        for z in 0..3 {
            g.slots[3 * z + x] = Some(Stack::one(605));
        }
        assert_eq!(g.result(true), Some(Stack::one(221)));
        assert_eq!(g.result(false), None);
        g.slots[3 + x] = Some(Stack::one(606));
        assert_ne!(g.result(true), Some(Stack::one(221)));
    }
    for corner in [0, 1, 3, 4] {
        let mut g = CraftGrid::default();
        for offset in [0, 1, 3, 4] {
            g.slots[corner + offset] = Some(Stack::one(603));
        }
        assert_eq!(g.result(true), Some(Stack::one(222)));
        assert_eq!(g.result(false), (corner == 0).then(|| Stack::one(222)));
    }
    let mut g = CraftGrid::default();
    g.slots[0] = Some(Stack::one(222));
    assert_eq!(g.result(true), None);
}

use rustcraft_survival::life::{Aim, Body, Command, Explorer, FieldAction, Life};
use rustcraft_voxel::machines::Machines;

const SIDES: [[i32; 3]; 6] = [
    [0, -1, 0],
    [0, 1, 0],
    [1, 0, 0],
    [-1, 0, 0],
    [0, 0, 1],
    [0, 0, -1],
];

#[test]
fn lightning_rods_signal_each_neighbor_and_strongly_power_only_their_support_for_eight_ticks() {
    let mut w = World::new(834);
    let mut checked = 0;
    for (face, x) in SIDES.into_iter().zip([-17, -16, -1, 0, 15, 16]) {
        let p = [x, 115, 0];
        let near = |side: [i32; 3], scale: i32| std::array::from_fn(|i| p[i] + side[i] * scale);
        for side in SIDES {
            let [x, y, z] = near(side, 1);
            w.set(x, y, z, Block::Stone);
        }
        for wet in [false, true] {
            for meta in 0..8 {
                let b = Block::from_item(221, meta)
                    .unwrap()
                    .attached(face)
                    .unwrap()
                    .with_waterlogged(wet);
                let mut m = Machines::default();
                w.set(x, 115, 0, b);
                m.edit(&mut w, p, [0., 0., -1.], face);
                assert!(!m.interact(&mut w, p, 3));
                assert!(m.charge_rod(&w, p, 4));
                for tick in 4..=12 {
                    m = serde_json::from_slice(&serde_json::to_vec(&m).unwrap()).unwrap();
                    m.tick(&mut w, tick);
                    let on = tick < 12;
                    if on {
                        assert!(!m.charge_rod(&w, p, tick));
                    }
                    let level = if on { 15 } else { 0 };
                    assert_eq!(m.signal(p), level);
                    assert_eq!(w.get(x, 115, 0), b.rod_power(on));
                    for side in SIDES {
                        assert_eq!(m.adjacent(&mut w, near(side, 1)), level);
                        assert_eq!(
                            m.adjacent(&mut w, near(side, 2)),
                            if side == face { level } else { 0 }
                        );
                    }
                }
                checked += 1;
            }
        }
    }
    assert_eq!(checked, 96);
}

#[test]
fn replacement_cancels_rod_charge_and_missing_columns_stay_unloaded() {
    let mut w = World::new(257);
    let mut m = Machines::default();
    let p = [15, 115, 0];
    let size = w.loaded_count();
    assert!(!m.charge_rod(&w, p, 1));
    assert_eq!(size, w.loaded_count());
    w.set(15, 115, 0, Block::LightningRod);
    assert!(m.charge_rod(&w, p, 2));
    m.tick(&mut w, 2);
    assert_eq!(m.signal(p), 15);
    w.set(15, 115, 0, Block::Stone);
    m.edit(&mut w, p, [0., 0., 1.], [0, -1, 0]);
    assert_eq!(m.signal(p), 0);
    assert!(!m.charge_rod(&w, p, 3));
    w.set(15, 115, 0, Block::OxidizedLightningRod);
    m.edit(&mut w, p, [0., 0., 1.], [0, -1, 0]);
    assert!(m.charge_rod(&w, p, 5));
    m.tick(&mut w, 5);
    m.tick(&mut w, 10);
    assert_eq!(m.signal(p), 15);
    m.tick(&mut w, 13);
    assert_eq!(w.get(15, 115, 0), Block::OxidizedLightningRod);
    assert_eq!(m.signal(p), 0);
}

#[test]
fn applying_wax_and_scraping_preserve_the_rod_pose_timer_and_water() {
    use rustcraft_survival::progress::Mode;
    let mut w = World::new(545);
    for (face, x) in SIDES.into_iter().zip([-17, -16, -1, 0, 15, 16]) {
        let p = [x, 115, 0];
        let aim = Aim {
            feet: [x as f32 + 0.5, 114., 2.5],
            direction: [0., 0., -1.],
            slot: 0,
            hit: Some((p, [x, 115, 1])),
            can_place: false,
        };
        for mode in [Mode::Survival, Mode::Creative] {
            for wet in [false, true] {
                let mut life = Life::default();
                let mut actor = Explorer::default();
                actor.mode = mode;
                let b = Block::OxidizedLightningRod
                    .attached(face)
                    .unwrap()
                    .with_waterlogged(wet);
                w.set(x, 115, 0, b);
                assert!(life.machines.charge_rod(&w, p, 1));
                life.machines.tick(&mut w, 1);
                actor.pack.items.belt[0] = Some(stack(603, 0, 2));
                let wax = life.act(&mut w, &mut actor, aim, false, Some(Command::Use));
                assert_eq!(wax.changed, Some(p));
                assert!(matches!(wax.field_action, Some(FieldAction::Wax)));
                let sealed = Block::WaxedOxidizedLightningRod
                    .attached(face)
                    .unwrap()
                    .with_waterlogged(wet);
                assert_eq!(w.get(x, 115, 0), sealed.rod_power(true));
                let retry = life.act(&mut w, &mut actor, aim, false, Some(Command::Use));
                assert!(retry.changed.is_none() && retry.field_action.is_none());
                assert_eq!(
                    actor.pack.items.belt[0],
                    Some(stack(603, 0, if mode == Mode::Creative { 2 } else { 1 }))
                );
                actor.pack.items.belt[0] = Some(Stack::one(271));
                let remove = life.act(&mut w, &mut actor, aim, false, Some(Command::Use));
                assert!(matches!(remove.field_action, Some(FieldAction::RemoveWax)));
                assert_eq!(w.get(x, 115, 0), b.rod_power(true));
                let peel = life.act(&mut w, &mut actor, aim, false, Some(Command::Use));
                assert!(matches!(peel.field_action, Some(FieldAction::Scrape)));
                let clean = Block::WeatheredLightningRod
                    .attached(face)
                    .unwrap()
                    .with_waterlogged(wet);
                assert_eq!(w.get(x, 115, 0), clean.rod_power(true));
                life.machines.tick(&mut w, 8);
                assert_eq!(life.machines.signal(p), 15);
                life.machines.tick(&mut w, 9);
                assert_eq!(w.get(x, 115, 0), clean);
            }
        }
    }
}

#[test]
fn a_dispenser_waxes_the_facing_copper_once_and_ejects_other_combs() {
    let carved = (0..16).map(|m| {
        let before = Block::from_item(220, m).unwrap();
        let after = Block::from_item(220, m | 4).unwrap();
        (before, after, m % 8 < 4)
    });
    for (base, expected, spent) in [
        (Block::ExposedCopper, Block::WaxedExposedCopper, true),
        (
            Block::WaxedWeatheredCopper,
            Block::WaxedWeatheredCopper,
            false,
        ),
        (
            Block::WeatheredLightningRodWest,
            Block::WaxedWeatheredLightningRodWest,
            true,
        ),
        (
            Block::WetExposedCopperLantern,
            Block::WetWaxedExposedCopperLantern,
            true,
        ),
        (
            Block::WaxedOxidizedCopperLantern,
            Block::WaxedOxidizedCopperLantern,
            false,
        ),
        (Block::RawCopperBlock, Block::RawCopperBlock, false),
        (Block::Stone, Block::Stone, false),
    ]
    .into_iter()
    .chain(carved)
    {
        let mut w = World::new(71);
        let mut life = Life::default();
        life.rules.spawn_animals = false;
        life.rules.spawn_monsters = false;
        let trigger = [14, 115, 0];
        let device = [15, 115, 0];
        for x in 13..=17 {
            w.set(x, 114, 0, Block::Stone);
        }
        for (p, b) in [
            (trigger, Block::StoneButton),
            (device, Block::Dispenser),
            ([16, 115, 0], base),
        ] {
            life.change(&mut w, p, b);
            life.machines.edit(&mut w, p, [1., 0., 0.], [0, -1, 0]);
        }
        assert!(life.machines.load_dispenser(&mut w, device, 603, 0, 64));
        assert!(life.machines.interact(&mut w, trigger, 0));
        for _ in 0..6 {
            life.tick(&mut w, &[[15.5, 115., 4.5]]);
        }
        assert_eq!(w.get(16, 115, 0), expected);
        let loose = life
            .entities
            .iter()
            .filter(|e| matches!(e.body,Body::Drop(s) if s==Stack::one(603)))
            .count();
        assert_eq!(loose, usize::from(!spent));
        assert_eq!(
            life.machines.stored_stacks().filter(|s| s.0 == 603).count(),
            0
        );
    }
}

#[test]
fn one_comb_locks_both_sign_faces_across_reloads_stale_writers_and_axes() {
    use rustcraft_survival::life::Station;
    use rustcraft_voxel::signs::{Board, Mount};
    let p = [-16, 115, 16];
    let aim = |side: f32| Aim {
        feet: [-15.5, 115., 16.5 + 3. * side],
        direction: [0., 0., -side],
        slot: 0,
        hit: Some((p, [-16, 115, 16 + side as i32])),
        can_place: true,
    };
    let line = |c| std::array::from_fn(|i| if i < 3 { c } else { '\0' });
    let write = |before, after| Command::EditSign {
        row: 1,
        expected: line(before),
        text: line(after),
    };
    for mount in [
        Mount::Post,
        Mount::Wall,
        Mount::Parallel,
        Mount::Converging,
        Mount::Bracket,
    ] {
        let mut w = World::new(22);
        let mut life = Life::default();
        let b = Board {
            kind: 9,
            mount,
            rotation: if mount == Mount::Bracket { 12 } else { 0 },
            wet: true,
        }
        .block()
        .unwrap();
        life.change(&mut w, p, b);
        let mut before = Vec::new();
        for (side, c, dye) in [(1., 'F', 14), (-1., 'B', 8)] {
            if mount == Mount::Wall && side < 0. {
                continue;
            }
            let mut actor = Explorer::default();
            life.act(&mut w, &mut actor, aim(side), false, Some(Command::Use));
            assert_eq!(actor.station, Station::Sign(p));
            life.act(&mut w, &mut actor, aim(side), false, Some(write('\0', c)));
            let mut paint = Explorer::default();
            paint.pack.items.belt[0] = Some(stack(351, dye, 1));
            life.act(&mut w, &mut paint, aim(side), false, Some(Command::Use));
            assert_eq!(life.furnishings.signs.dye(&p, side < 0.), dye as u8);
            if side > 0. {
                paint.pack.items.belt[0] = Some(Stack::one(602));
                let lit = life.act(&mut w, &mut paint, aim(side), false, Some(Command::Use));
                assert_eq!(lit.field_action, Some(FieldAction::Ink { glow: true }));
                assert_eq!(paint.pack.items.belt[0], None);
            }
            before.push((actor, side, c, dye));
        }
        let mut wax = Explorer::default();
        wax.pack.items.belt[0] = Some(stack(603, 0, 2));
        let result = life.act(&mut w, &mut wax, aim(1.), false, Some(Command::Use));
        assert_eq!(result.field_action, Some(FieldAction::Wax));
        assert!(life.furnishings.signs.waxed(&p));
        assert_eq!(wax.pack.items.belt[0], Some(Stack::one(603)));
        let mut saved: Life = serde_json::from_slice(&serde_json::to_vec(&life).unwrap()).unwrap();
        for (mut editor, side, c, dye) in before {
            let back = side < 0.;
            saved.act(&mut w, &mut editor, aim(side), false, Some(write(c, 'X')));
            assert!(!saved.furnishings.set_sign(&mut w, p, 1, b"XXX"));
            for stack in [
                Some(Stack::one(603)),
                Some(Stack::one(271)),
                Some(Stack::one(601)),
                Some(Stack::one(602)),
                Some(stack(351, 1, 1)),
                None,
            ] {
                let mut other = Explorer::default();
                other.pack.items.belt[0] = stack;
                let out = saved.act(&mut w, &mut other, aim(side), false, Some(Command::Use));
                assert!(out.field_action.is_none());
                assert_eq!(other.station, Station::Closed);
                assert_eq!(other.pack.items.belt[0], stack);
            }
            let view = &saved.furnishings.signs;
            assert!(view.waxed(&p));
            assert_eq!(view.glowing(&p, back), !back);
            assert_eq!(view.face(&p, back).unwrap()[1], c.to_string().repeat(3));
            assert_eq!(view.dye(&p, back), dye as u8);
        }
        assert_eq!(w.get(p[0], p[1], p[2]), b);
        saved.change(&mut w, p, Block::Air);
        assert!(!saved.furnishings.signs.waxed(&p));
        assert!(!saved.furnishings.signs.glowing(&p, false));
        saved.change(&mut w, p, b);
        assert!(saved.furnishings.set_sign(&mut w, p, 1, b"NEW"));
    }
}

fn light_site(base: [i32; 3], torch: u16, face: [i32; 3]) -> (World, Life, Aim) {
    let mut w = World::new(876);
    let mut l = Life::default();
    l.rules.spawn_animals = false;
    l.rules.spawn_monsters = false;
    let [x, y, z] = base;
    for i in x - 2..=x + 2 {
        for j in z - 2..=z + 2 {
            w.set(i, y - 1, j, Block::Stone);
            for h in y..=y + 6 {
                w.set(i, h, j, Block::Air);
            }
        }
    }
    let support = std::array::from_fn(|i| base[i] + face[i]);
    w.set(support[0], support[1], support[2], Block::Stone);
    let aim = Aim {
        feet: [x as f32 + 0.5, (y - 1) as f32, z as f32 + 3.5],
        direction: [0., -0.25, -1.],
        slot: 0,
        hit: Some((support, base)),
        can_place: true,
    };
    let mut actor = Explorer::default();
    actor.pack.items.belt[0] = Some(Stack::one(torch));
    assert_eq!(
        l.act(&mut w, &mut actor, aim, false, Some(Command::Use))
            .changed,
        Some(base)
    );
    assert_eq!(actor.pack.items.belt[0], None);
    let b = w.get(x, y, z);
    assert_eq!(b.launch_id(), torch);
    assert_eq!(b.support(), Some(face));
    assert_eq!(l.nearest_light(aim.feet), Some(base));
    assert_eq!(w.light_at(base, 0), 14);
    assert_eq!(w.light_at([x, y + 1, z], 0), 13);
    (w, l, aim)
}

fn count_drops(l: &Life, id: u16) -> usize {
    l.entities
        .iter()
        .filter_map(|e| match e.body {
            Body::Drop(s) if s.id == id => Some(usize::from(s.count)),
            _ => None,
        })
        .sum()
}

#[test]
fn placed_lights_survive_reload_then_leave_one_drop_on_failed_support() {
    for (face, x) in SIDES
        .into_iter()
        .filter(|face| face[1] != 1)
        .zip([-17, -16, -1, 15, 16])
    {
        for torch in [50, 223] {
            let (mut w, l, aim) = light_site([x, 115, -16], torch, face);
            let mut l: Life = serde_json::from_slice(&serde_json::to_vec(&l).unwrap()).unwrap();
            let (support, p) = aim.hit.unwrap();
            assert_eq!(l.nearest_light(aim.feet), Some(p));
            l.change(&mut w, support, Block::Air);
            for _ in 0..3 {
                l.tick(&mut w, &[aim.feet]);
            }
            assert_eq!(w.get(x, 115, -16), Block::Air);
            assert_eq!(l.nearest_light(aim.feet), None);
            assert_eq!(count_drops(&l, torch), 1);
            assert_eq!(w.light_at(p, 0), 0);
        }
    }
}

#[test]
fn water_and_lava_extinguish_copper_torches_but_only_water_recovers_an_item() {
    for (x, source) in [(-16, Block::Water), (16, Block::Lava)] {
        for flow in [false, true] {
            let p = [x, 115, 0];
            let (mut w, mut l, aim) = light_site(p, 223, [0, -1, 0]);
            if flow {
                // A channel forces the source to cross the seam. The open
                // control below instead drains toward the nearer western drop.
                for i in x - 2..=x + 2 {
                    for side in [-1, 1] {
                        w.set(i, 115, side, Block::Stone);
                    }
                }
                w.set(x - 2, 115, 0, Block::Stone);
                l.change(&mut w, [x - 1, 115, 0], source);
                for _ in 0..70 {
                    l.tick(&mut w, &[aim.feet]);
                    if w.get(x, 115, 0).is_fluid() {
                        break;
                    }
                }
            } else {
                l.change(&mut w, p, source);
            }
            let liquid = w.get(x, 115, 0);
            assert!(liquid.is_fluid(), "{source:?} flow {flow}");
            assert_eq!(liquid.is_water(), source.is_water());
            assert_eq!(liquid == source, !flow);
            assert_eq!(l.nearest_light(aim.feet), None);
            assert_eq!(count_drops(&l, 223), usize::from(source.is_water()));
        }
    }
}

#[test]
fn loose_blocks_rest_above_torches_but_interact_with_the_floor_on_descent() {
    for (loose, id) in [(Block::Sand, 12), (Block::Gravel, 13)] {
        for (space, fall) in [(false, false), (false, true), (true, true)] {
            let (mut w, mut life, aim) = light_site([15, 115, 0], 223, [-1, 0, 0]);
            if space {
                w.set(15, 114, 0, Block::Air);
                w.set(15, 113, 0, Block::Air);
                w.set(15, 112, 0, Block::Stone);
            }
            life.change(&mut w, [15, if fall { 119 } else { 116 }, 0], loose);
            for _ in 0..40 {
                life.tick(&mut w, &[aim.feet]);
            }
            assert_eq!(
                w.get(15, 115, 0),
                Block::CopperTorch.attached([-1, 0, 0]).unwrap()
            );
            assert_eq!(life.nearest_light(aim.feet), Some([15, 115, 0]));
            assert_eq!(w.get(15, 116, 0), if fall { Block::Air } else { loose });
            if space {
                assert_eq!(w.get(15, 113, 0), loose);
            }
            assert_eq!(count_drops(&life, id), usize::from(fall && !space));
        }
    }
}

#[test]
fn a_closer_drain_keeps_the_copper_torch_dry() {
    let p = [-16, 115, 0];
    let (mut w, mut l, aim) = light_site(p, 223, [0, -1, 0]);
    l.change(&mut w, [-17, 115, 0], Block::Water);
    for _ in 0..70 {
        l.tick(&mut w, &[aim.feet]);
    }
    assert!(w.get(-18, 115, 0).is_water());
    assert_eq!(w.get(-16, 115, 0), Block::CopperTorch);
    assert_eq!(l.nearest_light(aim.feet), Some(p));
    assert_eq!(count_drops(&l, 223), 0);
}

#[test]
fn copper_lantern_recipes_require_a_copper_torch_and_wax_the_matching_finish() {
    let mut grid = CraftGrid::default();
    grid.slots.fill(Some(Stack::one(606)));
    for torch in [50, 4176] {
        grid.slots[4] = Some(Stack::one(torch));
        assert_eq!(grid.result(true), None);
    }
    grid.slots[4] = Some(Stack::one(223));
    assert_eq!(grid.result(false), None);
    assert_eq!(
        grid.collect(true, &mut Inventory::default()),
        Some(Stack::one(4179))
    );
    assert_eq!(grid.slots, [None; 9]);
    for id in 4179..=4182 {
        for reverse in [false, true] {
            let mut grid = CraftGrid::default();
            grid.slots[0] = Some(Stack::one(603));
            grid.slots[1] = Some(Stack::one(id + 4));
            assert_eq!(grid.result(false), None);
            grid.slots[1] = Some(Stack::one(id));
            if reverse {
                grid.slots.swap(0, 1);
            }
            assert_eq!(
                grid.collect(false, &mut Inventory::default()),
                Some(Stack::one(id + 4))
            );
            assert_eq!(grid.slots, [None; 9]);
        }
    }
}

#[test]
fn copper_lanterns_keep_their_mount_water_and_light_through_finish_changes() {
    use rustcraft_survival::environment::{Environment, Weather};
    use rustcraft_voxel::maps::Atlas;

    let mut w = World::new(57);
    let mut struck = World::new(7);
    let (mut atlas, mut map) = (Atlas::default(), 0);
    let aim = Aim {
        feet: [16.5, 120., 2.5],
        direction: [0., 0., -1.],
        slot: 0,
        hit: Some(([16, 120, 0], [16, 120, 1])),
        can_place: true,
    };
    for finish in 0u16..8 {
        for side in [[0, -1, 0], [0, 1, 0]] {
            for wet in [false, true] {
                let pose = |f| {
                    Block::from_launch_id(4179 + f)
                        .unwrap()
                        .attached(side)
                        .unwrap()
                        .with_waterlogged(wet)
                };
                let b = pose(finish);
                assert_eq!(
                    b.patina(),
                    Block::from_item(219, finish.into()).unwrap().patina()
                );
                assert_eq!(b.copper(), None);
                assert_eq!(Instrument::above(b), Instrument::Harp);
                assert_eq!(b.ticks_randomly(), finish < 3);
                w.set(4, 118, 4, b);
                let pixels = atlas.survey(&w, &mut map, [4, 4]);
                assert_eq!(pixels[pixels.len() / 2], 117);

                // Seed 57 selects this cell and passes the weathering roll.
                w.set(15, 114 + side[1], -1, Block::Stone);
                w.set(15, 114, -1, b);
                Environment::default().tick(&mut w, 4502, &[[15.5, 114., -0.5]]);
                assert_eq!(
                    w.get(15, 114, -1),
                    pose(if finish < 3 { finish + 1 } else { finish })
                );

                // An exposed floor lantern can take a direct strike.
                if side[1] == -1 {
                    struck.set(0, 119, 0, Block::Stone);
                    struck.set(0, 120, 0, b);
                    struck.set(0, 121, 0, Block::Air);
                    let mut storm = Environment::default();
                    storm.tick(&mut struck, 0, &[]);
                    storm.weather = Weather::Thunder;
                    storm.tick(&mut struck, 7, &[[32.5, 121., 32.5]]);
                    assert_eq!(storm.lightning.unwrap().at, [0, 121, 0]);
                    assert_eq!(
                        struck.get(0, 120, 0),
                        pose(if finish < 4 { 0 } else { finish })
                    );
                }
                for (tool, action, next) in [
                    (603, FieldAction::Wax, finish | 4),
                    if finish >= 4 {
                        (258, FieldAction::RemoveWax, finish - 4)
                    } else {
                        (258, FieldAction::Scrape, finish.saturating_sub(1))
                    },
                ] {
                    w.set(16, 120 + side[1], 0, Block::Stone);
                    w.set(16, 120, 0, b);
                    let mut life = Life::default();
                    let mut actor = Explorer::default();
                    actor.pack.items.belt[0] = Some(Stack::one(tool));
                    for set in [ItemSet::Chest, ItemSet::Current] {
                        actor.item_set = set;
                        let out = life.act(&mut w, &mut actor, aim, false, Some(Command::Use));
                        let changed = set == ItemSet::Current && finish != next;
                        assert_eq!(out.field_action, changed.then_some(action));
                        let expected = pose(if changed { next } else { finish });
                        assert_eq!(w.get(16, 120, 0), expected);
                        assert_eq!(expected.emission(), 15);
                        if tool == 603 {
                            assert_eq!(
                                actor.pack.items.belt[0],
                                (!changed).then_some(Stack::one(603))
                            );
                        } else {
                            assert_eq!(
                                actor.pack.items.belt[0].unwrap().damage(),
                                u16::from(changed)
                            );
                        }
                    }
                }
            }
        }
    }
}
