use super::*;
use crate::{fish, progress::Mode, travel::Dimension::Overworld};
use Creature::{Nautilus, Pufferfish, ZombieNautilus};
use rustcraft_voxel::{ChunkPos, Column};

const START: Point = [4.5, 116., 8.5];
const END: Point = [10.5, 116., 8.5];

fn pool(kind: Creature) -> (Life, World, Explorer, Player) {
    let mut w = World::new(43);
    w.install(ChunkPos { x: 0, z: 0 }, Column::empty_for(w.generator()));
    for x in 1..15 {
        for z in 1..15 {
            w.set(x, 115, z, Block::Stone);
            for y in 116..=119 {
                w.set(x, y, z, Block::Water);
            }
        }
    }
    let mut l = Life::default();
    l.set_world_time(15_000);
    l.rules.spawn_animals = false;
    l.rules.spawn_monsters = false;
    l.rules.difficulty = Difficulty::Normal;
    l.entity(START, Body::Creature(kind), kind.max_hp());
    let a = Explorer {
        owner: 42,
        ..Default::default()
    };
    let mut p = Player::new(43);
    p.feet = END;
    (l, w, a, p)
}

fn reload(l: &Life) -> Life {
    serde_json::from_slice(&serde_json::to_vec(l).unwrap()).unwrap()
}

fn state(l: &Life) -> &Hunt {
    l.brains[&1].nautilus.as_deref().unwrap()
}

#[test]
fn angry_shells_pass_bystanders_then_strike_the_selected_swimmer_once() {
    for kind in [Nautilus, ZombieNautilus] {
        let (mut l, mut w, mut a, mut p) = pool(kind);
        let mut b = Explorer {
            owner: 11,
            ..Default::default()
        };
        let mut q = Player::new(43);
        q.feet = END;
        l.alarm(1, a.owner, p.feet);
        let mut impact = None;
        for t in 1..=16 {
            l.tick_players(&mut w, [(&b, &q), (&a, &p)]);
            if t == 1 {
                let speed = l.entities[0].at[0] - START[0];
                assert!((speed - 12. / f32::from(duration(kind))).abs() < 0.001);
                assert_eq!(l.brains[&1].plan.focus, Some(Focus::Player(42)));
                assert!(l.visible(END)[0].valid_for_play());
            }
            if t == 3 {
                l = reload(&l);
                Life::check_actors([(Overworld, &l)].into_iter()).unwrap();
                assert!(state(&l).charge.is_some());
            }
            l.tick_avatar(&mut w, &mut b, &mut q, false);
            l.tick_avatar(&mut w, &mut a, &mut p, false);
            if a.vitals.health < 20 && impact.is_none() {
                impact = Some(t);
                assert_eq!(state(&l).rest, 80);
                assert!(state(&l).charge.is_none());
                assert_eq!(l.visible(END)[0].mob_signal(), MobSignal::Strike(0));
                l = reload(&l);
            }
            assert_eq!(b.vitals.health, 20);
        }
        assert_eq!(impact, Some(if kind == Nautilus { 9 } else { 11 }));
        assert_eq!(a.vitals.health, 17);
        assert!(state(&l).rest > 0);
        assert_eq!(state(&l).angry, Some((Focus::Player(42), 384)));
    }
}

#[test]
fn a_dodge_keeps_the_original_heading_and_a_wall_cancels_the_charge() {
    for kind in [Nautilus, ZombieNautilus] {
        let (mut l, mut w, a, mut p) = pool(kind);
        l.alarm(1, a.owner, p.feet);
        l.tick_players(&mut w, [(&a, &p)]);
        p.feet[2] += 2.;
        l.tick_players(&mut w, [(&a, &p)]);
        assert_eq!(l.entities[0].at[2], START[2]);
        assert!(l.entities[0].at[0] >= START[0] + 1.);
        for y in 116..=119 {
            for z in 5..=12 {
                w.set(8, y, z, Block::Stone);
            }
        }
        l.tick_players(&mut w, [(&a, &p)]);
        assert!(state(&l).charge.is_none());
        assert_eq!(state(&l).rest, 80);
        assert!(l.entities[0].at[0] < 8.);
        for _ in 0..80 {
            l.tick_players(&mut w, [(&a, &p)]);
            assert!(state(&l).charge.is_none());
        }
        assert_eq!(state(&l).rest, 0);
    }
}

#[test]
fn bonds_juveniles_lures_and_ineligible_swimmers_preempt_fighting() {
    for kind in [Nautilus, ZombieNautilus] {
        for reason in [
            "tame", "peaceful", "dry", "creative", "hidden", "food", "missing",
        ] {
            let (mut l, mut w, mut a, mut p) = pool(kind);
            l.alarm(1, a.owner, p.feet);
            match reason {
                "tame" => {
                    while !mix(l.time ^ 1).is_multiple_of(3) {
                        l.time += 1;
                    }
                    assert_eq!(
                        l.nautilus_meal(&mut a, 0, fish::PUFFER),
                        Some(Feedback::Tamed)
                    );
                    assert!(!l.brains[&1].nautilus_aggravated());
                }
                "peaceful" => l.rules.difficulty = Difficulty::Peaceful,
                "dry" => p.feet[1] = 120.,
                "creative" => a.mode = Mode::Creative,
                "hidden" => {
                    for y in 116..=119 {
                        w.set(7, y, 8, Block::Stone);
                    }
                }
                "food" => a.gear.offhand = Some(Stack::one(fish::PUFFER)),
                "missing" => a.owner += 1,
                _ => unreachable!(),
            }
            l.tick_players(&mut w, [(&a, &p)]);
            assert_ne!(l.brains[&1].plan.goal, Goal::Pursue, "{kind:?} {reason}");
            if reason == "food" {
                assert_eq!(l.brains[&1].plan.goal, Goal::Follow);
                assert_eq!(l.brains[&1].plan.stop, 3.5);
            }
        }
    }
    let (mut l, mut w, mut a, p) = pool(Nautilus);
    l.entities[0].body = Body::Young(Nautilus);
    l.alarm(1, a.owner, p.feet);
    a.pack.items.belt[0] = Some(Stack::one(fish::PUFFER));
    l.tick_players(&mut w, [(&a, &p)]);
    assert!(l.brains[&1].nautilus.is_none());
    assert_eq!(l.brains[&1].plan.stop, 2.5);
}

#[test]
fn a_blow_from_a_mob_starts_retaliation_and_the_clock_expires() {
    for kind in [Nautilus, ZombieNautilus] {
        let (mut l, mut w, mut a, p) = pool(kind);
        a.mode = Mode::Creative;
        let source = Creature::Drowned;
        l.entity(END, Body::Creature(source), source.max_hp());
        let attacker = Mob::snapshot(&l.entities[1], &l.environment, true, l.time).unwrap();
        l.resolve_actions(&mut w, vec![Action::Strike(1, attacker)]);
        assert_eq!(state(&l).angry, Some((Focus::Creature(2), 400)));
        for _ in 0..14 {
            l.entities.iter_mut().find(|e| e.id == 2).unwrap().at = END;
            l.tick_players(&mut w, [(&a, &p)]);
        }
        let victim = l.entities.iter().find(|e| e.id == 2).unwrap();
        assert!(victim.health < source.max_hp());
        assert!(l.brains[&1].nautilus_aggravated());
        l.brains
            .get_mut(&1)
            .unwrap()
            .nautilus
            .as_mut()
            .unwrap()
            .angry = Some((Focus::Creature(2), 1));
        l.tick_players(&mut w, [(&a, &p)]);
        assert!(!l.brains[&1].nautilus_aggravated());
    }
}

#[test]
fn hunting_rolls_only_after_its_delay_and_picks_the_nearest_visible_puffer() {
    for kind in [Nautilus, ZombieNautilus] {
        for success in [true, false] {
            let (mut l, mut w, a, p) = pool(kind);
            l.entity(
                [7.5, 116., 8.5],
                Body::Creature(Pufferfish),
                Pufferfish.max_hp(),
            );
            l.entity(
                [5.5, 116., 5.5],
                Body::Creature(Pufferfish),
                Pufferfish.max_hp(),
            );
            l.entity([5.5, 116., 8.5], Body::Creature(Creature::Cod), 3);
            l.tick_players(&mut w, [(&a, &p)]);
            assert!((2399..=3599).contains(&state(&l).search));
            assert!(state(&l).charge.is_none());
            while (mix(w.seed() ^ 1_u64.rotate_left(31) ^ (l.time + 1)) & 1 != 0) != success {
                l.time += 1;
            }
            let homes = [START, [7.5, 116., 8.5], [5.5, 116., 5.5], [5.5, 116., 8.5]];
            for e in &mut l.entities {
                e.at = homes[(e.id - 1) as usize];
            }
            l.brains
                .get_mut(&1)
                .unwrap()
                .nautilus
                .as_mut()
                .unwrap()
                .search = 1;
            l = reload(&l);
            l.tick_players(&mut w, [(&a, &p)]);
            assert!((2400..=3600).contains(&state(&l).search));
            assert_eq!(state(&l).charge.is_some(), success);
            if !success {
                continue;
            }
            assert_eq!(state(&l).charge.unwrap().focus, Focus::Creature(2));
            for _ in 0..8 {
                if let Some(e) = l.entities.iter_mut().find(|e| e.id == 2) {
                    e.at = homes[1];
                }
                l.tick_players(&mut w, [(&a, &p)]);
            }
            assert!(!l.entities.iter().any(|e| e.id == 2));
            assert!(l.entities.iter().any(|e| e.id == 3 && e.health > 0));
            assert!(l.entities.iter().any(|e| e.id == 4 && e.health > 0));
        }
    }
}

#[test]
fn old_memories_load_and_invalid_turns_and_future_targets_are_rejected() {
    use serde_json::json;
    let (mut l, mut w, a, p) = pool(Nautilus);
    l.alarm(1, a.owner, p.feet);
    l.tick_players(&mut w, [(&a, &p)]);
    let saved = json!(l.brains[&1]);
    let mut old = saved.clone();
    old.as_object_mut().unwrap().remove("nautilus");
    assert!(
        serde_json::from_value::<Brain>(old)
            .unwrap()
            .nautilus
            .is_none()
    );
    for (key, value) in [
        ("rest", json!(81)),
        ("rest", json!(1)),
        ("search", json!(3601)),
        ("angry", json!([{"Player":42},401])),
    ] {
        let mut bad = saved.clone();
        bad["nautilus"][key] = value;
        assert!(serde_json::from_value::<Brain>(bad).is_err());
    }
    for (key, value) in [
        ("direction", json!([0., 0., 0.])),
        ("direction", json!([1., 1., 0.])),
        ("remaining", json!(25)),
    ] {
        let mut bad = saved.clone();
        bad["nautilus"]["charge"][key] = value;
        assert!(serde_json::from_value::<Brain>(bad).is_err());
    }
    let mut bad = saved;
    bad["nautilus"]["charge"]["focus"] = json!({"Creature": 2});
    l.brains.insert(1, serde_json::from_value(bad).unwrap());
    assert!(Life::check_actors([(Overworld, &l)].into_iter()).is_err());
}
