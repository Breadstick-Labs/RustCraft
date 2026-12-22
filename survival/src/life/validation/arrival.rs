//! Re-enter edited terrain with both the world and its station state restored.
use super::*;
use crate::travel::Travel;
use Block::*;
use rustcraft_voxel::{
    player::{Player, standing_on},
    portals,
    realms::END_ARRIVAL,
};

fn resume(w: &mut World, life: &mut Life) {
    let mut bytes = Vec::new();
    w.snapshot().write_to(&mut bytes).unwrap();
    *w = World::from_bytes(&bytes).unwrap();
    *life = reload(life);
}

fn stash(w: &mut World, life: &mut Life, pos: Cell, block: Block) {
    life.change(w, pos, block);
    if block == Chest {
        assert!(life.open_storage(w, pos));
        *life.storage_slot(pos, 0).unwrap() = Some(Stack::one(264));
    }
    if block == Furnace {
        life.forge(pos).output = Some(Stack::one(264));
    }
}

fn confirm(w: &mut World, life: &Life, pos: Cell, block: Block) {
    assert_eq!(at(w, pos), block);
    if block == Chest {
        assert_eq!(life.chest_view(pos).unwrap()[0], Some(Stack::one(264)));
    } else if block == Furnace {
        assert_eq!(life.furnace_at(pos).unwrap().output, Some(Stack::one(264)));
    }
    assert!(
        life.entities
            .iter()
            .all(|e| !matches!(e.body, Body::Drop(_)))
    );
}

#[test]
fn repaired_floor_or_clear_exit_survives_a_second_visit() {
    let [x, y, z] = END_ARRIVAL;
    for case in [
        "intact",
        "hole",
        "missing",
        "chest",
        "furnace",
        "column",
        "covered",
        "water",
        "fire",
        "low_ceiling",
    ] {
        let (mut w, mut life) = (World::with_generator(29, Generator::End), Life::default());
        let travel = Travel {
            dest: Dimension::End,
            from: [0, 65, 0],
            return_home: false,
        };
        let mut actor = Explorer::default();
        actor.journey.teleported(Dimension::End);
        assert_eq!(life.arrive(&mut w, &mut actor, travel), [100.5, 50., 0.5]);
        for i in x - 2..=x + 2 {
            for j in z - 2..=z + 2 {
                if case == "missing" || (case == "hole" && (i, j) == (x, z)) {
                    life.change(&mut w, [i, y - 1, j], Air);
                }
                if case == "covered" {
                    for dy in 0..4 {
                        life.change(&mut w, [i, y + dy, j], Stone);
                    }
                }
            }
        }
        match case {
            "chest" => stash(&mut w, &mut life, [x, y, z], Chest),
            "furnace" => stash(&mut w, &mut life, [x, y, z], Furnace),
            "column" => {
                for dy in 0..4 {
                    life.change(&mut w, [x, y + dy, z], Stone);
                }
            }
            "water" | "fire" => {
                life.change(
                    &mut w,
                    [x, y, z],
                    if case == "water" { Water } else { Fire },
                );
            }
            "low_ceiling" => {
                life.change(&mut w, [x, y + 1, z], Stone);
            }
            _ => (),
        }
        life.take_changes();
        let obstacle = w.get(x, y, z);
        resume(&mut w, &mut life);
        let pos = life.arrive(&mut w, &mut actor, travel);
        let [u, v, k] = cell(pos);
        assert_eq!(
            standing_on(&mut w, [u, v - 1, k]),
            Some(pos),
            "{case} at {pos:?}"
        );
        let changed = life.take_changes();
        assert!(changed.iter().all(|&p| at(&mut w, p) == Obsidian));
        let mut floor = 0;
        for i in x - 2..=x + 2 {
            for j in z - 2..=z + 2 {
                floor += usize::from(w.get(i, y - 1, j) == Obsidian);
            }
        }
        assert_eq!(floor, 25);
        if matches!(case, "hole" | "missing" | "intact") {
            assert_eq!(pos, [100.5, 50., 0.5]);
            assert_eq!(
                changed.len(),
                match case {
                    "hole" => 1,
                    "missing" => 25,
                    _ => 0,
                }
            );
        }
        confirm(&mut w, &life, END_ARRIVAL, obstacle);
        resume(&mut w, &mut life);
        let again = life.arrive(&mut w, &mut actor, travel);
        assert_eq!(pos, again);
        assert!(life.take_changes().is_empty());
        let mut player = Player::new(w.seed());
        player.relocate(pos);
        for _ in 0..160 {
            life.tick(&mut w, &[player.feet]);
            player.step(&mut w, Default::default(), false, 0.05);
            life.tick_actor(&mut w, &mut actor, player.feet, false);
        }
        assert_eq!(actor.vitals.health, 20, "{case}");
        assert!(player.grounded(), "{case}");
        assert_eq!(pos, player.feet, "{case}");
        record(
            "arrival",
            case,
            json!({"floor":floor,"changes":changed.len(),"feet":pos,"health":actor.vitals.health,"grounded":player.grounded()}),
        );
    }
}

#[test]
fn a_new_gate_checks_both_landings_and_does_not_erase_a_station_or_build() {
    for dest in [Dimension::Overworld, Dimension::Nether] {
        for block in [Chest, Furnace, Bedrock, Planks, Obsidian, Air] {
            for delta in [0, 128, 129] {
                let (mut w, mut life) = (
                    World::with_generator(115, dest.generator()),
                    Life::default(),
                );
                let mut actor = Explorer::default();
                let from = [-9, 75, 9];
                let [x, y, z] = portals::scale_nether(from, dest == Dimension::Nether);
                let target = [x + 1, y, z + 1];
                for i in x - 1..=x + 2 {
                    for j in z - 1..=z + 1 {
                        for h in y - 1..=y + 3 {
                            w.set(i, h, j, if h < y { Stone } else { Air });
                        }
                    }
                }
                if delta != 0 {
                    life.gates
                        .push(portals::build_gate(&mut w, [x + delta, y, z]));
                }
                stash(&mut w, &mut life, target, block);
                life.take_changes();
                let travel = Travel {
                    dest,
                    from,
                    return_home: false,
                };
                let feet = life.arrive(&mut w, &mut actor, travel);
                let gate = cell(feet);
                assert_eq!(at(&mut w, gate), NetherPortal);
                assert_eq!(at(&mut w, [gate[0], gate[1] - 1, gate[2]]), Obsidian);
                assert_eq!(gate == [x + 128, y, z], delta == 128);
                if block != Air {
                    confirm(&mut w, &life, target, block);
                }
                let changes = life.take_changes();
                assert_eq!(changes.is_empty(), delta == 128);
                resume(&mut w, &mut life);
                assert_eq!(life.arrive(&mut w, &mut actor, travel), feet);
                assert!(life.take_changes().is_empty());
                if block != Air {
                    confirm(&mut w, &life, target, block);
                }
                record(
                    "gate_site",
                    format!("{dest:?}/{block:?}/{delta}"),
                    json!({
                        "chosen":gate,"reused":delta!=0 && gate==[x+delta,y,z],
                        "retained":at(&mut w,target)==block,"changes":changes.len(),"restored":true
                    }),
                );
            }
        }
    }
}

#[test]
fn a_breached_gate_loses_its_field_and_a_charging_traveler_stays_put() {
    for axis in ["x", "z"] {
        for breach in 0..=6 {
            let (mut w, mut life) = (World::new(77), Life::default());
            let mut actor = Explorer::default();
            actor.pack.items.belt[0] = Some(Stack::one(259));
            let here = |u, v| {
                if axis == "x" {
                    [15 + u, 116 + v, -16]
                } else {
                    [15, 116 + v, -16 + u]
                }
            };
            for i in -1..=2 {
                for j in -1..=3 {
                    let [x, y, z] = here(i, j);
                    w.set(
                        x,
                        y,
                        z,
                        if i == -1 || i == 2 || j == -1 || j == 3 {
                            Obsidian
                        } else {
                            Air
                        },
                    );
                }
            }
            let field: Vec<_> = (0..6).map(|i| here(i % 2, i / 2)).collect();
            let aim = Aim {
                feet: center(here(0, 1)),
                hit: Some((here(0, -1), here(0, 0))),
                can_place: true,
                ..AIM
            };
            life.act(&mut w, &mut actor, aim, false, Some(Command::Use));
            assert_eq!(life.gates, [here(0, 0)]);
            let edits = life.take_changes();
            assert_eq!(edits.len(), 6);
            assert!(
                field
                    .iter()
                    .all(|p| edits.contains(p) && at(&mut w, *p) == NetherPortal)
            );
            assert!(life.change(&mut w, here(-1, 3), Air));
            assert_eq!(life.gates.len(), 1);
            let pos = center(field[(breach + 1) % 6]);
            for _ in 0..79 {
                assert!(actor.journey.contact(&mut w, pos).is_none());
            }
            let intact_travel = reload(&actor).journey.contact(&mut w, pos).unwrap();
            assert_eq!(intact_travel.dest, Dimension::Nether);
            resume(&mut w, &mut life);
            let broken = if breach == 6 {
                here(-1, 1)
            } else {
                field[breach]
            };
            assert!(life.change(&mut w, broken, Air));
            assert!(life.gates.is_empty());
            let remaining = field
                .iter()
                .filter(|&&p| at(&mut w, p) == NetherPortal)
                .count();
            assert_eq!(remaining, 0);
            resume(&mut w, &mut life);
            let traveled = actor.journey.contact(&mut w, pos).is_some();
            assert!(!traveled);
            record(
                "gate_break",
                format!("{axis}/{breach}"),
                json!({"published":edits.len(),"remaining":remaining,"traveled":traveled,"registered":life.gates.len()}),
            );
        }
    }
}

#[test]
fn untracked_damage_in_an_old_world_cannot_steal_traffic_from_a_live_gate() {
    let (mut w, mut life) = (
        World::with_generator(22, Generator::Nether),
        Life::default(),
    );
    let a = portals::build_gate(&mut w, [0, 90, 0]);
    let b = portals::build_gate(&mut w, [10, 90, 0]);
    life.gates.extend([a, b]);
    // A legacy write missed the normal block-change path.
    w.set(1, 90, 0, Chest);
    resume(&mut w, &mut life);
    let mut actor = Explorer::default();
    actor.journey.teleported(Dimension::Nether);
    for _ in 0..100 {
        assert!(actor.journey.contact(&mut w, center(a)).is_none());
    }
    let feet = life.arrive(
        &mut w,
        &mut actor,
        Travel {
            dest: Dimension::Nether,
            from: a,
            return_home: false,
        },
    );
    assert_eq!(cell(feet), b);
    assert_eq!(life.gates, [b]);
    assert_eq!(at(&mut w, [1, 90, 0]), Chest);
    assert_eq!(life.take_changes().len(), 5);
    for dx in 0..2 {
        for dy in 0..3 {
            assert_ne!(w.get(dx, 90 + dy, 0), NetherPortal);
            assert_eq!(w.get(10 + dx, 90 + dy, 0), NetherPortal);
        }
    }
}

#[test]
fn a_missing_bed_returns_to_safe_ground_without_emptying_a_station() {
    for generator in [
        Generator::Uplands,
        Generator::UplandsWilderness,
        Generator::EmeraldHighlands,
        Generator::EmeraldHighlandsWilderness,
        Generator::MasonVillages,
        Generator::Woodlands,
        Generator::WoodlandsWilderness,
        Generator::Quarry,
        Generator::QuarryWilderness,
        Generator::Bamboo,
        Generator::BambooWilderness,
        Generator::LushCaves,
        Generator::LushCavesWilderness,
        Generator::Reefs,
        Generator::ReefsWilderness,
        Generator::Apiaries,
        Generator::ApiariesWilderness,
    ] {
        let mut w = World::with_generator(77, generator);
        let mut life = Life::default();
        let [x, y, z] = generator.spawn(w.seed());
        let mut actor = Explorer::default();
        let old_bed = [x + 6, y, z];
        w.set(x + 6, y, z, Air);
        actor.bed = Some(old_bed);
        actor.pack.items.belt[0] = Some(Stack::one(388));
        for dx in -3..=3 {
            for dz in -3..=3 {
                w.set(x + dx, y - 1, z + dz, Stone);
                for dy in 0..=3 {
                    w.set(x + dx, y + dy, z + dz, Air);
                }
            }
        }
        stash(&mut w, &mut life, [x, y, z], Chest);
        w.set(x, y + 1, z, Stone);
        let trip = Travel {
            dest: Dimension::Overworld,
            from: [0, 60, 0],
            return_home: true,
        };
        let landed = life.arrive(&mut w, &mut actor, trip);
        assert!(actor.bed.is_none());
        assert_ne!(landed, Player::in_world(&w).feet);
        assert_eq!(actor.pack.items.belt[0], Some(Stack::one(388)));
        confirm(&mut w, &life, [x, y, z], Chest);
        resume(&mut w, &mut life);
        assert_eq!(actor.home_position(&mut w), landed);
        confirm(&mut w, &life, [x, y, z], Chest);
        record(
            "return_spawn",
            format!("{generator:?}"),
            json!({"missing_bed":old_bed,"origin":[x,y,z],"spawn":landed,"station_item":life.chest_view([x,y,z]).unwrap()[0].unwrap().id,"held":actor.pack.items.belt[0].unwrap().id}),
        );
    }
}

#[test]
fn resuming_a_throw_and_returning_to_a_parked_layer_are_distinct() {
    let mut w = World::new(77);
    let mut life = Life::default();
    let mut actor = Explorer {
        owner: 7,
        ..Default::default()
    };
    let mine = life.throw_item(AIM.feet, AIM.direction, 368, Some(actor.owner));
    let theirs = life.throw_item(AIM.feet, AIM.direction, 368, Some(8));
    let egg = life.throw_item(AIM.feet, AIM.direction, 344, Some(actor.owner));
    let impact = [8.5, 116., 0.5];
    life.arrivals.insert(actor.owner, impact);
    life.arrivals.insert(8, impact);
    resume(&mut w, &mut life);
    let mut same = life.clone();
    let mut same_actor = actor.clone();
    let out = same.act(&mut w, &mut same_actor, AIM, false, None);
    assert_eq!(out.teleport, Some(impact));
    assert_eq!(same_actor.vitals.health, 15);
    assert_eq!(same.throwers[&mine], actor.owner);
    life.arrive(
        &mut w,
        &mut actor,
        Travel {
            dest: Dimension::Overworld,
            from: [0, 80, 0],
            return_home: true,
        },
    );
    assert!(!life.arrivals.contains_key(&actor.owner));
    assert!(!life.throwers.contains_key(&mine));
    assert_eq!(life.arrivals[&8], impact);
    assert_eq!(life.throwers[&theirs], 8);
    assert_eq!(life.throwers[&egg], actor.owner);
    let back = life.act(&mut w, &mut actor, AIM, false, None);
    assert!(back.teleport.is_none());
    assert_eq!(actor.vitals.health, 20);
    for (name, state, visitor, result) in [
        ("same-layer", &same, &same_actor, out),
        ("new-visit", &life, &actor, back),
    ] {
        record(
            "return_throw",
            name,
            json!({
                "teleport":result.teleport,"health":visitor.vitals.health,
                "pending":state.throwers.contains_key(&mine),"other_owner":state.throwers[&theirs],
                "other_arrival":state.arrivals[&8],"egg_owner":state.throwers[&egg]
            }),
        );
    }
}
