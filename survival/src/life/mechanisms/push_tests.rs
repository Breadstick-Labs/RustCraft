use super::*;
use crate::progress::Mode;
use Block::*;
use rustcraft_voxel::player::Player;

const BASE: Cell = [15, 108, -16];
const AXES: [Cell; 6] = [
    [1, 0, 0],
    [-1, 0, 0],
    [0, 0, 1],
    [0, 0, -1],
    [0, 1, 0],
    [0, -1, 0],
];

fn pos(d: Cell, n: i32) -> Cell {
    std::array::from_fn(|i| BASE[i] + n * d[i])
}

fn place(w: &mut World, [x, y, z]: Cell, b: Block) {
    w.set(x, y, z, b);
}

fn build(w: &mut World, d: Cell, piston: Block, n: i32) -> Life {
    let mut l = Life::default();
    l.rules.spawn_monsters = false;
    l.rules.spawn_animals = false;
    for (p, b) in [(pos(d, -1), Lever), (BASE, piston)] {
        place(w, p, b);
        l.machines.edit(w, p, d.map(|i| i as f32), d.map(|i| -i));
    }
    for i in 1..=n {
        place(w, pos(d, i), Stone);
    }
    assert!(l.machines.interact(w, pos(d, -1), 0));
    l
}

fn save(w: &mut World, l: &mut Life) {
    let mut bytes = Vec::new();
    w.snapshot().write_to(&mut bytes).unwrap();
    *w = World::from_bytes(&bytes).unwrap();
    *l = serde_json::from_slice(&serde_json::to_vec(l).unwrap()).unwrap();
}

fn glider(w: &mut World, feet: Point) -> Player {
    let mut p = Player::from_pose(feet, 0., 0., 0);
    assert!(p.glide_step(w, true, false, false).unwrap().airborne);
    p.feet = feet;
    p
}

#[test]
fn posture_clears_an_overhead_piston_and_allows_a_push_through_a_low_tunnel() {
    let d = [1, 0, 0];
    let [x, y, z] = pos(d, 1);
    for overhead in [true, false] {
        for crawling in [true, false] {
            let mut w = World::with_generator(57, rustcraft_voxel::Generator::Void);
            let mut life = build(&mut w, d, Piston, 0);
            let floor = if overhead { y - 1 } else { y };
            let feet = [x as f32 + 0.5, floor as f32, z as f32 + 0.5];
            let mut p = glider(&mut w, feet);
            if crawling {
                p.fold_wings();
            }
            for column in x..=x + 1 {
                place(&mut w, [column, floor - 1, z], Stone);
                if !overhead {
                    place(&mut w, [column, floor + 1, z], Stone);
                }
            }
            let observed = life.tick_players(&mut w, [(&Explorer::default(), &p)]);
            p.apply_push(&w);
            let mut expected = feet;
            if !overhead {
                expected[0] += 1.;
            }
            assert_eq!(life.machines.signal(BASE), 15);
            assert_eq!(p.feet, expected);
            assert_eq!(observed[0].feet, expected);
            assert_eq!(observed[0].height, rustcraft_voxel::player::PRONE_HEIGHT);
        }
    }
}

#[test]
fn posture_only_launches_a_player_who_reaches_the_moving_slime_face() {
    let d = [1, 0, 0];
    let [x, y, z] = pos(d, 1);
    for prone in [true, false] {
        let mut w = World::with_generator(57, rustcraft_voxel::Generator::Void);
        let mut life = build(&mut w, d, Piston, 0);
        place(&mut w, [x, y, z], SlimeBlock);
        place(&mut w, [x, y - 1, z], Stone);
        let feet = [x as f32 + 1.5, (y - 1) as f32, z as f32 + 0.5];
        let mut p = if prone {
            glider(&mut w, feet)
        } else {
            Player::from_pose(feet, 0., 0., 0)
        };
        life.tick_players(&mut w, [(&Explorer::default(), &p)]);
        p.apply_push(&w);
        assert_eq!(p.feet[0], feet[0] + 1.);
        assert_eq!(p.launch_velocity(), (!prone).then_some([20., 0., 0.]));
    }
}

#[test]
fn posture_keeps_shared_coordinates_separate_during_a_stroke() {
    let d = [1, 0, 0];
    let [x, y, z] = pos(d, 1);
    for slime in [false, true] {
        for standing_first in [false, true] {
            let mut w = World::with_generator(57, rustcraft_voxel::Generator::Void);
            let mut life = build(&mut w, d, Piston, 0);
            if slime {
                // Stone pushes both players to the same destination. Only
                // the taller player touches the moving slime above it.
                place(&mut w, [x, y, z], SlimeBlock);
                place(&mut w, [x, y - 1, z], Stone);
            }
            let feet = [
                (x + i32::from(slime)) as f32 + 0.5,
                (y - 1) as f32,
                z as f32 + 0.5,
            ];
            let mut standing = Player::from_pose(feet, 0., 0., 0);
            let mut low = glider(&mut w, feet);
            low.fold_wings();
            let glide = low.launch_velocity().expect("folding keeps glide momentum");
            let (a, b) = (
                Explorer::default(),
                Explorer {
                    owner: 17,
                    ..Default::default()
                },
            );
            let mut players = [(&a, &standing), (&b, &low)];
            if !standing_first {
                players.reverse();
            }
            let bodies = life.tick_players(&mut w, players);
            standing.apply_push(&w);
            low.apply_push(&w);
            let moved = [feet[0] + 1., feet[1], feet[2]];
            assert_eq!(standing.feet, moved);
            assert_eq!(low.feet, if slime { moved } else { feet });
            assert_eq!(bodies[usize::from(!standing_first)], standing.body());
            assert_eq!(bodies[usize::from(standing_first)], low.body());
            assert_eq!(standing.launch_velocity(), slime.then_some([20., 0., 0.]));
            // An overhead stroke preserves the crawl's momentum. Being pushed
            // by the stone clears it without inheriting the slime launch.
            assert_eq!(low.launch_velocity(), (!slime).then_some(glide));
        }
    }
}

#[test]
fn posture_trips_only_wires_at_the_players_height() {
    let mut w = World::with_generator(57, rustcraft_voxel::Generator::Void);
    let mut life = Life::default();
    let feet = [15.5, 108., -15.5];
    let p = glider(&mut w, feet);
    let high = pos([0, 1, 0], 1);
    for cell in [BASE, high] {
        place(&mut w, cell, Tripwire);
        life.machines.edit(&mut w, cell, [1., 0., 0.], [0, -1, 0]);
    }
    life.tick_players(&mut w, [(&Explorer::default(), &p)]);
    assert!(at(&mut w, BASE).tripwire_powered());
    assert!(!at(&mut w, high).tripwire_powered());
    // Without a pose sample the legacy tick still assumes a standing player.
    life.tick(&mut w, &[feet]);
    assert!(at(&mut w, high).tripwire_powered());
}

#[test]
fn contact_is_atomic_and_a_stalled_stroke_retries_after_reload() {
    for d in AXES {
        for piston in [Piston, StickyPiston] {
            for n in [0, 1, 12] {
                let mut w = World::new(121);
                let mut life = build(&mut w, d, piston, n);
                let front = pos(d, n + 1);
                let mut feet = center(front);
                feet[1] = front[1] as f32 - if d[1] < 0 { 1. } else { 0. };
                let mut player = Player::new(121);
                player.relocate(feet);
                let target = std::array::from_fn(|i| feet[i] + d[i] as f32);
                let wall = pos(d, n + if d[1] == 0 { 2 } else { 3 });
                place(&mut w, wall, Bedrock);
                life.entity(feet, Body::Young(Creature::Chicken), 4);
                life.entity(feet, Body::Creature(Creature::Sheep), 8);
                let stack = Stack {
                    id: 35,
                    meta: 11,
                    count: 37,
                };
                life.drop_stack(feet, stack);
                life.time = 1;
                life.step_machines(&mut w, &[feet]);
                player.apply_push(&w);
                assert_eq!(player.feet, feet);
                assert!(life.entities.iter().all(|e| e.at == feet));
                assert_eq!(life.machines.signal(BASE), 0);
                assert_eq!(at(&mut w, front), Air);
                assert_eq!(at(&mut w, wall), Bedrock);
                save(&mut w, &mut life);
                // No neighbour notification. Only the saved retry can wake it.
                place(&mut w, wall, Air);
                life.time = 2;
                life.step_machines(&mut w, &[feet]);
                player.apply_push(&w);
                assert_eq!(player.feet, target, "{d:?} {n}");
                assert_eq!(life.machines.signal(BASE), 15);
                assert_eq!(
                    at(&mut w, front),
                    if n == 0 { Block::piston_head(d) } else { Stone }
                );
                assert!(!player.obstructed_by_edit(&w));
                for e in &life.entities {
                    // On a downward stroke a short body standing a full
                    // cell below the arriving block needs no displacement.
                    let short = matches!(e.body, Body::Young(_) | Body::Drop(_));
                    assert_eq!(e.at, if d[1] < 0 && short { feet } else { target });
                }
                save(&mut w, &mut life);
                life.time = 3;
                life.step_machines(&mut w, &[target]);
                player.apply_push(&w);
                assert_eq!(player.feet, target);
                assert_eq!(life.entities.len(), 3);
                assert!(matches!(life.entities[2].body,Body::Drop(s) if s==stack));
            }
        }
    }
}

#[test]
fn a_second_stroke_finds_a_pickup_lifted_earlier_in_the_same_tick() {
    let [x, y, z] = BASE;
    for remote in [0, 31, 32, 33, 64, 97] {
        let mut w = World::new(471);
        let mut l = build(&mut w, [0, 1, 0], Piston, 0);
        // The lift runs first. The second head is one level above the
        // original pickup and moves it across a chunk boundary.
        let upper = [x, y + 2, z];
        let switch = [x, y + 2, z + 2];
        for (cell, block) in [(switch, Lever), ([x, y + 2, z + 1], Piston)] {
            place(&mut w, cell, block);
            l.machines.edit(&mut w, cell, [0., 0., -1.], [0, 0, 1]);
        }
        assert!(l.machines.interact(&mut w, switch, 0));
        for i in 0..remote {
            l.entity([i as f32, 70., 80.], Body::Creature(Creature::Zombie), 20);
        }
        let mut p = center([x, y + 1, z]);
        p[1] = (y + 1) as f32;
        l.drop_stack(p, Stack::one(35));
        l.time = 1;
        l.step_machines(&mut w, &[]);
        assert_eq!(at(&mut w, [x, y + 1, z]), Block::piston_head([0, 1, 0]));
        assert_eq!(at(&mut w, upper), Block::piston_head([0, 0, -1]));
        assert_eq!(
            l.entities[remote].at,
            [p[0], p[1] + 1., p[2] - 1.],
            "{remote}"
        );
        assert!(l.entities[..remote].iter().all(|e| e.at[1] == 70.));
    }
}

#[test]
fn one_blocked_group_cancels_every_pending_shift() {
    let d = [1, 0, 0];
    let mut w = World::new(124);
    let mut l = build(&mut w, d, Piston, 0);
    let [x, y, z] = pos(d, 1);
    let p = [x as f32 + 0.5, y as f32, z as f32 + 0.5];
    l.entity(p, Body::Young(Creature::Chicken), 4);
    for _ in 0..64 {
        l.drop_stack([72., 75., -80.], Stack::one(4));
    }
    l.entity(p, Body::Creature(Creature::Enderman), 40);
    place(&mut w, [x + 1, y + 2, z], Bedrock);
    l.time = 1;
    l.step_machines(&mut w, &[]);
    assert_eq!(at(&mut w, pos(d, 1)), Air);
    assert_eq!(l.entities[0].at, p);
    assert_eq!(l.entities[65].at, p);
    place(&mut w, [x + 1, y + 2, z], Air);
    l.time = 2;
    l.step_machines(&mut w, &[]);
    assert_eq!(at(&mut w, pos(d, 1)), PistonHeadEast);
    assert_eq!(l.entities[0].at, [p[0] + 1., p[1], p[2]]);
    assert_eq!(l.entities[65].at, l.entities[0].at);
}

#[test]
fn even_a_thin_stop_for_one_pickup_cancels_the_whole_stroke() {
    let d = [1, 0, 0];
    let mut w = World::new(12);
    let mut l = build(&mut w, d, Piston, 1);
    let front = pos(d, 2);
    let mut low = center(front);
    low[1] = front[1] as f32;
    let mut high = low;
    high[1] += 0.75;
    place(&mut w, pos(d, 3), Slab);
    l.drop_stack(high, Stack::one(4));
    l.drop_stack(low, Stack::one(5));
    l.time = 1;
    l.step_machines(&mut w, &[high]);
    assert_eq!(w.after_push(high), high);
    assert_eq!(l.entities[0].at, high);
    assert_eq!(l.entities[1].at, low);
    assert_eq!(at(&mut w, front), Air);
    assert_eq!(at(&mut w, pos(d, 1)), Stone);
    assert_eq!(l.machines.signal(BASE), 0);
    l.entities.remove(1);
    l.time = 2;
    l.step_machines(&mut w, &[high]);
    high[0] += 1.;
    assert_eq!(l.entities[0].at, high);
    assert_eq!(at(&mut w, front), Stone);
    assert_eq!(at(&mut w, pos(d, 3)), Slab);
}

#[test]
fn a_fence_arm_cannot_grow_through_a_neighbouring_pickup() {
    let d = [1, 0, 0];
    let mut w = World::new(12);
    let mut l = build(&mut w, d, Piston, 0);
    let [x, y, z] = pos(d, 1);
    place(&mut w, [x, y, z + 1], Fence);
    // The pickup clears the post and the entire head cell.
    let p = [x as f32 + 0.5, y as f32, z as f32 + 1.16];
    // Keep the pickup alone in the final group, outside the moving row.
    for _ in 0..64 {
        l.drop_stack([80., 72., 80.], Stack::one(5));
    }
    l.drop_stack(p, Stack::one(4));
    l.time = 1;
    l.step_machines(&mut w, &[]);
    assert_eq!(l.entities[64].at, p);
    assert_eq!(at(&mut w, pos(d, 1)), Air);
    save(&mut w, &mut l);
    l.entities[64].at[0] += 0.4;
    l.time = 2;
    l.step_machines(&mut w, &[]);
    assert_eq!(at(&mut w, pos(d, 1)), PistonHeadEast);
    assert_eq!(at(&mut w, [x, y, z + 1]), Fence);
}

fn enclose_part(w: &mut World, part: Cell, block: Block) {
    place(w, part, block);
    for v in AXES {
        if v != [-1, 0, 0] {
            place(w, std::array::from_fn(|i| part[i] + v[i]), Bedrock);
        }
    }
}

#[test]
fn a_sealed_piston_waits_only_for_materials_with_a_possible_drop() {
    let d = [1, 0, 0];
    let part = pos(d, 2);
    for (block, waits) in [
        (ChorusFlower, false),
        (NetherSprouts, false),
        (ShortDryGrass, false),
        (TallDryGrass, false),
        (PaleMossFringe, false),
        (PaleHangingMoss, false),
        (SmallDripleaf, false),
        (GlowLichen, false),
        (Seagrass, false),
        (TallSeagrass, false),
        (SculkVein, false),
        (Frogspawn, false),
        (TurtleEgg, false),
        (BrittleIce, false),
        (Cake, false),
        (CandleCake, true),
        (CaveVines, false),
        (FruitCaveVines, true),
        (HangingPropagule3, false),
        (HangingPropagule4, true),
        (SweetBerryBush1, false),
        (SweetBerryBush2, true),
        (PaleMossCarpet, true),
        (AzaleaLeaves, true),
        (ChorusPlant, true),
    ] {
        let mut w = World::with_generator(14, rustcraft_voxel::Generator::Void);
        let mut l = build(&mut w, d, Piston, 1);
        enclose_part(&mut w, part, block);
        l.time = 1;
        l.step_machines(&mut w, &[]);
        assert_eq!(
            at(&mut w, part),
            if waits { block } else { Stone },
            "{block:?}"
        );
        assert_eq!(
            l.machines.signal(BASE),
            if waits { 0 } else { 15 },
            "{block:?}"
        );
        assert!(l.entities.is_empty(), "{block:?}");
    }
}

#[test]
fn a_sealed_fragile_part_waits_for_an_outlet_and_drops_exactly_once() {
    let d = [1, 0, 0];
    let mut w = World::new(14);
    let mut l = build(&mut w, d, Piston, 1);
    let part = pos(d, 2);
    enclose_part(&mut w, part, RedstoneWire);
    l.time = 1;
    l.step_machines(&mut w, &[]);
    assert_eq!(at(&mut w, part), RedstoneWire);
    assert_eq!(l.machines.signal(BASE), 0);
    assert!(l.entities.is_empty());
    save(&mut w, &mut l);
    let exit = [part[0], part[1] + 1, part[2]];
    place(&mut w, exit, Air);
    for step in 2..=3 {
        l.time = step;
        l.step_machines(&mut w, &[]);
        save(&mut w, &mut l);
        assert_eq!(at(&mut w, part), Stone);
        assert_eq!(at(&mut w, pos(d, 3)), Bedrock);
        assert_eq!(l.machines.signal(BASE), 15);
        assert_eq!(l.entities.len(), 1);
        assert_eq!(l.entities[0].at, center(exit));
        assert!(matches!(l.entities[0].body,Body::Drop(s) if s==Stack::one(331)));
    }
}

#[test]
fn a_closed_door_can_drop_through_its_own_vacated_upper_half() {
    let d = [1, 0, 0];
    for adhesive in [false, true] {
        let mut w = World::new(121);
        let mut life = build(&mut w, d, StickyPiston, 0);
        let foot = pos(d, if adhesive { 2 } else { 1 });
        let [x, y, z] = foot;
        let (top, upper) = IronDoor.door_partner(foot).unwrap();
        if adhesive {
            place(&mut w, pos(d, 1), SlimeBlock);
        }
        for p in [[x + 1, y, z], [x, y - 1, z], [x, y, z - 1], [x, y, z + 1]] {
            place(&mut w, p, Bedrock);
        }
        place(&mut w, foot, IronDoor);
        place(&mut w, top, upper);
        life.time = 1;
        life.step_machines(&mut w, &[]);
        assert_eq!(
            at(&mut w, foot),
            if adhesive { SlimeBlock } else { PistonHeadEast }
        );
        assert_eq!(at(&mut w, top), Air);
        assert_eq!(life.entities.len(), 1);
        assert_eq!(life.entities[0].at, center(top));
        assert!(matches!(life.entities[0].body, Body::Drop(s) if s == Stack::one(330)));
    }
}

fn enclosed_iron_door(w: &mut World, foot: Cell) -> (Cell, Block) {
    let [x, y, z] = foot;
    let (top, upper) = IronDoor.door_partner(foot).unwrap();
    for level in [y, y + 1] {
        place(w, [x + 1, level, z], Bedrock);
        place(w, [x, level, z - 1], Bedrock);
        place(w, [x, level, z + 1], Bedrock);
    }
    place(w, [x, y - 1, z], Bedrock);
    place(w, [x, y + 2, z], Bedrock);
    place(w, foot, IronDoor);
    place(w, top, upper);
    (top, upper)
}

#[test]
fn two_branches_wait_for_one_real_door_outlet_across_reload() {
    let d = [1, 0, 0];
    for open_top in [false, true] {
        let mut w = World::new(121);
        let mut life = build(&mut w, d, StickyPiston, 0);
        let foot = pos(d, 2);
        let [x, y, z] = foot;
        let (top, upper) = enclosed_iron_door(&mut w, foot);
        for level in [y, y + 1] {
            place(&mut w, [x - 1, level, z], SlimeBlock);
        }
        life.time = 1;
        life.step_machines(&mut w, &[]);
        assert_eq!(at(&mut w, foot), IronDoor);
        assert_eq!(at(&mut w, top), upper);
        assert!(life.entities.is_empty());
        save(&mut w, &mut life);
        let exit = [x + 1, y + i32::from(open_top), z];
        place(&mut w, exit, Air);
        for step in 2..=3 {
            life.time = step;
            life.step_machines(&mut w, &[]);
            assert_eq!(at(&mut w, foot), SlimeBlock);
            assert_eq!(at(&mut w, top), SlimeBlock);
            assert_eq!(life.entities.len(), 1);
            assert_eq!(life.entities[0].at, center(exit));
            assert!(matches!(life.entities[0].body, Body::Drop(s) if s == Stack::one(330)));
        }
    }
}

#[test]
fn a_second_piston_leaves_an_outlet_for_a_pending_door_drop() {
    let d = [1, 0, 0];
    for payload in [Stone, SlimeBlock] {
        for side_open in [false, true] {
            let mut w = World::new(121);
            let mut life = build(&mut w, d, Piston, 1);
            let foot = pos(d, 2);
            let [x, y, z] = foot;
            let (top, _) = enclosed_iron_door(&mut w, foot);
            let side = [x, y, z + 1];
            if side_open {
                place(&mut w, side, Air);
            }
            // The lower piston releases the door first. The upper piston
            // would fill the vacated half before the pickup exists.
            let switch = [x - 3, y + 1, z];
            let base = [x - 2, y + 1, z];
            for (p, b) in [(switch, Lever), (base, Piston)] {
                place(&mut w, p, b);
                life.machines.edit(&mut w, p, [1., 0., 0.], [-1, 0, 0]);
            }
            place(&mut w, [x - 1, y + 1, z], payload);
            assert!(life.machines.interact(&mut w, switch, 0));
            life.time = 1;
            life.step_machines(&mut w, &[]);
            assert_eq!(at(&mut w, foot), Stone);
            assert_eq!(at(&mut w, top), if side_open { payload } else { Air });
            assert_eq!(life.machines.signal(base), if side_open { 15 } else { 0 });
            assert_eq!(life.entities.len(), 1);
            assert_eq!(
                life.entities[0].at,
                center(if side_open { side } else { top })
            );
            assert!(matches!(life.entities[0].body, Body::Drop(s) if s == Stack::one(330)));

            save(&mut w, &mut life);
            let exit = [x + 1, y + 1, z];
            place(&mut w, exit, Air);
            life.time = 2;
            life.step_machines(&mut w, &[]);
            assert_eq!(at(&mut w, top), payload);
            assert_eq!(life.machines.signal(base), 15);
            assert_eq!(life.entities.len(), 1);
            assert_eq!(
                life.entities[0].at,
                center(if side_open { side } else { exit })
            );
            assert!(matches!(life.entities[0].body, Body::Drop(s) if s == Stack::one(330)));
        }
    }
}

#[test]
fn a_sticky_piston_breaks_supported_spikes_and_scaffolding_once() {
    let d = [1, 0, 0];
    for block in [
        SulfurSpike,
        PointedDripstone,
        Icicle,
        Block::scaffold(0, false, false),
    ] {
        let mut w = World::new(121);
        let mut life = build(&mut w, d, StickyPiston, 0);
        let head = pos(d, 1);
        let end = pos(d, 2);
        for [x, y, z] in [head, end] {
            place(&mut w, [x, y - 1, z], Stone);
        }
        place(&mut w, head, block);
        life.time = 1;
        life.step_machines(&mut w, &[]);
        assert_eq!(at(&mut w, head), PistonHeadEast, "{block:?}");
        assert_eq!(at(&mut w, end), Air, "{block:?}");
        save(&mut w, &mut life);
        life.time = 4;
        assert!(life.machines.interact(&mut w, pos(d, -1), life.time));
        life.step_machines(&mut w, &[]);
        assert_eq!(at(&mut w, head), Air);
        assert_eq!(at(&mut w, end), Air);
        assert_eq!(life.entities.len(), 1, "{block:?}");
        assert!(
            matches!(life.entities[0].body, Body::Drop(s) if s == Stack::one(block.launch_id()))
        );
    }
}

#[test]
fn adhesive_branches_break_a_door_or_double_plant_once_from_either_half() {
    let d = [1, 0, 0];
    for (lower, item) in [
        (WoodDoor, 324),
        (IronDoor, 330),
        (CopperDoor, 228),
        (Sunflower, 4196),
        (PitcherPlant, 4369),
    ] {
        // Hit the bottom only, top only, then both in one stroke.
        for (offset, both) in [(0, false), (-1, false), (0, true)] {
            let mut w = World::new(121);
            let mut life = build(&mut w, d, StickyPiston, 0);
            let [x, y, z] = pos(d, 2);
            let foot = [x, y + offset, z];
            let (top, upper) = lower
                .door_partner(foot)
                .or_else(|| lower.meadow_partner(foot))
                .unwrap();
            place(&mut w, [x, foot[1] - 1, z], Dirt);
            place(&mut w, foot, lower);
            place(&mut w, top, upper);
            life.machines.edit(&mut w, foot, [1., 0., 0.], [0, -1, 0]);
            place(&mut w, pos(d, 1), SlimeBlock);
            if both {
                place(&mut w, [x - 1, y + 1, z], SlimeBlock);
            }
            life.time = 1;
            life.step_machines(&mut w, &[]);
            assert_eq!(at(&mut w, foot), if offset == 0 { SlimeBlock } else { Air });
            assert_eq!(
                at(&mut w, top),
                if offset == -1 || both {
                    SlimeBlock
                } else {
                    Air
                }
            );
            assert_eq!(life.entities.len(), 1, "{lower:?} {offset} {both}");
            assert!(
                matches!(life.entities[0].body, Body::Drop(s) if s == Stack::one(item)),
                "{lower:?}"
            );
        }
    }
}

#[test]
fn picking_a_piston_head_tracks_its_owner_until_retraction() {
    for d in AXES {
        let head = pos(d, 1);
        let aim = Aim {
            feet: center(pos(d, 3)),
            direction: d.map(|n| -n as f32),
            slot: 0,
            hit: Some((head, pos(d, 2))),
            can_place: false,
        };
        let pick = |l: &mut Life, w: &mut World, mode| {
            let mut actor = Explorer {
                mode,
                ..Default::default()
            };
            l.act(w, &mut actor, aim, false, Some(Command::PickBlock));
            actor.pack.items.belt[0]
        };
        for piston in [Piston, StickyPiston] {
            let mut w = World::new(7);
            let mut l = build(&mut w, d, piston, 0);
            l.time = 1;
            l.step_machines(&mut w, &[]);
            save(&mut w, &mut l);
            let expected = Some(Stack::one(piston.launch_id()));
            assert_eq!(pick(&mut l, &mut w, Mode::Survival), None);
            assert_eq!(pick(&mut l, &mut w, Mode::Creative), expected);
            l.time += 1;
            assert!(l.machines.interact(&mut w, pos(d, -1), l.time));
            assert_eq!(pick(&mut l, &mut w, Mode::Creative), expected);
            l.step_machines(&mut w, &[]);
            assert_eq!(at(&mut w, head), Air);
            assert_eq!(pick(&mut l, &mut w, Mode::Creative), None);
            // A retracted sticky piston cannot claim a stray head.
            for orphan in [PistonHead, Block::piston_head(d)] {
                place(&mut w, head, orphan);
                assert_eq!(pick(&mut l, &mut w, Mode::Creative), Some(Stack::one(33)));
            }
        }
    }
}

#[test]
fn a_selected_head_spends_one_tool_use_and_drops_only_its_own_base() {
    for d in AXES {
        for piston in [Piston, StickyPiston] {
            for mode in [Mode::Survival, Mode::Creative] {
                let mut w = World::new(7);
                let mut l = build(&mut w, d, piston, 0);
                let head = pos(d, 1);
                let other = pos(d, 2);
                place(&mut w, other, StickyPiston);
                l.machines
                    .edit(&mut w, other, d.map(|n| -n as f32), [0, -1, 0]);
                l.time = 1;
                l.step_machines(&mut w, &[]);
                assert_eq!(l.machines.piston_owner(&mut w, head), Some(BASE));
                let mut actor = Explorer {
                    mode,
                    ..Default::default()
                };
                actor.pack.items.belt[0] = Some(Stack::one(278));
                let aim = Aim {
                    feet: center(pos(d, 3)),
                    direction: d.map(|n| -n as f32),
                    slot: 0,
                    hit: Some((head, other)),
                    can_place: false,
                };
                let survival = mode == Mode::Survival;
                // A diamond pick takes six ticks to break the owning piston.
                // Hold through three more ticks to catch duplicate removals.
                let break_tick = if survival { 6 } else { 1 };
                for tick in 1..=break_tick + 3 {
                    assert_eq!(
                        l.act(&mut w, &mut actor, aim, true, None).changed,
                        (tick == break_tick).then_some(BASE),
                        "{piston:?} {d:?} {mode:?} tick {tick}"
                    );
                    l.time += 1;
                }
                assert_eq!(at(&mut w, BASE), Air);
                assert_eq!(at(&mut w, head), Air);
                assert_eq!(at(&mut w, other).launch_id(), 29);
                assert_eq!(l.machines.signal(BASE), 0);
                assert_eq!(
                    actor.pack.items.belt[0].unwrap().damage(),
                    u16::from(survival)
                );
                assert_eq!(
                    actor
                        .journal
                        .mined
                        .get(&piston.launch_id())
                        .copied()
                        .unwrap_or_default(),
                    u32::from(survival)
                );
                assert!(!actor.journal.mined.contains_key(&34));
                save(&mut w, &mut l);
                l.step_machines(&mut w, &[]);
                assert_eq!(l.entities.len(), usize::from(survival));
                if survival {
                    assert!(
                        matches!(l.entities[0].body,Body::Drop(s) if s==Stack::one(piston.launch_id()))
                    );
                }
                assert_eq!(at(&mut w, head), Air);
                assert_eq!(l.machines.signal(BASE), 0);
            }
        }
    }
}

#[test]
fn an_old_missing_head_rechecks_its_power_and_cannot_overwrite_a_chest() {
    let d = [1, 0, 0];
    let mut w = World::new(34);
    let mut l = build(&mut w, d, StickyPiston, 0);
    let head = pos(d, 1);
    l.tick(&mut w, &[]);
    assert_eq!(l.machines.signal(BASE), 15);
    place(&mut w, head, Chest);
    save(&mut w, &mut l);
    for _ in 0..3 {
        l.tick(&mut w, &[]);
    }
    assert_eq!(at(&mut w, head), Chest);
    assert_eq!(l.machines.signal(BASE), 0);
    place(&mut w, head, Air);
    l.machines.neighbor_change(head);
    l.tick(&mut w, &[]);
    assert_eq!(at(&mut w, head), PistonHeadEast);
    assert_eq!(l.machines.signal(BASE), 15);
}

#[test]
fn a_lift_catches_a_falling_player_but_cannot_erase_a_landing() {
    let d = [0, 1, 0];
    let y = (BASE[1] + 1) as f32;
    for landed in [true, false] {
        let mut w = World::new(121);
        let mut life = build(&mut w, d, Piston, 0);
        let mut avatar = Player::new(w.seed());
        let mut actor = Explorer::default();
        avatar.relocate([15.5, y + 10., -15.5]);
        life.tick_avatar(&mut w, &mut actor, &mut avatar, false);
        for _ in 0..50 {
            avatar.step(&mut w, Default::default(), false, 0.05);
            if (landed && avatar.grounded()) || (!landed && avatar.feet[1] < y + 1.) {
                break;
            }
        }
        assert_eq!(avatar.grounded(), landed);
        let old = avatar.feet;
        life.tick_players(&mut w, [(&actor, &avatar)]);
        avatar.apply_push(&w);
        assert_eq!(avatar.feet[1], old[1] + 1.);
        for _ in 0..10 {
            life.tick_avatar(&mut w, &mut actor, &mut avatar, false);
            avatar.step(&mut w, Default::default(), false, 0.05);
            life.tick_players(&mut w, [(&actor, &avatar)]);
        }
        assert_eq!(avatar.feet[1], y + 1.);
        assert_eq!(
            actor.vitals.health,
            if landed { 13 } else { 20 },
            "landed = {landed}"
        );
    }
}
