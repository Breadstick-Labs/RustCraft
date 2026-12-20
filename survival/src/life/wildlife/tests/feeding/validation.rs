use super::*;
use crate::validation::record;
mod aim_young;
use Creature::*;

#[test]
fn followers_can_be_aimed_at_individually_after_a_gate_and_a_checkpoint() {
    for (kind, feeds) in [
        (Cow, &[296][..]),
        (Sheep, &[124, 296]),
        (Pig, &[296, 585]),
        (Mooshroom, &[296]),
        (Chicken, &[295, 296, 361, 362]),
    ] {
        for &feed in feeds {
            for mode in [Mode::Survival, Mode::Creative, Mode::Hardcore] {
                for narrow in [true, false] {
                    feed_pair(kind, feed, mode, narrow);
                }
            }
        }
    }
}

fn feed_pair(kind: Creature, feed: u16, mode: Mode, narrow: bool) {
    let pen = if narrow { "lane" } else { "gate" };
    let name = format!("{kind:?}/{feed}/{mode:?}/{pen}");
    let (mut life, mut w) = arena();
    let (mut farmer, mut p) = player(11, 0);
    farmer.mode = mode;
    farmer.pack.items.belt[0] = stack(feed, 3);
    let first = add(&mut life, kind, 0, -5);
    let second = add(&mut life, kind, 0, -8);
    w.set(0, Y, -4, Block::OpenGate);
    for x in [-1, 1] {
        for z in -8..=0 {
            if narrow || z <= -4 {
                w.set(x, Y, z, Block::Stone);
                w.set(x, Y + 1, z, Block::Stone);
            }
        }
    }
    let radius = if kind == Chicken { 0.20 } else { 0.29 };
    for tick in 0..140 {
        if tick == 66 {
            life = reload(&life);
        }
        life.tick_players(&mut w, [(&farmer, &p)]);
        for id in [first, second] {
            let pos = mob(&life, id).at;
            assert_eq!(pos[1], p.feet[1]);
            if narrow {
                assert!(
                    (radius..=1. - radius).contains(&pos[0]),
                    "{name} {id} at {tick} {pos:?}"
                );
            }
        }
    }
    let a = mob(&life, first).at;
    let b = mob(&life, second).at;
    let separated = dist(a, b) > if kind == Chicken { 0.4 } else { 1. };
    assert!(a[2] > -3. && b[2] > -3. && separated, "{name} {a:?} {b:?}");
    for (id, pos) in [(first, a), (second, b)] {
        let dx = pos[0] - p.feet[0];
        let dz = p.feet[2] - pos[2];
        p.yaw = dx.atan2(dz);
        // Aim at the head of the rear animal over its companion.
        let rise: f32 = match (kind, id == second) {
            (Chicken, true) => 0.80,
            (Chicken, false) => 1.2,
            (Pig, true) => 0.44,
            (_, true) => 0.13,
            _ => 0.75,
        };
        p.pitch = -rise.atan2(dx.hypot(dz));
        let hit = p.target(&mut w).map(|t| t.cell.to_array());
        assert_eq!(
            life.feeding_target(&mut w, &p, hit, feed),
            Some(kind),
            "{name} {id} {a:?} {b:?}"
        );
        point_use(&mut life, &mut w, &mut farmer, &p);
        assert!(
            life.environment.love.contains_key(&id),
            "{name} {id} {a:?} {b:?}"
        );
        life.tick_players(&mut w, [(&farmer, &p)]);
    }
    assert_eq!(
        farmer.pack.items.belt[0],
        stack(feed, if mode == Mode::Creative { 3 } else { 1 })
    );
    for _ in 0..60 {
        life.tick_players(&mut w, [(&farmer, &p)]);
    }

    let young = life
        .entities
        .iter()
        .filter(|e| matches!(e.body, Body::Young(k) if k == kind))
        .count();
    let parents = [first, second]
        .into_iter()
        .filter(|id| {
            life.environment
                .cooldown
                .get(id)
                .is_some_and(|t| *t > life.time)
        })
        .count();
    assert_eq!((young, parents), (1, 2), "{name}");
    record(
        "farm_pair",
        name,
        serde_json::json!({
            "separated": separated, "young": young, "parents": parents,
            "hand": farmer.pack.items.belt[0],
        }),
    );
}
