//! Separate arrivals and shallow-water routes use real follow decisions.
use super::*;

#[test]
fn separate_catch_up_positions_across_clocks_and_group_sizes() {
    let (base, mut w) = arena();
    let (owner, p) = player(44, 20);
    for count in [2, 3, 5] {
        let mut arrivals = 0;
        let mut overlaps = 0;
        for time in 0..128 {
            let mut life = base.clone();
            life.time = time;
            for z in 0..count {
                let id = add(&mut life, Wolf, -21, z);
                life.environment.owner.insert(id, owner.owner);
            }
            life.tick_players(&mut w, [(&owner, &p)]);
            for (i, e) in life.entities.iter().enumerate() {
                if dist(e.at, p.feet) < 9. {
                    arrivals += 1;
                }
                if life.entities[..i]
                    .iter()
                    .any(|other| dist(e.at, other.at) <= 0.75)
                {
                    overlaps += 1;
                }
            }
        }
        assert_eq!(arrivals, count * 128);
        assert_eq!(overlaps, 0);
        record(
            "pet_arrival",
            count,
            json!({"owners":1, "trials":128, "arrivals":arrivals, "overlaps":overlaps}),
        );
    }
}

#[test]
fn regrouping_pets_do_not_share_an_arrival_after_reload() {
    let (mut life, mut w) = arena();
    let (owner, p) = player(44, 20);
    life.time = 4;
    for z in 0..2 {
        let id = add(&mut life, Wolf, -21, z);
        life.environment.owner.insert(id, owner.owner);
    }
    life.tick_players(&mut w, [(&owner, &p)]);
    let mut life: Life = serde_json::from_slice(&serde_json::to_vec(&life).unwrap()).unwrap();
    for _ in 0..40 {
        life.tick_players(&mut w, [(&owner, &p)]);
        let [a, b] = [life.entities[0].at, life.entities[1].at];
        assert!(dist(a, p.feet) < 9. && dist(b, p.feet) < 9.);
        assert!(dist(a, b) > 0.75, "{a:?} {b:?}");
    }
}

fn flooded_lane(w: &mut World) {
    for x in -6..=5 {
        if x < 0 {
            w.set(x, Y - 2, 0, Block::Stone);
            w.set(x, Y - 1, 0, Block::Water);
        }
        for z in [-1, 1] {
            for y in Y..Y + 3 {
                w.set(x, y, z, Block::Stone);
            }
        }
    }
}

#[test]
fn followers_already_in_water_can_reach_a_dry_bank_after_reload() {
    let (base, mut w) = arena();
    flooded_lane(&mut w);
    let (mut owner, p) = player(44, 3);
    for kind in [Wolf, Cow, Sheep, Pig, Chicken, Mooshroom] {
        owner.pack.items.belt[0] = Some(Stack::one(if kind == Pig {
            crate::alchemy::CARROT
        } else if kind == Chicken {
            295
        } else {
            296
        }));
        let mut life = base.clone();
        let id = add(&mut life, kind, -4, 0);
        if kind == Wolf {
            life.environment.owner.insert(id, owner.owner);
        }
        life.entities[0].at[1] -= 0.5;
        let mut arrival = None;
        for tick in 0..110 {
            if tick == 13 {
                life = serde_json::from_slice(&serde_json::to_vec(&life).unwrap()).unwrap();
            }
            life.tick_players(&mut w, [(&owner, &p)]);
            let at = mob(&life, id).at;
            if at[0] >= 0. && at[1] == Y as f32 {
                arrival.get_or_insert(tick + 1);
            }
            assert!(
                terrain::fits(&mut w, Mob::unowned(kind, at, false), at),
                "{kind:?} {at:?}"
            );
        }
        let at = mob(&life, id).at;
        assert!(at[0] >= 0. && at[1] == Y as f32, "{kind:?} {at:?}");
        let food = owner.pack.items.belt[0].unwrap().count;
        assert_eq!(food, 1);
        record(
            "follow_water",
            format!("{kind:?}"),
            json!({
                "entity":expected(kind).0, "bank_tick":arrival,
                "lure_count":food, "owner":life.environment.owner.contains_key(&id)
            }),
        );
    }
}

#[test]
fn swimming_respects_owner_sitting_obstacles_and_gaps() {
    let (mut base, mut w) = arena();
    flooded_lane(&mut w);
    let (owner, p) = player(44, 3);
    let (guest, q) = player(55, 3);
    let id = add(&mut base, Wolf, -4, 0);
    base.environment.owner.insert(id, owner.owner);
    base.entities[0].at[1] -= 0.5;
    let mut life = base.clone();
    for _ in 0..30 {
        life.tick_players(&mut w, [(&guest, &q)]);
    }
    assert_eq!(mob(&life, id).at[0], -3.5);
    life.environment.sitting.insert(id);
    for _ in 0..30 {
        life.tick_players(&mut w, [(&owner, &p)]);
    }
    assert_eq!(mob(&life, id).at[0], -3.5);
    for block in [Block::Stone, Block::Fence, Block::Air] {
        let mut life = base.clone();
        for y in Y - 6..=Y + 2 {
            w.set(
                -2,
                y,
                0,
                if block == Block::Fence && y >= Y {
                    Block::Air
                } else {
                    block
                },
            );
        }
        for _ in 0..100 {
            life.tick_players(&mut w, [(&owner, &p)]);
            let at = mob(&life, id).at;
            assert!(at[0] < -2. && at[1] >= Y as f32 - 1., "{block:?} {at:?}");
        }
    }
}

#[test]
fn a_single_dry_regroup_site_admits_only_one_pet() {
    let (mut life, mut w) = arena();
    let (owner, p) = player(44, 20);
    life.time = 4;
    // Leave only the owner and the two wolves' preferred square.
    for x in 17..=23 {
        for z in -3..=3 {
            if !matches!((x, z), (20, 0) | (19, -2)) {
                for y in Y - 5..Y {
                    w.set(x, y, z, Block::Air);
                }
            }
        }
    }
    for z in 0..2 {
        let id = add(&mut life, Wolf, -21, z);
        life.environment.owner.insert(id, owner.owner);
    }
    life.tick_players(&mut w, [(&owner, &p)]);
    assert_eq!(
        life.entities
            .iter()
            .filter(|e| e.at == point(19, -2))
            .count(),
        1
    );
    assert_eq!(life.entities.iter().filter(|e| e.at[0] < 0.).count(), 1);
}

#[test]
fn swimming_follows_the_lure_only_while_selected() {
    let (mut life, mut w) = arena();
    flooded_lane(&mut w);
    let (mut owner, mut p) = player(44, 3);
    owner.pack.items.belt[1] = Some(Stack::one(296));
    let id = add(&mut life, Cow, -4, 0);
    life.entities[0].at[1] -= 0.5;
    let mut advance = |life: &mut Life, slot, count| {
        p.slot = slot;
        for _ in 0..count {
            life.tick_players(&mut w, [(&owner, &p)]);
        }
        mob(life, id).at[0]
    };
    assert_eq!(advance(&mut life, 0, 20), -3.5);
    assert!(advance(&mut life, 1, 15) > -3.0);
    let stop = advance(&mut life, 0, 8);
    assert_eq!(advance(&mut life, 0, 20), stop);
    assert_ne!(life.brains[&id].plan.goal, Goal::Follow);
}

// A real destination requires both dry footing and overhead cover. Reload
// after the first choice to exercise the stored plan as well as the search.
#[test]
fn nearer_shelter_requires_a_safe_place_to_stand_even_after_a_reload() {
    for kind in [Zombie, Skeleton, Villager] {
        for scenario in ["clear", "flood", "gap", "lost_roof", "lost_floor"] {
            let (mut life, mut w) = arena();
            if kind != Villager {
                life.set_world_time(1000);
            }
            let id = add(&mut life, kind, 0, 0);
            w.set(3, Y + 2, 0, Block::Stone);
            w.set(-1, Y + 2, 0, Block::Stone);
            match scenario {
                "flood" => {
                    // Plates keep the nearer roof flooded without blocking
                    // the path or flooding the second shelter across x=0.
                    for (x, z) in [(-2, 0), (0, 0), (-1, -1), (-1, 1)] {
                        w.set(x, Y, z, Block::StonePlate);
                    }
                    w.set(-1, Y, 0, Block::Water);
                }
                "gap" => {
                    w.set(-1, Y - 1, 0, Block::Air);
                }
                _ => {}
            }
            let (mut viewer, p) = player(42, -12);
            viewer.mode = Mode::Creative;
            life.tick_players(&mut w, [(&viewer, &p)]);
            let first = cell(life.brains[&id].plan.destination);
            let mut sought_cover = life.brains[&id].plan.goal == Goal::Shelter;
            if kind != Zombie {
                let initially_safe = !matches!(scenario, "flood" | "gap");
                assert_eq!(
                    first,
                    [if initially_safe { -1 } else { 3 }, Y, 0],
                    "{kind:?} {scenario}"
                );
            }
            match scenario {
                "lost_roof" => {
                    w.set(-1, Y + 2, 0, Block::Air);
                }
                "lost_floor" => {
                    w.set(-1, Y - 1, 0, Block::Air);
                }
                _ => {}
            }
            let mut life: Life =
                serde_json::from_slice(&serde_json::to_vec(&life).unwrap()).unwrap();
            for _ in 1..55 {
                life.tick_players(&mut w, [(&viewer, &p)]);
                sought_cover |= life.brains[&id].plan.goal == Goal::Shelter;
            }
            if scenario == "flood" {
                assert_eq!(w.get(-1, Y, 0), Block::Water);
                assert_eq!(w.get(3, Y, 0), Block::Air);
            }
            // A zombie can wander under a roof without choosing it as a goal.
            if kind == Zombie {
                assert!(!sought_cover, "{scenario}");
                record(
                    "shelter",
                    format!("{kind:?}/{scenario}"),
                    json!({
                        "entity":expected(kind).0, "day":life.world_time() < 12_000,
                        "sought_cover":sought_cover
                    }),
                );
                continue;
            }
            let [x, y, z] = cell(mob(&life, id).at);
            assert_eq!(
                [x, y, z],
                [if scenario == "clear" { -1 } else { 3 }, Y, 0],
                "{kind:?} {scenario}"
            );
            let dry = !w.get(x, y, z).is_fluid() && w.get(x, y - 1, z).is_solid();
            let covered = w.get(x, y + 2, z).is_solid();
            assert!(dry && covered);
            record(
                "shelter",
                format!("{kind:?}/{scenario}"),
                json!({
                    "entity":expected(kind).0, "day":life.world_time() < 12_000,
                    "first_x":first[0],"final_x":x,"dry":dry,"covered":covered
                }),
            );
        }
    }
}
