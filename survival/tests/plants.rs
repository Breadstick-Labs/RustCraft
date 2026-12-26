//! Plant behavior through normal item use, support changes, and saved worlds.
use rustcraft_survival::{
    Stack,
    life::{Aim, Body, Command, Explorer, Life},
    progress::Mode,
};
use rustcraft_voxel::{Block, ChunkPos, Generator, World};

const NEAR: [f32; 3] = [14.5, 111., 2.5];
const BASE: [i32; 3] = [15, 110, 0];

fn garden() -> (World, Life, Explorer) {
    let mut w = World::with_generator(64, Generator::End);
    let mut life = Life::default();
    life.rules.spawn_animals = false;
    life.rules.spawn_monsters = false;
    for x in 13..=17 {
        for z in -2..=2 {
            w.set(x, 108, z, Block::Stone);
            w.set(x, 109, z, Block::Dirt);
        }
    }
    (w, life, Explorer::default())
}

fn aim([x, y, z]: [i32; 3]) -> Aim {
    Aim {
        feet: NEAR,
        direction: [0., -0.7, -0.714],
        slot: 0,
        can_place: true,
        hit: Some(([x, y, z], [x, y + 1, z])),
    }
}

fn use_on(w: &mut World, life: &mut Life, actor: &mut Explorer, p: [i32; 3]) -> Option<[i32; 3]> {
    life.act(w, actor, aim(p), false, Some(Command::Use))
        .changed
}

fn drops(life: &Life, id: u16) -> Vec<Stack> {
    life.entities
        .iter()
        .filter_map(|e| match e.body {
            Body::Drop(s) if s.id == id => Some(s),
            _ => None,
        })
        .collect()
}

fn reload(w: &mut World, life: &mut Life) {
    let mut bytes = Vec::new();
    w.snapshot().write_to(&mut bytes).unwrap();
    *w = World::from_bytes(&bytes).unwrap();
    *life = serde_json::from_slice(&serde_json::to_vec(life).unwrap()).unwrap();
}

#[test]
fn mushrooms_ignore_bright_light_and_drop_once_on_support_loss() {
    use Block::*;
    for (id, b) in [(39, BrownMushroom), (40, RedMushroom)] {
        for floor in [Stone, UpperSlab, UpperStoneStairs, Mud, Fence] {
            let (mut w, mut life, mut actor) = garden();
            let soil = [15, 109, 0];
            actor.pack.items.belt[0] = Some(Stack::one(id));
            w.set(16, 110, 0, Torch);
            w.set(15, 109, 0, Slab);
            assert_eq!(use_on(&mut w, &mut life, &mut actor, soil), None);
            assert_eq!(actor.pack.items.belt[0], Some(Stack::one(id)));
            w.set(15, 109, 0, floor);
            assert_eq!(w.light_at(BASE, 0), 13);
            assert_eq!(
                use_on(&mut w, &mut life, &mut actor, soil),
                Some(BASE),
                "{b:?} on {floor:?}"
            );
            assert!(actor.pack.items.belt[0].is_none());
            life.tick(&mut w, &[NEAR]);
            assert_eq!(w.get(15, 110, 0), b);
            life.change(&mut w, soil, Slab);
            reload(&mut w, &mut life);
            for _ in 0..3 {
                life.tick(&mut w, &[NEAR]);
            }
            assert_eq!(w.get(15, 110, 0), Air);
            assert_eq!(drops(&life, id), [Stack::one(id)]);
        }
    }
}

#[test]
fn cane_accepts_overworld_soils_and_sands_and_rechecks_the_ditch_across_a_seam() {
    use Block::*;
    let soils = [
        Dirt,
        Grass,
        RootedDirt,
        CoarseDirt,
        Podzol,
        Mycelium,
        Sand,
        RedSand,
        Mud,
        MuddyMangroveRoots,
        MuddyMangroveRootsX,
        MuddyMangroveRootsZ,
        MossBlock,
        PaleMossBlock,
        SuspiciousSand,
        SuspiciousSand3,
        DesertWellSand,
        WarmRuinSand,
    ];
    let wet = [
        Water,
        FlowingWater,
        RedStainedGlassPaneWaterlogged,
        FrostedIce,
    ];
    for (i, ground) in soils.into_iter().enumerate() {
        let (mut w, mut life, mut actor) = garden();
        let soil = [15, 109, 0];
        w.set(15, 109, 0, ground);
        actor.pack.items.belt[0] = Some(Stack::one(338));
        w.set(16, 109, 0, Ice);
        assert_eq!(use_on(&mut w, &mut life, &mut actor, soil), None);
        w.set(16, 109, 0, wet[i % wet.len()]);
        assert_eq!(
            use_on(&mut w, &mut life, &mut actor, soil),
            Some(BASE),
            "{ground:?}"
        );
        assert!(actor.pack.items.belt[0].is_none());
        life.tick(&mut w, &[NEAR]);
        assert_eq!(w.get(15, 110, 0), SugarCane);
        life.change(&mut w, [16, 109, 0], Stone);
        reload(&mut w, &mut life);
        for _ in 0..3 {
            life.tick(&mut w, &[NEAR]);
        }
        assert_eq!(w.get(15, 110, 0), Air);
        assert_eq!(w.get(15, 109, 0), ground);
        assert_eq!(drops(&life, 338), [Stack::one(338)]);
    }
    let (mut w, mut life, mut actor) = garden();
    actor.pack.items.belt[0] = Some(Stack::one(338));
    w.set(16, 109, 0, Water);
    for ground in [
        Farmland,
        DirtPath,
        Stone,
        Gravel,
        SuspiciousGravel,
        MangroveRoots,
    ] {
        w.set(15, 109, 0, ground);
        assert_eq!(use_on(&mut w, &mut life, &mut actor, [15, 109, 0]), None);
        assert_eq!(actor.pack.items.belt[0], Some(Stack::one(338)));
    }
}

#[test]
fn cane_needs_side_water_and_collapses_once_when_the_last_supply_is_removed() {
    for mode in [Mode::Survival, Mode::Creative] {
        let (mut w, mut life, mut actor) = garden();
        actor.mode = mode;
        w.set(16, 109, 1, Block::Water);
        w.set(16, 108, 0, Block::Water);
        actor.pack.items.belt[0] = Some(Stack::one(338));
        assert_eq!(use_on(&mut w, &mut life, &mut actor, [15, 109, 0]), None);
        assert_eq!(actor.pack.items.belt[0], Some(Stack::one(338)));
        w.set(16, 108, 0, Block::Stone);
        w.set(16, 109, 1, Block::Dirt);
        w.set(16, 109, 0, Block::Water);
        w.set(14, 109, 0, Block::Water);
        for y in 110..=113 {
            actor.pack.items.belt[0] = Some(Stack::one(338));
            assert_eq!(
                use_on(&mut w, &mut life, &mut actor, [15, y - 1, 0]),
                Some([15, y, 0])
            );
            assert_eq!(actor.pack.items.belt[0].is_some(), mode == Mode::Creative);
        }
        life.change(&mut w, [14, 109, 0], Block::Dirt);
        for _ in 0..5 {
            life.tick(&mut w, &[NEAR]);
        }
        assert_eq!(w.get(15, 113, 0), Block::SugarCane);
        actor.pack.items.belt[0] = Some(Stack::one(325));
        assert_eq!(
            use_on(&mut w, &mut life, &mut actor, [16, 109, 0]),
            Some([16, 109, 0])
        );
        reload(&mut w, &mut life);
        for _ in 0..10 {
            life.tick(&mut w, &[NEAR]);
        }
        assert!((110..=113).all(|y| w.get(15, y, 0) == Block::Air));
        // The falling cuttings may already have joined one another.
        let cane = drops(&life, 338);
        assert!(cane.iter().all(|s| s.meta == 0 && s.count > 0));
        assert_eq!(cane.iter().map(|s| u32::from(s.count)).sum::<u32>(), 4);
    }
}

#[test]
fn cactus_requires_sand_and_breaks_only_above_the_new_obstruction() {
    let (mut w, mut life, mut actor) = garden();
    actor.pack.items.belt[0] = Some(Stack::one(81));
    assert_eq!(use_on(&mut w, &mut life, &mut actor, [15, 109, 0]), None);
    w.set(15, 109, 0, Block::Sand);
    for invalid in [Block::Stone, Block::Lava, Block::Cactus] {
        w.set(16, 110, 0, invalid);
        assert_eq!(use_on(&mut w, &mut life, &mut actor, [15, 109, 0]), None);
        assert_eq!(actor.pack.items.belt[0], Some(Stack::one(81)));
    }
    w.set(16, 110, 0, Block::Air);
    w.set(16, 110, 1, Block::Stone);
    for y in 110..=112 {
        actor.pack.items.belt[0] = Some(Stack::one(81));
        assert_eq!(
            use_on(&mut w, &mut life, &mut actor, [15, y - 1, 0]),
            Some([15, y, 0])
        );
        assert_eq!(actor.pack.items.belt[0], None);
    }
    life.change(&mut w, [16, 111, 0], Block::Fence);
    for _ in 0..6 {
        life.tick(&mut w, &[NEAR]);
    }
    assert_eq!(w.get(15, 110, 0), Block::Cactus);
    assert_eq!(w.get(15, 111, 0), Block::Air);
    assert_eq!(w.get(15, 112, 0), Block::Air);
    assert_eq!(drops(&life, 81), vec![Stack::one(81); 2]);
    life.change(&mut w, [15, 109, 0], Block::Dirt);
    life.tick(&mut w, &[NEAR]);
    assert_eq!(w.get(15, 110, 0), Block::Air);
    assert_eq!(drops(&life, 81).len(), 3);
}

#[test]
fn unloaded_farms_restart_on_approach_and_bone_meal_does_not_force_stalk_growth() {
    for (id, b) in [(338, Block::SugarCane), (81, Block::Cactus)] {
        let (mut w, mut life, mut actor) = garden();
        w.set(15, 109, 0, Block::Sand);
        w.set(16, 109, 0, Block::Water);
        actor.pack.items.belt[0] = Some(Stack::one(id));
        assert_eq!(
            use_on(&mut w, &mut life, &mut actor, [15, 109, 0]),
            Some(BASE)
        );
        let meal = Stack {
            meta: 15,
            ..Stack::one(351)
        };
        actor.pack.items.belt[0] = Some(meal);
        assert_eq!(use_on(&mut w, &mut life, &mut actor, BASE), None);
        assert_eq!(actor.pack.items.belt[0], Some(meal));
        assert_eq!(w.get(15, 111, 0), Block::Air);
        // Clear the placement events, then reload with no renderer to request the chunk.
        for _ in 0..20 {
            life.tick(&mut w, &[NEAR]);
            life.take_changes();
        }
        reload(&mut w, &mut life);
        for t in 21..=4000 {
            life.environment.tick(&mut w, t, &[[400., 111., 0.]]);
        }
        assert!(w.loaded(ChunkPos::at(15, 0)).is_none());
        for t in 4001..=100_000 {
            life.environment.tick(&mut w, t, &[[-70., 111., 0.]]);
        }
        assert_eq!(w.get(15, 112, 0), b);
        assert_eq!(w.get(15, 113, 0), Block::Air);
    }
}

#[test]
fn a_sapling_needs_clear_space_and_preserves_its_tree_type_across_a_seam() {
    for meta in 0..3 {
        let (mut w, mut life, mut actor) = garden();
        actor.pack.items.belt[0] = Some(Stack {
            meta,
            ..Stack::one(6)
        });
        assert_eq!(
            use_on(&mut w, &mut life, &mut actor, [15, 109, 0]),
            Some(BASE)
        );
        let meal = Stack {
            meta: 15,
            ..Stack::one(351)
        };
        actor.pack.items.belt[0] = Some(meal);
        // The shared NEAR pose actually intersects the lower crown of short trees.
        let clear = Aim {
            feet: [14.5, 111., 3.5],
            ..aim(BASE)
        };
        w.set(15, 113, 0, Block::Glass);
        assert_eq!(
            life.act(&mut w, &mut actor, clear, false, Some(Command::Use))
                .changed,
            None
        );
        assert_eq!(actor.pack.items.belt[0], Some(meal));
        assert_eq!(w.get(15, 113, 0), Block::Glass);
        assert_eq!(w.get(15, 111, 0), Block::Air);
        w.set(15, 113, 0, Block::Air);
        if meta == 0 {
            assert_eq!(use_on(&mut w, &mut life, &mut actor, BASE), None);
            assert_eq!(actor.pack.items.belt[0], Some(meal));
        }
        assert_eq!(
            life.act(&mut w, &mut actor, clear, false, Some(Command::Use))
                .changed,
            Some(BASE)
        );
        assert_eq!(actor.pack.items.belt[0], None);
        assert_eq!(Some(w.get(15, 110, 0)), Block::from_item(17, meta));
        assert!((111..=118).any(|y| Some(w.get(16, y, 0)) == Block::from_item(18, meta)));
        assert!(life.take_changes().into_iter().any(|p| p[0] == 16));
    }
}

#[test]
fn sheared_leaves_retain_their_type_and_placed_foliage_survives_a_reload() {
    for meta in 0..3 {
        let (mut w, mut life, mut actor) = garden();
        let leaf = Block::from_item(18, meta).unwrap();
        w.set(15, 110, 0, leaf);
        actor.pack.items.belt[0] = Some(Stack::one(359));
        for _ in 0..10 {
            if life
                .act(&mut w, &mut actor, aim(BASE), true, None)
                .changed
                .is_some()
            {
                break;
            }
        }
        let stack = Stack {
            meta,
            ..Stack::one(18)
        };
        assert_eq!(drops(&life, 18), [stack]);
        assert!(drops(&life, 6).is_empty());
        actor.pack.items.belt[0] = Some(stack);
        assert_eq!(
            use_on(&mut w, &mut life, &mut actor, [15, 109, 0]),
            Some(BASE)
        );
        w.set(16, 110, 0, leaf);
        reload(&mut w, &mut life);
        for t in 1..=25_000 {
            life.environment.tick(&mut w, t, &[NEAR]);
        }
        assert_eq!(w.get(15, 110, 0), leaf.placed());
        assert_eq!(w.get(16, 110, 0), Block::Air);
    }
}

#[test]
fn chopping_a_generated_tree_sheds_its_canopy_over_time_without_losing_the_next_tree() {
    // Seed 64 has different trees on the old first trail and in fresh terrain.
    check_canopy(Generator::Landmarks, [11, -9], [12, 10]);
    check_canopy(Generator::CURRENT, [-24, -15], [23, 32]);
    check_canopy(Generator::CURRENT, [-12, 54], [57, 27]);
}

fn check_canopy(generator: Generator, cut: [i32; 2], keep: [i32; 2]) {
    let mut w = World::with_generator(64, generator);
    let mut life = Life::default();
    let mut find = |[cx, cz]: [i32; 2]| {
        for x in cx - 2..=cx + 2 {
            for z in cz - 1..=cz + 2 {
                let y = w.surface(x, z).height + 1;
                if w.get(x, y, z) == Block::Log {
                    return [x, y, z];
                }
            }
        }
        panic!("expected a generated tree near {cx}, {cz} in {generator:?}");
    };
    let [x, y, z] = find(cut);
    let [other_x, other_y, other_z] = find(keep);
    let leaves = |w: &mut World, trunk: [i32; 3]| {
        let [x, y, z] = trunk;
        let mut count = 0;
        for dx in -3..=3 {
            for dz in -3..=3 {
                for dy in 1..=7 {
                    count += usize::from(w.get(x + dx, y + dy, z + dz).natural_leaves());
                }
            }
        }
        count
    };
    let start = leaves(&mut w, [x, y, z]);
    assert!(start > 50);
    let mut logs = 0;
    for h in y..y + 8 {
        if w.get(x, h, z) == Block::Log {
            life.change(&mut w, [x, h, z], Block::Air);
            logs += 1;
        }
    }
    assert!(logs >= 4);
    assert_eq!(leaves(&mut w, [x, y, z]), start);
    let player = [[x as f32 + 0.5, y as f32, z as f32 + 1.5]];
    for t in 1..=1200 {
        life.environment.tick_phase(&mut w, t, 6000, &player);
    }
    let midway = leaves(&mut w, [x, y, z]);
    assert!((1..start).contains(&midway));
    reload(&mut w, &mut life);
    for t in 1201..=24_000 {
        life.environment.tick_phase(&mut w, t, 6000, &player);
    }
    assert_eq!(leaves(&mut w, [x, y, z]), 0);
    assert!(leaves(&mut w, [other_x, other_y, other_z]) > 50);
    assert_eq!(w.get(other_x, other_y, other_z), Block::Log);
}

#[test]
fn a_pad_targets_the_top_of_a_source_or_ice_and_releases_only_one_item() {
    use Block::*;
    use rustcraft_survival::placement;
    use rustcraft_voxel::player::Player;
    for base in [
        Water,
        Ice,
        FlowingWater,
        WaterFlow7,
        FallingWater,
        Lava,
        Stone,
    ] {
        let (mut w, mut life, mut a) = garden();
        for z in 0..=5 {
            w.set(15, 109, z, base);
        }
        let mut player = Player::new(64);
        player.relocate([15.5, 110., 2.5]);
        player.yaw = 0.;
        player.pitch = -1.72f32.atan2(2.);
        let held = Some(Stack::one(111));
        a.pack.items.belt[0] = held;
        let target = placement::target(&mut w, &player, held);
        let aim = Aim {
            feet: player.feet,
            direction: player.forward().into(),
            slot: 0,
            hit: target.map(|t| t.hit),
            can_place: target.is_some_and(|t| t.clear_of(&player)),
        };
        let out = life.act_from(
            &mut w,
            &mut a,
            aim,
            false,
            Some(Command::Use),
            Some(&player),
        );
        let placed = matches!(base, Water | Ice);
        assert_eq!(out.changed, placed.then_some(BASE), "{base:?}");
        assert_eq!(a.pack.items.belt[0], if placed { None } else { held });
        assert_eq!(w.get(15, 109, 0), base);
        if placed {
            assert_eq!(w.get(15, 110, 0), LilyPad);
            life.change(&mut w, [15, 109, 0], Dirt);
            if base == Water {
                life.change(&mut w, BASE, Water);
            }
            reload(&mut w, &mut life);
            for _ in 0..4 {
                life.tick(&mut w, &[NEAR]);
            }
            assert_ne!(w.get(15, 110, 0), LilyPad);
            assert_eq!(drops(&life, 111), [Stack::one(111)]);
        }
    }
}

#[test]
fn hoes_cannot_till_from_below_or_above_the_build_limit() {
    let (mut w, mut life, mut a) = garden();
    for id in (290..=294).chain([667, 722]) {
        a.pack.items.belt[0] = Some(Stack::one(id));
        for (y, dy, allowed) in [
            (109, -1, false),
            (127, 1, false),
            (109, 0, true),
            (109, 1, true),
        ] {
            w.set(15, y, 0, Block::Grass);
            let target = [15, y, 0];
            let hit = Some((target, [15, y + dy, i32::from(dy == 0)]));
            let before = a.pack.items.belt[0].unwrap().damage();
            let out = life.act(
                &mut w,
                &mut a,
                Aim { hit, ..aim(target) },
                false,
                Some(Command::Use),
            );
            assert_eq!(out.changed, allowed.then_some(target));
            assert_eq!(
                a.pack.items.belt[0].unwrap().damage(),
                before + u16::from(allowed)
            );
        }
    }
}

#[test]
fn fertilizer_only_costs_a_dose_when_a_supported_plant_advances() {
    for (id, soil, mature) in [
        (295, Block::Farmland, Some(Block::Wheat)),
        (361, Block::Farmland, Some(Block::PumpkinStem)),
        (362, Block::Farmland, Some(Block::MelonStem)),
        (372, Block::SoulSand, None),
    ] {
        let (mut w, mut life, mut a) = garden();
        w.set(15, 109, 0, soil);
        a.pack.items.belt[0] = Some(Stack::one(id));
        if id == 295 {
            w.set(16, 110, 0, Block::Glowstone);
        }
        assert_eq!(use_on(&mut w, &mut life, &mut a, [15, 109, 0]), Some(BASE));
        if id == 295 {
            w.set(16, 110, 0, Block::Air);
            assert_eq!(w.get(15, 110, 0), Block::Wheat0);
        }
        let meal = Stack {
            meta: 15,
            ..Stack::one(351)
        };
        let dose = |w: &mut World, life: &mut Life, a: &mut Explorer, accepts: bool| {
            a.pack.items.belt[0] = Some(meal);
            assert_eq!(use_on(w, life, a, BASE), accepts.then_some(BASE));
            assert_eq!(a.pack.items.belt[0], (!accepts).then_some(meal));
            reload(w, life);
        };
        if let Some(mature) = mature {
            for n in 1..=4 {
                dose(&mut w, &mut life, &mut a, true);
                if w.get(15, 110, 0) == mature {
                    assert!(n >= 2);
                    break;
                }
            }
            assert_eq!(w.get(15, 110, 0), mature);
        } else {
            dose(&mut w, &mut life, &mut a, false);
        }
        dose(&mut w, &mut life, &mut a, false);
    }
}

#[test]
fn a_falling_stream_releases_one_pad_on_the_fifth_tick_through_reload() {
    let (mut w, mut life, mut a) = garden();
    w.set(15, 109, 0, Block::Water);
    a.pack.items.belt[0] = Some(Stack::one(111));
    assert_eq!(use_on(&mut w, &mut life, &mut a, [15, 109, 0]), Some(BASE));
    life.change(&mut w, [15, 111, 0], Block::Water);
    for t in 1..=10 {
        if t == 4 || t == 6 {
            reload(&mut w, &mut life);
        }
        life.tick(&mut w, &[NEAR]);
        assert_eq!(
            w.get(15, 110, 0),
            if t < 5 {
                Block::LilyPad
            } else {
                Block::FallingWater
            }
        );
        assert_eq!(drops(&life, 111).len(), usize::from(t >= 5));
    }
}

#[test]
fn returning_to_a_grown_plot_never_digs_through_the_field_or_a_roof() {
    use Block::*;
    use rustcraft_voxel::player::Player;
    for (plant, height) in [
        (Cactus, 111.),
        (Dirt, 109.9375),
        (Pumpkin, 110.),
        (Melon, 110.),
        (Log, 110.),
    ] {
        let (mut w, mut life, _) = garden();
        let mut player = Player::new(64);
        player.relocate([15.5, height, 0.5]);
        if plant == Cactus {
            w.set(15, 109, 0, Sand);
            w.set(15, 110, 0, Cactus);
        }
        if plant == Log {
            for y in 110..=113 {
                w.set(15, y, 0, Log);
            }
            for [dx, dz] in [[1, 0], [-1, 0], [0, 1], [0, -1]] {
                w.set(15 + dx, 111, dz, Stone);
            }
            w.set(15, 114, 0, Stone);
            assert!(!life.recover_player(&mut w, &mut player));
            w.set(15, 114, 0, Leaves);
        }
        w.set(15, height as i32, 0, plant);
        reload(&mut w, &mut life);
        assert!(player.obstructed_by_edit(&w));
        assert!(life.recover_player(&mut w, &mut player), "{plant:?}");
        assert!(!player.obstructed_by_edit(&w));
        assert_eq!(w.get(15, height as i32, 0), plant);
        assert!(!life.recover_player(&mut w, &mut player));
    }
}

#[test]
fn a_living_creative_visitor_blocks_growth_but_a_death_screen_does_not() {
    use rustcraft_voxel::player::Player;
    let (mut w, mut life, mut actor) = garden();
    w.set(15, 110, 0, Block::SpruceSapling);
    let mut visitor = Explorer::default();
    visitor.mode = Mode::Creative;
    let mut p = Player::new(64);
    p.relocate([15.5, 110., 0.5]);
    let dose = Stack {
        meta: 15,
        ..Stack::one(351)
    };
    actor.pack.items.belt[0] = Some(dose);
    let use_from = Aim {
        feet: [15.5, 110., 3.5],
        ..aim(BASE)
    };
    life.tick_players(&mut w, [(&visitor, &p)]);
    assert_eq!(
        life.act(&mut w, &mut actor, use_from, false, Some(Command::Use))
            .changed,
        None
    );
    assert_eq!(actor.pack.items.belt[0], Some(dose));
    visitor.mode = Mode::Survival;
    visitor.vitals.health = 0;
    life.tick_players(&mut w, [(&visitor, &p)]);
    assert_eq!(
        life.act(&mut w, &mut actor, use_from, false, Some(Command::Use))
            .changed,
        Some(BASE)
    );
    assert!(actor.pack.items.belt[0].is_none());
}

#[path = "plants/garden.rs"]
mod understory;
