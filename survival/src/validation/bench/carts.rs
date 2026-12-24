use super::*;

const POS: [i32; 3] = [8, 116, 8];
fn aim(sign: f32) -> Aim {
    Aim {
        feet: [8.5, 114.84, 8.5 - sign * 3.],
        direction: [0., 0., sign],
        slot: 0,
        hit: None,
        can_place: true,
    }
}

fn setup() -> (Life, World) {
    let mut w = World::new(101);
    let mut life = Life::default();
    life.rules.spawn_animals = false;
    life.rules.spawn_monsters = false;
    w.set(8, 115, 8, Block::Stone);
    w.set(8, 116, 8, Block::Rail);
    life.fleet
        .launch(&mut w, VehicleKind::FurnaceCart, POS, aim(1.).direction)
        .unwrap();
    (life, w)
}

// Inspect the state the next host would restore, including direction.
// The public view exposes yaw, which only updates during actual motion.
fn cart(life: &Life) -> (u16, f32) {
    let value = serde_json::to_value(&life.fleet).unwrap();
    let c = &value["crafts"][0];
    (
        c["fuel"].as_u64().unwrap() as u16,
        c["dir"][1].as_f64().unwrap() as f32,
    )
}
fn reload<T: serde::Serialize + serde::de::DeserializeOwned>(s: &T) -> T {
    serde_json::from_slice(&serde_json::to_vec(s).unwrap()).unwrap()
}

fn operator(owner: u64, mode: Mode, meta: u64) -> Explorer {
    let mut a = Explorer::default();
    a.owner = owner;
    a.mode = mode;
    a.pack.items.belt[0] = Some(Stack {
        id: 263,
        meta,
        count: 64,
    });
    a
}

#[test]
fn the_last_whole_charge_is_owned_by_one_player_even_at_a_save_boundary() {
    for meta in [0, 1] {
        for mode in [Mode::Survival, Mode::Creative] {
            for before in [
                0u16, 28399, 28400, 28401, 28800, 29166, 29167, 29168, 32000, 32400, 32767, 32768,
                61200, 61934, 61935, 61936, 64800, 65535,
            ] {
                let (mut life, mut w) = setup();
                if before > 28800 {
                    // An imported cart, possibly above the new limit.
                    // Preserve paid fuel until ordinary use consumes it.
                    let mut saved = serde_json::to_value(&life.fleet).unwrap();
                    saved["crafts"][0]["fuel"] = json!(before);
                    life.fleet = serde_json::from_value(saved).unwrap();
                } else if before > 0 {
                    let mut filler = operator(3, Mode::Survival, meta);
                    for _ in 0..8 {
                        life.act(&mut w, &mut filler, aim(1.), false, Some(Command::Use));
                    }
                    assert_eq!(filler.pack.items.belt[0].unwrap().count, 56);
                    // An isolated rail consumes one powered step without travel.
                    for t in 0..28800 - before {
                        life.fleet
                            .tick(&mut w, &mut life.machines, &[aim(1.).feet], u64::from(t));
                    }
                }
                life = reload(&life);
                assert_eq!(cart(&life), (before, 1.));
                let mut after = before;
                let mut dir = 1.;
                let mut spent = 0;
                let mut accepted = 0;
                for (owner, sign) in [(1, -1.), (2, 1.)] {
                    let mut a = operator(owner, mode, meta);
                    let expected = after.checked_add(3600).filter(|&total| total <= 32000);
                    life.act(&mut w, &mut a, aim(sign), false, Some(Command::Use));
                    if let Some(new) = expected {
                        after = new;
                        dir = sign;
                        accepted += 1;
                    }
                    let debit = u8::from(expected.is_some() && mode == Mode::Survival);
                    assert_eq!(
                        a.pack.items.belt[0],
                        Some(Stack {
                            id: 263,
                            meta,
                            count: 64 - debit
                        })
                    );
                    spent += debit;
                    life = reload(&life);
                    assert_eq!(cart(&life), (after, dir));
                }
                w.set(8, 116, 7, Block::Rail);
                w.set(8, 116, 9, Block::Rail);
                life.tick(&mut w, &[aim(1.).feet]);
                assert_eq!(cart(&life), (after - 1, dir));
                let delta = life.fleet.views().next().unwrap().at[2] - 8.5;
                assert_eq!(delta.signum(), dir);
                record(
                    "cart_charge",
                    format!("{mode:?}/{meta}/{before}"),
                    json!({
                        "before":before,"after":after,"accepted":accepted,"spent":spent,
                        "heading":dir as i32,"next":after-1,"players":2,
                    }),
                );
            }
        }
    }
}

#[test]
fn held_use_never_recharges_twice_or_starts_a_station_behind_a_cart() {
    for mode in [Mode::Survival, Mode::Creative] {
        for meta in [0, 1, 2, u64::MAX] {
            let (mut life, mut w) = setup();
            w.set(8, 116, 7, Block::EnchantingTable);
            let mut a = operator(3, mode, meta);
            let look = Aim {
                hit: Some(([8, 116, 7], [8, 116, 8])),
                ..aim(-1.)
            };
            for command in [Command::Use, Command::RepeatUse, Command::RepeatUse] {
                life.act(&mut w, &mut a, look, false, Some(command));
                assert!(matches!(a.station, Station::Closed));
                assert_eq!(cart(&life).0, if meta < 2 { 3600 } else { 0 });
                assert_eq!(
                    a.pack.items.belt[0].unwrap().count,
                    64 - u8::from(meta < 2 && mode == Mode::Survival)
                );
            }
        }
    }
}

#[test]
fn an_obstructed_cart_or_empty_stack_cannot_spend_coal() {
    let (mut life, mut w) = setup();
    let mut a = operator(1, Mode::Survival, 0);
    w.set(8, 116, 9, Block::Stone);
    let look = Aim {
        hit: Some(([8, 116, 9], [8, 116, 10])),
        ..aim(-1.)
    };
    life.act(&mut w, &mut a, look, false, Some(Command::Use));
    assert_eq!(cart(&life), (0, 1.));
    assert_eq!(a.pack.items.belt[0].unwrap().count, 64);
    w.set(8, 116, 9, Block::Air);
    a.pack.items.belt[0].as_mut().unwrap().count = 0;
    life.act(&mut w, &mut a, aim(-1.), false, Some(Command::Use));
    assert_eq!(cart(&life), (0, 1.));
}

#[test]
fn active_furnace_burns_fuel_off_rail_but_dormant_vehicles_pause() {
    let (mut life, mut w) = setup();
    let mut a = operator(1, Mode::Survival, 1);
    life.act(&mut w, &mut a, aim(-1.), false, Some(Command::Use));
    life.tick(&mut w, &[]);
    assert_eq!(cart(&life), (3600, -1.));
    w.set(8, 116, 8, Block::Air);
    life.tick(&mut w, &[aim(-1.).feet]);
    life = reload(&life);
    assert_eq!(cart(&life), (3599, -1.));
    w.set(8, 116, 8, Block::Rail);
    for t in 1..=3601 {
        life.fleet
            .tick(&mut w, &mut life.machines, &[aim(-1.).feet], t);
        assert_eq!(cart(&life).0, 3599u16.saturating_sub(t as u16));
    }
}

#[test]
fn one_charge_has_a_fixed_range_across_grades_tracks_and_reload() {
    for track in [Block::Rail, Block::PoweredRail, Block::ActiveRail] {
        for direction in ["east", "west", "south", "north"] {
            let (dx, dz) = match direction {
                "east" => (1, 0),
                "west" => (-1, 0),
                "south" => (0, 1),
                _ => (0, -1),
            };
            let mut w = World::new(82);
            let mut life = Life::default();
            // Step up a short hill, down through a valley and back to level.
            let height = |i: i32| {
                100 + match i {
                    40..60 => i - 40,
                    60..80 => 20,
                    80..120 => 100 - i,
                    120..140 => -20,
                    140..160 => i - 160,
                    _ => 0,
                }
            };
            for i in 0..=722 {
                w.set(i * dx, height(i) - 1, i * dz, Block::Stone);
                w.set(i * dx, height(i), i * dz, track);
                w.set(i * dx, height(i) + 1, i * dz, Block::Air);
            }
            let look = [dx as f32, 0., dz as f32];
            let id = life
                .fleet
                .launch(&mut w, VehicleKind::FurnaceCart, [0, 100, 0], look)
                .unwrap();
            assert!(life.fleet.fuel(id, look));
            for t in 1..=3600 {
                let at = life.fleet.views().next().unwrap().at;
                let before_y = at[1];
                life.fleet.tick(&mut w, &mut life.machines, &[at], t);
                let at = life.fleet.views().next().unwrap().at;
                assert!(
                    (at[1] - before_y).abs() <= 0.201,
                    "tick {t} jumped {before_y} -> {}",
                    at[1]
                );
                let distance = (at[0] - 0.5) * look[0] + (at[2] - 0.5) * look[2];
                assert!(
                    (distance - t as f32 / 5.).abs() < 0.03,
                    "{track:?}/{direction} at step {t} reached {distance}"
                );
                if [201, 430, 630, 1800, 3599].contains(&t) {
                    life = reload(&life);
                    assert_eq!(cart(&life).0, 3600 - t as u16);
                }
            }
            let at = life.fleet.views().next().unwrap().at;
            let distance = (at[0] - 0.5) * look[0] + (at[2] - 0.5) * look[2];
            assert_eq!(cart(&life).0, 0);
            record(
                "cart_pace",
                format!("{track:?}/{direction}"),
                json!({"blocks":distance.round() as i32,"ticks":3600,"fuel":cart(&life).0,"resumes":5}),
            );
        }
    }
}

#[test]
fn cart_additions_accept_both_orders_in_a_pocket_or_table() {
    for (part, cart) in [(54, 342), (61, 343), (46, 407), (210, 408)] {
        for i in 0..9 {
            for j in 0..9 {
                if i == j {
                    continue;
                }
                let mut grid = crate::CraftGrid::default();
                grid.slots[i] = Some(Stack::one(328));
                grid.slots[j] = Some(Stack::one(part));
                let product = Some(Stack::one(cart));
                assert_eq!(grid.result(true), product, "{cart} {i} {j}");
                let pocket = [0, 1, 3, 4];
                if pocket.contains(&i) && pocket.contains(&j) {
                    assert_eq!(grid.result(false), product, "{cart} {i} {j}");
                }
            }
        }
    }
}
