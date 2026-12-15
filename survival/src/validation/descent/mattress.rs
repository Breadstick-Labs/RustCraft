//! A mattress turns part of the impact into an upward motion. It also
//! remains a usable bed and a valid return point.
use super::*;
use crate::life::{Aim, Command};

const TOP: f32 = Y as f32 + 9. / 16.;

fn mattress(part: Block) -> (World, Player, Life, Explorer) {
    let (mut world, p, l, a) = rig(TOP + 10.);
    let base = [X, Y, 0];
    world.set(X, Y, 0, part);
    if let Some(([x, y, z], b)) = part.bed_partner(base) {
        world.set(x, y - 1, z, Stone);
        world.set(x, y, z, b);
    }
    (world, p, l, a)
}

#[test]
fn reaching_the_bed_uses_the_impact_speed_and_crouching_settles() {
    for part in [
        Bed,
        BedFootNorth,
        BedHeadNorth,
        BedFootEast,
        BedHeadEast,
        BedFootSouth,
        BedHeadSouth,
        BedFootWest,
        BedHeadWest,
    ] {
        for crouch in [false, true] {
            for resume in [false, true] {
                let (mut w, mut p, mut l, mut a) = mattress(part);
                let mut hits = 0;
                let mut at = None;
                let mut ratio = 0;
                let mut peak = TOP;
                for step in 1..=360 {
                    let before = p.grounded();
                    p.sneaking = crouch;
                    p.step(&mut w, Default::default(), false, 1. / 60.);
                    if at == Some(step - 1) {
                        let initial = (step - 1) as f32 * (24. / 60.);
                        let launch = (p.feet[1] - TOP) * 60. + 24. / 60.;
                        if !crouch {
                            ratio = (launch / initial * 100.).round() as i32;
                            assert_eq!(ratio, 75, "{part:?}");
                        } else {
                            assert_eq!(p.feet[1], TOP);
                        }
                    }
                    if !before && p.grounded() {
                        assert_eq!(p.feet[1], TOP);
                        hits += 1;
                        if at.is_none() {
                            at = Some(step);
                            if resume {
                                restore(&mut w, &mut p, &mut l, &mut a);
                            }
                        }
                    }
                    if at.is_some() {
                        peak = peak.max(p.feet[1]);
                    }
                    if step % 3 == 0 {
                        l.time += 1;
                        l.tick_avatar(&mut w, &mut a, &mut p, false);
                        assert_eq!(a.vitals.health, if at.is_some() { 18 } else { 20 });
                    }
                }
                assert!(p.grounded());
                assert_eq!(p.feet[1], TOP);
                if crouch {
                    assert_eq!(hits, 1);
                } else {
                    assert!(hits > 1 && (5.0..6.1).contains(&(peak - TOP)));
                }
                record(
                    "mattress",
                    format!("{part:?}/{crouch}/{resume}"),
                    json!({"launch_percent":ratio,"hits":hits,"health":a.vitals.health,"settled":p.grounded()}),
                );
            }
        }
    }
}

#[test]
fn sleep_started_in_the_air_keeps_the_impact_until_waking_or_loading() {
    for mode in ["sleep", "leave", "reload", "broken"] {
        let mut w = World::new(91);
        let (_, mut p, mut l, mut a) = mattress(Bed);
        for x in X - 2..=X + 2 {
            for z in -2..=2 {
                w.set(x, Y - 1, z, Stone);
                for y in Y..=Y + 14 {
                    w.set(x, y, z, Air);
                }
            }
        }
        w.set(X, Y, 0, Bed);
        l.set_world_time(15000);
        let mut started = None;
        let mut end = None;
        for t in 1..=145 {
            l.time += 1;
            for _ in 0..3 {
                if a.interaction.resting() {
                    p.settle(&mut w, 1. / 60.);
                } else {
                    p.step(&mut w, Default::default(), false, 1. / 60.);
                }
            }
            l.tick_avatar(&mut w, &mut a, &mut p, false);
            let age = started.map(|start| t - start);
            let enter = started.is_none() && p.feet[1] - TOP <= 1.9;
            let cancel = mode == "leave" && age == Some(10);
            if mode == "broken" && age == Some(10) {
                l.change(&mut w, [X, Y, 0], Air);
            }
            let aim = Aim {
                feet: p.feet,
                direction: [0., -1., 0.],
                slot: 0,
                hit: Some(([X, Y, 0], [X, Y + 1, 0])),
                can_place: false,
            };
            let out = l.act(
                &mut w,
                &mut a,
                aim,
                false,
                (enter || cancel).then_some(Command::Use),
            );
            if enter {
                assert!(p.feet[1] > TOP);
                assert!(a.interaction.resting());
                started = Some(t);
            }
            if let Some(dest) = out.teleport {
                p.relocate(dest);
            }
            if mode == "reload" && age == Some(10) {
                restore(&mut w, &mut p, &mut l, &mut a);
            }
            if started.is_some() && !a.interaction.resting() {
                end.get_or_insert(t);
            }
            if end.is_none() {
                assert_eq!(a.vitals.health, 20, "{mode} tick {t}");
                if age.is_some_and(|n| n > 3) {
                    assert_eq!(p.feet[1], TOP);
                }
            } else if end.is_some_and(|e| t > e) {
                assert_eq!(a.vitals.health, 18, "{mode} tick {t}");
            }
        }
        let duration = end.unwrap() - started.unwrap();
        assert_eq!(duration, if mode == "sleep" { 101 } else { 10 });
        record(
            "sleep_fall",
            mode,
            json!({"asleep":duration,"health":a.vitals.health,"deaths":a.journal.deaths}),
        );
    }
}
