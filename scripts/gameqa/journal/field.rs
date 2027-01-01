//! Complete both creature checklists with player actions. Each new encounter
//! has prepared terrain and residents. The same player's journal travels on.
use super::*;
use rustcraft_survival::{
    dragon::{Dragon, Phase},
    life::villagers::Outfit,
};
use rustcraft_voxel::Generator;

fn reload_player(actor: &mut Explorer) {
    *actor = serde_json::from_slice(&serde_json::to_vec(actor).unwrap()).unwrap();
    actor.recover_inventory_progress();
}

fn face(feet: [f32; 3], direction: [f32; 3]) -> Aim {
    Aim {
        feet,
        direction,
        slot: 0,
        hit: None,
        can_place: false,
    }
}

fn fight_dragon(a: &mut Explorer) {
    let mut w = World::with_generator(124, Generator::End);
    let mut life = Life::default();
    let far = [120., 65., 0.];
    life.tick(&mut w, &[far]);
    a.pack.items.belt[0] = stack(261, 1);
    a.pack.items.bag[0] = stack(262, 10);
    for [x, y, z] in Dragon::crystal_positions(w.seed()) {
        let shot = face([x - 5., y - 1.62, z], [1., 0., 0.]);
        life.act(&mut w, a, shot, false, Some(Command::Use));
        for _ in 0..20 {
            life.tick(&mut w, &[shot.feet]);
        }
        life.act(&mut w, a, shot, false, Some(Command::ReleaseWeapon));
        for _ in 0..3 {
            life.tick(&mut w, &[shot.feet]);
        }
    }
    assert_eq!(life.encounter.dragon.as_ref().unwrap().crystals, 0);
    life.deliver_progress(a);
    assert!(!a.journal.has(Goal::DragonKill));
    assert_eq!(a.journal.count(Goal::Monsters), 41);
    a.pack.items.belt[0] = stack(276, 1);
    for _ in 0..60 {
        let dragon = life.encounter.dragon.as_ref().unwrap();
        if !matches!(dragon.phase, Phase::Flying) {
            break;
        }
        let [x, y, z] = dragon.head();
        let swing = face([x - 2., y - 1.62, z], [1., 0., 0.]);
        life.act(&mut w, a, swing, false, Some(Command::Attack));
        for _ in 0..10 {
            life.tick(&mut w, &[far]);
        }
    }
    assert!(a.journal.has(Goal::DragonKill));
}

#[test]
fn every_monster_counts_once_across_rejoins_and_the_dragon_finishes_the_list() {
    use Creature::*;
    let mut a = Explorer::default();
    a.owner = 42;
    let mut w = World::with_generator(1, Generator::Void);
    for z in 5..=9 {
        w.set(8, 115, z, Block::Stone);
    }
    let creatures = [
        Blaze,
        Bogged,
        Breeze,
        CamelHusk,
        CaveSpider,
        Creaking,
        Creeper,
        Drowned,
        ElderGuardian,
        Enderman,
        Endermite,
        Evoker,
        Frostbite,
        Ghast,
        Guardian,
        Hoglin,
        Husk,
        MagmaCube,
        Parched,
        Phantom,
        Piglin,
        PiglinBrute,
        Pigman,
        Pillager,
        Ravager,
        Shulker,
        Silverfish,
        Skeleton,
        Slime,
        Spider,
        Stray,
        Vex,
        Vindicator,
        Witch,
        Wither,
        WitherSkeleton,
        Zoglin,
        Zombie,
        ZombieHorse,
        ZombieNautilus,
    ];
    let encounters = creatures
        .into_iter()
        .map(|k| (k, false))
        .chain([(Zombie, true)]);
    let swing = face([8.5, 116., 8.5], [0., -0.6, -0.8]);
    for (kind, infected) in encounters {
        let count = a.journal.count(Goal::Monsters);
        for repeat in [false, true] {
            let mut life = Life::default();
            life.entity([8.5, 116., 6.5], Body::Creature(kind), 1);
            if infected {
                life.entities[0].form = Form::Infected(Outfit::from_code(1, true));
            }
            // Rejoining starts a fresh attack cooldown. A weak first hit
            // can be absorbed even by a target with one health point left.
            a.pack.items.belt[0] = stack(276, 1);
            life.act(&mut w, &mut a, swing, false, None);
            assert_eq!(a.journal.count(Goal::Monsters), count + u32::from(repeat));
            life.time += 20;
            life.act(&mut w, &mut a, swing, false, Some(Command::Attack));
            assert!(
                !life.entities.iter().any(|e| e.id == 1 && e.health != 0),
                "{kind:?}"
            );
            assert_eq!(a.journal.count(Goal::Monsters), count + 1, "{kind:?}");
            reload_player(&mut a);
            assert!(!a.journal.has(Goal::Monsters));
        }
    }
    let mut expected = a.gear.clone();
    expected.gain(100);
    fight_dragon(&mut a);
    reload_player(&mut a);
    assert!(a.journal.has(Goal::Monsters));
    assert_eq!(a.journal.count(Goal::Monsters), 42);
    assert_eq!(
        (a.gear.levels, a.gear.progress),
        (expected.levels, expected.progress)
    );
}

fn feed(life: &mut Life, w: &mut World, a: &mut Explorer, index: usize, food: Stack) {
    let x = life.entities[index].at[0];
    let aim = face([x, 116., 8.5], [0., -0.6, -0.8]);
    a.pack.items.belt[0] = Some(food);
    life.time += 1;
    life.act(w, a, aim, false, Some(Command::Use));
}

fn herd(w: &mut World, a: &mut Explorer, kind: Creature, food: Stack) -> Life {
    use Creature::*;
    let mut life = Life::default();
    life.rules.spawn_animals = false;
    life.rules.spawn_monsters = false;
    for x in 2..=14 {
        for z in 1..=13 {
            w.set(
                x,
                115,
                z,
                if kind == Turtle {
                    Block::Sand
                } else {
                    Block::Stone
                },
            );
            for y in 116..=118 {
                let pool = matches!(kind, Axolotl | Nautilus) && y <= 117;
                w.set(x, y, z, if pool { Block::Water } else { Block::Air });
            }
        }
    }
    if kind == Panda {
        w.set(5, 116, 5, Block::Bamboo);
    }
    let parents = if kind == Mule {
        [Horse, Donkey]
    } else {
        [kind; 2]
    };
    for (parent, x) in parents.into_iter().zip([7.65, 9.35]) {
        let health = match parent {
            Wolf => 40,
            Horse => 30,
            Donkey | Llama => 15,
            _ => parent.species().health,
        };
        life.entity([x, 116., 6.5], Body::Creature(parent), health);
    }
    // Start with tamed adults. A donkey or llama gets its equipment
    // record on the first interaction. No parent has a feeder yet.
    for (i, parent) in parents.into_iter().enumerate() {
        if matches!(parent, Donkey | Llama) {
            feed(&mut life, w, a, i, food);
        }
    }
    if matches!(kind, Horse | Mule | Donkey | Llama | Nautilus | Wolf | Cat) {
        let mut saved = serde_json::to_value(&life).unwrap();
        for id in ["1", "2"] {
            if matches!(kind, Horse | Mule | Donkey | Llama) {
                saved["horses"][id]["tamer"] = a.owner.into();
            } else {
                saved["environment"]["owner"][id] = a.owner.into();
            }
        }
        life = serde_json::from_value(saved).unwrap();
    }
    life
}

#[test]
fn every_pair_credits_the_feeder_on_the_birth_tick_after_a_reload() {
    use Creature::*;
    let mut a = Explorer::default();
    a.owner = 42;
    let mut b = Explorer::default();
    b.owner = 9;
    let mut farmer = Player::from_pose([8.5, 116., 11.5], 0., 0., 0);
    let mut visitor = Player::from_pose([11.5, 116., 11.5], 0., 0., 0);
    let mut w = World::with_generator(50, Generator::Void);
    for (kind, item) in [
        (Armadillo, 375),
        (Axolotl, 519),
        (Bee, 37),
        (Camel, 81),
        (Cat, 349),
        (Chicken, 295),
        (Cow, 296),
        (Donkey, 322),
        (Fox, 199),
        (Frog, 341),
        (Goat, 296),
        (Hoglin, 158),
        (Horse, 322),
        (Llama, 4099),
        (Mooshroom, 296),
        (Mule, 322),
        (Nautilus, 349),
        (Ocelot, 349),
        (Panda, 203),
        (Pig, 585),
        (Rabbit, 37),
        (Sheep, 296),
        (Sniffer, 688),
        (Strider, 158),
        (Turtle, 4282),
        (Wolf, 319),
    ] {
        let food = Stack {
            meta: u64::from(kind == Strider),
            ..Stack::one(item)
        };
        let before = a.journal.count(Goal::BreedAll);
        let mut life = herd(&mut w, &mut a, kind, food);
        for i in 0..2 {
            feed(&mut life, &mut w, &mut a, i, food);
            assert_eq!(
                a.interaction.message(life.time),
                Some(Feedback::Fed),
                "{kind:?}"
            );
            assert_eq!(a.journal.count(Goal::BreedAll), before);
        }
        // Untrusted ocelots run away if they see either player.
        if kind == Ocelot {
            for x in 3..=13 {
                for y in 116..=118 {
                    w.set(x, y, 9, Block::Stone);
                }
            }
        }
        for tick in 1..=51 {
            life.tick_players(&mut w, [(&a, &farmer), (&b, &visitor)]);
            if tick == 25 {
                life = serde_json::from_slice(&serde_json::to_vec(&life).unwrap()).unwrap();
                reload_player(&mut a);
            }
            life.tick_avatar(&mut w, &mut b, &mut visitor, false);
            life.tick_avatar(&mut w, &mut a, &mut farmer, false);
            let count = before + u32::from(tick >= 50);
            assert_eq!(
                a.journal.count(Goal::BreedAll),
                count,
                "{kind:?} tick {tick}"
            );
            assert_eq!(a.journal.has(Goal::BreedAll), count == 26);
            assert!(!b.journal.has(Goal::Breed));
            assert_eq!(b.journal.count(Goal::BreedAll), 0);
        }
    }
    reload_player(&mut a);
    assert!(a.journal.has(Goal::BreedAll));
    assert_eq!((a.gear.levels, a.gear.progress), (6, 7));
}
