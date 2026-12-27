//! Generated structures must activate through the same world index as player cages.
use super::*;
use rustcraft_voxel::{
    ChunkPos,
    structures::{Kind::*, preview},
};

fn occupants(world: &World, p: Cell) -> Vec<Block> {
    world
        .spawners_near(center(p))
        .filter_map(|(at, b)| (at == p).then_some(b))
        .collect()
}

#[test]
fn structure_eggs_survive_streaming_and_respect_replacements() {
    for kind in [
        MonsterRoom,
        Mineshaft,
        Stronghold,
        WoodlandMansion,
        NetherFortress,
        BastionRemnant,
        TrialChambers,
    ] {
        let view = preview(kind);
        let g = kind.generator();
        let mut w = World::with_generator(view.seed, g);
        let mut count = 0;
        for (local, b) in view
            .blocks
            .into_iter()
            .filter(|(_, b)| matches!(b.launch_id(), 52 | 4318))
        {
            let p @ [x, y, z] = std::array::from_fn(|i| view.origin[i] + local[i]);
            let pos = ChunkPos::at(x, z);
            let egg = crate::eggs::configured(b).unwrap();
            count += 1;
            println!("{kind:?} {p:?} {b:?} {}", egg.name);
            assert!(match kind {
                MonsterRoom => matches!(
                    egg.kind,
                    Creature::Zombie | Creature::Spider | Creature::Skeleton
                ),
                Mineshaft => egg.kind == Creature::CaveSpider,
                Stronghold => egg.kind == Creature::Silverfish,
                NetherFortress => egg.kind == Creature::Blaze,
                WoodlandMansion => egg.kind == Creature::Spider,
                BastionRemnant => egg.kind == Creature::MagmaCube,
                TrialChambers =>
                    b.trial_state() == Some((egg.preset.unwrap(), false, 1))
                        && egg.preset.unwrap().trial_spawner(),
                _ => false,
            });
            w.install(pos, g.column(view.seed, pos));
            assert_eq!(w.get(x, y, z), b);
            assert_eq!(occupants(&w, p), [b]);
            assert_eq!(w.edited_block(p), None);
            w.unload(pos);
            assert!(occupants(&w, p).is_empty());
            assert_eq!(w.get(x, y, z), b);
            assert_eq!(occupants(&w, p), [b]);
            for replacement in [Block::PigSpawner, Block::EmptySpawner, Block::Air] {
                assert!(w.set(x, y, z, replacement));
                w.unload(pos);
                let mut bytes = vec![];
                w.snapshot().write_to(&mut bytes).unwrap();
                w = World::from_bytes(&bytes).unwrap();
                w.install(pos, g.column(view.seed, pos));
                assert_eq!(w.get(x, y, z), replacement);
                assert_eq!(
                    occupants(&w, p),
                    if replacement.launch_id() == 52 {
                        vec![replacement]
                    } else {
                        vec![]
                    }
                );
            }
        }
        assert_eq!(count, if kind == TrialChambers { 5 } else { 1 }, "{kind:?}");
    }
}

#[test]
fn generated_cages_spawn_the_displayed_creature_in_the_game_loop() {
    for kind in [
        MonsterRoom,
        Mineshaft,
        Stronghold,
        WoodlandMansion,
        NetherFortress,
        BastionRemnant,
        TrialChambers,
    ] {
        let view = preview(kind);
        // Tall uses the pre-wave chamber clock. Exercise that timer through
        // reload as well as the current generator's ordinary cages.
        let g = if kind == TrialChambers {
            rustcraft_voxel::Generator::Tall
        } else {
            kind.generator()
        };
        let mut w = World::with_generator(view.seed, g);
        // Skip the initial regional population pass to isolate cage activity.
        let mut life = Life {
            time: 2,
            ..Default::default()
        };
        let mut eggs = vec![];
        for (local, b) in view
            .blocks
            .into_iter()
            .map(|(p, b)| (p, b.trial_state().map_or(b, |(selector, _, _)| selector)))
            .filter(|(_, b)| b.configured_spawner())
        {
            let p @ [x, y, z] = std::array::from_fn(|i| view.origin[i] + local[i]);
            assert_eq!(w.get(x, y, z), b);
            eggs.push((p, life.configured_egg(p, b).unwrap()));
        }
        let feet = if kind == TrialChambers {
            center(view.origin)
        } else {
            center(eggs[0].0)
        };
        for _ in 0..19 {
            life.tick(&mut w, &[feet, feet]);
        }
        for (p, _) in &eggs {
            assert_eq!(life.cages[p].ticks(), 1, "{kind:?} {p:?}");
        }
        let mut data = vec![];
        w.snapshot().write_to(&mut data).unwrap();
        let mut w = World::from_bytes(&data).unwrap();
        let mut life: Life = serde_json::from_slice(&serde_json::to_vec(&life).unwrap()).unwrap();
        for &([x, y, z], egg) in &eggs {
            assert_eq!(w.get(x, y, z), egg.preset.unwrap());
        }
        for _ in 0..80 {
            life.tick(&mut w, &[feet]);
            if eggs.iter().all(|(p, _)| life.cages[p].ticks() > 0) {
                break;
            }
        }
        for (p, egg) in &eggs {
            let matches = life
                .entities
                .iter()
                .filter(|e| matches!(e.body,Body::Creature(k)|Body::Young(k) if k==egg.kind))
                .count();
            println!(
                "{kind:?} {p:?} {} {matches} entities, cooldown {}",
                egg.name,
                life.cages[p].ticks()
            );
            assert!(
                matches > 0 && life.cages[p].ticks() > 0,
                "{kind:?} {p:?} {egg:?}"
            );
        }
    }
}

#[test]
fn deep_chamber_starts_a_trial_and_preserves_its_breeze_after_reload() {
    use rustcraft_voxel::Generator;
    for version in [Generator::Trials, Generator::Watersheds] {
        run_deep_chamber(World::with_generator(3905553, version));
    }
}

fn run_deep_chamber(mut w: World) {
    let mut life = Life {
        time: 2,
        ..Default::default()
    };
    let p = [104, -36, 200];
    let feet = [104.5, -36., 198.5];
    let cage = Block::TrialBreezeSpawner;
    assert_eq!(w.get(104, -36, 200), cage.trial_pose(false, 1));
    life.tick(&mut w, &[feet]);
    assert_eq!(occupants(&w, p), [cage.trial_pose(false, 2)]);
    assert!(!life.cages.contains_key(&p));
    let mut data = vec![];
    w.snapshot().write_to(&mut data).unwrap();
    let mut w = World::from_bytes(&data).unwrap();
    let mut life: Life = serde_json::from_slice(&serde_json::to_vec(&life).unwrap()).unwrap();
    assert_eq!(w.get(104, -36, 200), cage.trial_pose(false, 2));
    // Target the spawned Breezes directly but use the ordinary melee and
    // death paths so a stale living ID would prevent the trial payout.
    let mut actor = Explorer::default();
    actor.pack.items.belt[0] = Some(Stack::one(276));
    let aim = Aim {
        feet,
        direction: [0., 0., 1.],
        slot: 0,
        hit: None,
        can_place: false,
    };
    let mut phases = Vec::new();
    for _ in 0..300 {
        life.tick(&mut w, &[feet]);
        if life.time.is_multiple_of(11)
            && let Some(i) = life
                .entities
                .iter()
                .position(|e| matches!(e.body, Body::Creature(Creature::Breeze)))
        {
            life.attack(&mut w, aim, 276, &mut actor, i);
        }
        let (selector, ominous, phase) = w.get(104, -36, 200).trial_state().unwrap();
        assert_eq!((selector, ominous), (cage, false));
        if phases.last() != Some(&phase) {
            phases.push(phase);
        }
        if phase == 5 {
            break;
        }
    }
    assert_eq!(actor.journal.kills, 2);
    assert_eq!(phases, [2, 3, 4, 5]);
    let rewards: Vec<_> = life
        .entities
        .iter()
        .filter_map(|e| match e.body {
            Body::Drop(s) if matches!(s.id, 675 | 297 | 366 | 373) => Some(s),
            _ => None,
        })
        .collect();
    assert_eq!(rewards.len(), 1);
    assert!(rewards[0].valid());
}

#[test]
fn all_trial_pieces_hatch_their_configured_species() {
    let mut total = 0;
    for piece in rustcraft_voxel::templates::catalog() {
        if !piece.name().starts_with("trial_chambers/spawner/") {
            continue;
        }
        piece.visit(0, 0, |_, b| {
            let Some((selector, false, 1)) = b.trial_state() else {
                return;
            };
            total += 1;
            let egg = crate::eggs::configured(b).unwrap();
            let mob = hatch::hatchling(&Life::default(), egg, [0.; 3], 0);
            let species = piece.name().rsplit('/').next().unwrap();
            let expected = match species {
                "baby_zombie" => "zombie",
                "poison_skeleton" => "bogged",
                _ => species,
            };
            assert_eq!(
                format!("{:?}", mob.kind).to_lowercase(),
                expected.replace('_', "")
            );
            if mob.kind == Creature::Zombie {
                assert_eq!(mob.young, species == "baby_zombie");
            }
            assert_eq!(egg.preset.unwrap(), selector);
            assert!(mob.kind.monster());
        });
    }
    assert_eq!(total, 14);
}
