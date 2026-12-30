//! Hold and release probes run through the same actor path as a host tick.
use super::{
    Aim, Block, Body, Explorer, Life, Stack, World, enchanted, harvest_state, json, record,
};
use crate::{life::equipment::Gear, progress::Mode};
use rustcraft_voxel::player::Player;

const CELL: [i32; 3] = [15, 116, -16];
const FEET: [f32; 3] = [15.5, 115., -13.5];

fn aim(upper: bool) -> Aim {
    let y = CELL[1] + i32::from(upper);
    Aim {
        feet: FEET,
        direction: [0., 0., -1.],
        slot: 0,
        hit: Some(([15, y, -16], [15, y, -15])),
        can_place: false,
    }
}

fn place(w: &mut World, b: Block) {
    w.set(15, 115, -16, Block::Stone);
    if b.is_upper_door() {
        w.set(15, 116, -16, b.door_partner([15, 117, -16]).unwrap().1);
        w.set(15, 117, -16, b);
    } else {
        w.set(15, 116, -16, b);
        w.set(15, 117, -16, Block::Air);
    }
}

fn player(w: &mut World, wet: bool, grounded: bool) -> Player {
    w.set(15, 114, -14, Block::Stone);
    w.set(15, 115, -14, Block::Air);
    w.set(15, 116, -14, if wet { Block::Water } else { Block::Air });
    let mut p = Player::new(77);
    p.relocate(FEET);
    if grounded {
        p.step(w, Default::default(), false, 0.05);
    }
    assert_eq!(p.grounded(), grounded);
    assert_eq!(w.medium(p.eye().to_array()).is_water(), wet);
    p
}

#[derive(Default, Clone, serde::Serialize)]
struct BreakTimes {
    speed: u32,
    harvestable: bool,
    ground: u64,
    air: u64,
    swim: u64,
    both: u64,
    repeat: u64,
    wear: u16,
}

#[test]
fn every_tool_finishes_the_advertised_work_and_observes_held_cadence() {
    let mut w = World::new(77);
    let mut trials = vec![std::collections::BTreeMap::new(); Block::ALL.len()];
    for (condition, wet, ground) in [
        ("ground", false, true),
        ("swim", true, true),
        ("air", false, false),
        ("both", true, false),
    ] {
        let p = player(&mut w, wet, ground);
        // Keep the sampled grounding and eye medium, but give the egg no
        // landing on the player's floor or at the top of the swim column.
        let mut island = World::with_generator(77, rustcraft_voxel::Generator::Void);
        if wet {
            for y in CELL[1]..=CELL[1] + 7 {
                island.set(15, y, -14, Block::Water);
            }
        }
        for tool in [
            0, 359, 270, 271, 269, 290, 274, 275, 273, 291, 257, 258, 256, 292, 278, 279, 277, 293,
            285, 286, 284, 294,
        ] {
            let (mut edits, mut instant, mut longest) = (0, 0, 0);
            for &b in Block::ALL {
                let world = if b == Block::DragonEgg {
                    &mut island
                } else {
                    &mut w
                };
                let mut life = Life::default();
                let mut a = Explorer::default();
                a.pack.items.belt[0] = (tool != 0).then(|| Stack::one(tool));
                let aim = aim(b.is_upper_door());
                let query = harvest_state(b, tool, wet, ground).filter(|_| !b.is_hall_fixture());
                let sample = trials[usize::from(b.state_id())]
                    .entry(tool)
                    .or_insert(None);
                let Some(rate) = query else {
                    place(world, b);
                    let out = life.act_from(world, &mut a, aim, true, None, Some(&p));
                    assert_eq!(out.changed, None, "{b:?}");
                    assert!(a.mining_cell().is_none() && life.entities.is_empty());
                    continue;
                };
                if b == Block::Obsidian
                    && wet
                    && !ground
                    && !matches!(tool, 270 | 274 | 257 | 278 | 285)
                {
                    assert_eq!(rate.ticks, 125_001);
                }
                longest = longest.max(rate.ticks);
                edits += 1;
                instant += usize::from(rate.ticks == 1);
                let times = sample.get_or_insert_with(BreakTimes::default);
                for cycle in 0..=u32::from(ground && !wet) {
                    place(world, b);
                    let delay = if cycle == 1 && rate.ticks > 1 { 5 } else { 0 };
                    let total = rate.ticks + delay;
                    let start = life.time;
                    for tick in 1..=total {
                        life.time += 1;
                        let progress = a.progress;
                        let out = life.act_from(world, &mut a, aim, true, None, Some(&p));
                        assert_eq!(
                            out.changed,
                            (tick == total).then_some(CELL),
                            "{b:?} {tool} {condition} {tick}/{total}"
                        );
                        if tick <= delay || tick == total {
                            assert_eq!(a.progress, 0.);
                        } else {
                            assert!(a.progress > progress && a.progress < 1., "{b:?} {tick}");
                        }
                    }
                    let wear = a.pack.items.belt[0].map_or(0, Stack::damage);
                    let measured = life.time - start;
                    match (cycle, wet, ground) {
                        (0, false, true) => {
                            // Normal dry progress uses 50 work units per unit of tool speed.
                            // Capture the rate separately from the elapsed actor ticks.
                            let dry = super::digging_state(b, tool, 0, false, true).unwrap();
                            assert_eq!(dry.per_tick % 50, 0);
                            times.speed = dry.per_tick / 50;
                            times.harvestable = dry.harvestable;
                            times.ground = measured;
                            times.wear = wear;
                        }
                        (0, false, false) => times.air = measured,
                        (0, true, true) => times.swim = measured,
                        (0, true, false) => times.both = measured,
                        _ => times.repeat = measured,
                    }
                    assert_eq!(
                        wear,
                        if cycle == 0 {
                            times.wear
                        } else {
                            2 * times.wear
                        },
                        "{b:?} {tool}"
                    );
                    assert!(
                        life.entities
                            .iter()
                            .all(|e| !matches!(e.body, Body::Drop(s) if !s.valid()))
                    );
                }
            }
            record(
                "mining_cycle",
                format!("{tool}/{condition}"),
                json!({
                    "states": Block::ALL.len(), "edits": edits, "instant":instant, "longest":longest
                }),
            );
        }
    }
    for (b, tools) in Block::ALL.iter().zip(trials) {
        record(
            "mining_state",
            b.state_id(),
            json!({"name": format!("{b:?}"), "material": b.launch_id(), "tools": tools}),
        );
    }
}

#[test]
fn pickups_extend_the_held_stack_without_restarting_a_break() {
    for (case, finish, count) in [
        ("steady", 150, 1),
        ("single", 150, 2),
        ("stream", 150, 2),
        ("other", 150, 1),
        ("empty", 159, 1),
        ("slot", 159, 1),
        ("variant", 159, 1),
        ("item", 159, 1),
        ("last", 159, 0),
    ] {
        let mut world = World::new(77);
        let mut p = player(&mut world, false, true);
        p.yaw = 0.;
        p.pitch = 0.;
        world.set(15, 116, -15, Block::Air);
        place(&mut world, Block::Stone);
        let mut life = Life::default();
        life.rules.spawn_animals = false;
        life.rules.spawn_monsters = false;
        let mut a = Explorer::default();
        a.pack.items.belt[0] = match case {
            "empty" => None,
            "variant" => Some(Stack::one(35)),
            _ => Some(Stack::one(3)),
        };
        if matches!(case, "single" | "stream" | "empty" | "other") {
            life.drop_stack(FEET, Stack::one(if case == "other" { 4 } else { 3 }));
        }
        let mut observed = None;
        for time in 1u32..=finish {
            if case == "stream" && time.is_multiple_of(10) {
                life.drop_stack(FEET, Stack::one(3));
            }
            life.tick(&mut world, &[FEET]);
            life.tick_avatar(&mut world, &mut a, &mut p, false);
            if time == 10 {
                match case {
                    "slot" => {
                        p.slot = 1;
                        a.pack.items.belt[1] = a.pack.items.belt[0];
                    }
                    "variant" => a.pack.items.belt[0].as_mut().unwrap().meta = 1,
                    "item" => a.pack.items.belt[0] = Some(Stack::one(4)),
                    "last" => a.pack.items.belt[0] = None,
                    _ => (),
                }
                observed = Some(a.pack.items.belt[p.slot].map_or(0, |s| s.count));
            }
            let mut aim = aim(false);
            aim.slot = p.slot;
            let hit = crate::placement::target(&mut world, &p, a.pack.items.belt[p.slot]).unwrap();
            assert_eq!(Some(hit.hit), aim.hit);
            let before = a.progress;
            let out = life.act_from(&mut world, &mut a, aim, true, None, Some(&p));
            assert_eq!(
                out.changed,
                (time == finish).then_some(CELL),
                "{case}/{time}"
            );
            if time != finish {
                assert_eq!(
                    a.progress < before,
                    time == 10 && finish == 159,
                    "{case}/{time}"
                );
            }
        }
        assert_eq!(observed, Some(count));
        if case == "stream" {
            assert!(a.pack.items.belt[0].unwrap().count >= 15);
        }
        record(
            "mining_pickup",
            case,
            json!({"finish":finish, "count_at_10":observed}),
        );
    }
}

#[test]
fn changing_gauge_strength_cannot_rewind_a_break() {
    let mut w = World::new(55);
    let switch = [16, 116, -16];
    w.set(16, 115, -16, Block::Stone);
    for (tool, ticks) in [
        (0, 24),
        (270, 12),
        (274, 6),
        (257, 4),
        (278, 3),
        (285, 2),
        (279, 24),
    ] {
        let mut runs = 0;
        let mut flips = 0;
        for period in 0..=25 {
            for initial in [false, true] {
                let mut life = Life::default();
                let mut a = Explorer::default();
                a.pack.items.belt[0] = (tool != 0).then(|| Stack::one(tool));
                place(&mut w, Block::Tideglass);
                w.set(16, 116, -16, Block::Lever);
                for p in [CELL, switch] {
                    life.machines
                        .edit(&mut w, p, aim(false).direction, [0, -1, 0]);
                }
                let mut last = Block::Tideglass;
                for t in 1..=ticks {
                    life.time = t;
                    if (initial && t == 1) || (period > 0 && t > 1 && (t - 1) % period == 0) {
                        assert!(life.machines.interact(&mut w, switch, t));
                    }
                    life.machines.tick(&mut w, t);
                    let gauge = w.get(15, 116, -16);
                    flips += usize::from(last != gauge);
                    last = gauge;
                    let out = life.act(&mut w, &mut a, aim(false), true, None);
                    assert_eq!(out.changed, (t == ticks).then_some(CELL));
                }
                assert_eq!(a.journal.mined[&123], 1);
                assert_eq!(life.entities.len(), 1);
                assert!(matches!(life.entities[0].body, Body::Drop(s) if s == Stack::one(123)));
                runs += 1;
            }
        }
        assert!(flips > 0);
        record(
            "mining_signal",
            tool,
            json!({"runs": runs, "flips": flips, "ticks": ticks}),
        );
    }
}

#[test]
fn only_an_eligible_harvest_issues_one_collectible_reward() {
    let mut w = World::new(77);
    let silk = enchanted(278, 33, 1);
    for (b, lo, hi) in [
        (Block::CoalOre, 0, 2),
        (Block::IronOre, 0, 0),
        (Block::GoldOre, 0, 0),
        (Block::LapisOre, 2, 5),
        (Block::DiamondOre, 3, 7),
        (Block::EmeraldOre, 3, 7),
        (Block::DeepslateEmeraldOre, 3, 7),
        (Block::EmeraldBlock, 0, 0),
        (Block::CopperOre, 0, 0),
        (Block::DeepslateCopperOre, 0, 0),
        (Block::RedstoneOre, 1, 5),
        (Block::GlowingOre, 1, 5),
        (Block::AncientDebris, 0, 0),
        (Block::DeepslateCoalOre, 0, 2),
        (Block::DeepslateDiamondOre, 3, 7),
        (Block::DeepslateGoldOre, 0, 0),
        (Block::DeepslateIronOre, 0, 0),
        (Block::DeepslateLapisOre, 2, 5),
        (Block::DeepslateRedstoneOre, 1, 5),
        (Block::DeepslateGlowingOre, 1, 5),
        (Block::NetherGoldOre, 0, 1),
        (Block::Spawner, 15, 43),
    ] {
        for (kind, held, mode) in [
            ("pick", Some(Stack::one(278)), Mode::Survival),
            ("silk", Some(silk), Mode::Survival),
            ("hand", None, Mode::Survival),
            ("creative", Some(Stack::one(278)), Mode::Creative),
        ] {
            let mut life = Life::default();
            let mut actor = Explorer::default();
            actor.mode = mode;
            actor.pack.items.belt[0] = held;
            place(&mut w, b);
            let mut ticks = 0;
            loop {
                ticks += 1;
                assert!(ticks <= if b == Block::AncientDebris { 3001 } else { 500 });
                life.time += 1;
                let out = life.act(&mut w, &mut actor, aim(false), true, None);
                if out.changed == Some(CELL) {
                    break;
                }
                assert!(life.encounter.view(FEET).rewards.is_empty());
            }
            let mut life: Life =
                serde_json::from_slice(&serde_json::to_vec(&life).unwrap()).unwrap();
            let orbs = life.encounter.view(FEET).rewards.len();
            let mut recipient = Explorer::default();
            let near = [15.5, 116., -15.5];
            life.tick_actor(&mut w, &mut recipient, near, false);
            let xp = (0..=43)
                .find(|&amount| {
                    let mut g = Gear::default();
                    g.gain(amount);
                    (g.levels, g.progress) == (recipient.gear.levels, recipient.gear.progress)
                })
                .expect("bounded XP");
            assert_eq!(orbs, usize::from(xp != 0));
            if kind == "pick" || kind == "silk" && b == Block::Spawner {
                assert!((lo..=hi).contains(&xp), "{b:?} {xp}");
            } else {
                assert_eq!(xp, 0);
            }
            life.tick_actor(&mut w, &mut actor, near, false);
            assert_eq!((actor.gear.levels, actor.gear.progress), (0, 0));
            assert!(life.encounter.view(FEET).rewards.is_empty());
            record(
                "mining_xp",
                format!("{b:?}/{kind}"),
                json!({"xp":xp,"orbs":orbs,"ticks":ticks}),
            );
        }
    }
}
