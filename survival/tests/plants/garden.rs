use super::*;
use rustcraft_survival::{Furnace, creative, life::FieldAction, placement};
use rustcraft_voxel::Block::*;

const BELOW: [i32; 3] = [15, 109, 0];
const ABOVE: [i32; 3] = [15, 111, 0];
const MEAL: Stack = Stack {
    id: 351,
    meta: 15,
    count: 1,
};

#[test]
fn item_poses_and_leaf_smelting_use_the_registered_material() {
    for &b in Block::ALL.iter().filter(|b| b.is_garden()) {
        let stack = placement::pick(b).unwrap();
        let profile = b.garden().unwrap();
        assert_eq!(placement::block(stack), Some(profile.base));
        assert_eq!(
            creative::PALETTE
                .iter()
                .filter(|&&(id, _)| id == stack.id)
                .count(),
            1
        );
        assert_eq!(
            stack.fuel_ticks(),
            if matches!(stack.id, 191 | 192 | 198) {
                100
            } else {
                0
            }
        );
        assert!(stack.valid());
        assert!(!(Stack { meta: 1, ..stack }).valid());
        let json = serde_json::to_string(&stack).unwrap();
        assert_eq!(serde_json::from_str::<Stack>(&json).unwrap(), stack);
    }
    for &leaf in Block::ALL.iter().filter(|b| b.is_leaves()) {
        let mut kiln = Furnace {
            input: placement::pick(leaf),
            fuel: Some(Stack {
                count: 2,
                ..Stack::one(198)
            }),
            ..Default::default()
        };
        for _ in 0..199 {
            kiln.tick();
        }
        assert_eq!(kiln.output, None);
        kiln.tick();
        assert_eq!(kiln.output, Some(Stack::one(198)), "{leaf:?}");
        assert!(kiln.input.is_none() && kiln.fuel.is_none());
    }
}

#[test]
fn pale_carpet_keeps_rolled_walls_and_meal_fills_only_missing_edges() {
    let (mut w, mut life, mut actor) = garden();
    life.time = 0;
    for [dx, _, dz] in Block::MOSS_SIDES {
        for y in [110, 111] {
            w.set(15 + dx, y, dz, Stone);
        }
    }
    actor.pack.items.belt[0] = Some(Stack::one(189));
    assert_eq!(use_on(&mut w, &mut life, &mut actor, BELOW), Some(BASE));
    assert_eq!(actor.pack.items.belt[0], None);
    assert_eq!(w.get(15, 110, 0), PaleMossCarpet);
    // At this seed and tick the west and east walls grow an upper strip.
    assert_eq!(w.get(15, 111, 0).moss_fringe_mask(), 3);
    reload(&mut w, &mut life);
    assert_eq!(w.get(15, 111, 0).moss_fringe_mask(), 3);
    actor.pack.items.belt[0] = Some(MEAL);
    assert_eq!(use_on(&mut w, &mut life, &mut actor, ABOVE), None);
    assert_eq!(actor.pack.items.belt[0], Some(MEAL));
    assert_eq!(use_on(&mut w, &mut life, &mut actor, BASE), Some(BASE));
    assert_eq!(w.get(15, 111, 0).moss_fringe_mask(), 15);
    assert_eq!(actor.pack.items.belt[0], None);
    actor.pack.items.belt[0] = Some(MEAL);
    assert_eq!(use_on(&mut w, &mut life, &mut actor, BASE), None);
    assert_eq!(actor.pack.items.belt[0], Some(MEAL));
    // The east wall crosses a chunk boundary. Removing either half
    // cuts only that side, and replacing the wall doesn't regrow it.
    assert!(life.change(&mut w, [16, 110, 0], Air));
    assert!(life.change(&mut w, [15, 111, -1], Slab));
    for _ in 0..4 {
        life.tick(&mut w, &[NEAR]);
    }
    assert_eq!(w.get(15, 111, 0).moss_fringe_mask(), 9);
    assert!(life.change(&mut w, [16, 110, 0], Stone));
    for _ in 0..4 {
        life.tick(&mut w, &[NEAR]);
    }
    assert_eq!(w.get(15, 111, 0).moss_fringe_mask(), 9);
    assert_eq!(use_on(&mut w, &mut life, &mut actor, BASE), Some(BASE));
    assert_eq!(w.get(15, 111, 0).moss_fringe_mask(), 11);
    assert!(life.change(&mut w, BELOW, Air));
    for _ in 0..6 {
        life.tick(&mut w, &[NEAR]);
    }
    assert_eq!(w.get(15, 110, 0), Air);
    assert_eq!(w.get(15, 111, 0), Air);
    assert_eq!(drops(&life, 189), [Stack::one(189)]);
}

#[test]
fn pale_carpet_needs_the_same_wall_on_both_levels_and_clear_space_above() {
    for obstruction in [Air, Stone, Water, PaleMossCarpet] {
        let (mut w, mut life, mut actor) = garden();
        w.set(15, 110, 0, PaleMossCarpet);
        w.set(15, 111, 0, obstruction);
        w.set(16, 110, 0, Stone);
        w.set(14, 111, 0, Stone);
        actor.pack.items.belt[0] = Some(MEAL);
        assert_eq!(use_on(&mut w, &mut life, &mut actor, BASE), None);
        assert_eq!(actor.pack.items.belt[0], Some(MEAL));
        w.set(16, 111, 0, Stone);
        let success = obstruction == Air;
        assert_eq!(
            use_on(&mut w, &mut life, &mut actor, BASE).is_some(),
            success
        );
        assert_eq!(actor.pack.items.belt[0].is_none(), success);
        assert_eq!(
            w.get(15, 111, 0),
            if success {
                Block::moss_fringe(2).unwrap()
            } else {
                obstruction
            }
        );
    }
}

#[test]
fn path_and_tillage_reject_covered_soil_and_charge_one_successful_use() {
    for start in [Grass, Dirt, Mycelium, Podzol, CoarseDirt, RootedDirt] {
        let (mut w, mut life, mut actor) = garden();
        w.set(15, 110, 0, start);
        actor.pack.items.belt[0] = Some(Stack::one(256));
        w.set(15, 111, 0, Stone);
        assert_eq!(use_on(&mut w, &mut life, &mut actor, BASE), None);
        w.set(15, 111, 0, Air);
        let under = Aim {
            hit: Some((BASE, BELOW)),
            ..aim(BASE)
        };
        assert_eq!(
            life.act(&mut w, &mut actor, under, false, Some(Command::Use))
                .changed,
            None
        );
        assert_eq!(actor.pack.items.belt[0], Some(Stack::one(256)));
        let out = life.act(&mut w, &mut actor, aim(BASE), false, Some(Command::Use));
        assert_eq!(out.changed, Some(BASE));
        assert_eq!(out.field_action, Some(FieldAction::Flatten));
        assert_eq!(w.get(15, 110, 0), DirtPath);
        assert_eq!(actor.pack.items.belt[0].unwrap().damage(), 1);
        actor.pack.items.belt[0] = Some(Stack::one(290));
        assert_eq!(use_on(&mut w, &mut life, &mut actor, BASE), Some(BASE));
        assert_eq!(w.get(15, 110, 0), Farmland);
        assert_eq!(actor.pack.items.belt[0].unwrap().damage(), 1);
    }
    for start in [Dirt, Grass, DirtPath, CoarseDirt] {
        let (mut w, mut life, mut actor) = garden();
        w.set(15, 110, 0, start);
        actor.pack.items.belt[0] = Some(Stack::one(290));
        for cover in [Stone, Torch, SnowLayer] {
            w.set(15, 111, 0, cover);
            assert_eq!(use_on(&mut w, &mut life, &mut actor, BASE), None);
        }
        w.set(15, 111, 0, Air);
        let bottom = Aim {
            hit: Some((BASE, BELOW)),
            ..aim(BASE)
        };
        assert_eq!(
            life.act(&mut w, &mut actor, bottom, false, Some(Command::Use))
                .changed,
            None
        );
        assert_eq!(w.get(15, 110, 0), start);
        assert_eq!(actor.pack.items.belt[0], Some(Stack::one(290)));
        let side = Aim {
            hit: Some((BASE, [16, 110, 0])),
            ..aim(BASE)
        };
        let out = life.act(&mut w, &mut actor, side, false, Some(Command::Use));
        assert_eq!(out.field_action, Some(FieldAction::Till));
        assert_eq!(
            w.get(15, 110, 0),
            if start == CoarseDirt { Dirt } else { Farmland }
        );
        assert_eq!(actor.pack.items.belt[0].unwrap().damage(), 1);
    }
    for start in [CoarseDirt, RootedDirt, Podzol, Mycelium] {
        let (mut w, mut life, mut actor) = garden();
        w.set(15, 110, 0, start);
        actor.pack.items.belt[0] = Some(Stack::one(290));
        assert_eq!(
            use_on(&mut w, &mut life, &mut actor, BASE).is_some(),
            !matches!(start, Podzol | Mycelium)
        );
        assert_eq!(
            w.get(15, 110, 0),
            if matches!(start, Podzol | Mycelium) {
                start
            } else {
                Dirt
            }
        );
        assert_eq!(drops(&life, 195).len(), usize::from(start == RootedDirt));
    }
}

#[test]
fn litter_retains_orientation_and_drops_the_whole_pile_exactly_once() {
    let (mut w, mut life, mut actor) = garden();
    actor.pack.items.belt[0] = Some(Stack {
        count: 5,
        ..Stack::one(198)
    });
    assert_eq!(use_on(&mut w, &mut life, &mut actor, BELOW), Some(BASE));
    for n in 2..=4 {
        let rotated = Aim {
            direction: [1., 0., 0.],
            ..aim(BASE)
        };
        assert_eq!(
            life.act(&mut w, &mut actor, rotated, false, Some(Command::Use))
                .changed,
            Some(BASE)
        );
        assert_eq!(w.get(15, 110, 0), Block::litter(2, n));
    }
    assert_eq!(use_on(&mut w, &mut life, &mut actor, BASE), None);
    assert_eq!(actor.pack.items.belt[0], Some(Stack::one(198)));
    reload(&mut w, &mut life);
    life.change(&mut w, BELOW, Air);
    for _ in 0..8 {
        life.tick(&mut w, &[NEAR]);
    }
    assert_eq!(w.get(15, 110, 0), Air);
    assert_eq!(
        drops(&life, 198),
        [Stack {
            count: 4,
            ..Stack::one(198)
        }]
    );
}

#[test]
fn cave_vines_retain_age_on_pick_and_clipping_and_harvest_only_ripe_berries() {
    let (mut w, mut life, mut actor) = garden();
    w.set(15, 111, 0, Stone);
    let down = Aim {
        hit: Some((ABOVE, BASE)),
        ..aim(ABOVE)
    };
    actor.pack.items.belt[0] = Some(Stack::one(199));
    assert_eq!(
        life.act(&mut w, &mut actor, down, false, Some(Command::Use))
            .changed,
        Some(BASE)
    );
    assert_eq!(w.get(15, 110, 0), CaveVines);
    w.set(15, 110, 0, Block::cave_vine(Some(17), false));
    actor.pack.items.belt[0] = Some(MEAL);
    assert_eq!(use_on(&mut w, &mut life, &mut actor, BASE), Some(BASE));
    assert_eq!(w.get(15, 110, 0).emission(), 14);
    reload(&mut w, &mut life);
    actor.pack.items.belt[0] = Some(Stack::one(359));
    for (age, expected) in [(17, FieldAction::PickBerries), (25, FieldAction::ClipVine)] {
        let out = life.act(&mut w, &mut actor, aim(BASE), false, Some(Command::Use));
        assert_eq!(out.changed, Some(BASE));
        assert_eq!(out.field_action, Some(expected));
        assert_eq!(w.get(15, 110, 0), Block::cave_vine(Some(age), false));
    }
    assert_eq!(actor.pack.items.belt[0].unwrap().damage(), 1);
    let repeated = life.act(&mut w, &mut actor, aim(BASE), false, Some(Command::Use));
    assert_eq!(repeated.field_action, None);
    assert_eq!(drops(&life, 199), [Stack::one(199)]);
    assert_eq!(w.get(15, 110, 0).emission(), 0);
}

#[test]
fn dripleaves_reserve_both_cells_retain_water_and_collapse_after_losing_a_stem() {
    for (soil, wet, allowed) in [
        (Clay, false, true),
        (MossBlock, false, true),
        (Dirt, false, false),
        (Dirt, true, true),
        (Stone, true, false),
        (PaleMossBlock, false, false),
    ] {
        let (mut w, mut life, mut actor) = garden();
        w.set(15, 109, 0, soil);
        if wet {
            w.set(15, 110, 0, Water);
        }
        actor.pack.items.belt[0] = Some(Stack::one(200));
        w.set(15, 111, 0, Stone);
        assert_eq!(use_on(&mut w, &mut life, &mut actor, BELOW), None);
        assert_eq!(actor.pack.items.belt[0], Some(Stack::one(200)));
        w.set(15, 111, 0, Air);
        assert_eq!(
            use_on(&mut w, &mut life, &mut actor, BELOW).is_some(),
            allowed,
            "{soil:?} {wet}"
        );
        if !allowed {
            continue;
        }
        assert_eq!(w.get(15, 110, 0), Block::small_leaf(2, false, wet));
        assert_eq!(w.get(15, 111, 0), Block::small_leaf(2, true, false));
        reload(&mut w, &mut life);
        actor.pack.items.belt[0] = Some(MEAL);
        assert_eq!(use_on(&mut w, &mut life, &mut actor, ABOVE), Some(ABOVE));
        let height = (110..118)
            .take_while(|&y| w.get(15, y, 0).launch_id() == 201)
            .count();
        assert!((2..=5).contains(&height));
        assert_eq!(w.get(15, 110, 0).is_waterlogged(), wet);
        assert_eq!(
            w.get(15, 109 + height as i32, 0).tilt(),
            Some(rustcraft_voxel::Tilt::Flat)
        );
        life.change(&mut w, BELOW, Air);
        for _ in 0..14 {
            life.tick(&mut w, &[NEAR]);
        }
        assert_eq!(
            drops(&life, 201)
                .iter()
                .map(|s| usize::from(s.count))
                .sum::<usize>(),
            height
        );
        assert_eq!(w.get(15, 110, 0) == Water, wet);
    }
}

const ON_LEAF: [f32; 3] = [15.5, 110.9375, 0.5];
const SWITCH: [i32; 3] = [16, 110, 0];

fn lever(w: &mut World, life: &mut Life) {
    w.set(16, 110, 0, Lever);
    life.machines.edit(w, SWITCH, [1., 0., 0.], [0, -1, 0]);
    assert!(life.machines.interact(w, SWITCH, life.time));
}

#[test]
fn dripleaf_extension_follows_the_stalk_and_preserves_each_source() {
    use rustcraft_voxel::Tilt;
    for (wet_base, wet_top) in [(false, false), (true, false), (false, true), (true, true)] {
        let (mut w, mut life, mut actor) = garden();
        let leaf = Block::big_leaf(1, Tilt::Full, wet_base);
        w.set(15, 110, 0, leaf);
        w.set(15, 111, 0, Stone);
        actor.pack.items.belt[0] = Some(Stack::one(201));
        assert_eq!(use_on(&mut w, &mut life, &mut actor, BASE), None);
        assert_eq!(w.get(15, 110, 0), leaf);
        assert_eq!(actor.pack.items.belt[0], Some(Stack::one(201)));
        w.set(15, 111, 0, if wet_top { Water } else { Air });
        assert_eq!(use_on(&mut w, &mut life, &mut actor, BASE), Some(ABOVE));
        assert_eq!(actor.pack.items.belt[0], None);
        let stem = Block::big_leaf(1, Tilt::Stem, wet_base);
        let top = Block::big_leaf(1, Tilt::Flat, wet_top);
        assert_eq!(w.get(15, 110, 0), stem);
        assert_eq!(w.get(15, 111, 0), top);
        reload(&mut w, &mut life);
        assert_eq!(w.get(15, 110, 0), stem);
        assert_eq!(w.get(15, 111, 0), top);
    }
}

#[test]
fn dripleaf_contact_tilt_and_recovery_persist_after_leaving_and_reloading() {
    use rustcraft_voxel::{Tilt::*, machines::DeviceSound};
    for wet in [false, true] {
        let (mut w, mut life, _) = garden();
        let leaf = |tilt| Block::big_leaf(3, tilt, wet);
        w.set(15, 110, 0, leaf(Flat));
        for feet in [[16.5, 110.9375, 0.5], [15.5, 110.0, 0.5], [15.5, 111., 0.5]] {
            life.tick(&mut w, &[feet]);
            assert_eq!(w.get(15, 110, 0), leaf(Flat));
        }
        // Even a short step at the edge across the column boundary is enough.
        life.tick(&mut w, &[[16.1, 110.9375, 0.5]]);
        for elapsed in 0..=120 {
            if matches!(elapsed, 4 | 11 | 93) {
                reload(&mut w, &mut life);
            }
            let expected = match elapsed {
                0..=9 => Unstable,
                10..=19 => Partial,
                20..=119 => Full,
                _ => Flat,
            };
            assert_eq!(w.get(15, 110, 0), leaf(expected), "wet={wet} t={elapsed}");
            let mut heard = life
                .machines
                .audible_devices(life.time, NEAR)
                .filter(|e| e.at == BASE && e.tick == life.time)
                .map(|e| e.sound);
            let tilt = match elapsed {
                10 | 20 => Some(DeviceSound::Dripleaf(false)),
                120 => Some(DeviceSound::Dripleaf(true)),
                _ => None,
            };
            assert_eq!(heard.next(), tilt, "wet={wet} t={elapsed}");
            assert_eq!(heard.next(), None);
            drop(heard);
            life.tick(&mut w, &[NEAR]);
        }
        assert!(
            serde_json::to_value(&life.environment)
                .unwrap()
                .get("tilts")
                .is_none()
        );
    }
}

#[test]
fn dripleaf_physically_supports_the_player_then_lowers_and_drops_them() {
    use rustcraft_voxel::player::Player;
    let (mut w, mut life, _) = garden();
    w.set(15, 110, 0, BigDripleaf);
    let mut p = Player::new(w.seed());
    p.relocate([15.5, 111.5, 0.5]);
    for _ in 0..60 {
        p.step(&mut w, Default::default(), false, 1. / 60.);
    }
    assert_eq!(p.feet, ON_LEAF);
    life.tick(&mut w, &[p.feet]);
    for elapsed in 1..=32 {
        life.tick(&mut w, &[p.feet]);
        for _ in 0..3 {
            p.step(&mut w, Default::default(), false, 1. / 60.);
        }
        if elapsed == 9 {
            assert_eq!(p.feet, ON_LEAF);
        }
        if elapsed == 19 {
            assert_eq!(p.feet[1], 110.8125);
        }
    }
    assert_eq!(p.feet[1], 110.);
    assert_eq!(w.get(15, 110, 0), BigDripleafFull);
}

#[test]
fn dripleaf_redstone_holds_the_tip_but_does_not_block_a_projectile() {
    let (mut w, mut life, _) = garden();
    w.set(15, 110, 0, BigDripleafEast);
    lever(&mut w, &mut life);
    for _ in 0..30 {
        life.tick(&mut w, &[ON_LEAF]);
        assert_eq!(w.get(15, 110, 0), BigDripleafEast);
    }
    life.throw_item([15.5, 112., 0.5], [0., -1., 0.], 262, None);
    for _ in 0..8 {
        life.tick(&mut w, &[NEAR]);
        if w.get(15, 110, 0) == BigDripleafFullEast {
            break;
        }
    }
    assert_eq!(w.get(15, 110, 0), BigDripleafFullEast);
    for _ in 0..99 {
        life.tick(&mut w, &[NEAR]);
    }
    assert_eq!(w.get(15, 110, 0), BigDripleafFullEast);
    life.tick(&mut w, &[NEAR]);
    assert_eq!(w.get(15, 110, 0), BigDripleafEast);
    assert!(life.machines.interact(&mut w, SWITCH, life.time));
    life.tick(&mut w, &[ON_LEAF]);
    for _ in 0..10 {
        life.tick(&mut w, &[NEAR]);
    }
    assert_eq!(w.get(15, 110, 0), BigDripleafPartialEast);
    assert!(life.machines.interact(&mut w, SWITCH, life.time));
    life.tick(&mut w, &[NEAR]);
    assert_eq!(w.get(15, 110, 0), BigDripleafEast);
}

#[test]
fn dripleaf_stem_power_has_no_effect_and_replacement_forgets_the_timer() {
    let (mut w, mut life, _) = garden();
    w.set(15, 110, 0, BigDripleafStem);
    w.set(15, 111, 0, BigDripleaf);
    lever(&mut w, &mut life);
    life.tick(&mut w, &[[15.5, 111.9375, 0.5]]);
    assert_eq!(w.get(15, 111, 0), BigDripleafUnstable);
    life.environment.set(&mut w, life.time, ABOVE, Stone);
    for _ in 0..25 {
        life.tick(&mut w, &[NEAR]);
    }
    assert_eq!(w.get(15, 111, 0), Stone);
    assert!(
        serde_json::to_value(&life.environment)
            .unwrap()
            .get("tilts")
            .is_none()
    );
}

#[test]
fn either_small_dripleaf_half_clears_the_pair_once_and_retains_both_sources() {
    for wet in 0..4 {
        for face in [BASE, ABOVE] {
            for (mode, tool, count) in [
                (Mode::Creative, None, 0),
                (Mode::Survival, None, 0),
                (Mode::Survival, Some(Stack::one(359)), 1),
            ] {
                let (mut w, mut life, mut actor) = garden();
                w.set(15, 109, 0, Clay);
                w.set(15, 110, 0, Block::small_leaf(2, false, wet & 1 != 0));
                w.set(15, 111, 0, Block::small_leaf(2, true, wet & 2 != 0));
                actor.mode = mode;
                actor.pack.items.belt[0] = tool;
                let out = life.act(&mut w, &mut actor, aim(face), true, Some(Command::Attack));
                assert_eq!(out.changed, Some(face));
                for i in 0..2 {
                    assert_eq!(
                        w.get(15, 110 + i, 0),
                        if wet & (1 << i) != 0 { Water } else { Air }
                    );
                }
                assert_eq!(drops(&life, 200), vec![Stack::one(200); count]);
                reload(&mut w, &mut life);
                for _ in 0..3 {
                    life.tick(&mut w, &[NEAR]);
                }
                assert_eq!(drops(&life, 200), vec![Stack::one(200); count]);
            }
        }
    }
}

#[test]
fn replacing_a_small_dripleaf_cannot_clear_an_unrelated_upper_cell() {
    for unrelated in [
        Stone,
        Water,
        Block::small_leaf(1, true, true),
        Block::small_leaf(2, false, false),
    ] {
        let (mut w, mut life, _) = garden();
        w.set(15, 110, 0, Block::small_leaf(2, false, false));
        w.set(15, 111, 0, unrelated);
        assert!(life.change(&mut w, BASE, Air));
        assert_eq!(w.get(15, 111, 0), unrelated);
    }
}

#[test]
fn a_bush_spreads_once_across_a_seam_and_never_replaces_or_floats() {
    let (mut w, mut life, mut a) = garden();
    w.set(15, 110, 0, Bush);
    w.set(14, 109, 0, Stone);
    w.set(15, 110, -1, Stone);
    w.set(15, 110, 1, Bush);
    a.pack.items.belt[0] = Some(Stack { count: 2, ..MEAL });
    assert!(use_on(&mut w, &mut life, &mut a, BASE).is_some());
    assert_eq!(a.pack.items.belt[0], Some(MEAL));
    reload(&mut w, &mut life);
    assert_eq!(use_on(&mut w, &mut life, &mut a, BASE), None);
    assert_eq!(a.pack.items.belt[0], Some(MEAL));
    assert_eq!(w.get(16, 110, 0), Bush);
    assert_eq!(w.get(15, 110, 0), Bush);
    assert_eq!(w.get(14, 110, 0), Air);
    assert_eq!(w.get(15, 110, -1), Stone);
    assert_eq!(w.get(15, 110, 1), Bush);
}

#[test]
fn water_bottles_convert_only_plain_coarse_and_rooted_dirt_to_mud() {
    for soil in [
        Dirt, CoarseDirt, RootedDirt, Podzol, Grass, Mud, DirtPath, MossBlock,
    ] {
        let (mut w, mut life, mut a) = garden();
        a.pack.items.belt[0] = Some(Stack::one(373));
        w.set(15, 109, 0, soil);
        let converts = matches!(soil, Dirt | CoarseDirt | RootedDirt);
        assert_eq!(
            use_on(&mut w, &mut life, &mut a, BELOW),
            converts.then_some(BELOW)
        );
        assert_eq!(w.get(15, 109, 0), if converts { Mud } else { soil });
        assert_eq!(
            a.pack.items.belt[0],
            Some(Stack::one(if converts { 374 } else { 373 }))
        );
    }
}
