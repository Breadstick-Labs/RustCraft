use super::*;
use rustcraft_voxel::{ChunkPos, Column, climate::Habitat};

const PAD: Cell = [-4144, 116, -4080];

pub(super) fn desert() -> World {
    let mut w = World::with_generator(7, Generator::CopperVeins);
    let [a, _, b] = PAD;
    assert_eq!(w.habitat(a, 116, b), Habitat::Desert);
    let q = ChunkPos::at(a, b);
    for x in q.x - 2..=q.x + 2 {
        for z in q.z - 2..=q.z + 2 {
            w.install(ChunkPos { x, z }, Column::empty_for(w.generator()));
        }
    }
    for x in a - 16..a + 16 {
        for z in b - 16..b + 16 {
            w.set(x, 115, z, Block::Sand);
        }
    }
    w
}

pub(super) fn pack(w: &mut World, roll: u64) -> Life {
    let mut life = Life::default();
    life.set_world_time(18_000);
    let site = PAD;
    assert!(life.try_group(w, site, Husk, roll));
    assert!(
        life.valid_horses(),
        "{roll} {:?} {:?}",
        life.entities,
        life.jockeys
    );
    life.rules.spawn_monsters = false;
    life.rules.spawn_animals = false;
    load(&life)
}

#[test]
fn each_eligible_desert_husk_can_arrive_with_both_seats_taken() {
    let mut w = desert();
    // Four members per pack. In the last pack two separate draws succeed.
    for (roll, pairs, child) in [
        (413, 0, false),
        (424, 1, false),
        (27_711, 1, true),
        (22_032, 2, false),
    ] {
        let l = pack(&mut w, roll);
        assert_eq!(l.jockeys.len(), 2 * pairs, "roll {roll} {:?}", l.entities);
        assert_eq!(
            l.entities.len(),
            4 + 2 * pairs,
            "roll {roll} {:?}",
            l.entities
        );
        for &[front, rear] in l.jockeys.as_chunks::<2>().0 {
            assert_eq!(front.mount, rear.mount);
            let m = unique(&l.entities, front.mount).unwrap();
            assert!(matches!(m.body, Body::Creature(CamelHusk)));
            let a = unique(&l.entities, front.rider).unwrap();
            let b = unique(&l.entities, rear.rider).unwrap();
            assert_eq!(l.jockey_vehicle(a), Some(CamelHusk));
            assert_eq!(l.jockey_vehicle(b), Some(CamelHusk));
            assert_eq!(matches!(a.body, Body::Young(Husk)), child);
            assert_eq!(a.weapon(), Weapon::IronSpear);
            assert_eq!(b.weapon(), Weapon::Bow);
            assert_eq!(l.jockey_on(m.id), Some(a.id));
            assert_eq!(a.at[1], m.at[1] + if child { 1.8125 } else { 1.3 });
            assert_eq!(b.at[1], m.at[1] + 1.3);
            assert!((dist(a.at, b.at).sqrt() - if child { 1.305 } else { 1.2 }).abs() < 0.01);
        }
    }
}

#[test]
fn spear_unseats_only_the_struck_rider_and_promotes_the_archer_before_save() {
    let mut w = desert();
    let first = pack(&mut w, 424);
    let [front, rear] = first.jockeys[..] else {
        panic!("missing camel")
    };
    for victim in [front.rider, rear.rider, front.mount] {
        let mut l = load(&first);
        l.unseat_creature(victim);
        let l = load(&l);
        assert_eq!(l.jockeys.len(), if victim == front.mount { 2 } else { 1 });
        let driver = if victim == front.rider {
            rear.rider
        } else {
            front.rider
        };
        assert_eq!(l.jockey_on(front.mount), Some(driver));
        assert_eq!(at(&l, driver), at(&first, front.rider));
        assert!(unique(&l.entities, victim).is_some());
    }
}

#[test]
fn death_promotes_the_archer_releases_both_or_leaves_a_passive_mount() {
    let mut w = desert();
    let first = pack(&mut w, 424);
    let [front, rear] = first.jockeys[..] else {
        panic!("missing camel")
    };
    let m = front.mount;
    for deaths in [[front.rider, rear.rider], [rear.rider, front.rider], [m, 0]] {
        let mut l = load(&first);
        for id in deaths {
            if id == 0 {
                break;
            }
            let e = l
                .entities
                .remove(l.entities.iter().position(|e| e.id == id).unwrap());
            l.finish_creature(&mut w, e, 0);
            l = load(&l);
            if id == deaths[0] && id != m {
                let remaining = deaths[1];
                assert_eq!(l.jockey_on(m), Some(remaining));
                assert_eq!(at(&l, remaining), at(&first, front.rider));
            } else {
                assert!(l.jockeys.is_empty());
            }
        }
    }
    let mut l = load(&first);
    l.rules.difficulty = Difficulty::Peaceful;
    l.tick(&mut w, &[at(&first, m)]);
    let l = load(&l);
    assert!(l.jockeys.is_empty());
    assert!(unique(&l.entities, m).is_some());
}

#[test]
fn failed_draw_or_clearance_leaves_the_original_husk_and_gear() {
    let mut w = pen();
    for (slot, fits) in [(999, true), (1000, false)] {
        let seed = (0..)
            .find(|&d| mix(d ^ 0x562) % 10_000 == slot && !loadout::young_undead(d))
            .unwrap();
        for trial in ["space", "ceiling", "rear", "full", "player", "peaceful"] {
            let mut l = Life::default();
            let p = super::SITE;
            if trial == "full" {
                for _ in 0..254 {
                    l.entity([32., 109., 32.], Body::Creature(Chicken), 4);
                }
            }
            if trial == "peaceful" {
                l.rules.difficulty = Difficulty::Peaceful;
                assert!(l.may_spawn(CamelHusk));
                assert!(!l.may_spawn(Parched));
            }
            if trial == "player" {
                l.growth_players.push(above(p, 2.4));
            }
            l.admit_natural(&w, p, Husk, seed);
            let before = l.next_id;
            let kit = unique(&l.entities, before).unwrap().kit;
            assert!(l.jockeys.is_empty());
            let obstruct = match trial {
                "ceiling" => Some([6, 111, 6]),
                "rear" => Some([6, 112, 5]),
                _ => None,
            };
            if let Some([x, y, z]) = obstruct {
                w.set(x, y, z, Block::Stone);
            }
            l.try_camel_jockey(&mut w, seed);
            if let Some([x, y, z]) = obstruct {
                w.set(x, y, z, Block::Air);
            }
            if fits && trial == "space" {
                assert_eq!(l.jockeys.len(), 2);
            } else {
                assert!(l.jockeys.is_empty(), "{slot} {trial}");
                assert_eq!(l.next_id, before);
                assert_eq!(at(&l, before), p);
                assert_eq!(unique(&l.entities, before).unwrap().kit, kit);
            }
        }
    }
}

#[test]
fn camel_seats_reject_wrong_order_equipment_positions_and_overbooking() {
    let mut w = desert();
    let first = pack(&mut w, 424);
    let [front, rear] = first.jockeys[..] else {
        panic!()
    };
    for fault in 0..7 {
        let mut l = load(&first);
        let e = l.entities.iter_mut().find(|e| e.id == rear.rider).unwrap();
        match fault {
            0 => l.jockeys.reverse(),
            1 => l.jockeys.push(rear),
            2 => l.jockeys[0] = rear,
            3 => e.kit = e.kit.with_weapon(Weapon::IronSpear),
            4 => e.at[2] += 0.01,
            5 => l.jockeys[1] = front,
            _ => l.jockeys = vec![rear],
        }
        assert!(!l.valid_horses(), "{fault}");
    }
    let mut cropped = first.resident_views();
    cropped.retain(|e| e.id != front.rider);
    let view = first.horse_view(at(&first, front.mount), &cropped, &Explorer::default(), []);
    assert!(view.jockeys.is_empty());
    assert!(view.valid(&cropped, &Explorer::default(), 0));
}

#[test]
fn a_mounted_spear_and_promoted_archer_can_both_reach_a_player() {
    let mut w = desert();
    for (roll, archer) in [(424, false), (27_711, false), (424, true)] {
        let mut l = pack(&mut w, roll);
        let [front, rear] = l.jockeys[..] else {
            panic!()
        };
        let keep = if archer { rear } else { front };
        l.entities.retain(|e| keep.contains(e.id));
        l.sync_jockeys();
        l.entities.reverse();
        l = load(&l);
        let [x, y, z] = at(&l, front.mount);
        let mut p = Player::in_world(&w);
        p.feet = [x, y, z + 7.];
        let mut a = Explorer {
            owner: 29,
            ..Default::default()
        };
        a.vitals.food = 15;
        for i in 0..200 {
            if i == 12 {
                l = load(&l);
            }
            l.tick_players(&mut w, [(&a, &p)]);
            assert!(keep.linked(&l.entities));
            l.tick_actor(&mut w, &mut a, p.feet, false);
            if a.vitals.health < 20 {
                break;
            }
        }
        assert!(
            a.vitals.health < 20,
            "{roll} {archer} {:?} {:?}",
            at(&l, front.mount),
            p.feet
        );
    }
}

fn use_camel(
    l: &mut Life,
    w: &mut World,
    a: &mut Explorer,
    mount: u64,
    hand: Option<u16>,
) -> Option<Point> {
    let [x, y, z] = at(l, mount);
    let target = Aim {
        feet: [x, y, z + 3.],
        direction: [0., -0.12, -0.99],
        slot: 0,
        hit: None,
        can_place: false,
    };
    a.pack.items.belt[0] = hand.map(Stack::one);
    let index = l.entities.iter().position(|e| e.id == mount).unwrap();
    l.horse_use(w, a, target, index, None).unwrap().teleport
}

#[test]
fn two_monsters_allow_tack_but_no_third_rider() {
    let mut w = desert();
    let mut l = pack(&mut w, 424);
    let mount = l.jockeys[0].mount;
    let mut a = Explorer::default();
    assert_eq!(use_camel(&mut l, &mut w, &mut a, mount, Some(329)), None);
    assert!(a.pack.items.belt[0].is_none());
    for hand in [None, Some(359)] {
        assert_eq!(use_camel(&mut l, &mut w, &mut a, mount, hand), None);
        assert!(a.mount.is_none());
        assert_eq!(a.pack.items.belt[0], hand.map(Stack::one));
    }
    assert_eq!(l.horse_tack(mount).unwrap().saddle, Some(Stack::one(329)));
    let mut forged = load(&l);
    assert!(forged.horses.get_mut(&mount).unwrap().board(
        CamelHusk,
        a.owner,
        forged.time,
        false,
        mount
    ));
    assert!(!forged.valid_horses());
}

#[test]
fn the_rear_spearman_cannot_eject_a_driver_during_a_turn() {
    let mut w = desert();
    let mut l = pack(&mut w, 424);
    let j = l.jockeys[0];
    l.entities.retain(|e| j.contains(e.id));
    l.sync_jockeys();
    let mut a = Explorer {
        owner: 11,
        ..Default::default()
    };
    use_camel(&mut l, &mut w, &mut a, j.mount, Some(329));
    let mut p = Player::in_world(&w);
    p.relocate(use_camel(&mut l, &mut w, &mut a, j.mount, None).unwrap());
    for t in 0..16 {
        p.yaw = t as f32 * 0.67;
        l.control_horse(&a, &p, Some(([0., 1.], false)));
        l.tick_players(&mut w, [(&a, &p)]);
        l.tick_avatar(&mut w, &mut a, &mut p, false);
        let out = l.act(
            &mut w,
            &mut a,
            Aim {
                feet: p.feet,
                slot: 0,
                direction: [0., 0., -1.],
                hit: None,
                can_place: false,
            },
            false,
            None,
        );
        if let Some(pos) = out.teleport {
            p.relocate(pos);
        }
        assert_eq!(a.mount, Some(crate::life::Ride::Horse(j.mount)));
        assert!(l.valid_horses());
    }
}

#[test]
fn player_takes_front_seat_and_releases_it_to_the_lone_hostile() {
    use crate::life::Ride;
    let mut w = desert();
    for (roll, which, height) in [(424, 0, 1.3), (27_711, 0, 1.8125), (424, 1, 1.3)] {
        for saddle in [false, true] {
            let mut l = pack(&mut w, roll);
            let j = l.jockeys[which];
            l.entities.retain(|e| j.contains(e.id));
            l.sync_jockeys();
            l = load(&l);
            let mut a = Explorer {
                owner: 28,
                ..Default::default()
            };
            let mut b = Explorer {
                owner: 29,
                ..Default::default()
            };
            let m = j.mount;
            let [x, y, z] = at(&l, m);
            if saddle {
                use_camel(&mut l, &mut w, &mut a, m, Some(329));
                assert!(a.pack.items.belt[0].is_none());
            }
            if height == 1.3 {
                let [i, h, k] = cell([x, y + 3., z - 0.7]);
                w.set(i, h, k, Block::Stone);
                assert!(use_camel(&mut l, &mut w, &mut a, m, None).is_none());
                assert!(a.mount.is_none());
                assert_eq!(at(&l, j.rider), [x, y + height, z + 0.5]);
                w.set(i, h, k, Block::Air);
            }
            assert_eq!(
                use_camel(&mut l, &mut w, &mut a, m, None),
                Some([x, y + 1.4, z + 0.5])
            );
            assert_eq!(a.mount, Some(Ride::Horse(m)));
            assert_eq!(at(&l, j.rider), [x, y + height, z - 0.7]);
            l = load(&l);
            assert!(use_camel(&mut l, &mut w, &mut b, m, None).is_none());
            assert!(b.mount.is_none());
            for (viewer, peer, driver) in [(&a, &b, 0), (&b, &a, 1)] {
                let view = l.horse_view([x, y, z], &l.resident_views(), viewer, [peer]);
                assert!(view.valid(&l.resident_views(), viewer, 1));
                assert_eq!(view.animal(m).unwrap().rider, Some(driver));
                assert_eq!(view.jockeys, [j]);
                assert!(view.passenger(m).is_none());
            }
            let cropped = l.horse_view([x, y, z], &l.resident_views(), &b, []);
            assert!(cropped.jockeys.is_empty() && cropped.valid(&l.resident_views(), &b, 0));
            let mut shifted = load(&l);
            shifted
                .entities
                .iter_mut()
                .find(|e| e.id == j.rider)
                .unwrap()
                .at = [x + 0.7, y + height, z];
            assert!(!shifted.valid_horses());
            let mut forged = load(&l);
            assert!(forged.horses.get_mut(&m).unwrap().board(
                CamelHusk,
                b.owner,
                forged.time,
                false,
                m
            ));
            assert!(!forged.valid_horses());
            let mut p = Player::in_world(&w);
            p.feet = l.camel_seat(&a).unwrap();
            p.yaw = std::f32::consts::FRAC_PI_2;
            for _ in 0..3 {
                l.control_horse(&a, &p, Some(([0., 1.], false)));
                l.tick_players(&mut w, [(&a, &p)]);
                p.feet = l.follow_horse(m, a.owner).unwrap();
                l = load(&l);
            }
            let q = at(&l, m);
            let r = at(&l, j.rider);
            let view = l.horse_view(q, &l.resident_views(), &b, [&a]);
            assert!(view.valid(&l.resident_views(), &b, 1));
            assert_eq!(view.jockeys, [j]);
            assert!((dist(p.feet, r) - (1.2f32.powi(2) + (height - 1.4f32).powi(2))).abs() < 0.005);
            if saddle {
                assert!(q[0] > x && r[0] < q[0] && p.feet[0] > q[0]);
            }
            l.release_ride(a.mount.take().unwrap(), a.owner);
            assert_eq!(at(&l, j.rider), [q[0], q[1] + height, q[2] + 0.5]);
            assert_eq!(load(&l).jockeys, [j]);
        }
    }
}

#[test]
fn mixed_camel_keeps_the_promotion_clear_on_exit_unseat_and_expiry() {
    promotion(false);
}

#[test]
fn mixed_camel_rechecks_the_front_after_a_visitor_places_stone() {
    promotion(true);
}

fn promotion(placement: bool) {
    let mut w = World::with_generator(7, Generator::Void);
    for x in 0..16 {
        for z in 0..16 {
            w.set(x, 115, z, Block::Stone);
        }
        if !placement && x >= 9 {
            w.set(x, 119, 9, Block::Stone);
        }
    }
    let original = pack(&mut desert(), 424);
    for (which, reverse) in [(0, false), (0, true), (1, false), (1, true)] {
        if placement {
            w.set(9, 119, 9, Block::Air);
            w.set(9, 119, 10, Block::Stone);
            w.set(9, 117, 6, Block::Stone);
        }
        let mut l = load(&original);
        let j = l.jockeys[which];
        l.entities.retain(|e| j.contains(e.id));
        if reverse {
            l.entities.reverse();
        }
        l.entities.iter_mut().find(|e| e.id == j.mount).unwrap().at = [8.5, 116., 8.5];
        l.sync_jockeys();
        let mut driver = Explorer {
            owner: 28,
            ..Default::default()
        };
        let mut p = Player::new(7);
        p.yaw = std::f32::consts::FRAC_PI_2;
        use_camel(&mut l, &mut w, &mut driver, j.mount, Some(329));
        assert!(driver.pack.items.belt[0].is_none());
        p.feet = use_camel(&mut l, &mut w, &mut driver, j.mount, None).unwrap();
        for _ in 0..8 {
            l.control_horse(&driver, &p, Some(([0., 1.], false)));
            l.tick_players(&mut w, [(&driver, &p)]);
            p.feet = l.follow_horse(j.mount, driver.owner).unwrap();
            l = load(&l);
        }
        assert!(at(&l, j.mount)[0] > 8.5);
        // The player is facing +X. After release, the rider regains the
        // canonical +Z seat, under the low edge of the roof if unchecked.
        if placement {
            let mut visitor = Explorer {
                owner: 338,
                ..Default::default()
            };
            visitor.pack.items.belt[0] = Some(Stack::one(1));
            let mut viewer = Player::new(7);
            viewer.relocate([9.5, 118., 6.5]);
            viewer.yaw = std::f32::consts::PI;
            let t = crate::placement::target(&mut w, &viewer, visitor.pack.items.belt[0]).unwrap();
            assert!(t.clear_of(&viewer) && t.clear_of(&p));
            assert_eq!(t.hit, ([9, 119, 10], [9, 119, 9]));
            let aim = Aim {
                feet: viewer.feet,
                direction: viewer.forward().to_array(),
                slot: 0,
                hit: Some(t.hit),
                can_place: true,
            };
            l.act_from(
                &mut w,
                &mut visitor,
                aim,
                false,
                Some(Command::Use),
                Some(&viewer),
            );
            assert!(visitor.pack.items.belt[0].is_none());
            assert_eq!(w.get(9, 119, 9), Block::Stone);
            let mut occupied = load(&l);
            assert!(use_camel(&mut occupied, &mut w, &mut visitor, j.mount, None).is_none());
            assert!(visitor.mount.is_none());
            assert_eq!(occupied.jockey_on(j.mount), Some(j.rider));

            // A temporary obstruction in the empty seat must not pin the
            // two occupied seats in place.
            let mut moving = p;
            for _ in 0..8 {
                occupied.control_horse(&driver, &moving, Some(([0., 1.], false)));
                occupied.tick_players(&mut w, [(&driver, &moving)]);
                moving.feet = occupied.follow_horse(j.mount, driver.owner).unwrap();
                occupied = load(&occupied);
                assert_eq!(occupied.jockey_on(j.mount), Some(j.rider));
            }
            assert!(at(&occupied, j.mount)[0] > 10.8);

            // The only open side of this alcove leads out of the loaded
            // column. Release at the previous safe position instead.
            let mut edge = load(&l);
            let mut cell = World::with_generator(7, Generator::Void);
            for x in 13..16 {
                for z in 13..16 {
                    cell.set(x, 115, z, Block::Stone);
                    if x == 13 || z != 14 {
                        cell.set(x, 119, z, Block::Stone);
                    }
                }
            }
            let center = [15.09, 116., 14.4];
            edge.entities
                .iter_mut()
                .find(|e| e.id == j.mount)
                .unwrap()
                .at = center;
            edge.sync_jockeys();
            let rear = at(&edge, j.rider);
            edge.release_ride_in(&mut cell, driver.mount.unwrap(), driver.owner);
            let edge = load(&edge);
            assert!(edge.jockey_on(j.mount).is_none());
            assert_eq!(at(&edge, j.rider), rear);
            assert_eq!(at(&edge, j.mount), center);
            assert_eq!(cell.loaded_count(), 1);
        }
        for mode in ["exit", "unseat", "timeout", "leave", "death"] {
            let before = w.loaded_count();
            let mut game = load(&l);
            let mut a = driver.clone();
            match mode {
                "exit" => {
                    let aim = Aim {
                        feet: p.feet,
                        slot: 0,
                        direction: [0., 0., -1.],
                        hit: None,
                        can_place: false,
                    };
                    assert!(
                        game.act(&mut w, &mut a, aim, false, Some(Command::Dismount))
                            .teleport
                            .is_some()
                    );
                    assert!(a.mount.is_none());
                }
                "unseat" => game.release_ride_in(&mut w, a.mount.take().unwrap(), a.owner),
                "leave" => game.depart_in(&mut w, &mut a, p.feet),
                "death" => {
                    game.hit_player(&mut a, p.feet, 100, false);
                    assert!(a.mount.is_none());
                    game = load(&game);
                    game.tick(&mut w, &[p.feet]);
                }
                _ => {
                    for _ in 0..6 {
                        game.tick_players(&mut w, [(&a, &p)]);
                        game = load(&game);
                    }
                }
            }
            let game = load(&game);
            assert!(game.horses[&j.mount].rider().is_none(), "{mode}");
            let m = unique(&game.entities, j.mount)
                .unwrap()
                .collision_body()
                .unwrap();
            let r = unique(&game.entities, j.rider)
                .unwrap()
                .collision_body()
                .unwrap();
            if matches!(mode, "exit" | "unseat" | "leave") {
                assert_eq!(m.at, at(&l, j.mount));
                assert_eq!(w.loaded_count(), before);
            }
            if placement {
                assert!(game.jockey_on(j.mount).is_none(), "{mode}");
                assert!(!m.overlaps(r), "{mode} {:?} {:?}", m.at, r.at);
                assert_eq!(r.at[1], 116.);
            } else {
                assert_eq!(r.at, seat_at(m, r, false));
            }
            assert!(
                terrain::fits_read(&mut w, r, r.at, terrain::TerrainRead::Loaded),
                "{mode} {which} {:?}",
                r.at
            );
        }
    }
}

#[test]
fn a_camel_husk_can_only_be_leashed_after_both_hostiles_leave() {
    let mut w = desert();
    let mut life = pack(&mut w, 424);
    let [front, rear] = life.jockeys[..] else {
        panic!("missing camel")
    };
    let [x, y, z] = at(&life, front.mount);
    let aim = Aim {
        feet: [x, y, z + 3.],
        direction: [0., -0.4, -0.9165151],
        hit: None,
        slot: 0,
        can_place: false,
    };
    for remove in [None, Some(front.rider), Some(rear.rider)] {
        if let Some(id) = remove {
            let i = life.entities.iter().position(|e| e.id == id).unwrap();
            let rider = life.entities.remove(i);
            life.finish_creature(&mut w, rider, 0);
        }
        // Use a fresh walker for each case. A lone passenger leaves
        // room to board, after which that rider cannot handle leads.
        let mut life = load(&life);
        let mut actor = Explorer::default();
        actor.pack.items.belt[0] = Some(crate::Stack::one(420));
        let free = life.jockeys.is_empty();
        let target = life.animal_target(&mut w, aim, None).unwrap();
        assert_eq!(life.entities[target].id, front.mount);
        life.act(&mut w, &mut actor, aim, false, Some(Command::Use));
        let life = load(&life);
        assert_eq!(life.leads.iter().any(|link| link.holds(front.mount)), free);
        assert_eq!(actor.pack.items.belt[0].is_none(), free);
        assert!(life.valid_horses());
    }
}
