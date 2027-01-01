use super::*;
fn aim(x: f32) -> Aim {
    Aim {
        feet: [x, 100., 0.],
        direction: [0., 0., -1.],
        slot: 0,
        hit: None,
        can_place: false,
    }
}

#[test]
fn breeding_and_hostile_loot_are_reachable_through_actor_commands() {
    let mut life = Life::default();
    let mut a = Explorer::default();
    let mut w = World::new(39);
    life.rules.spawn_animals = false;
    life.rules.spawn_monsters = false;
    for x in -1..4 {
        for z in -3..0 {
            w.set(x, 100, z, Block::Stone);
        }
    }
    for x in [0., 2.] {
        life.entity([x, 101., -2.], Body::Creature(Creature::Cow), 10);
    }
    a.pack.items.belt[0] = Some(Stack {
        id: 296,
        meta: 0,
        count: 2,
    });
    for x in [0., 2.] {
        life.act(&mut w, &mut a, aim(x), false, Some(Command::Use));
    }
    assert_eq!(life.environment.love.len(), 2);
    // Include the calf's first step. Tick 51 also gives the next
    // creature its deterministic drop in this fixture.
    ticks(&mut life, &mut w, aim(0.).feet, 51);
    assert!(
        life.entities
            .iter()
            .any(|e| e.age == 1 && matches!(e.body, Body::Young(Creature::Cow)))
    );
    assert!(a.pack.items.belt[0].is_none());
    life.entity([5., 101., -2.], Body::Creature(Creature::Enderman), 1);
    life.act(&mut w, &mut a, aim(5.), false, Some(Command::Attack));
    assert!(
        life.entities
            .iter()
            .any(|e| matches!(e.body,Body::Drop(s) if s.id==368))
    );
}

#[test]
fn only_the_wolfs_owner_can_change_its_sitting_state() {
    let mut life = Life::default();
    let mut w = World::new(9);
    let mut a = Explorer::default();
    life.entity([0., 101., -2.], Body::Creature(Creature::Wolf), 10);
    let id = life.entities[0].id;
    while !mix(life.time ^ id).is_multiple_of(3) {
        life.time += 1;
    }
    a.pack.items.belt[0] = Some(Stack::one(352));
    life.act(&mut w, &mut a, aim(0.), false, Some(Command::Use));
    assert_eq!(life.environment.owner.get(&id), Some(&a.owner));
    assert!(life.environment.sitting.contains(&id));
    life.act(
        &mut w,
        &mut Explorer::default(),
        aim(0.),
        false,
        Some(Command::Use),
    );
    assert!(life.environment.sitting.contains(&id));
    life.act(&mut w, &mut a, aim(0.), false, Some(Command::Use));
    assert!(!life.environment.sitting.contains(&id));
}

mod animals;
mod archery;
mod attention;
mod barrage;
mod barter;
mod beam_view;
mod body_motion;
mod caravan;
mod chase;
mod chicken_eggs;
mod companions;
mod constructs;
mod cubes;
mod decisions;
mod ecology;
mod endermen;
mod endermites;
mod feeding;
mod goats;
mod griefing;
mod grove;
mod heat;
mod hops;
mod losses;
mod monsters;
mod panda;
mod polar;
mod simulation;
mod sizes;
mod spells;
mod swarm;
mod swoop;
mod throwing;
mod turtles;
mod tusks;
mod validation;

const Y: i32 = 116;

fn point(x: i32, z: i32) -> Point {
    [x as f32 + 0.5, Y as f32, z as f32 + 0.5]
}

fn player(owner: u64, x: i32) -> (Explorer, Player) {
    let actor = Explorer {
        owner,
        ..Default::default()
    };
    let mut player = Player::new(7);
    player.feet = point(x, 0);
    (actor, player)
}

fn arena() -> (Life, World) {
    arena_in(rustcraft_voxel::Generator::CURRENT)
}

fn arena_in(generator: rustcraft_voxel::Generator) -> (Life, World) {
    let mut w = World::with_generator(7, generator);
    // Entity-count fixtures need an isolated floor. A generated spring
    // far below the pen can now wash moss off a bank and spawn drops.
    for x in -2..=1 {
        for z in -1..=0 {
            w.install(
                rustcraft_voxel::ChunkPos { x, z },
                rustcraft_voxel::Column::empty_for(w.generator()),
            );
        }
    }
    arena_on(w)
}

fn arena_on(mut w: World) -> (Life, World) {
    let mut life = Life::default();
    life.set_world_time(15_000);
    life.rules.spawn_animals = false;
    life.rules.spawn_monsters = false;
    for x in -24..=24 {
        for z in -10..=10 {
            w.set(x, Y - 1, z, Block::Stone);
            for y in Y..=Y + 6 {
                w.set(x, y, z, Block::Air);
            }
        }
    }
    (life, w)
}

fn add(life: &mut Life, kind: Creature, x: i32, z: i32) -> u64 {
    life.entity(point(x, z), Body::Creature(kind), 20);
    life.entities.last().unwrap().id
}

fn mob(life: &Life, id: u64) -> &Entity {
    life.entities.iter().find(|e| e.id == id).unwrap()
}

fn ticks(life: &mut Life, w: &mut World, player: Point, count: usize) {
    for _ in 0..count {
        life.tick(w, &[player]);
    }
}

mod fangs;
mod happy_ghast;
mod harvest;
mod mouth;
mod records;
mod recovery;
mod sunlight;
mod trader_drink;
mod transformation;
mod villager_cases;

#[test]
fn sulfur_spring_renews_mob_nausea_and_raises_creatures_and_drops() {
    let mut life = Life::default();
    life.rules.spawn_animals = false;
    life.rules.spawn_monsters = false;
    let mut w = World::new(91);
    let feet = [15.5, 101., -15.5];
    w.set(15, 99, -16, Block::Lava);
    w.set(15, 100, -16, Block::PotentSulfur);
    w.set(15, 101, -16, Block::Water);
    life.entity(feet, Body::Creature(Creature::Cow), 10);
    let cow = life.entities[0].id;
    life.entity(feet, Body::Drop(Stack::one(4249)), 5);
    life.tick(&mut w, &[[18.5, 101., -15.5]]);
    let dose = crate::alchemy::SULFUR_GAS;
    assert_eq!(life.alchemy.active(cow, dose.effect), Some(dose));
    assert_eq!(life.entities.len(), 2);
    for e in &life.entities {
        assert!(e.at[1] > 101.4, "{e:?}");
    }
}

#[test]
fn dripstone_landings_hurt_ground_creatures_and_contained_lava_is_lethal_to_a_chick() {
    let (life, mut w) = arena();
    let feet = [0.5, Y as f32 + 0.3125, 0.5];
    w.set(0, Y, 0, Block::LavaCauldron);
    for protected in [false, true] {
        let mut l = life.clone();
        l.entity(feet, Body::Young(Creature::Chicken), 4);
        let id = l.next_id;
        if protected {
            l.alchemy.apply_coating(
                id,
                Creature::Chicken,
                crate::alchemy::Dose {
                    effect: crate::alchemy::Effect::FireResistance,
                    ticks: 200,
                    amplifier: 0,
                    splash: false,
                },
            );
        }
        l.tick(&mut w, &[point(5, 0)]);
        assert_eq!(
            l.entities.iter().find(|e| e.id == id).map(|e| e.health),
            protected.then_some(4)
        );
        assert!(!l.burning.contains_key(&id));
        assert_eq!(w.get(0, Y, 0), Block::LavaCauldron);
    }
    w.set(3, Y, 0, Block::PointedDripstone);
    let mut nav = navigation::Navigation::default();
    for (kind, expected) in [(Creature::Pig, Some(7)), (Creature::Chicken, None)] {
        let landing = [3.5, Y as f32 + 0.6875, 0.5];
        let high = [3.5, landing[1] + 4., 0.5];
        let mid = [3.5, landing[1] + 1., 0.5];
        assert_eq!(
            nav.impalement(&mut w, Mob::unowned(kind, high, false), mid),
            None
        );
        let save = serde_json::to_vec(&nav).unwrap();
        nav = serde_json::from_slice(&save).unwrap();
        assert_eq!(
            nav.impalement(&mut w, Mob::unowned(kind, mid, false), landing),
            expected
        );
    }
}
