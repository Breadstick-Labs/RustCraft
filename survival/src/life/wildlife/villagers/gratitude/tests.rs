use super::*;
use crate::travel::Dimension;
use Gift::{Offering, Waiting};

const HOME: Point = [8.5, 116., 8.5];

fn visitor(owner: u64, dx: f32) -> Observer {
    Observer {
        owner,
        position_only: false,
        ..Observer::at([HOME[0] + dx, HOME[1], HOME[2]])
    }
}

fn setup() -> (Life, World, u64) {
    let mut life = Life::default();
    life.set_world_time(2000);
    life.rules.spawn_animals = false;
    life.rules.spawn_monsters = false;
    let mut w = World::with_generator(73, Generator::Void);
    for x in 1..=26 {
        for z in 5..=11 {
            w.set(x, 115, z, Block::Stone);
        }
    }
    life.entity(HOME, Body::Creature(Creature::Villager), 20);
    let id = life.next_id;
    let me = Mob::snapshot(&life.entities[0], &life.environment, false, life.time).unwrap();
    life.brains.insert(id, Brain::new(me, life.time));
    life.relics.award_hero(7, 1);
    (life, w, id)
}

fn reload(life: &Life) -> Life {
    serde_json::from_slice(&serde_json::to_vec(life).unwrap()).unwrap()
}

fn saved_ok(life: &Life) -> bool {
    Life::check_custody(
        [(Dimension::Overworld, life)].into_iter(),
        std::iter::empty(),
    )
    .is_ok()
}

// Hold positions fixed to exercise exact countdown and cell boundaries.
// The whole-world test below uses the moving actors.
fn offer(life: &mut Life, w: &mut World, players: &[Observer]) -> Option<Plan> {
    life.time += 1;
    let me = Mob::snapshot(&life.entities[0], &life.environment, false, life.time).unwrap();
    let s = Senses {
        me,
        trusted: None,
        lead: None,
        others: &[],
        groups: &[],
        moved_pets: &[],
        players,
        now: life.time,
        night: life.night(),
        sunny: false,
        sitting: false,
        ridden: false,
        jockey_chicken: false,
        seats: &Default::default(),
        work: None,
        mate: None,
    };
    life.hero_gift_turn(w, 0, &s)
}

#[test]
fn every_profession_has_only_valid_gifts_and_fletcher_empty_rolls_are_real() {
    use Profession::*;
    for (job, choices) in [
        (Unemployed, 1),
        (Nitwit, 1),
        (Armorer, 4),
        (Butcher, 5),
        (Cartographer, 2),
        (Cleric, 2),
        (Farmer, 3),
        (Fisherman, 2),
        (Fletcher, 14),
        (Leatherworker, 1),
        (Librarian, 1),
        (Mason, 1),
        (Shepherd, 16),
        (Toolsmith, 4),
        (Weaponsmith, 3),
    ] {
        let mut gifts = BTreeSet::new();
        let (mut empty, mut plain) = (0, 0);
        for roll in 0..78 {
            assert_eq!(present(job, true, roll), Some(farming::POPPY));
            let Some(s) = present(job, false, roll) else {
                empty += 1;
                continue;
            };
            assert!(s.valid_for_transfer() && s.count == 1, "{job:?} {s:?}");
            plain += usize::from(s.id == 262);
            if job == Fletcher && s.id != 262 {
                let (f, form) = Formula::read(s).unwrap();
                assert_eq!((form, f.grade()), (Delivery::Tipped, Grade::Base));
            }
            gifts.insert((s.id, s.meta));
        }
        assert_eq!(gifts.len(), choices, "{job:?}");
        assert_eq!(
            (plain, empty),
            if job == Fletcher { (52, 13) } else { (0, 0) }
        );
    }
}

#[test]
fn gifts_wait_for_a_visible_hero_then_approach_and_throw_after_twenty_ticks() {
    let (mut life, mut w, id) = setup();
    let hero = visitor(7, 5.);
    let other = visitor(8, 3.);
    for players in [[hero, other], [other, hero]] {
        assert!(offer(&mut life, &mut w, &players).is_none());
    }
    for absent in [
        visitor(7, 16.),
        Observer {
            active: false,
            ..hero
        },
        Observer {
            position_only: true,
            ..hero
        },
    ] {
        assert!(offer(&mut life, &mut w, &[absent]).is_none());
    }
    w.set(10, 117, 8, Block::Stone);
    assert!(offer(&mut life, &mut w, &[hero]).is_none());
    w.set(10, 117, 8, Block::Air);
    assert_eq!(life.brains[&id].hero_gift, None);
    for _ in 0..FIRST {
        assert!(offer(&mut life, &mut w, &[hero]).is_none());
    }
    assert_eq!(life.brains[&id].hero_gift, Some(Waiting(0)));
    let plan = offer(&mut life, &mut w, &[hero]).unwrap();
    assert!(plan.speed > 0.);
    assert_eq!(plan.focus, Some(Focus::Player(7)));
    life = reload(&life);
    assert!(saved_ok(&life));
    let close = visitor(7, 4.);
    for _ in 0..20 {
        assert_eq!(offer(&mut life, &mut w, &[close]).unwrap().speed, 0.);
    }
    assert_eq!(life.entities.len(), 1);
    // Five cells lies on the excluded boundary even after the wait.
    assert!(offer(&mut life, &mut w, &[hero]).unwrap().speed > 0.);
    assert_eq!(life.entities.len(), 1);
    offer(&mut life, &mut w, &[close]).unwrap();
    assert!(matches!(
        life.brains[&id].hero_gift,
        Some(Waiting(600..=6600))
    ));
    let item = life.entities[1].clone();
    assert!(matches!(item.body, Body::Drop(s) if s == Stack::one(295)));
    assert!(!life.pickups.available(&item));
    assert!(life.pickups.available(&Entity { age: 10, ..item }));
    life = reload(&life);
    assert!(saved_ok(&life));
    assert!(offer(&mut life, &mut w, &[close]).is_none());
    assert_eq!(life.entities.len(), 2);
}

#[test]
fn a_first_tame_preserves_hero_time_and_the_intended_gift_recipient() {
    for recipient in [0, 7] {
        let (mut life, mut w, id) = setup();
        life.relics.award_hero(0, 3);
        life.relics.tick_heroes(&[visitor(0, 3.)]);
        life.brains.get_mut(&id).unwrap().hero_gift = Some(Offering {
            owner: recipient,
            elapsed: 20,
        });
        life.entity([11.5, 116., 6.5], Body::Creature(Creature::Wolf), 8);
        life.time = life.next_id;
        let mut actor = Explorer::default();
        actor.pack.items.belt[0] = Some(Stack::one(352));
        assert!(life.companion_use(&mut w, visitor(0, 3.).feet, &mut actor, 0, 1));
        assert_ne!(actor.owner, 0);
        life = reload(&life);
        assert!(saved_ok(&life));
        assert_eq!(life.relics.hero_level(0), 0);
        assert_eq!(life.relics.hero_level(actor.owner), 3);
        assert_eq!(life.relics.hero_level(7), 1);

        let owner = if recipient == 0 {
            actor.owner
        } else {
            recipient
        };
        let plan = offer(&mut life, &mut w, &[visitor(owner, 3.)]).unwrap();
        assert_eq!(plan.focus, Some(Focus::Player(owner)));
        assert!(matches!(life.entities[2].body, Body::Drop(s) if s == Stack::one(295)));
        assert!(offer(&mut life, &mut w, &[visitor(owner, 3.)]).is_none());
        assert_eq!(life.entities.len(), 3);

        // The first tame must not reset the time already spent online.
        let local = [visitor(actor.owner, 3.)];
        for _ in 0..47_998 {
            life.relics.tick_heroes(&local);
        }
        assert_eq!(life.relics.hero_level(actor.owner), 3);
        life.relics.tick_heroes(&local);
        assert_eq!(life.relics.hero_level(actor.owner), 0);
        assert_eq!(life.relics.hero_level(7), 1);
    }
}

#[test]
fn interruption_timeout_or_expiry_retires_the_offer_without_paying_again() {
    let (mut base, mut w, id) = setup();
    base.brains.get_mut(&id).unwrap().hero_gift = Some(Offering {
        owner: 7,
        elapsed: 20,
    });
    let near = visitor(7, 3.);
    for reason in [
        "occluded",
        "expired",
        "other hero",
        "timeout",
        "bell",
        "night",
        "absent",
    ] {
        let mut life = reload(&base);
        let mut players = vec![near];
        match reason {
            "occluded" => {
                w.set(10, 117, 8, Block::Stone);
            }
            "expired" => {
                for _ in 0..48_000 {
                    life.relics.tick_heroes(&[near]);
                }
                assert_eq!(life.relics.hero_level(7), 0);
            }
            "other hero" => {
                life.relics.award_hero(2, 5);
                players.push(visitor(2, -3.));
            }
            "timeout" => {
                life.brains.get_mut(&id).unwrap().hero_gift = Some(Offering {
                    owner: 7,
                    elapsed: 100,
                })
            }
            "bell" => life.brains.get_mut(&id).unwrap().bell_refuge = Some(([8, 116, 8], 99)),
            "night" => life.set_world_time(15_000),
            _ => players.clear(),
        }
        assert!(offer(&mut life, &mut w, &players).is_none(), "{reason}");
        w.set(10, 117, 8, Block::Air);
        assert_eq!(life.entities.len(), 1, "{reason}");
        assert!(
            matches!(life.brains[&id].hero_gift, Some(Waiting(600..=6600))),
            "{reason}"
        );
    }
}

#[test]
fn a_real_daytime_turn_tosses_to_the_hero_and_keeps_the_cooldown_after_reload() {
    let (mut life, mut w, id) = setup();
    let hero = visitor(7, 3.);
    life.brains.get_mut(&id).unwrap().hero_gift = Some(Offering {
        owner: 7,
        elapsed: 20,
    });
    life.step_world(&mut w, &[hero.feet], &[hero]);
    let drops = |life: &Life| {
        life.entities
            .iter()
            .filter(|e| matches!(e.body, Body::Drop(s) if s == Stack::one(295)))
            .map(|e| e.at[0])
            .collect::<Vec<_>>()
    };
    let first = drops(&life);
    assert_eq!(first.len(), 1);
    life = reload(&life);
    life.step_world(&mut w, &[hero.feet], &[hero]);
    let later = drops(&life);
    assert_eq!(later.len(), 1);
    assert!(later[0] > first[0]);
}

#[test]
fn gift_clock_is_optional_bounded_and_belongs_to_a_villager() {
    let (base, _, id) = setup();
    let mut life = reload(&base);
    assert_eq!(life.brains[&id].hero_gift, None);
    assert!(saved_ok(&life));
    assert_eq!(Gift::cooldown(0), Waiting(FIRST));
    assert_eq!(Gift::cooldown(6000), Waiting(LONGEST));
    for (gift, valid) in [
        (Waiting(0), true),
        (Waiting(6600), true),
        (Waiting(6601), false),
        (
            Offering {
                owner: 7,
                elapsed: 100,
            },
            true,
        ),
        (
            Offering {
                owner: 7,
                elapsed: 101,
            },
            false,
        ),
    ] {
        life.brains.get_mut(&id).unwrap().hero_gift = Some(gift);
        assert_eq!(saved_ok(&reload(&life)), valid);
    }
    let brain = life.brains.get_mut(&id).unwrap();
    brain.kind = Creature::Cow;
    brain.hero_gift = Some(Waiting(5));
    assert!(!saved_ok(&reload(&life)));
}
