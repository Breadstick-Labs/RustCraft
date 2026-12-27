use super::*;

const SUMMON: &str = "/logic summon rabbit killer";

fn rabbit(life: &mut Life, young: bool, coat: u8) -> u64 {
    let body = if young {
        Body::Young(Rabbit)
    } else {
        Body::Creature(Rabbit)
    };
    life.entity(point(0, 0), body, 3);
    life.entities.last_mut().unwrap().paint(coat);
    life.next_id
}

#[test]
fn summon_requires_creative_an_open_top_and_room_for_one_rabbit() {
    let (mut life, mut w) = arena();
    life.rules.spawn_animals = true;
    let (mut a, mut p) = player(1, 0);
    p.yaw = 0.;
    p.pitch = -0.68;
    assert!(life.owner_logic(&mut w, &mut a, &p, SUMMON).is_err());
    a.mode = Mode::Creative;
    life.rules.spawn_animals = false;
    assert!(life.owner_logic(&mut w, &mut a, &p, SUMMON).is_err());
    life.rules.spawn_animals = true;
    a.vitals.health = 0;
    assert!(life.owner_logic(&mut w, &mut a, &p, SUMMON).is_err());
    a.vitals.health = 20;
    for bad in [
        "rabbit",
        "rabbit 99",
        "rabbit killer 1",
        "wolf killer",
        "rabbit Toast",
    ] {
        assert!(
            life.owner_logic(&mut w, &mut a, &p, &format!("/logic summon {bad}"))
                .is_err()
        );
    }
    w.set(0, Y, -1, Block::Stone);
    w.set(0, Y + 1, -1, Block::Stone);
    assert!(life.owner_logic(&mut w, &mut a, &p, SUMMON).is_err());
    w.set(0, Y, -1, Block::Air);
    w.set(0, Y + 1, -1, Block::Air);
    assert!(life.entities.is_empty());
    life.owner_logic(&mut w, &mut a, &p, SUMMON).unwrap();
    assert!(life.owner_logic(&mut w, &mut a, &p, SUMMON).is_err());
    let restored = reload(&life);
    assert_eq!(restored.entities.len(), 1);
    let e = &restored.entities[0];
    assert!(matches!(e.body, Body::Creature(Rabbit)));
    assert_eq!((e.at, e.health, e.form.coat()), (point(0, -2), 3, 7));
    assert_eq!(restored.name_for(e.id), Some("The Killer Bunny"));
}

#[test]
fn attack_damage_and_armor_depend_on_the_underlying_coat_at_both_ages() {
    let (base, mut w) = arena();
    for young in [false, true] {
        for (difficulty, damage) in [
            (Difficulty::Peaceful, 0),
            (Difficulty::Easy, 5),
            (Difficulty::Normal, 8),
            (Difficulty::Hard, 12),
        ] {
            for (coat, name) in [
                (0, "The Killer Bunny"),
                (6, "Toast"),
                (7, "Toast"),
                (7, "The Killer Bunny"),
            ] {
                let mut life = base.clone();
                life.rules.difficulty = difficulty;
                let id = rabbit(&mut life, young, coat);
                life.names.insert(id, name.into());
                let (mut a, mut p) = player(8, 1);
                life.tick_players(&mut w, [(&a, &p)]);
                life.tick_avatar(&mut w, &mut a, &mut p, false);
                let loss = if coat == 7 { damage } else { 0 };
                assert_eq!(
                    a.vitals.health,
                    20 - loss,
                    "{difficulty:?} {young} {coat} {name}"
                );
                assert_eq!(
                    mob(&life, id).physical_damage(3),
                    if coat == 7 { 2 } else { 3 }
                );
                let mut life = reload(&life);
                life.tick_players(&mut w, [(&a, &p)]);
                life.tick_avatar(&mut w, &mut a, &mut p, false);
                assert_eq!(a.vitals.health, 20 - loss);
                assert_eq!(mob(&life, id).form.coat(), coat);
                assert_eq!(
                    life.visible(p.feet)[0].form.coat(),
                    if name == "Toast" { 6 } else { coat }
                );
            }
        }
    }
}

#[test]
fn pursuit_follows_visible_survivors_and_switches_to_a_wolf_when_safe() {
    let (base, mut w) = arena();
    for young in [false, true] {
        let mut life = base.clone();
        life.rules.difficulty = Difficulty::Normal;
        let id = rabbit(&mut life, young, 7);
        let (mut a, mut p) = player(9, 7);
        let (mut b, q) = player(3, 1);
        b.mode = Mode::Creative;
        w.set(3, Y, 0, Block::Stone);
        w.set(3, Y + 1, 0, Block::Stone);
        life.tick_players(&mut w, [(&a, &p), (&b, &q)]);
        assert!(life.brains[&id].plan.focus.is_none());
        w.set(3, Y, 0, Block::Air);
        w.set(3, Y + 1, 0, Block::Air);
        let mut hopped = false;
        for _ in 0..100 {
            life.tick_players(&mut w, [(&a, &p), (&b, &q)]);
            hopped |= mob(&life, id).at[1] > Y as f32 + 0.2;
            life.tick_avatar(&mut w, &mut a, &mut p, false);
            if a.vitals.health < 20 {
                break;
            }
        }
        assert!(hopped);
        assert_eq!(a.vitals.health, 12);
        assert!(mob(&life, id).at[0] > 5.);
        life.rules.difficulty = Difficulty::Peaceful;
        let wolf = add(&mut life, Wolf, 12, 0);
        life.environment.owner.insert(wolf, b.owner);
        life.environment.sitting.insert(wolf);
        for _ in 0..100 {
            life.tick_players(&mut w, [(&a, &p), (&b, &q)]);
            if mob(&life, wolf).health < 20 {
                break;
            }
        }
        assert_eq!(mob(&life, wolf).health, 12);
        assert!(mob(&life, id).at[0] > 10.);
    }
}

#[test]
fn retaliation_prefers_the_attacker_until_they_leave_survival() {
    let (mut life, mut w) = arena();
    life.rules.difficulty = Difficulty::Normal;
    let id = rabbit(&mut life, false, 7);
    let (mut a, p) = player(8, 2);
    let (mut b, q) = player(5, 6);
    life.tick_players(&mut w, [(&a, &p), (&b, &q)]);
    assert_eq!(life.brains[&id].plan.focus, Some(Focus::Player(a.owner)));
    life.alarm(id, b.owner, q.feet);
    life.tick_players(&mut w, [(&a, &p), (&b, &q)]);
    assert_eq!(life.brains[&id].plan.focus, Some(Focus::Player(b.owner)));
    b.mode = Mode::Creative;
    life.tick_players(&mut w, [(&a, &p), (&b, &q)]);
    assert_eq!(life.brains[&id].plan.focus, Some(Focus::Player(a.owner)));
    a.vitals.health = 0;
    life.tick_players(&mut w, [(&a, &p), (&b, &q)]);
    assert!(life.brains[&id].plan.focus.is_none());
}

#[test]
fn an_inherited_killer_coat_survives_growth_but_never_appears_regionally() {
    for &h in rustcraft_voxel::climate::Habitat::ALL {
        for roll in 0..200 {
            assert!(spawn::regional_coat(Rabbit, h, roll) < 6);
        }
    }
    let (mut life, mut w) = arena();
    for x in 0..=1 {
        let id = add(&mut life, Rabbit, x, 0);
        life.entities.last_mut().unwrap().paint(7);
        life.names.insert(id, "Toast".into());
        life.environment.love.insert(id, 600);
    }
    ticks(&mut life, &mut w, point(22, 0), 50);
    let mut life = reload(&life);
    let kit = life
        .entities
        .iter_mut()
        .find(|e| matches!(e.body, Body::Young(Rabbit)))
        .unwrap();
    assert_eq!((kit.form.coat(), kit.health), (7, 3));
    kit.age = Rabbit.growth_ticks() - 1;
    let id = kit.id;
    assert_eq!(life.name_for(id), Some("The Killer Bunny"));
    life.tick(&mut w, &[point(22, 0)]);
    let adult = mob(&life, id);
    assert!(matches!(adult.body, Body::Creature(Rabbit)));
    assert_eq!((adult.form.coat(), adult.health), (7, 3));
    assert_eq!(life.name_for(id), Some("The Killer Bunny"));
}
