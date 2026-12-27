// The storm is a fixture. Its contact with each resident runs on a world tick.
fn lightning_at(g: &mut Game, at: [i32; 3]) {
    g.life.environment.lightning = Some(rustcraft_survival::environment::Lightning {
        at,
        tick: g.life.time + 1,
    });
    g.wait(1);
    assert_eq!(g.life.environment.lightning.unwrap().tick, g.life.time);
}

fn storm_resident(g: &Game) -> &rustcraft_survival::life::Entity {
    let mut residents =
        g.life.entities.iter().filter(|e| {
            e.villager().is_some() || matches!(e.body, Body::Creature(Creature::Witch))
        });
    let e = residents.next().unwrap();
    assert!(residents.next().is_none());
    e
}

#[test]
fn lightning_tests_a_childs_original_width_and_leaves_one_adult_witch() {
    use rustcraft_survival::Difficulty::{Normal, Peaceful};
    for (x, difficulty, hit) in [
        (6.5, Normal, true),
        (9.745, Normal, true),
        (9.745_f32.next_up(), Normal, false),
        (6.5, Peaceful, true),
        (9.745, Peaceful, true),
    ] {
        let mut g = Game::new(39);
        g.life.rules.spawn_monsters = true;
        g.life.rules.difficulty = difficulty;
        g.life
            .entity([x, 116., 6.5], Body::Young(Creature::Villager), 20);
        let id = storm_resident(&g).id;
        g.reload();
        g.world.get(x.floor() as i32, 115, 6);
        assert_eq!(storm_resident(&g).at[0], x);
        lightning_at(&mut g, [6, 116, 6]);
        g.reload();
        let e = storm_resident(&g);
        assert_eq!(e.id, id);
        if hit && difficulty == Normal {
            assert!(matches!(e.body, Body::Creature(Creature::Witch)));
            assert_eq!((e.health, e.form), (26, Form::Natural));
        } else {
            assert!(matches!(e.body, Body::Young(Creature::Villager)));
            assert_eq!(e.health, if hit { 15 } else { 20 });
        }
    }
}

#[test]
fn lightning_releases_only_the_converted_sellers_composter() {
    use rustcraft_survival::{
        Difficulty::{Normal, Peaceful},
        life::villagers::Profession::{Farmer, Unemployed},
    };
    // With a bolt at z=9 the two representable z values straddle
    // the near face of its contact volume.
    for (z, bolt_z, difficulty, hp) in [
        (6.5, 6, Normal, 26),
        (6.2_f32.next_up(), 9, Normal, 26),
        (6.2, 9, Normal, 20),
        (6.5, 6, Peaceful, 15),
        (6.2_f32.next_up(), 9, Peaceful, 15),
    ] {
        let mut g = Game::new(39);
        g.world.set(9, 116, 6, Block::Composter);
        g.life
            .entity([8.5, 116., z], Body::Creature(Creature::Villager), 20);
        let id = raid_tag(&mut g, "Sam");
        g.actor.pack.items.belt[0] = stack(296, 20);
        g.press(0, Command::Use);
        g.inventory(&[stack(388, 1)]);
        g.life.rules.spawn_monsters = true;
        g.life.rules.difficulty = difficulty;
        g.reload();
        assert_eq!(g.world.get(9, 116, 6), Block::Composter);
        let seller = storm_resident(&g);
        assert_eq!(seller.villager().unwrap().profession, Farmer);
        assert_eq!(seller.at[2], z);
        lightning_at(&mut g, [8, 116, bolt_z]);
        g.reload();
        let seller = storm_resident(&g);
        assert_eq!((seller.id, seller.health), (id, hp));
        assert_eq!(g.life.name_for(id), Some("Sam"));
        let converted = hp == 26;
        assert_eq!(
            matches!(seller.body, Body::Creature(Creature::Witch)),
            converted
        );
        assert_eq!(g.world.get(9, 116, 6), Block::Composter);
        g.life
            .entity([10.5, 116., 6.5], Body::Creature(Creature::Villager), 20);
        let other = g.life.entities.last().unwrap().id;
        g.wait(1);
        g.reload();
        let applicant = g.life.entities.iter().find(|e| e.id == other).unwrap();
        assert_eq!(
            applicant.villager().unwrap().profession,
            if converted { Farmer } else { Unemployed }
        );
        let view =
            g.life
                .village_view(g.player.feet, g.actor.owner, &g.life.visible(g.player.feet));
        assert_eq!(view.farmers.len(), 1);
        assert_eq!(view.farmers[0].id, if converted { other } else { id });
        g.inventory(&[stack(388, 1)]);
    }
}

#[test]
fn lightning_finds_a_naturally_arriving_adult_on_a_village_road() {
    use rustcraft_survival::{
        Difficulty::{Normal, Peaceful},
        life::villagers::Origin,
    };
    use rustcraft_voxel::{ChunkPos, Generator::Watersheds, structures};
    let seed = 3_905_553;

    assert!(
        structures::sites_in(Watersheds, seed, ChunkPos::at(1672, 2808))
            .iter()
            .any(|s| s.kind == structures::Kind::Village)
    );
    // The first daytime pasture roll samples this unedited gravel road.
    let road = ChunkPos::at(1671, 2790);
    for (difficulty, bolt_x) in [
        (Normal, 1668),
        (Normal, 1671),
        (Peaceful, 1668),
        (Peaceful, 1671),
    ] {
        let mut g = Game::new(seed);
        g.world = World::with_generator(seed, Watersheds);
        g.life.rules.difficulty = difficulty;
        for x in road.x - 1..=road.x + 1 {
            for z in road.z - 1..=road.z + 1 {
                g.world.column(ChunkPos { x, z });
            }
        }
        assert_eq!(g.world.get(1671, 66, 2790), Block::Gravel);
        g.player.relocate([1691.5, 64., 2765.5]);
        g.life.time = 399;
        g.life.set_world_time(6000);
        g.life.rules.spawn_animals = true;
        assert!(g.life.entities.is_empty());
        g.wait(1);
        let adult = storm_resident(&g);
        let id = adult.id;
        assert!(matches!(adult.body, Body::Creature(Creature::Villager)));
        assert_eq!(adult.villager().unwrap().origin, Origin::Snowy);
        assert_eq!(adult.at.map(|v| v.floor() as i32), [1671, 67, 2790]);
        g.life.rules.spawn_monsters = true;
        g.reload();
        g.world.column(road);
        // One cell beyond the last contacting block leaves the resident alone.
        lightning_at(&mut g, [1667, 67, 2790]);
        assert_eq!(storm_resident(&g).health, 20);
        lightning_at(&mut g, [bolt_x, 67, 2790]);
        g.reload();
        let e = storm_resident(&g);
        assert_eq!(e.id, id);
        if difficulty == Normal {
            assert!(matches!(e.body, Body::Creature(Creature::Witch)));
            assert_eq!(e.health, 26);
        } else {
            assert_eq!(e.villager().unwrap().origin, Origin::Snowy);
            assert_eq!(e.health, 15);
        }
    }
}
