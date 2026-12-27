use super::*;

fn eggs() -> impl Iterator<Item = (Stack, Creature)> {
    use Creature::*;
    [TropicalFish, Cod, Salmon, Pufferfish]
        .into_iter()
        .enumerate()
        .map(|(i, kind)| {
            (
                Stack {
                    meta: 121 + i as u64,
                    ..Stack::one(383)
                },
                kind,
            )
        })
}

fn check_fry(life: &Life, expected: Creature, egg: Stack) {
    assert_eq!(life.entities.len(), 1);
    let e = &life.entities[0];
    assert_eq!(life.fish_at(e).unwrap().kind(), expected);
    assert_eq!(e.health, 3);
    assert_eq!(life.pick_egg(0), Some(egg));
    assert!(!life.swimmers[&e.id].released);
}

#[test]
fn each_fish_egg_hatches_from_a_hand_and_a_live_dispenser_and_picks_back() {
    for (egg, kind) in eggs() {
        let (mut life, mut world) = tank(false);
        life.rules.spawn_animals = true;
        let mut actor = Explorer::default();
        actor.pack.items.belt[0] = Some(egg);
        use_hand(&mut life, &mut world, &mut actor);
        assert_eq!(actor.pack.items.belt[0], None);
        check_fry(&reload(&life), kind, egg);

        let (mut life, mut world) = tank(true);
        life.rules.spawn_animals = true;
        // Skip the unrelated world population pass on tick one.
        life.time = 10;
        let device = [0, 117, 0];
        let switch = [0, 118, 0];
        for (pos, b) in [(device, Block::Dispenser), (switch, Block::Lever)] {
            world.set(pos[0], pos[1], pos[2], b);
            life.machines
                .edit(&mut world, pos, [0., -1., 0.], [0, -1, 0]);
        }
        assert!(
            life.machines
                .load_dispenser(&mut world, device, 383, egg.meta, 1)
        );
        assert!(life.machines.interact(&mut world, switch, 0));
        for _ in 0..5 {
            life.tick(&mut world, &[FEET]);
        }
        assert_eq!(life.machines.stored_stacks().count(), 0);
        check_fry(&reload(&life), kind, egg);
    }
}

#[test]
fn same_block_cage_swaps_eggs_and_clears_the_saved_species_on_removal() {
    let (mut life, mut world) = tank(false);
    let aim = Aim {
        feet: FEET,
        direction: [0., -0.6, -0.8],
        slot: 0,
        hit: Some((WATER, [0, 116, 1])),
        can_place: true,
    };
    let mut actor = Explorer::default();
    assert!(life.change(&mut world, WATER, Block::SquidSpawner));
    for (egg, kind) in eggs() {
        for repeat in [false, true] {
            actor.pack.items.belt[0] = Some(egg);
            life.act(&mut world, &mut actor, aim, false, Some(Command::Use));
            assert_eq!(actor.pack.items.belt[0], repeat.then_some(egg));
            life = reload(&life);
            assert_eq!(
                life.configured_egg(WATER, world.block_state(WATER))
                    .unwrap()
                    .kind,
                kind
            );
            let local = life.fish_view(FEET, &[]);
            assert!(local.valid(&[]));
            assert_eq!(
                life.cage_views(&world, FEET)[0]
                    .occupant
                    .creature()
                    .unwrap(),
                kind
            );
            assert!(life.cage_views(&world, [21., 116., 0.]).is_empty());
        }
    }
    assert!(life.change(&mut world, WATER, Block::Air));
    assert!(life.change(&mut world, WATER, Block::SquidSpawner));
    assert_eq!(
        reload(&life)
            .configured_egg(WATER, Block::SquidSpawner)
            .unwrap()
            .kind,
        Creature::Squid
    );
    assert_eq!(
        life.cage_views(&world, FEET)[0].occupant,
        SpawnSpec::Adult(Creature::Squid)
    );
}

#[test]
fn nether_evaporation_still_releases_the_bucket_occupant() {
    let mut world = World::with_generator(78, rustcraft_voxel::Generator::Nether);
    for x in -1..=1 {
        for z in -1..=1 {
            for y in 116..=117 {
                world.set(x, y, z, Block::Air);
            }
        }
    }
    for fish in [
        Fish::Cod,
        Fish::Salmon(Size::Large),
        reef(),
        Fish::Pufferfish(Puff::Calm),
    ] {
        let mut l = Life::default();
        let bucket = fish.bucket(2).unwrap();
        assert_eq!(l.release_fish(&mut world, WATER, bucket), Some(325));
        assert_eq!(at(&mut world, WATER), Block::Air);
        let saved = reload(&l);
        let e = &saved.entities[0];
        assert_eq!(saved.fish_at(e), Some(fish));
        assert_eq!(e.health, 2);
    }
}

#[test]
fn fish_drop_one_meal_even_with_looting_and_only_cod_and_salmon_cook_on_fire() {
    for fish in forms() {
        for burning in [false, true] {
            let mut l = Life::default();
            l.fish_arrival(AT, fish, 3, false);
            let mut e = l.entities.remove(0);
            e.health = 0;
            if burning {
                l.burning.insert(e.id, l.time + 10);
            }
            l.creature_loot(&e, 3);
            let meals: Vec<_> = l
                .entities
                .iter()
                .filter_map(|e| match e.body {
                    Body::Drop(s) if s.id != 351 => Some(s),
                    _ => None,
                })
                .collect();
            let id = match fish {
                Fish::Cod => {
                    if burning {
                        350
                    } else {
                        349
                    }
                }
                Fish::Salmon(_) => {
                    if burning {
                        517
                    } else {
                        516
                    }
                }
                Fish::Pufferfish(_) => 518,
                Fish::Tropical(_) => 515,
            };
            assert_eq!(meals, [Stack::one(id)]);
            assert!(reload(&l).swimmers.is_empty());
        }
    }
}
