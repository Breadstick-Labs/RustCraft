use super::*;
use crate::life::trail::Notice;
use rustcraft_voxel::{millwater, player::Player};

#[test]
fn wharf_charges_only_for_a_complete_basket() {
    use Notice::{Full, NeedReeds, Sold, WrongDesk};
    let stack = |id, count| Some(Stack { id, count, meta: 0 });
    let pair = stack(124, 2);
    let spare = stack(124, 3);
    let single = stack(124, 1);
    let stone = Some(Stack::one(1));
    let bread = |count| stack(297, count);
    // All remaining slots are occupied. Payment can itself create the only opening.
    for (case, hand, next, notice, result) in [
        ("last", pair, stone, Some(Sold), [bread(2), stone]),
        ("split", single, single, Some(NeedReeds), [single, single]),
        ("merge", spare, bread(62), Some(Sold), [single, bread(64)]),
        (
            "overflow",
            pair,
            bread(63),
            Some(Sold),
            [bread(1), bread(64)],
        ),
        ("partial", spare, bread(63), Some(Full), [spare, bread(63)]),
        ("full", spare, stone, Some(Full), [spare, stone]),
        ("free", spare, None, Some(Sold), [single, bread(2)]),
        ("creative", pair, None, None, [pair, None]),
        ("spare_desk", pair, None, Some(WrongDesk), [pair, None]),
        ("blocked", pair, None, None, [pair, None]),
        ("sheep", pair, None, None, [single, None]),
    ] {
        let mut w = World::with_generator(64, rustcraft_voxel::Generator::Landmarks);
        let mut life = Life::default();
        let mut a = Explorer {
            owner: 7,
            ..Default::default()
        };
        if case == "creative" {
            a.mode = Mode::Creative;
        }
        a.pack.items.bag.fill(stone);
        a.pack.items.belt.fill(stone);
        a.pack.items.belt[..2].copy_from_slice(&[hand, next]);
        let mut expected = a.pack.items.clone();
        expected.belt[..2].copy_from_slice(&result);
        let y = millwater::deck(64) + 1;
        let x = if case == "spare_desk" { 27 } else { 26 };
        let mut p = Player::in_world(&w);
        p.relocate([x as f32 + 0.5, y as f32, 0.5]);
        p.yaw = 0.;
        p.pitch = -0.51;
        if case == "spare_desk" {
            w.set(x, y, -2, Block::MillCounter);
        }
        if case == "blocked" {
            w.set(x, y + 1, -1, Block::Stone);
        }
        life.tick_players(&mut w, [(&a, &p)]);
        if case == "sheep" {
            life.spawn_creature([26.5, y as f32, -0.62], Creature::Sheep);
        }
        let ray = crate::placement::target(&mut w, &p, hand).unwrap();
        let hit = if case == "blocked" {
            [x, y + 1, -1]
        } else {
            [x, y, -2]
        };
        assert_eq!(ray.hit.0, hit, "{case}");
        let aim = Aim {
            feet: p.feet,
            hit: Some(ray.hit),
            direction: p.forward().into(),
            slot: p.slot,
            can_place: ray.clear_of(&p),
        };
        life.act_from(&mut w, &mut a, aim, false, Some(Command::Use), Some(&p));
        let sold = notice == Some(Sold);
        let mill = life.mill.as_ref().unwrap();
        assert_eq!(
            a.trail.notice,
            notice.map(|n| (n, life.time + 70)),
            "{case}"
        );
        assert_eq!(
            a.interaction.message(life.time) == Some(Feedback::Fed),
            case == "sheep"
        );
        assert_eq!(a.pack.items, expected, "{case}");
        assert_eq!(mill.stock, u8::from(!sold));
        assert_eq!(mill.last_buyer, sold.then_some(a.owner));
        assert_eq!(a.trail.has_lead(), sold);
        record(
            "wharf",
            case,
            json!({
                "mode":a.mode, "before":[hand,next],"after":a.pack.items.belt[..2],"hit":ray.hit.0,
                "notice":a.trail.notice.map(|n|n.0),"fed":a.interaction.message(life.time)==Some(Feedback::Fed),
                "stock":mill.stock,"buyer":mill.last_buyer,"clue":a.trail.has_lead()
            }),
        );
    }
}
