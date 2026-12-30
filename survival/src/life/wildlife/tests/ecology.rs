use super::*;
use Creature::*;

#[test]
fn spawn_sites_fit_the_whole_animal_and_reject_unsafe_floors() {
    use Block::*;
    let (mut life, mut w) = arena();
    let p = [0, Y, 0];
    for (kind, clearance) in [
        (Enderman, 3),
        (Skeleton, 2),
        (Pigman, 2),
        (Villager, 2),
        (Zombie, 2),
        (Creeper, 2),
        (Blaze, 2),
        (Ghast, 4),
        (SnowGolem, 2),
        (Cow, 2),
        (Sheep, 2),
        (Mooshroom, 2),
        (Pig, 1),
        (Wolf, 1),
        (Chicken, 1),
        (Spider, 1),
        (CaveSpider, 1),
        (Silverfish, 1),
        (Creature::Slime, 2),
        (MagmaCube, 2),
    ] {
        w.set(0, Y + clearance, 0, Stone);
        assert_eq!(
            life.spawn_position(&mut w, p, kind),
            Some(point(0, 0)),
            "{kind:?}"
        );
        w.set(0, Y + clearance - 1, 0, Slab);
        assert_eq!(life.spawn_position(&mut w, p, kind), None, "{kind:?}");
        w.set(0, Y + clearance - 1, 0, Air);
        w.set(0, Y + clearance, 0, Air);
    }
    w.set(1, Y + 1, 0, Stone);
    assert_eq!(life.spawn_position(&mut w, p, Ghast), None);
    assert_eq!(life.spawn_position(&mut w, p, Skeleton), Some(point(0, 0)));
    w.set(1, Y + 1, 0, Air);
    for base in [
        Air,
        Lava,
        Water,
        Bedrock,
        Glowstone,
        Glass,
        TintedGlass,
        Fence,
        FenceGate,
        Cactus,
        Chest,
        Slab,
        Leaves,
        Spawner,
    ] {
        w.set(0, Y - 1, 0, base);
        assert_eq!(life.spawn_position(&mut w, p, Blaze), None, "{base:?}");
    }
    w.set(0, Y - 1, 0, SoulSand);
    assert_eq!(
        life.spawn_position(&mut w, p, Blaze),
        Some([0.5, Y as f32 - 0.125, 0.5])
    );
    w.set(0, Y - 1, 0, Grass);
    w.set(0, Y, 0, SnowLayer);
    assert_eq!(
        life.spawn_position(&mut w, p, Wolf),
        Some([0.5, Y as f32, 0.5])
    );
    w.set(0, Y, 0, SnowLayer2);
    assert_eq!(life.spawn_position(&mut w, p, Wolf), None);
    w.set(0, Y, 0, Air);
    for hazard in [Lava, Fire, Cobweb, Water, NetherPortal] {
        w.set(0, Y + 1, 0, hazard);
        assert_eq!(life.spawn_position(&mut w, p, Blaze), None, "{hazard:?}");
    }
    w.set(0, Y + 1, 0, Air);
    life.entity(point(0, 0), Body::Young(Chicken), 4);
    assert_eq!(life.spawn_position(&mut w, p, Wolf), None);
    // The neighboring cell is free for a wolf but too tight for a ghast.
    assert_eq!(
        life.spawn_position(&mut w, [1, Y, 0], Wolf),
        Some(point(1, 0))
    );
    assert_eq!(life.spawn_position(&mut w, [1, Y, 0], Ghast), None);
}

#[test]
fn only_three_free_cells_admit_tall_visitors_to_the_end() {
    // Surround the observer's entire spawn ring with a low ceiling.
    let mut w = World::with_generator(64, Generator::End);
    for x in -29..=29 {
        for z in -29..=29 {
            if !(26 * 26..=30 * 30).contains(&(x * x + z * z)) {
                continue;
            }
            for y in 32..=106 {
                w.set(
                    x,
                    y,
                    z,
                    if y == 81 {
                        Block::EndStone
                    } else if y == 84 {
                        Block::Stone
                    } else {
                        Block::Air
                    },
                );
            }
        }
    }
    for open in [false, true] {
        if open {
            for x in -29..=29 {
                for z in -29..=29 {
                    if (26 * 26..=30 * 30).contains(&(x * x + z * z)) {
                        w.set(x, 84, z, Block::Air);
                    }
                }
            }
        }
        let mut life = Life {
            time: 100,
            ..Default::default()
        };
        life.try_group(&mut w, [28, 82, 0], Enderman, 1);
        assert_eq!(
            life.entities
                .iter()
                .any(|e| matches!(e.body, Body::Creature(Enderman)) && e.at[1] == 82.),
            open
        );
    }
}

#[test]
fn farm_stock_needs_a_lit_pasture_and_squid_need_a_water_column() {
    let mut w = World::with_generator(0, Generator::Uplands);
    let y = 108; // Above nearby village lamps.
    let mut life = Life::default();
    life.set_world_time(1000);
    for j in 42..=y + 9 {
        w.set(0, j, 0, Block::Air);
    }
    for base in [
        Block::Stone,
        Block::Sand,
        Block::Cactus,
        Block::Dirt,
        Block::Planks,
    ] {
        w.set(0, y, 0, base);
        life.try_member(&mut w, [0, y + 1, 0], Sheep, 1);
        assert!(life.entities.is_empty(), "{base:?}");
    }
    w.set(0, y, 0, Block::Grass);
    life.try_member(&mut w, [0, y + 1, 0], Sheep, 1);
    assert!(matches!(
        life.entities[0].body,
        Body::Creature(Sheep | Cow | Chicken | Pig)
    ));
    life.entities.clear();
    life.set_world_time(15000);
    w.set(0, y + 1, 1, Block::Torch);
    life.try_member(&mut w, [0, y + 1, 0], Skeleton, 7);
    assert!(life.entities.is_empty());
    w.set(0, y + 1, 1, Block::Air);
    life.try_member(&mut w, [0, y + 1, 0], Skeleton, 7);
    assert!(matches!(life.entities[0].body, Body::Creature(Skeleton)));
    life.entities.clear();
    life.rules.spawn_monsters = false;
    for j in 50..=52 {
        w.set(0, j, 0, Block::Water);
        life.try_member(&mut w, [0, 51, 0], Squid, 3);
        assert_eq!(life.entities.len(), usize::from(j == 52));
    }
    assert!(matches!(life.entities[0].body, Body::Creature(Squid)));
    assert_eq!(life.entities[0].at, [0.5, 51., 0.5]);
}

#[test]
fn generated_cages_match_their_surroundings_and_obey_light_and_difficulty() {
    let mut w = World::with_generator(0, Generator::Uplands);
    let [x, z] = rustcraft_voxel::strongholds(0)[0];
    for ([x, y, z], kind) in [
        ([2004, 30, 2035], Zombie),
        ([4694, 30, 4859], CaveSpider),
        ([x, 25, z + 5], Silverfish),
    ] {
        assert_eq!(w.get(x, y, z), Block::Spawner);
        let viewer = [x as f32 + 0.5, y as f32, z as f32 - 1.5];
        let mut life = Life::default();
        life.rules.difficulty = Difficulty::Peaceful;
        life.spawn_from_cage(&mut w, viewer, 0);
        assert!(life.entities.is_empty());
        life.rules.difficulty = Difficulty::Normal;
        life.spawn_from_cage(&mut w, viewer, 0);
        assert_eq!(life.entities.len(), 1, "{kind:?}");
        assert!(matches!(life.entities[0].body,Body::Creature(k) if k==kind));
        w.set(x, y + 1, z, Block::Torch);
        life.entities.clear();
        life.spawn_from_cage(&mut w, viewer, 0);
        if kind == CaveSpider {
            // This mine has a second, independent dungeon in reach.
            assert_eq!(w.get(4689, 27, 4848), Block::Spawner);
            assert_eq!(life.entities.len(), 1);
            assert!(matches!(life.entities[0].body, Body::Creature(Zombie)));
            assert!(dist(life.entities[0].at, center([4689, 27, 4848])) < 5.);
        } else {
            assert!(life.entities.is_empty(), "{kind:?}");
        }
    }
}

#[test]
fn every_host_observer_gets_a_cage_turn_even_in_a_group_of_three() {
    let mut w = World::with_generator(19, Generator::Uplands);
    let players = w
        .generator()
        .strongholds(w.seed())
        .map(|[x, z]| [x as f32 + 0.5, 25., z as f32 + 3.5])
        .collect::<Vec<_>>();
    let mut life = Life::default();
    for before in [0, 159, 319] {
        life.time = before;
        life.tick(&mut w, &players);
    }
    for p in players {
        assert!(
            life.entities
                .iter()
                .any(|e| matches!(e.body, Body::Creature(Silverfish)) && dist(e.at, p) < 36.),
            "{p:?}"
        );
    }
}

#[test]
fn nether_fortress_support_is_local_and_lava_is_not_a_floor() {
    let mut w = World::with_generator(77, Generator::Nether);
    for (floor, expected) in [
        (Block::Lava, None),
        (Block::Netherrack, Some(Ghast)),
        (Block::NetherBricks, Some(Blaze)),
    ] {
        let mut life = Life {
            time: 1,
            ..Default::default()
        };
        for x in 4..=8 {
            for z in 3..=7 {
                for y in 63..=68 {
                    w.set(x, y, z, if y == 63 { floor } else { Block::Air });
                }
            }
        }
        w.set(8, 63, 5, Block::NetherBricks);
        if expected == Some(Blaze) {
            // A natural fortress blaze can appear in bright light. Cage
            // activation has its own light limit.
            w.set(7, 64, 5, Block::Glowstone);
            assert!(w.light_at([6, 64, 5], 0) > 11);
            assert!(
                life.natural_position(Skeleton, &mut w, [6, 64, 5], 20)
                    .is_none()
            );
        }
        life.try_member(&mut w, [6, 64, 5], expected.unwrap_or(Ghast), 20);
        assert_eq!(
            life.entities.len(),
            usize::from(expected.is_some()),
            "{floor:?}"
        );
        if let Some(kind) = expected {
            assert!(matches!(life.entities[0].body, Body::Creature(k) if k==kind));
        }
    }
}

fn eggs(life: &Life) -> usize {
    life.entities
        .iter()
        .filter(|e| matches!(e.body, Body::Drop(Stack { id: 344, .. })))
        .count()
}

#[test]
fn adult_hens_count_active_ticks_across_saves_and_young_never_lay() {
    let (mut life, mut w) = arena();
    let (mut farmer, p) = player(42, 1);
    farmer.pack.items.belt[0] = Some(Stack::one(295));
    life.spawn_creature(point(0, 0), Chicken);
    let id = life.next_id;
    life.entity(point(-3, 0), Body::Young(Chicken), 4);
    let chick = life.next_id;
    life.tick_players(&mut w, [(&farmer, &p)]);
    let wait = life.brains[&id].egg_wait;
    assert!((6000..=12000).contains(&(wait + 1)));
    assert_eq!(life.brains[&chick].egg_wait, 0);
    life = serde_json::from_slice(&serde_json::to_vec(&life).unwrap()).unwrap();
    for _ in 0..300 {
        life.tick(&mut w, &[]);
    }
    assert_eq!(life.brains[&id].egg_wait, wait);
    for _ in 1..wait {
        life.tick_players(&mut w, [(&farmer, &p)]);
    }
    assert_eq!(eggs(&life), 0);
    life.tick_players(&mut w, [(&farmer, &p)]);
    assert_eq!(eggs(&life), 1);
    assert_eq!(life.brains[&id].egg_wait, 0);
    assert_eq!(life.brains[&chick].egg_wait, 0);
    life.tick_players(&mut w, [(&farmer, &p)]);
    assert_eq!(eggs(&life), 1);
    assert!((6000..=12000).contains(&(life.brains[&id].egg_wait + 1)));
}

#[test]
fn natural_flocks_lay_collectable_eggs_in_generated_pastures() {
    for (generation, seed) in [
        (Generator::Uplands, 0),
        (Generator::Uplands, 1),
        (Generator::Uplands, 7),
        (Generator::Watersheds, 13),
    ] {
        let mut life = Life::default();
        life.rules.advance_time = false;
        // Keep one pasture independent of underground spawns. On seed
        // zero different wolf hunts can leave the animal cap full of
        // sheep, cows and wolves before the first chicken turn.
        life.rules.spawn_monsters = seed != 0;
        life.set_world_time(1000);
        let mut w = World::with_generator(seed, generation);
        let p = Player::in_world(&w);
        let q = rustcraft_voxel::ChunkPos::at(p.feet[0] as i32, p.feet[2] as i32);
        for dx in -3..=3 {
            for dz in -3..=3 {
                w.column(rustcraft_voxel::ChunkPos {
                    x: q.x + dx,
                    z: q.z + dz,
                });
            }
        }
        let a = Explorer::default();
        let mut first = None;
        for step in 1..=15_000 {
            life.tick_players(&mut w, [(&a, &p)]);
            if life
                .entities
                .iter()
                .any(|e| matches!(e.body, Body::Creature(Chicken)))
            {
                first.get_or_insert(step);
            }
            if eggs(&life) > 0 {
                break;
            }
        }
        assert!(first.is_some(), "no flock for seed {seed}");
        assert!(eggs(&life) > 0, "no eggs for seed {seed}");
        assert!(life.time >= first.unwrap() + 5999);
    }
}

#[test]
fn a_hatching_egg_can_produce_a_brood_on_the_near_side_of_a_wall() {
    let (mut life, mut w) = arena();
    w.set(1, Y, 0, Block::Stone);
    let start = [0.98, Y as f32 + 0.2, 0.5];
    let mut totals = [0usize; 5];
    let mut brood = None;
    for id in 1..=8192 {
        life.entities.clear();
        life.time = id;
        life.hatch_egg(&mut w, id, 0, start, [1.64, start[1], 0.5], false);
        totals[life.entities.len()] += 1;
        if life.entities.len() == 4 {
            brood = Some(id);
        }
        for (index, e) in life.entities.iter().enumerate() {
            let chick = e.collision_body().unwrap();
            for other in &life.entities[..index] {
                assert!(
                    !chick.overlaps(other.collision_body().unwrap()),
                    "Chicks overlap at {:?} and {:?} after draw {id}",
                    e.at,
                    other.at
                );
            }
            assert!(matches!(e.body, Body::Young(Chicken)));
            assert_eq!(e.health, 4);
            assert!(e.at[0] < 1.);
            assert!(terrain::fits(
                &mut w,
                Mob::unowned(Chicken, e.at, true),
                e.at
            ));
        }
    }
    assert_eq!(totals[2] + totals[3], 0);
    assert!(
        (900..=1150).contains(&(totals[1] + totals[4])),
        "{totals:?}"
    );
    assert!((15..=52).contains(&totals[4]), "{totals:?}");

    // A busy hatch site must not change a four-chick draw or send a
    // chick through the wall. Also check the same geometry at negative x.
    let id = brood.unwrap();
    let mut sample = Life::default();
    for x in [0, -2] {
        let point = [x as f32 + 0.98, start[1], 0.5];
        w.set(x + 1, Y, 0, Block::Stone);
        // A swept egg can hit just 0.02 blocks beyond its previous sample.
        for (crowded, swept) in [(false, false), (true, false), (false, true), (true, true)] {
            let end = [
                x as f32 + if swept { 0.9999 } else { 1.64 },
                start[1],
                point[2],
            ];
            sample.entities.clear();
            sample.growth_players = if crowded {
                vec![[x as f32 + 0.5, start[1], 0.5]]
            } else {
                Vec::new()
            };
            sample.time = id;
            sample.hatch_egg(&mut w, id, 1, point, end, swept);
            assert_eq!(sample.entities.len(), 4);
            for (i, e) in sample.entities.iter().enumerate() {
                assert_eq!(e.form.coat(), 2);
                assert_eq!(cell(e.at), [x, Y, 0]);
                let chick = e.collision_body().unwrap();
                assert!(terrain::fits(&mut w, chick, e.at));
                if !crowded {
                    assert!(
                        sample.entities[..i]
                            .iter()
                            .all(|other| !chick.overlaps(other.collision_body().unwrap()))
                    );
                }
            }
        }
    }
    let mut throws = 0;
    for _ in 0..128 {
        life.entities.clear();
        life.throw_item(start, [1., 0., 0.], 344, None);
        life.tick(&mut w, &[point(-2, 0)]);
        if !life.entities.is_empty() {
            throws += 1;
            assert!(
                life.entities
                    .iter()
                    .all(|e| matches!(e.body, Body::Young(Chicken)) && e.at[0] < 1.)
            );
        }
    }
    assert!((4..=32).contains(&throws));
}

#[test]
fn a_graze_requires_time_on_grass_and_accelerates_lamb_growth_only_once() {
    for interrupted in [false, true] {
        let (mut life, mut w) = arena();
        w.set(0, Y - 1, 0, Block::Grass);
        life.entity(point(0, 0), Body::Young(Sheep), Sheep.max_hp());
        let id = life.next_id;
        let viewer = point(9, 0);
        ticks(&mut life, &mut w, viewer, 20);
        life = serde_json::from_slice(&serde_json::to_vec(&life).unwrap()).unwrap();
        let until = life.brains[&id].plan.until;
        assert!((45..=65).contains(&until));
        if interrupted {
            w.set(0, Y - 1, 0, Block::Stone);
        }
        while life.time + 10 < until {
            life.tick(&mut w, &[viewer]);
        }
        w.set(0, Y - 1, 0, Block::Grass);
        ticks(&mut life, &mut w, viewer, 10);
        let bonus = if interrupted { 0 } else { 1200 };
        assert_eq!(mob(&life, id).age, until as u32 + bonus);
        assert_eq!(w.get(0, Y - 1, 0), Block::Grass);
        if !interrupted {
            for x in -6..=6 {
                for z in -6..=6 {
                    w.set(x, Y - 1, z, Block::Grass);
                }
            }
            ticks(&mut life, &mut w, viewer, 500);
            assert_eq!(mob(&life, id).age, life.time as u32 + 1200);
        }
    }
}

#[test]
fn local_light_controls_spider_aggression_and_water_protects_undead_from_sun() {
    let (mut life, mut w) = arena();
    let id = add(&mut life, Spider, 1, 0);
    let (actor, p) = player(90, 0);
    w.set(1, Y, 1, Block::Torch);
    life.tick_players(&mut w, [(&actor, &p)]);
    assert!(life.brains[&id].plan.focus.is_none());
    w.set(1, Y, 1, Block::Air);
    for x in -9..=10 {
        for z in -9..=9 {
            w.set(x, Y + 2, z, Block::Stone);
        }
    }
    life.set_world_time(1000);
    for _ in 0..10 {
        life.tick_players(&mut w, [(&actor, &p)]);
    }
    assert!(life.brains[&id].plan.focus.is_some());
    for kind in [Zombie, Skeleton] {
        let (mut life, mut w) = arena();
        life.set_world_time(1000);
        let wet = add(&mut life, kind, -1, 0);
        let dry = add(&mut life, kind, 2, 0);
        w.set(-1, Y, 0, Block::Water);
        // Keep the pair stationary throughout a full ignition window.
        for _ in 0..120 {
            life.time += 1;
            life.prepare_mobs(&mut w, &[Observer::at(point(9, 0))], false);
            assert!(!life.burning.contains_key(&wet));
        }
        assert_eq!(mob(&life, wet).health, 20);
        assert!(life.burning.contains_key(&dry));
        assert!((14..20).contains(&mob(&life, dry).health));
    }
}

#[test]
fn local_species_find_their_generated_biomes_and_settlements() {
    let mut w = World::with_generator(0, Generator::Uplands);
    for (kind, x, z) in [
        (Villager, 4625, 4792),
        (Wolf, -3287, 950),
        (Mooshroom, 1831, -4948),
    ] {
        let mut life = Life::default();
        life.set_world_time(1000);
        let y = w.surface(x, z).height + 1;
        let q = rustcraft_voxel::ChunkPos::at(x, z);
        for dx in -1..=1 {
            for dz in -1..=1 {
                w.column(rustcraft_voxel::ChunkPos {
                    x: q.x + dx,
                    z: q.z + dz,
                });
            }
        }
        if kind == Villager {
            life.village_resident(&mut w, [x, y, z]);
        } else {
            life.try_group(&mut w, [x, y, z], kind, 7);
        }
        assert!(
            life.entities
                .iter()
                .any(|e| matches!(e.body,Body::Creature(k) if k==kind)),
            "{kind:?}"
        );
        life.entities.clear();
        life.rules.spawn_animals = false;
        if kind == Villager {
            life.village_resident(&mut w, [x, y, z]);
        } else {
            life.try_group(&mut w, [x, y, z], kind, 7);
        }
        assert!(life.entities.is_empty());
    }
}

#[test]
fn below_the_slime_boundary_only_slime_pockets_ignore_light() {
    // Chunk 0,0 qualifies on seed zero. Its eastern neighbor does not.
    let mut w = World::with_generator(0, Generator::Uplands);
    for (x, y, expected) in [(3, 39, true), (19, 39, false), (3, 40, false)] {
        let mut life = Life::default();
        for j in y - 5..=y + 6 {
            w.set(
                x,
                j,
                3,
                if j < y || j > y + 2 {
                    Block::Stone
                } else {
                    Block::Air
                },
            );
        }
        // Draw 10 now produces a large slime. Leave all 2.08 blocks
        // of the body clear, including the edges of the top layer.
        for i in x - 1..=x + 1 {
            for k in 2..=4 {
                w.set(i, y, k, Block::Air);
                w.set(i, y + 1, k, Block::Air);
                w.set(i, y + 2, k, Block::Air);
            }
        }
        w.set(x + 1, y, 3, Block::Torch);
        assert!(w.light_at([x, y, 3], 0) > 7);
        life.try_member(&mut w, [x, y, 3], Slime, 10);
        assert_eq!(life.entities.len(), usize::from(expected));
        if expected {
            assert!(matches!(life.entities[0].body, Body::Creature(Slime)));
            assert_eq!(life.entities[0].cube_size(), Some(4));
            life.entities.clear();
            life.rules.spawn_monsters = false;
            life.try_member(&mut w, [x, y, 3], Slime, 10);
            assert!(life.entities.is_empty());
        }
    }
}

#[test]
fn a_fortress_cage_stops_under_torchlight_and_has_a_local_limit() {
    let mut w = World::with_generator(3, Generator::Nether);
    let [cx, y, z] = Generator::Nether.spawn(3);
    let x = cx + 39;
    assert_eq!(w.get(x, y, z), Block::Spawner);
    let mut life = Life::default();
    let viewer = [x as f32 + 0.5, y as f32, z as f32 + 2.5];
    w.set(x, y + 1, z, Block::Torch);
    life.spawn_from_cage(&mut w, viewer, 1);
    assert!(life.entities.is_empty());
    w.set(x, y + 1, z, Block::Air);
    for _ in 0..7 {
        life.spawn_from_cage(&mut w, viewer, 1);
    }
    assert_eq!(life.entities.len(), 4);
    assert!(
        life.entities
            .iter()
            .all(|e| matches!(e.body, Body::Creature(Blaze)))
    );
}

#[test]
fn snow_golems_start_on_the_cleared_base() {
    let (mut life, mut w) = arena();
    for h in [Y, Y + 1] {
        w.set(0, h, 0, Block::Snow);
    }
    w.set(0, Y + 2, 0, Block::Pumpkin);
    assert!(!life.construct_golem(&mut w, [0, Y + 2, 0], false));
    w.set(0, Y + 2, 0, Block::CarvedPumpkin);
    assert!(life.construct_golem(&mut w, [0, Y + 2, 0], false));
    assert_eq!(life.entities.len(), 1);
    assert_eq!(life.entities[0].at, [0.5, Y as f32 + 0.05, 0.5]);
    assert!(matches!(life.entities[0].body, Body::Creature(SnowGolem)));
    assert!((Y..=Y + 2).all(|h| w.get(0, h, 0) == Block::Air));
}

#[test]
fn sheep_eat_short_forage_plants_only_after_a_complete_graze() {
    for (ground, plant) in [
        (Block::Dirt, Block::GrassTuft),
        (Block::Dirt, Block::Fern),
        (Block::Sand, Block::ShortDryGrass),
        (Block::Sand, Block::TallDryGrass),
    ] {
        for (body, shorn, griefing) in [
            (Body::Creature(Sheep), true, true),
            (Body::Creature(Sheep), true, false),
            (Body::Creature(Sheep), false, true),
            (Body::Creature(Sheep), false, false),
            (Body::Young(Sheep), false, true),
            (Body::Young(Sheep), false, false),
        ] {
            let (mut life, mut w) = arena();
            w.set(0, Y - 2, 0, Block::Stone);
            w.set(0, Y - 1, 0, ground);
            w.set(0, Y, 0, plant);
            let young = matches!(body, Body::Young(_));
            life.entity(point(0, 0), body, Sheep.max_hp());
            let id = life.next_id;
            life.entities[0].form = Form::Wool { dye: 11, shorn };
            if shorn {
                life.entities
                    .iter_mut()
                    .find(|e| e.id == id)
                    .unwrap()
                    .set_shorn(true);
            }
            let sensor = [2, Y, 0];
            w.set(2, Y, 0, Block::SculkSensor);
            let viewer = point(9, 0);
            ticks(&mut life, &mut w, viewer, 39);
            assert_eq!(w.get(0, Y, 0), plant);
            assert_eq!(
                life.entities
                    .iter()
                    .find(|e| e.id == id)
                    .unwrap()
                    .form
                    .shorn(),
                shorn
            );
            assert_eq!(mob(&life, id).age, 39);
            assert_eq!(life.machines.sculk_frequency(sensor), 0);
            life = serde_json::from_slice(&serde_json::to_vec(&life).unwrap()).unwrap();
            // A rule change during the meal applies when the sheep takes its bite.
            life.rules.mob_griefing = griefing;
            let mut heard_graze = false;
            for _ in 0..30 {
                life.tick(&mut w, &[viewer]);
                heard_graze |= life.machines.sculk_frequency(sensor) == 8;
            }
            assert_eq!(
                w.get(0, Y, 0),
                if griefing { Block::Air } else { plant },
                "{plant:?}"
            );
            assert!(heard_graze, "{plant:?}");
            assert_eq!(w.get(0, Y - 1, 0), ground);
            assert!(
                !life
                    .entities
                    .iter()
                    .find(|e| e.id == id)
                    .unwrap()
                    .form
                    .shorn()
            );
            assert_eq!(
                mob(&life, id).form,
                Form::Wool {
                    dye: 11,
                    shorn: false
                }
            );
            assert_eq!(mob(&life, id).age, 69 + if young { 1200 } else { 0 });
        }
    }
}

#[test]
fn bare_dirt_and_double_height_plants_do_not_regrow_wool() {
    for (lower, upper) in [
        (Block::Air, Block::Air),
        (Block::DoubleTallGrass, Block::DoubleTallGrassUpper),
        (Block::LargeFern, Block::LargeFernUpper),
    ] {
        let (mut life, mut w) = arena();
        w.set(0, Y - 1, 0, Block::Dirt);
        w.set(0, Y, 0, lower);
        w.set(0, Y + 1, 0, upper);
        let id = add(&mut life, Sheep, 0, 0);
        life.entities
            .iter_mut()
            .find(|e| e.id == id)
            .unwrap()
            .set_shorn(true);
        life.entities[0].set_shorn(true);
        ticks(&mut life, &mut w, point(9, 0), 70);
        assert_eq!(w.get(0, Y, 0), lower);
        assert_eq!(w.get(0, Y + 1, 0), upper);
        assert!(
            life.entities
                .iter()
                .find(|e| e.id == id)
                .unwrap()
                .form
                .shorn()
        );
        assert_eq!(
            mob(&life, id).form,
            Form::Wool {
                dye: 0,
                shorn: true
            }
        );
    }
}

#[test]
fn a_growth_locked_lamb_can_graze_without_advancing_its_age() {
    let (mut life, mut w) = arena();
    w.set(0, Y - 1, 0, Block::Grass);
    life.entity(point(0, 0), Body::Young(Sheep), Sheep.max_hp());
    let id = life.next_id;
    life.flowers.restore_lock(id);
    let viewer = point(9, 0);
    ticks(&mut life, &mut w, viewer, 20);
    life = serde_json::from_slice(&serde_json::to_vec(&life).unwrap()).unwrap();
    let end = life.brains[&id].plan.until;
    assert!(life.flowers.locked(id));
    while life.time < end {
        life.tick(&mut w, &[viewer]);
        assert_eq!(mob(&life, id).age, 0);
    }
    assert_eq!(life.brains[&id].next_growth_bonus, 0);
    assert_eq!(w.get(0, Y - 1, 0), Block::Grass);
}
