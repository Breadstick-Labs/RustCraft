//! Drive the same observer and visibility path used by the host. These
//! checks cover snapshots after movement. Unit tests check exact admission.
use rustcraft_survival::{
    Difficulty, Stack,
    life::{Body, Creature, Explorer, Life},
    progress::Mode,
};
use rustcraft_voxel::{ChunkPos, Generator, World, player::Player};

fn fresh(seed: u64, g: Generator) -> (World, Player, Life) {
    let mut world = World::with_generator(seed, g);
    let p = Player::at_spawn(&mut world);
    let q = ChunkPos::at(p.feet[0].floor() as i32, p.feet[2].floor() as i32);
    for dx in -3..=3 {
        for dz in -3..=3 {
            world.column(ChunkPos {
                x: q.x + dx,
                z: q.z + dz,
            });
        }
    }
    (world, p, Life::default())
}

fn visible_creatures(l: &Life, p: &Player) -> Vec<Creature> {
    l.visible(p.feet)
        .into_iter()
        .filter_map(|e| match e.body {
            Body::Creature(k) | Body::Young(k) => Some(k),
            _ => None,
        })
        .collect()
}

#[test]
fn unrelated_objects_do_not_starve_newly_loaded_land() {
    for distant_population in [false, true] {
        let (mut w, p, mut l) = fresh(3_905_553, Generator::Trials);
        for i in 0..300 {
            let body = if distant_population {
                Body::Creature(Creature::Pig)
            } else {
                Body::Drop(Stack::one(4))
            };
            l.entity([1024. + 4. * i as f32, 120., 2048.], body, 10);
        }
        let a = Explorer::default();
        l.tick_players(&mut w, [(&a, &p)]);
        assert!(!visible_creatures(&l, &p).is_empty());
    }
}

#[test]
fn eligibility_survives_switching_between_disabled_creative_and_peaceful() {
    let (mut w, p, mut l) = fresh(64, Generator::Trials);
    let mut a = Explorer::default();
    l.rules.spawn_animals = false;
    l.rules.spawn_monsters = false;
    for _ in 0..20 {
        l.tick_players(&mut w, [(&a, &p)]);
    }
    assert!(visible_creatures(&l, &p).is_empty());
    l.rules.spawn_animals = true;
    l.rules.spawn_monsters = true;
    l.rules.difficulty = Difficulty::Peaceful;
    a.mode = Mode::Creative;
    a.vitals.health = 0;
    for _ in 0..20 {
        l.tick_players(&mut w, [(&a, &p)]);
    }
    assert!(visible_creatures(&l, &p).is_empty());
    a.vitals.health = 20;
    for _ in 0..20 {
        l.tick_players(&mut w, [(&a, &p)]);
    }
    assert!(!visible_creatures(&l, &p).is_empty());
    a.mode = Mode::Survival;
    l.set_world_time(15000);
    for _ in 0..200 {
        l.tick_players(&mut w, [(&a, &p)]);
    }
    assert!(visible_creatures(&l, &p).iter().all(|k| !k.monster()));
}

#[test]
fn enderman_encounters_share_the_hostile_spawn_switch_with_the_overworld() {
    let (mut w, p, mut l) = fresh(3_905_553, Generator::Trials.end());
    let a = Explorer::default();
    l.rules.spawn_monsters = false;
    for _ in 0..300 {
        l.tick_players(&mut w, [(&a, &p)]);
    }
    assert!(visible_creatures(&l, &p).is_empty());
    assert!(l.encounter.dragon.is_some());
    l.rules.spawn_monsters = true;
    for _ in 0..500 {
        l.tick_players(&mut w, [(&a, &p)]);
    }
    assert!(visible_creatures(&l, &p).contains(&Creature::Enderman));
}
