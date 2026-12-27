use super::*;
use rustcraft_voxel::{ChunkPos, Column, climate::Habitat};

const PAD: Cell = [520, 116, 520];
const POS: Point = [520.5, 116., 520.5];

pub(super) fn plains() -> World {
    let mut w = World::with_generator(11, Generator::Watersheds);
    let q = ChunkPos::at(520, 520);
    for x in q.x - 1..=q.x + 1 {
        for z in q.z - 1..=q.z + 1 {
            w.install(ChunkPos { x, z }, Column::empty_for(w.generator()));
        }
    }
    assert_eq!(w.habitat(520, 116, 520), Habitat::Plains);
    for x in 513..=527 {
        for z in 513..=527 {
            w.set(x, 115, z, Block::Grass);
        }
    }
    w
}

fn night() -> Life {
    let mut l = Life::default();
    l.set_world_time(18_000);
    l
}

pub(super) fn horseman(w: &mut World, young: bool) -> (Life, Jockey) {
    let mut l = night();
    assert!(l.try_group(w, PAD, ZombieHorse, if young { 6690 } else { 1542 }));
    assert_eq!(l.entities.len(), 2);
    let [j] = l.jockeys[..] else {
        panic!("no rider")
    };
    let mount = unique(&l.entities, j.mount).unwrap();
    let e = unique(&l.entities, j.rider).unwrap();
    assert!(matches!(mount.body, Body::Creature(ZombieHorse)));
    assert_eq!(mount.at, POS);
    assert!(matches!(
        e.body,
        Body::Creature(Zombie) | Body::Young(Zombie)
    ));
    assert_eq!(matches!(e.body, Body::Young(_)), young);
    assert_eq!(e.weapon(), Weapon::IronSpear);
    assert_eq!(e.at, above(POS, if young { 1.13125 } else { 0.61875 }));
    assert!(l.wild_since.contains_key(&j.rider));
    assert!(l.wild_since.contains_key(&j.mount));
    l.rules.spawn_monsters = false;
    l.rules.spawn_animals = false;
    (load(&l), j)
}

#[test]
fn natural_horseman_has_a_real_spear_and_independent_ages() {
    let mut w = plains();
    for young in [false, true] {
        let (l, j) = horseman(&mut w, young);
        assert!(j.linked(&l.entities));
    }
    let mut l = night();
    l.spawn_creature(POS, ZombieHorse);
    assert_eq!(l.entities.len(), 1);
    assert!(l.jockeys.is_empty());
}

#[test]
fn horseman_requires_dark_grass_and_clear_space_for_both_arrivals() {
    let mut w = plains();
    let [x, y, z] = PAD;
    for floor in [Block::Stone, Block::Dirt, Block::Mycelium] {
        w.set(x, y - 1, z, floor);
        assert!(!night().try_group(&mut w, PAD, ZombieHorse, 1542));
    }
    w.set(x, y - 1, z, Block::Grass);
    w.set(x + 13, y, z, Block::Torch);
    assert_eq!(w.light_at(PAD, 0), 1);
    assert!(!night().try_group(&mut w, PAD, ZombieHorse, 1542));
    w.set(x + 13, y, z, Block::Air);
    assert_eq!(w.light_at(PAD, 0), 0);
    let mut day = night();
    day.set_world_time(6000);
    assert!(!day.try_group(&mut w, PAD, ZombieHorse, 1542));
    for a in x - 2..=x + 2 {
        for b in z - 2..=z + 2 {
            w.set(a, y + 3, b, Block::Stone);
        }
    }
    horseman(&mut w, false);
    for i in 0..4 {
        let mut l = night();
        match i {
            0 => {
                w.set(x, y + 2, z, Block::Stone);
            }
            1 => {
                w.set(x, y + 2, z, Block::Air);
                l.entity(above(POS, 2.), Body::Creature(Chicken), 4);
            }
            2 => l.growth_players.push(above(POS, 2.)),
            _ => {
                for _ in 0..255 {
                    l.entity([80., 100., 80.], Body::Creature(Chicken), 4);
                }
            }
        }
        let before = l.next_id;
        assert!(!l.try_group(&mut w, PAD, ZombieHorse, 1542), "{i}");
        assert_eq!(l.next_id, before);
        assert!(l.jockeys.is_empty());
    }
}

#[test]
fn horseman_releases_both_survivors_and_cannot_share_the_saddle() {
    let mut w = plains();
    let (base, j) = horseman(&mut w, false);
    for id in [j.rider, j.mount] {
        let mut l = load(&base);
        let rider = unique(&l.entities, j.rider).unwrap().clone();
        let e = l
            .entities
            .remove(l.entities.iter().position(|e| e.id == id).unwrap());
        assert_eq!(l.jockey_vehicle(&rider), Some(ZombieHorse));
        l.finish_creature(&mut w, e, 0);
        assert!(l.jockey_vehicle(&rider).is_none());
        assert!(load(&l).jockeys.is_empty());
        for _ in 0..12 {
            l.tick(&mut w, &[POS]);
        }
        let survivor = unique(&l.entities, if id == j.mount { j.rider } else { j.mount }).unwrap();
        assert_eq!(survivor.at[1], POS[1]);
    }
    let mut l = load(&base);
    l.rules.difficulty = Difficulty::Peaceful;
    l.tick(&mut w, &[POS]);
    l = load(&l);
    assert!(l.jockeys.is_empty());
    assert!(unique(&l.entities, j.mount).is_some());
    assert!(unique(&l.entities, j.rider).is_none());
    let away = [650., 116., 520.5];
    for touched in [true, false] {
        let mut l = load(&base);
        if touched {
            let mut a = Explorer {
                owner: 5,
                ..Default::default()
            };
            let aim = Aim {
                feet: [520.5, 116., 522.5],
                direction: [0., -0.45, -0.893],
                hit: None,
                slot: 0,
                can_place: false,
            };
            l.act(&mut w, &mut a, aim, false, Some(Command::Use));
            assert!(a.mount.is_none());
            assert!(!l.wild_since.contains_key(&j.mount));
        }
        l = load(&l);
        for _ in 0..2 {
            l.tick(&mut w, &[away]);
        }
        assert_eq!(load(&l).entities.len(), if touched { 2 } else { 0 });
    }
}

#[test]
fn spear_rider_can_steer_and_strike_from_the_saddle_after_reload() {
    let mut w = plains();
    let mut player = Player::in_world(&w);
    player.feet = [520.5, 116., 526.5];
    for young in [false, true] {
        let (base, j) = horseman(&mut w, young);
        for reverse in [false, true] {
            let mut l = load(&base);
            if reverse {
                l.entities.reverse();
            }
            let mut a = Explorer {
                owner: 39,
                ..Default::default()
            };
            a.vitals.food = 16;
            for i in 0..220 {
                if i == 20 {
                    l = load(&l);
                }
                l.tick_players(&mut w, [(&a, &player)]);
                assert!(j.linked(&l.entities));
                l.tick_actor(&mut w, &mut a, player.feet, false);
                if a.vitals.health < 20 {
                    break;
                }
            }
            assert!(
                at(&l, j.mount)[2] > POS[2] + 1.,
                "{young} {reverse} {:?}",
                at(&l, j.mount)
            );
            assert!(
                a.vitals.health < 20,
                "{young} {reverse} {:?}",
                at(&l, j.mount)
            );
        }
    }
}

#[test]
fn peaceful_allows_only_the_unridden_horse_on_an_enabled_monster_turn() {
    let mut w = plains();
    let mut l = night();
    l.rules.difficulty = Difficulty::Peaceful;
    l.rules.spawn_animals = false;
    l.rules.spawn_monsters = false;
    assert!(!l.try_group(&mut w, PAD, ZombieHorse, 1542));
    l.rules.spawn_monsters = true;
    assert!(!l.try_group(&mut w, PAD, Zombie, 1542));
    assert!(l.try_group(&mut w, PAD, ZombieHorse, 1542));
    assert_eq!(l.entities.len(), 1);
    assert!(matches!(l.entities[0].body, Body::Creature(ZombieHorse)));
    assert!(load(&l).jockeys.is_empty());
}

#[test]
fn an_occupied_zombie_horse_can_be_leashed_only_once_tamed() {
    let mut w = plains();
    let (mut l, j) = horseman(&mut w, false);
    let mut a = Explorer {
        owner: 5,
        ..Default::default()
    };
    let aim = Aim {
        feet: [520.5, 116., 522.5],
        direction: [0., -0.45, -0.893],
        hit: None,
        slot: 0,
        can_place: false,
    };
    a.pack.items.belt[0] = Some(crate::Stack::one(420));
    l.act(&mut w, &mut a, aim, false, Some(Command::Use));
    assert!(l.leads.is_empty());
    assert!(a.pack.items.belt[0].is_some());
    l.horses.get_mut(&j.mount).unwrap().tamer = Some(a.owner);
    l.act(&mut w, &mut a, aim, false, Some(Command::Use));
    assert!(l.leads.iter().any(|link| link.holds(j.mount)));
    assert!(!l.wild_since.contains_key(&j.mount));
    assert!(load(&l).valid_horses());
    l.horses.get_mut(&j.mount).unwrap().tamer = None;
    assert!(!l.valid_horses());
}
