use rustcraft_survival::{
    Stack, creative, item, labels,
    life::{Aim, Body, Command, Creature, Explorer, Life, Weapon},
    placement,
    progress::Mode,
};
use rustcraft_voxel::{Block, World};

fn egg(meta: u64) -> Stack {
    Stack {
        meta,
        ..Stack::one(383)
    }
}

fn aim() -> Aim {
    Aim {
        feet: [0.5, 116., 2.5],
        direction: [0., -0.55, -1.],
        hit: Some(([0, 115, 0], [0, 116, 0])),
        slot: 0,
        can_place: true,
    }
}

#[test]
fn eggs_and_the_empty_cage_are_available_to_creative_players() {
    let found: Vec<_> = creative::search("spawn egg").collect();
    assert_eq!(found.len(), 87);
    assert_eq!(labels::name(Some(egg(127))), "Bee Spawn Egg");
    assert!(found.iter().any(|(_, stack, _)| stack.meta == 127));
    assert_eq!(item(383).unwrap().limit, 64);
    assert_eq!(labels::name(Some(egg(91))), "Sheep Spawn Egg");
    let index = creative::PALETTE
        .iter()
        .position(|&key| key == (383, 91))
        .unwrap();
    let mut w = World::new(64);
    let mut life = Life::default();
    let mut actor = Explorer::default();
    for mode in [Mode::Survival, Mode::Hardcore, Mode::Creative] {
        actor.mode = mode;
        for cmd in [
            Command::Inventory,
            Command::CreativeSlot(index as u16),
            Command::Close,
        ] {
            life.act(&mut w, &mut actor, aim(), false, Some(cmd));
        }
        let hand = actor.pack.items.belt[0];
        assert_eq!(
            hand,
            (mode == Mode::Creative).then_some(Stack {
                count: 64,
                ..egg(91)
            })
        );
    }
}

#[test]
fn placing_a_cage_does_not_duplicate_a_natural_dungeon() {
    assert!(creative::search("spawner").any(|(_, s, _)| s.id == 52));
    let empty = placement::block(Stack::one(52)).unwrap();
    assert_ne!(empty, Block::Spawner);
    assert_eq!(empty.launch_id(), 52);
    assert_eq!(placement::pick(empty), Some(Stack::one(52)));
    assert_eq!(placement::pick(Block::Spawner), Some(Stack::one(52)));
}

#[test]
fn a_fresh_use_hatches_the_selected_species_without_throwing_a_chicken_egg() {
    let mut w = World::new(64);
    w.set(0, 115, 0, Block::Stone);
    let mut life = Life::default();
    let mut actor = Explorer::default();
    actor.pack.items.belt[0] = Some(egg(91));
    life.act(&mut w, &mut actor, aim(), false, Some(Command::Use));
    assert!(
        life.entities
            .iter()
            .any(|e| matches!(e.body, Body::Creature(Creature::Sheep)))
    );
    assert_eq!(actor.pack.items.belt[0], None);
}

use rustcraft_survival::eggs::{EGGS, from_meta};

#[test]
fn each_creative_key_hatches_picks_and_configures_the_corresponding_mob() {
    let mut ids = std::collections::HashSet::new();
    let mut w = World::new(64);
    w.set(0, 115, 0, Block::Stone);
    for species in EGGS {
        let mut life = Life::default();
        let mut actor = Explorer::default();
        assert!(ids.insert(species.meta));
        let held = egg(species.meta.into());
        assert!(held.valid());
        assert!(species.preset.is_none());
        assert_eq!(from_meta(held.meta).unwrap().kind, species.kind);
        assert_eq!(
            labels::name(Some(held)),
            format!("{} Spawn Egg", species.name)
        );
        assert_eq!(
            creative::PALETTE
                .iter()
                .filter(|&&entry| entry == (383, species.meta))
                .count(),
            1
        );
        actor.mode = Mode::Creative;
        actor.pack.items.belt[0] = Some(held);
        life.act(&mut w, &mut actor, aim(), false, Some(Command::Use));
        assert_eq!(actor.pack.items.belt[0], Some(held));
        assert_eq!(life.entities.len(), 1, "{}", species.name);
        assert!(
            matches!(life.entities[0].body,Body::Creature(kind)|Body::Young(kind) if kind==species.kind)
        );
        assert_eq!(life.entities[0].at, [0.5, 116., 0.5]);
        actor.pack.items.belt[0] = None;
        let to_mob = Aim {
            feet: [0.5, 116., 3.5],
            direction: [0., if species.kind.fish() { -0.49 } else { -0.4 }, -1.],
            hit: None,
            ..aim()
        };
        life.act(&mut w, &mut actor, to_mob, false, Some(Command::PickBlock));
        assert_eq!(actor.pack.items.belt[0], Some(held), "{}", species.name);
        for existing in [Block::EmptySpawner, Block::Spawner] {
            actor.pack.items.belt[0] = Some(held);
            let mut life = Life::default();
            w.set(0, 115, 0, existing);
            let out = life.act(&mut w, &mut actor, aim(), false, Some(Command::Use));
            assert!(life.entities.is_empty());
            assert_eq!(out.changed, Some([0, 115, 0]));
            assert_eq!(
                life.cage_views(&w, aim().feet)[0].occupant,
                rustcraft_survival::life::SpawnSpec::from_egg(*species)
            );
            assert_eq!(w.get(0, 115, 0), Block::EmptySpawner);
            assert_eq!(
                life.configured_egg([0, 115, 0], Block::EmptySpawner)
                    .unwrap()
                    .meta,
                species.meta
            );
            assert_eq!(placement::pick(Block::EmptySpawner), Some(Stack::one(52)));
            assert_eq!(actor.pack.items.belt[0], None, "{}", species.name);
        }
        w.set(0, 115, 0, Block::Stone);
    }
}

#[test]
fn malformed_metadata_blocked_uses_and_disabled_mobs_never_create_a_substitute() {
    let mut w = World::new(64);
    let mut life = Life::default();
    let mut actor = Explorer::default();
    for meta in [0, 1, 89, 98, 91 + 65536, u64::MAX] {
        assert!(!egg(meta).valid());
        assert!(from_meta(meta).is_none());
        for base in [Block::Stone, Block::EmptySpawner] {
            w.set(0, 115, 0, base);
            actor.pack.items.belt[0] = Some(egg(meta));
            life.act(&mut w, &mut actor, aim(), false, Some(Command::Use));
            assert_eq!(actor.pack.items.belt[0], Some(egg(meta)));
            assert_eq!(w.get(0, 115, 0), base);
        }
    }
    w.set(0, 115, 0, Block::Stone);
    w.set(0, 117, 0, Block::Stone);
    actor.pack.items.belt[0] = Some(egg(91));
    life.act(&mut w, &mut actor, aim(), false, Some(Command::Use));
    assert_eq!(actor.pack.items.belt[0], Some(egg(91)));
    w.set(0, 117, 0, Block::Air);
    for bad in [
        Aim {
            feet: [40., 116., 0.],
            ..aim()
        },
        Aim { hit: None, ..aim() },
        Aim {
            can_place: false,
            ..aim()
        },
        Aim {
            hit: Some(([0, 115, 0], [6, 116, 0])),
            ..aim()
        },
    ] {
        life.act(&mut w, &mut actor, bad, false, Some(Command::Use));
        assert_eq!(actor.pack.items.belt[0], Some(egg(91)));
    }
    life.rules.spawn_animals = false;
    life.act(&mut w, &mut actor, aim(), false, Some(Command::Use));
    assert_eq!(actor.pack.items.belt[0], Some(egg(91)));
    life.rules.difficulty = rustcraft_survival::Difficulty::Peaceful;
    actor.pack.items.belt[0] = Some(egg(54));
    life.act(&mut w, &mut actor, aim(), false, Some(Command::Use));
    assert!(life.entities.is_empty());
    assert_eq!(actor.pack.items.belt[0], Some(egg(54)));
    assert!(!actor.journal.used.contains_key(&383));
}

#[test]
fn child_inherits_parent_dye_and_one_survival_egg_is_consumed() {
    let mut w = World::new(64);
    for x in -3..=3 {
        for z in -3..=3 {
            w.set(x, 115, z, Block::Stone);
        }
    }
    let mut life = Life::default();
    let mut actor = Explorer::default();
    life.entity([0.5, 116., 0.5], Body::Creature(Creature::Sheep), 8);
    life.entities[0].paint(7);
    let target = Aim { hit: None, ..aim() };
    actor.pack.items.belt[0] = Some(egg(90));
    life.act(&mut w, &mut actor, target, false, Some(Command::Use));
    assert_eq!(actor.pack.items.belt[0], Some(egg(90)));
    actor.pack.items.belt[0] = Some(Stack {
        count: 2,
        ..egg(91)
    });
    life.act(&mut w, &mut actor, target, false, Some(Command::Use));
    assert_eq!(actor.pack.items.belt[0], Some(egg(91)));
    assert_eq!(life.entities.len(), 2);
    assert!(matches!(
        life.entities[1].body,
        Body::Young(Creature::Sheep)
    ));
    assert_eq!(life.entities[1].form.coat(), 7);
}

#[test]
fn all_faces_and_partial_floors_resolve_the_open_side() {
    let mut w = World::new(64);
    w.set(0, 115, 0, Block::Stone);
    for adjacent in [
        [0, 116, 0],
        [0, 114, 0],
        [1, 115, 0],
        [-1, 115, 0],
        [0, 115, 1],
        [0, 115, -1],
    ] {
        let mut life = Life::default();
        let mut actor = Explorer::default();
        actor.pack.items.belt[0] = Some(egg(54));
        let target = Aim {
            hit: Some(([0, 115, 0], adjacent)),
            ..aim()
        };
        life.act(&mut w, &mut actor, target, false, Some(Command::Use));
        let [x, y, z] = life.entities[0].at;
        assert_eq!(x, adjacent[0] as f32 + 0.5);
        assert_eq!(z, adjacent[2] as f32 + 0.5);
        assert!(if adjacent[1] == 114 {
            y < 114.
        } else {
            y == adjacent[1] as f32
        });
    }
    w.set(0, 115, 0, Block::Slab);
    let mut life = Life::default();
    let mut actor = Explorer::default();
    actor.pack.items.belt[0] = Some(egg(91));
    life.act(&mut w, &mut actor, aim(), false, Some(Command::Use));
    assert_eq!(life.entities[0].at[1], 115.5);
}

#[test]
fn real_rays_prefer_a_reachable_wall_then_fall_back_to_fluid_sources() {
    let mut w = World::new(64);
    let mut player = rustcraft_voxel::player::Player::in_world(&w);
    player.relocate([0.5, 115., 2.5]);
    player.pitch = 0.;
    player.yaw = 0.;
    for (fluid, meta, kind) in [
        (Block::Water, 94, Creature::Squid),
        (Block::Water, 125, Creature::GlowSquid),
        (Block::Lava, 62, Creature::MagmaCube),
    ] {
        let hand = Some(egg(meta));
        w.set(0, 116, 0, fluid);
        w.set(0, 116, -2, Block::Stone);
        let wall = placement::target(&mut w, &player, hand).unwrap();
        assert_eq!(wall.hit.0, [0, 116, -2]);
        w.set(0, 116, -2, Block::Air);
        assert!(placement::target(&mut w, &player, Some(Stack::one(344))).is_none());
        let source = placement::target(&mut w, &player, hand).unwrap();
        assert_eq!(source.hit.0, [0, 116, 0]);
        let mut life = Life::default();
        let mut actor = Explorer::default();
        actor.pack.items.belt[0] = hand;
        let ray = Aim {
            hit: Some(source.hit),
            feet: player.feet,
            direction: player.forward().to_array(),
            slot: 0,
            can_place: source.clear_of(&player),
        };
        life.act_from(
            &mut w,
            &mut actor,
            ray,
            false,
            Some(Command::Use),
            Some(&player),
        );
        assert_eq!(w.get(0, 116, 0), fluid);
        assert_eq!(actor.pack.items.belt[0], None);
        assert_eq!(life.entities.len(), 1);
        assert!(matches!(life.entities[0].body,Body::Creature(k)|Body::Young(k) if k==kind));
        assert_eq!(life.entities[0].at, [0.5, 116., 0.5], "{kind:?}");
    }
    w.set(0, 116, 0, Block::FlowingWater);
    assert!(placement::target(&mut w, &player, Some(egg(94))).is_none());
}

#[test]
fn ordinary_egg_replaces_chamber_rules_once_even_when_the_species_agrees() {
    let mut w = World::new(64);
    let mut life = Life::default();
    let mut actor = Explorer::default();
    w.set(0, 115, 0, Block::TrialSlowSkeletonSpawner);
    for changed in [true, false] {
        actor.pack.items.belt[0] = Some(egg(51));
        let out = life.act(&mut w, &mut actor, aim(), false, Some(Command::Use));
        assert_eq!(out.changed.is_some(), changed);
        assert_eq!(actor.pack.items.belt[0].is_none(), changed);
        let block = w.get(0, 115, 0);
        let occupant = life.configured_egg([0, 115, 0], block).unwrap();
        assert_eq!(occupant.kind, Creature::Skeleton);
        assert!(!occupant.chamber());
    }
}

#[test]
fn silk_touch_destroys_cages_and_releases_xp_without_dropping_a_spawn_source() {
    let mut w = World::new(64);
    let mut pick = Stack::one(278);
    pick.enchant(
        (0..4096)
            .filter_map(|seed| rustcraft_survival::enchant::roll(278, 40, seed))
            .find(|s| s.level(33) == 1)
            .unwrap(),
    );
    for &b in Block::ALL.iter().filter(|b| b.launch_id() == 52) {
        let mut life = Life::default();
        let mut actor = Explorer::default();
        w.set(0, 115, 0, b);
        actor.pack.items.belt[0] = Some(pick);
        for _ in 0..500 {
            life.time += 1;
            if life
                .act(&mut w, &mut actor, aim(), true, None)
                .changed
                .is_some()
            {
                break;
            }
        }
        assert_eq!(w.get(0, 115, 0), Block::Air);
        assert!(w.spawners_near(aim().feet).next().is_none());
        assert!(
            life.entities
                .iter()
                .all(|e| !matches!(e.body, Body::Drop(_)))
        );
        assert_eq!(life.encounter.view(aim().feet).rewards.len(), 1);
    }
}

#[test]
fn creative_pick_ignores_out_of_range_hotbar_slots() {
    let mut w = World::new(64);
    let mut actor = Explorer::default();
    actor.mode = Mode::Creative;
    actor.pack.items.belt[0] = Some(Stack::one(52));
    let original = actor.pack.items.belt;
    let mut life = Life::default();
    life.entity([0.5, 116., 0.5], Body::Creature(Creature::Sheep), 8);
    for slot in [original.len(), usize::MAX] {
        let target = Aim {
            slot,
            hit: None,
            ..aim()
        };
        life.act(&mut w, &mut actor, target, false, Some(Command::PickBlock));
        assert_eq!(actor.pack.items.belt, original);
    }
}

#[test]
fn slime_and_magma_cube_eggs_use_all_three_natural_sizes() {
    let mut w = World::new(64);
    w.set(0, 115, 0, Block::Stone);
    for (meta, kind) in [(55, Creature::Slime), (62, Creature::MagmaCube)] {
        let mut sizes = [false; 3];
        let mut life = Life::default();
        let mut actor = Explorer::default();
        for _ in 0..32 {
            life.entities.clear();
            life.time += 1;
            actor.pack.items.belt[0] = Some(egg(meta));
            life.act(&mut w, &mut actor, aim(), false, Some(Command::Use));
            assert_eq!(life.entities.len(), 1);
            let e = &life.entities[0];
            match (e.body, e.cube_size()) {
                (Body::Young(k), Some(1)) if k == kind => {
                    assert_eq!(e.health, 1);
                    sizes[0] = true;
                }
                (Body::Creature(k), Some(2)) if k == kind => {
                    assert_eq!(e.health, 4);
                    sizes[1] = true;
                }
                (Body::Creature(k), Some(4)) if k == kind => {
                    assert_eq!(e.health, 16);
                    sizes[2] = true;
                }
                _ => panic!("wrong egg outcome"),
            }
        }
        assert_eq!(sizes, [true; 3]);
    }
}

// Spawn Egg §Usage. A matching adult or young target gets the baby route.
// A species mismatch must not pass through the animal to the pad behind it.
#[test]
fn apiary_egg_chooses_an_adult_in_open_air_and_a_child_at_either_age() {
    let mut w = World::new(64);
    w.set(0, 115, 0, Block::Stone);
    let mut l = Life::default();
    let mut a = Explorer::default();
    a.pack.items.belt[0] = Some(egg(127));
    l.act(&mut w, &mut a, aim(), false, Some(Command::Use));
    assert_eq!(a.pack.items.belt[0], None);
    assert_eq!(l.entities.len(), 1);
    assert!(matches!(l.entities[0].body, Body::Creature(Creature::Bee)));
    w.set(0, 115, 0, Block::Air);
    for body in [Body::Creature(Creature::Bee), Body::Young(Creature::Bee)] {
        for (mode, meta, child) in [
            (Mode::Survival, 127, true),
            (Mode::Creative, 127, true),
            (Mode::Survival, 91, false),
        ] {
            let mut l = Life::default();
            l.entity([0.5, 116., 0.5], body, 10);
            let mut a = Explorer::default();
            a.mode = mode;
            let held = Stack {
                count: 2,
                ..egg(meta)
            };
            a.pack.items.belt[0] = Some(held);
            let target = Aim {
                feet: [0.5, 116., 3.5],
                direction: [0., -0.49, -1.],
                hit: None,
                ..aim()
            };
            l.act(&mut w, &mut a, target, false, Some(Command::Use));
            let count = if child && mode == Mode::Survival {
                1
            } else {
                2
            };
            assert_eq!(
                a.pack.items.belt[0],
                Some(Stack { count, ..egg(meta) }),
                "{body:?} {mode:?} {meta}"
            );
            assert_eq!(l.entities.len(), 1 + usize::from(child));
            if child {
                assert!(matches!(l.entities[1].body, Body::Young(Creature::Bee)));
                assert_eq!((l.entities[1].health, l.entities[1].form.coat()), (10, 0));
                assert_ne!(l.entities[1].id, l.entities[0].id);
            }
        }
    }
}

#[test]
fn matching_land_animal_eggs_produce_offspring_and_never_consume_a_mismatch() {
    let mut w = World::new(64);
    for x in -4..=4 {
        for z in -4..=4 {
            w.set(x, 115, z, Block::Grass);
        }
    }
    for entry in EGGS.iter().filter(|e| e.meta >= 132) {
        let mut life = Life::default();
        let mut actor = Explorer::default();
        life.entity([0.5, 116., 0.5], Body::Creature(entry.kind), 6);
        let target = Aim { hit: None, ..aim() };
        actor.pack.items.belt[0] = Some(egg(90));
        life.act(&mut w, &mut actor, target, false, Some(Command::Use));
        // An allay accepts even an unrelated egg as a sample. Retrieve
        // that exact stack before checking that its own egg also stays intact.
        if entry.kind == Creature::Allay {
            assert_eq!(actor.pack.items.belt[0], None);
            life.act(&mut w, &mut actor, target, false, Some(Command::Use));
        }
        assert_eq!(actor.pack.items.belt[0], Some(egg(90)), "{}", entry.name);
        assert_eq!(life.entities.len(), 1);
        let matching = egg(entry.meta.into());
        actor.pack.items.belt[0] = Some(Stack {
            count: 2,
            ..matching
        });
        life.act(&mut w, &mut actor, target, false, Some(Command::Use));
        if entry.kind == Creature::Allay {
            assert_eq!(life.entities.len(), 1);
            assert_eq!(actor.pack.items.belt[0], Some(matching));
            let v = life.village_view(target.feet, actor.owner, &life.visible(target.feet));
            assert_eq!(v.allay_item(life.entities[0].id), Some(matching));
            continue;
        }
        if !matches!(
            entry.kind,
            Creature::Armadillo
                | Creature::Husk
                | Creature::Frostbite
                | Creature::Drowned
                | Creature::SulfurCube
                | Creature::Ocelot
                | Creature::PolarBear
                | Creature::Rabbit
                | Creature::Cat
                | Creature::Goat
                | Creature::Fox
                | Creature::Panda
                | Creature::Piglin
                | Creature::Hoglin
                | Creature::Zoglin
                | Creature::Strider
                | Creature::Sniffer
                | Creature::Donkey
                | Creature::Mule
                | Creature::Llama
                | Creature::TraderLlama
                | Creature::Camel
                | Creature::SkeletonHorse
                | Creature::ZombieHorse
                | Creature::HappyGhast
                | Creature::Turtle
                | Creature::Dolphin
                | Creature::Nautilus
                | Creature::Axolotl
        ) {
            assert_eq!(life.entities.len(), 1);
            assert_eq!(
                actor.pack.items.belt[0],
                Some(Stack {
                    count: 2,
                    ..matching
                })
            );
            continue;
        }
        assert_eq!(actor.pack.items.belt[0], Some(matching), "{}", entry.name);
        assert_eq!(life.entities.len(), 2);
        assert!(matches!(life.entities[1].body,Body::Young(k) if k==entry.kind));
        let child = &life.entities[1];
        if let Some(hp) = match entry.kind {
            Creature::Husk | Creature::Frostbite | Creature::Drowned => {
                Some(entry.kind.species().health)
            }
            Creature::SulfurCube => Some(4),
            Creature::Piglin => Some(16),
            Creature::Hoglin | Creature::Zoglin => Some(40),
            Creature::Strider => Some(20),
            Creature::Sniffer => Some(14),
            Creature::Turtle | Creature::Dolphin | Creature::Nautilus | Creature::Axolotl => {
                Some(entry.kind.species().health)
            }
            _ => None,
        } {
            assert_eq!((child.health, child.weapon()), (hp, Weapon::Bare));
        }
    }
}

#[test]
fn nether_egg_rolls_preserve_age_equipment_and_child_health() {
    use Creature::*;
    use Weapon::*;
    let mut w = World::new(64);
    w.set(0, 115, 0, Block::Stone);
    for (meta, kind, hp) in [
        (142, Piglin, 16),
        (143, PiglinBrute, 50),
        (144, Hoglin, 40),
        (145, Zoglin, 40),
        (146, WitherSkeleton, 20),
        (147, Strider, 20),
    ] {
        let mut young = 0;
        let mut arms = [0; 3];
        for t in 0..256 {
            let mut life = Life::default();
            life.time = t;
            let mut actor = Explorer::default();
            actor.pack.items.belt[0] = Some(egg(meta));
            life.act(&mut w, &mut actor, aim(), false, Some(Command::Use));
            assert_eq!(life.entities.len(), 1, "{kind:?} {t}");
            assert!(actor.pack.items.belt[0].is_none());
            let e = &life.entities[0];
            assert_eq!(e.health, hp);
            match e.body {
                Body::Young(k) if k == kind => {
                    young += 1;
                    assert_eq!(e.weapon(), Bare);
                }
                Body::Creature(k) if k == kind => match k {
                    Piglin => {
                        arms[match e.weapon() {
                            Crossbow => 0,
                            GoldenSword => 1,
                            GoldenSpear => 2,
                            other => panic!("{other:?}"),
                        }] += 1
                    }
                    PiglinBrute => assert_eq!(e.weapon(), GoldenAxe),
                    WitherSkeleton => assert_eq!(e.weapon(), StoneSword),
                    _ => assert_eq!(e.weapon(), Bare),
                },
                _ => panic!("unexpected hatch {kind:?} {t}"),
            }
        }
        if matches!(kind, Piglin | Hoglin | Zoglin) {
            assert!((32..=73).contains(&young), "{kind:?} {young}");
        } else {
            assert_eq!(young, 0);
        }
        if kind == Piglin {
            assert!(arms.into_iter().all(|n| n > 0), "{arms:?}");
        }
    }
}
