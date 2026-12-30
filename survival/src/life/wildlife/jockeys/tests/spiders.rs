use super::*;
use rustcraft_voxel::{ChunkPos, Column};

fn spider(w: &World) -> (Life, Jockey) {
    let mut l = Life::default();
    l.set_world_time(18_000);
    let primary = l.spawn_hatchling(w, Mob::unowned(Spider, SITE, false), 90);
    let [pair] = l.jockeys[..] else {
        panic!("no rider")
    };
    assert_eq!(pair.mount, primary);
    assert_eq!(at(&l, pair.rider), above(SITE, 0.065));
    assert_eq!(l.entities[1].weapon(), Weapon::Bow);
    l.rules.spawn_monsters = false;
    l.rules.spawn_animals = false;
    (load(&l), pair)
}

#[test]
fn natural_spider_roll_and_distant_retirement_keep_the_right_ids() {
    let mut w = World::with_generator(11, Generator::Watersheds);
    let site = [520, 116, 520];
    for x in 30..=34 {
        for z in 30..=34 {
            w.install(ChunkPos { x, z }, Column::empty_for(w.generator()));
        }
    }
    w.set(520, 115, 520, Block::Stone);
    let mut l = Life::default();
    l.set_world_time(18_000);
    assert!(l.try_group(&mut w, site, Spider, 1563));
    let [pair] = l.jockeys[..] else {
        panic!("no natural pair")
    };
    assert_eq!(l.entities.len(), 2);
    assert_eq!(l.entities[1].weapon(), Weapon::Bow);
    let far = [Observer::at([720., 116., 520.])];
    l.retire_wildlife(&World::new(11), &far);
    l = load(&l);
    l.names.insert(pair.mount, "Silk".into());
    l.retire_wildlife(&w, &far);
    assert_eq!(load(&l).jockeys, [pair]);
    l.names.clear();
    l.retire_wildlife(&w, &far);
    l.sync_jockeys();
    assert!(load(&l).jockeys.is_empty());
    assert_eq!(l.entities.len(), 1);
    assert_eq!(l.entities[0].id, pair.rider);
    l.retire_wildlife(&w, &far);
    assert!(l.entities.is_empty());
}

#[test]
fn one_bucket_and_no_extra_occupants_or_loading() {
    let w = pen();
    for slot in 0..100 {
        let roll = (0..).find(|v| mix(v ^ 0x57a1_ada1) % 100 == slot).unwrap();
        let mut l = Life::default();
        l.spawn_hatchling(&w, Mob::unowned(Spider, SITE, false), roll);
        assert_eq!(l.jockeys.len(), usize::from(slot == 0));
    }
    for mode in 0..6 {
        let mut l = Life::default();
        let mut w = pen();
        match mode {
            0 => l.rules.difficulty = Difficulty::Peaceful,
            1 => {
                for _ in 0..255 {
                    l.entity([1., 109., 1.], Body::Creature(Cow), 10);
                }
            }
            2 => l.growth_players.push(above(SITE, 1.)),
            3 => l.entity(above(SITE, 1.), Body::Creature(Cow), 10),
            4 => w = World::new(25),
            _ => {}
        }
        l.entity(
            SITE,
            Body::Creature(if mode == 5 { CaveSpider } else { Spider }),
            12,
        );
        let before = l.next_id;
        l.try_spider_jockey(&w, 90);
        assert_eq!(l.next_id, before);
        assert!(l.jockeys.is_empty());
        if mode == 4 {
            assert!(w.loaded_block(cell(SITE)).is_none());
        }
    }
}

#[test]
fn short_ceiling_only_hurts_the_archer_at_eye_level() {
    for (block, y, hurts) in [
        (Block::Glass, 110, false),
        (Block::Stone, 111, false),
        (Block::Stone, 110, true),
    ] {
        let mut w = pen();
        for x in 0..16 {
            for z in 0..16 {
                w.set(x, y, z, block);
            }
        }
        let (mut l, j) = spider(&w);
        for tick in 1..=21 {
            if tick == 10 {
                l = load(&l);
            }
            l.tick(&mut w, &[[6.5, 109., 13.5]]);
            let lost = if hurts { (tick - 1) / 10 + 1 } else { 0 };
            assert_eq!(
                unique(&l.entities, j.rider).unwrap().health,
                20 - lost,
                "{block:?} y{y} t{tick}"
            );
            assert_eq!(unique(&l.entities, j.mount).unwrap().health, 16);
            assert!(j.linked(&l.entities));
        }
    }
}

#[test]
fn mounted_archer_fires_in_both_orders() {
    let mut w = pen();
    let (original, j) = spider(&w);
    for reversed in [false, true] {
        let mut l = load(&original);
        if reversed {
            l.entities.reverse();
        }
        let target = [6.5, 109., 14.5];
        let mut player = Player::in_world(&w);
        player.feet = target;
        let mut actor = Explorer {
            owner: 39,
            ..Default::default()
        };
        let mut shot = false;
        for tick in 1..=140 {
            if tick == 16 {
                l = load(&l);
            }
            l.tick_players(&mut w, [(&actor, &player)]);
            l.tick_actor(&mut w, &mut actor, target, false);
            assert!(j.linked(&l.entities));
            shot |= l
                .entities
                .iter()
                .any(|e| matches!(e.body, Body::Missile { arrow: true, .. }));
            if actor.vitals.health < 20 {
                break;
            }
        }
        assert!(shot && actor.vitals.health < 20);
    }
}

#[test]
fn freezing_keeps_the_seat_and_current_equipment() {
    let mut w = pen();
    let (mut l, j) = spider(&w);
    let kit = l.entities[1]
        .kit
        .with_armor(0, ArmorMaterial::Iron)
        .with_left_handed(true);
    l.entities[1].kit = kit;
    for x in 0..16 {
        for z in 0..16 {
            w.set(x, 110, z, Block::PowderSnow);
        }
    }
    // The mounted skeleton starts in snow. It shakes on tick 140, then
    // converts after the same 301 ticks as an unmounted skeleton.
    for tick in 1..=442 {
        if tick == 441 {
            l = load(&l);
        }
        l.tick(&mut w, &[[6.5, 109., 13.5]]);
        assert!(j.linked(&l.entities), "t{tick}");
        let e = unique(&l.entities, j.rider).unwrap();
        assert_eq!(e.kit, kit);
        let kind = if tick < 441 { Skeleton } else { Stray };
        assert!(matches!(e.body, Body::Creature(k) if k == kind), "t{tick}");
        assert_eq!(
            e.form == Form::Transforming,
            (140..441).contains(&tick),
            "t{tick}"
        );
    }
    assert_eq!(load(&l).jockeys, [j]);
}
