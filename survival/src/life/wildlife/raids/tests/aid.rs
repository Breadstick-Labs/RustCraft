use super::*;
use crate::alchemy::{Delivery, Effect, Formula, Grade, Kind};
use Creature::*;
use brain::Focus;

const CASTER: Point = [5.5, 116., 8.5];
fn pair(kind: Creature, health: u16, range: f32) -> (Life, World, u64, u64) {
    let (mut l, w) = start(Difficulty::Normal, 1);
    l.entities.clear();
    l.spawn_creature(CASTER, Witch);
    let source = l.next_id;
    l.spawn_creature([CASTER[0] + range, 116., CASTER[2]], kind);
    let ally = l.next_id;
    l.entities.last_mut().unwrap().health = health;
    let raid = &mut l.raids.0[0];
    raid.wave = 4;
    raid.cooldown = 0;
    raid.members.insert(source);
    raid.total_health = u32::from(Witch.max_hp());
    if matches!(kind, Vindicator | Witch) {
        raid.members.insert(ally);
        raid.total_health += u32::from(health);
    }
    (l, w, source, ally)
}

fn turn(l: &mut Life, w: &mut World, d: f32, observer: Observer) {
    l.entities[0].at = CASTER;
    l.entities[1].at = [CASTER[0] + d, 116., CASTER[2]];
    l.time += 1;
    l.wildlife_step(w, &[observer]);
}

fn safe() -> Observer {
    Observer {
        vulnerable: false,
        ..Observer::at(WATCH)
    }
}

#[test]
fn a_saved_support_potion_can_restore_health_or_regenerate_on_impact() {
    for hp in [4, 5] {
        let (mut l, mut w, _, ally) = pair(Vindicator, hp, 1.);
        for _ in 0..85 {
            turn(&mut l, &mut w, 1., safe());
            if !l.alchemy.payloads.is_empty() {
                break;
            }
        }
        assert_eq!(l.alchemy.payloads.len(), 1);
        l = reload(&l);
        for _ in 0..25 {
            l.tick(&mut w, &[WATCH]);
            if l.alchemy.payloads.is_empty() {
                break;
            }
        }
        assert!(l.alchemy.payloads.is_empty(), "{:?}", l.entities);
        let h = l.entities.iter().find(|e| e.id == ally).unwrap().health;
        if hp == 4 {
            assert!(h > 4, "{h} {:?} {:?}", l.entities, l.impacts);
        }
        assert_eq!(
            l.alchemy.active(ally, Effect::Regeneration).is_some(),
            hp > 4
        );
    }
}

#[test]
fn active_witches_lob_help_at_release_health_and_reacquire_after_a_break() {
    for (d, hp, kind) in [
        (2., 4, Kind::Healing),
        (3., 5, Kind::Regeneration),
        (7., 24, Kind::Regeneration),
    ] {
        let (mut l, mut w, id, ally) = pair(Vindicator, 24, d);
        let mut locks = Vec::new();
        let mut throws = Vec::new();
        let mut prior = None;
        for n in 1..=190 {
            if n == 40 {
                l.entities[1].health = hp;
                l = reload(&l);
            }
            turn(&mut l, &mut w, d, safe());
            let focus = l.brains[&id].plan.focus;
            if focus != prior && focus == Some(Focus::Creature(ally)) {
                locks.push(n);
            }
            prior = focus;
            if let Some(shot) = l.entities.iter().find(|e| {
                e.age == 0
                    && matches!(
                        e.body,
                        Body::Shot {
                            kind: ShotKind::Potion,
                            ..
                        }
                    )
            }) {
                throws.push(n);
                let view = l.visible(WATCH);
                let owner = Explorer::default();
                let bottle = l
                    .elixir_view(WATCH, &view, &owner, [])
                    .projectile(shot.id)
                    .unwrap();
                assert_eq!(
                    bottle,
                    Formula::find(kind, Grade::Base)
                        .unwrap()
                        .stack(Delivery::Splash)
                );
                let (v, _) = shot.projectile_sample().unwrap();
                let speed = dist(v, [0.; 3]).sqrt();
                assert_eq!(speed < 0.57, d <= 2., "{d} {speed}");
                assert!(focus.is_none());
                assert!(l.brains[&id].barrage.is_none());
            }
        }
        assert_eq!(throws.len(), 2, "{locks:?} {throws:?}");
        assert_eq!(locks.len(), 2);
        assert_eq!(throws, [locks[0] + 60, locks[1] + 60]);
        assert!(locks[1] >= locks[0] + 100);
    }
}

#[test]
fn a_witch_stops_for_cover_during_a_rescue() {
    let (mut l, mut w, caster, ally) = pair(Vindicator, 4, 6.);
    let watcher = Observer {
        owner: 77,
        ..Observer::at([4.5, 116., 8.5])
    };
    for _ in 0..30 {
        turn(&mut l, &mut w, 6., watcher);
    }
    assert_eq!(l.brains[&caster].plan.focus, Some(Focus::Creature(ally)));
    for y in 116..=118 {
        w.set(8, y, 8, Block::Stone);
    }
    for _ in 0..50 {
        turn(&mut l, &mut w, 6., watcher);
    }
    assert!(l.alchemy.payloads.is_empty());
    for y in 116..=118 {
        w.set(8, y, 8, Block::Air);
    }
    l = reload(&l);
    for _ in 0..16 {
        turn(&mut l, &mut w, 6., watcher);
    }
    let bottle = Formula::find(Kind::Healing, Grade::Base)
        .unwrap()
        .stack(Delivery::Splash);
    assert_eq!(l.alchemy.payloads.len(), 1);
    assert_eq!(l.alchemy.payloads.values().next(), Some(&bottle));
}

#[test]
fn a_real_strike_redirects_a_witch_cast_to_the_attacker_only() {
    use crate::progress::Mode;
    use rustcraft_voxel::player::Player;
    for case in ["strike", "pass", "creative", "leave", "outside"] {
        let (mut l, mut w, caster, ally) = pair(Vindicator, 4, 5.);
        let enrolled = case != "outside";
        if !enrolled {
            l.raids = Raids::default();
        }
        let mut player = Player::new(7);
        player.feet = [5.5, 116., 10.5];
        let mut visitor = Player::new(8);
        visitor.feet = [4.5, 116., 8.5];
        let mut a = Explorer {
            mode: if case == "creative" {
                Mode::Creative
            } else {
                Mode::Survival
            },
            owner: 29,
            ..Default::default()
        };
        let bystander = Explorer {
            owner: 32,
            ..Default::default()
        };
        let helper = Some(Focus::Creature(ally));
        let mut locked = None;
        let mut shot = None;
        for n in 1..=200 {
            l.entities[0].at = CASTER;
            l.entities[1].at = [10.5, 116., 8.5];
            if n == 40 {
                if enrolled {
                    assert_eq!(l.brains[&caster].plan.focus, helper);
                }
                if case != "pass" {
                    l.act(
                        &mut w,
                        &mut a,
                        Aim {
                            feet: player.feet,
                            direction: [0., 0., -1.],
                            slot: 0,
                            hit: None,
                            can_place: false,
                        },
                        false,
                        Some(Command::Attack),
                    );
                    assert_eq!(l.entities[0].health, 25);
                    l = reload(&l);
                }
            }
            if n == 45 && case == "leave" {
                player.feet[2] += 40.;
            }
            l.time += 1;
            if n < 40 {
                l.wildlife_step(&mut w, &[safe()]);
            } else {
                let attacker = Observer::new(&a, &player);
                l.wildlife_step(
                    &mut w,
                    &[Observer::new(&bystander, &visitor), attacker, attacker],
                );
            }
            let focus = l.brains[&caster].plan.focus;
            if focus == helper && locked.is_none() {
                locked = Some(n);
            }
            if n == 40 {
                let wanted = if matches!(case, "pass" | "creative") {
                    helper
                } else {
                    Some(Focus::Player(a.owner))
                };
                assert_eq!(focus, wanted, "{case}");
                l = reload(&l);
            }
            if n == 46 && case == "leave" {
                assert_ne!(focus, Some(Focus::Player(a.owner)));
            }
            if let Some(&bottle) = l.alchemy.payloads.values().next() {
                let attack = matches!(case, "strike" | "outside");
                let kind = if attack { Kind::Poison } else { Kind::Healing };
                assert_eq!(
                    bottle,
                    Formula::find(kind, Grade::Base)
                        .unwrap()
                        .stack(Delivery::Splash),
                    "{case} t{n}"
                );
                if attack {
                    assert_eq!(focus, Some(Focus::Player(a.owner)));
                }
                shot = Some(n);
                break;
            }
        }
        let n = shot.unwrap_or_else(|| panic!("no release in {case}"));
        if case == "leave" {
            assert!(n > 150);
        } else {
            // Drinking a defensive potion can skip a throw, never pause its clock.
            let elapsed = n - locked.unwrap_or(40);
            assert!(
                matches!(elapsed, 60 | 120 | 180),
                "{case} t{n}, lock {locked:?}"
            );
        }
    }
}

#[test]
fn a_witch_needs_a_live_event_and_a_visible_non_witch_raider() {
    for case in [
        "outside", "witch", "wall", "finished", "lost", "idle", "foreign",
    ] {
        let k = match case {
            "witch" => Witch,
            "idle" => Cow,
            _ => Vindicator,
        };
        let (mut l, mut w, id, ally) = pair(k, 4, 6.);
        let r = &mut l.raids.0[0];
        match case {
            "outside" => r.members.clear(),
            "finished" => r.outcome = Outcome::Defeat,
            "wall" => {
                for y in 116..=118 {
                    w.set(8, y, 8, Block::Stone);
                }
            }
            "foreign" => {
                r.members.remove(&ally);
            }
            _ => {}
        }
        let mut saw = false;
        for n in 1..=90 {
            if case == "lost" && n == 42 {
                l.raids = Raids::default();
            }
            turn(&mut l, &mut w, 6., safe());
            saw |= l.brains[&id].plan.focus == Some(Focus::Creature(ally));
        }
        assert_eq!(saw, matches!(case, "foreign" | "lost"), "{case}");
        assert_eq!(
            l.alchemy.payloads.len(),
            usize::from(case == "foreign"),
            "{case}"
        );
    }
}
