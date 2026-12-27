use super::*;
use rustcraft_voxel::vehicles::VehicleKind::{Boat, Cart};

#[test]
fn trapped_cats_require_a_live_nearby_seat_and_a_completed_night() {
    let (base, mut w) = arena();
    let bed = [0, Y, 0];
    w.set(0, Y, 0, Block::BedHeadNorth);
    w.set(0, Y, 1, Block::BedFootNorth);
    for (case, dx, kind, expected) in [
        ("near", 9, Cart, true),
        ("far", -10, Cart, false),
        ("boat", -9, Boat, true),
        ("vertical", -9, Boat, false),
        ("day", -3, Boat, false),
        ("interrupted", -3, Boat, false),
        ("sat", -3, Boat, false),
        ("lost", -3, Boat, false),
        ("unloaded", -3, Boat, false),
        ("other", -3, Boat, false),
        ("dead", -3, Boat, false),
    ] {
        let mut l = base.clone();
        let (mut a, p) = player(82, 1);
        if case == "day" {
            l.set_world_time(6000);
            l.environment.weather = crate::environment::Weather::Thunder;
        }
        let at = if kind == Boat {
            let y = if case == "vertical" { Y + 4 } else { Y - 1 };
            w.set(dx, y, 0, Block::PackedIce);
            [dx, y, 0]
        } else {
            w.set(dx, Y, 0, Block::Rail);
            [dx, Y, 0]
        };
        l.fleet.launch(&mut w, kind, at, [0., 0., 1.]).unwrap();
        let id = add(&mut l, Cat, dx, 0);
        l.entities[0].at = l.fleet.views().next().unwrap().at;
        l.environment
            .owner
            .insert(id, if case == "other" { 99 } else { 82 });
        l.start_rest(
            &mut w,
            &mut a,
            bed,
            Aim {
                feet: p.feet,
                ..aim(0.)
            },
        );
        assert!(a.interaction.resting());
        for t in 1..=REST_TICKS {
            l.tick_players(&mut w, [(&a, &p)]);
            if t == 65 {
                l = reload(&l);
            }
        }
        let ticket = l.passengers[&id];
        assert_eq!(
            l.fleet.rider_position(ticket),
            Some(mob(&l, id).at),
            "{case}"
        );
        let chunk = rustcraft_voxel::ChunkPos { x: -1, z: 0 };
        match case {
            "sat" => {
                l.command_pet(id);
            }
            "lost" => {
                l.fleet.dismount(ticket);
            }
            "unloaded" => w.unload(chunk),
            "dead" => l.entities[0].health = 0,
            "interrupted" => a.vitals.damaged_since_rest = true,
            _ => {}
        }
        l.finish_sleep_tick(&mut w, std::iter::once(&mut a));
        l.finish_sleep_tick(&mut w, std::iter::once(&mut a));
        if case == "unloaded" {
            assert!(w.loaded(chunk).is_none());
        }
        assert_eq!(
            gifts(&l),
            if expected { vec![415] } else { vec![] },
            "{case}"
        );
        w.set(
            at[0],
            at[1],
            0,
            if at[1] < Y { Block::Stone } else { Block::Air },
        );
    }
}
