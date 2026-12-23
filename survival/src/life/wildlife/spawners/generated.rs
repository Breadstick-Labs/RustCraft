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
        for (local, b) in view.blocks.into_iter().filter(|(_, b)| b.launch_id() == 52) {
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
                TrialChambers => b.trial_spawner(),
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
                    if replacement == Block::PigSpawner {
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
        let mut w = World::with_generator(view.seed, kind.generator());
        // Skip the initial regional population pass to isolate cage activity.
        let mut life = Life {
            time: 2,
            ..Default::default()
        };
        let mut eggs = vec![];
        for (local, b) in view
            .blocks
            .into_iter()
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
            assert_eq!(life.spawner_ticks[p].ticks(), 1, "{kind:?} {p:?}");
        }
        let mut data = vec![];
        w.snapshot().write_to(&mut data).unwrap();
        let mut w = World::from_bytes(&data).unwrap();
        let mut life: Life = serde_json::from_slice(&serde_json::to_vec(&life).unwrap()).unwrap();
        for &([x, y, z], egg) in &eggs {
            assert_eq!(w.get(x, y, z), egg.spawner);
        }
        for _ in 0..80 {
            life.tick(&mut w, &[feet]);
            if eggs.iter().all(|(p, _)| life.spawner_ticks[p].ticks() > 0) {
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
                life.spawner_ticks[p].ticks()
            );
            assert!(
                matches > 0 && life.spawner_ticks[p].ticks() > 0,
                "{kind:?} {p:?} {egg:?}"
            );
        }
    }
}

#[test]
fn all_trial_pieces_hatch_their_configured_species() {
    let mut total = 0;
    for piece in rustcraft_voxel::templates::catalog() {
        if !piece.name().starts_with("trial_chambers/spawner/") {
            continue;
        }
        piece.visit(0, 0, |_, b| {
            if b.launch_id() != 52 {
                return;
            }
            total += 1;
            let egg = crate::eggs::configured(b).unwrap();
            let mob = hatch::hatchling(egg, [0.; 3], 0);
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
            assert_eq!(egg.spawner, b);
            assert!(mob.kind.monster());
        });
    }
    assert_eq!(total, 14);
}
