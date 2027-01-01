fn cure_job_patient(
    g: &mut Game,
    at: [f32; 3],
    body: Body,
    look: rustcraft_survival::life::villagers::Outfit,
) -> u64 {
    g.life.entity(at, body, 20);
    let e = g.life.entities.last_mut().unwrap();
    e.form = Form::Infected(look);
    assert_eq!(e.zombie_villager(), Some(look));
    e.id
}

fn cure_job_entity(g: &Game, id: u64) -> &rustcraft_survival::life::Entity {
    g.life.entities.iter().find(|e| e.id == id).unwrap()
}

#[test]
fn cure_job_keeps_a_traded_sellers_stock_as_the_other_three_recover() {
    use rustcraft_survival::life::villagers::{Origin, Outfit, Profession::*};
    use serde_json::{json, to_value};
    let mut g = Game::new(39);
    g.life.rules.difficulty = rustcraft_survival::Difficulty::Hard;
    g.life.rules.advance_time = false;
    g.life.set_world_time(3000);
    g.world.set(9, 116, 6, Block::Composter);
    g.life
        .entity([8.5, 116., 6.5], Body::Creature(Creature::Villager), 20);
    let seller = g.life.entities[0].id;
    g.actor.pack.items.belt[0] = stack(296, 20);
    g.player.pitch = -0.3;
    g.press(0, Command::Use);
    g.inventory(&[stack(388, 1)]);
    let career = |g: &Game| to_value(&g.life).unwrap()["careers"][seller.to_string()].clone();
    let before = career(&g);
    assert_eq!(before["traded"], true);
    assert_eq!(before["produce"][0], 1);
    assert!(before["experience"].as_u64().unwrap() > 0);
    assert!(before["last_supply"].is_number());
    // A wounded trader, a shaded zombie and no nearby player to distract it.
    g.life.entities[0].health = 1;
    for x in 7..=9 {
        for z in 4..=7 {
            g.world.set(x, 119, z, Block::Stone);
            if x != 8 || !(5..=6).contains(&z) {
                g.world.set(x, 117, z, Block::Stone);
            }
        }
    }
    g.life
        .entity([8.5, 116., 5.5], Body::Creature(Creature::Zombie), 20);
    let attacker = g.life.entities.last().unwrap().id;
    g.player.relocate([8.5, 116., 52.5]);
    for _ in 0..80 {
        g.wait(1);
        if cure_job_entity(&g, seller).zombie_villager().is_some() {
            break;
        }
    }
    assert_eq!(
        cure_job_entity(&g, seller)
            .zombie_villager()
            .unwrap()
            .profession,
        Farmer
    );
    assert!(career(&g)["site"].is_null());
    g.life.entities.retain(|e| e.id != attacker);
    g.player.relocate([8.5, 116., 8.5]);
    let outfit = |profession| Outfit {
        origin: Origin::Desert,
        profession,
    };
    let adult = Body::Creature(Creature::Zombie);
    let cleric = cure_job_patient(&mut g, [4.5, 116., 6.5], adult, outfit(Cleric));
    let nitwit = cure_job_patient(&mut g, [12.5, 116., 6.5], adult, outfit(Nitwit));
    let child = cure_job_patient(
        &mut g,
        [8.5, 116., 11.5],
        Body::Young(Creature::Zombie),
        outfit(Unemployed),
    );
    for (x, z) in [(5, 6), (11, 6), (9, 11)] {
        g.world.set(x, 116, z, Block::Composter);
    }
    // Resume a checkpoint with four treatments about to finish.
    let mut checkpoint = to_value(&g.life).unwrap();
    for id in [seller, cleric, nitwit, child] {
        let patient = &mut checkpoint["recovery"]["patients"][id.to_string()];
        patient["cure"] = json!({"owner":g.actor.owner,"left":1});
        if patient["gear"].is_null() {
            patient["gear"] = json!({"items":[null,null,null,null,null],"taken":0,"remainder":0});
        }
    }
    g.life = serde_json::from_value(checkpoint).unwrap();
    for (steps, role) in [(1, Cleric), (1, Unemployed), (20, Farmer)] {
        g.reload();
        assert_eq!(g.world.get(5, 116, 6), Block::Composter);
        g.wait(steps);
        assert_eq!(g.life.world_time(), 3000);
        for (id, job) in [(cleric, role), (nitwit, Nitwit), (child, Unemployed)] {
            assert_eq!(cure_job_entity(&g, id).villager(), Some(outfit(job)));
        }
        assert!(matches!(
            cure_job_entity(&g, child).body,
            Body::Young(Creature::Villager)
        ));
        assert_eq!(
            cure_job_entity(&g, seller).villager().unwrap().profession,
            Farmer
        );
        let after = career(&g);
        for field in ["traded", "last_supply", "used", "experience", "produce"] {
            assert_eq!(after[field], before[field], "{field}");
        }
    }
    assert_eq!(career(&g)["site"], before["site"]);
}

#[test]
fn cure_job_a_village_patient_waits_for_a_real_workstation() {
    use rustcraft_survival::life::villagers::{Origin, Outfit, Profession::*};
    use rustcraft_voxel::{ChunkPos, Generator::Watersheds, structures};
    let seed = 3_905_553;
    let mut g = Game::new(seed);
    g.life.rules.advance_time = false;
    g.life.set_world_time(3000);
    g.world = World::with_generator(seed, Watersheds);
    assert!(
        structures::sites_in(Watersheds, seed, ChunkPos::at(1672, 2808))
            .iter()
            .any(|s| s.kind == structures::Kind::Village)
    );
    assert_eq!(g.world.get(1671, 66, 2790), Block::Gravel);
    let look = Outfit {
        origin: Origin::Snowy,
        profession: Cleric,
    };
    let id = cure_job_patient(
        &mut g,
        [1671.5, 67., 2790.5],
        Body::Creature(Creature::Zombie),
        look,
    );
    g.world.set(1671, 70, 2790, Block::Stone);
    g.player.relocate([1671.5, 67., 2792.5]);
    g.player.pitch = -0.3;
    g.actor.pack.items.belt[0] = stack(322, 1);
    g.actor.pack.items.belt[1] = Some(Stack {
        meta: 16392,
        ..Stack::one(373)
    });
    g.press(0, Command::Use);
    assert_eq!(g.actor.pack.items.belt[0], stack(322, 1));
    g.press(1, Command::Use);
    let status = |g: &Game| {
        *g.life
            .village_view(g.player.feet, g.actor.owner, &g.life.visible(g.player.feet))
            .patient(id)
            .unwrap()
    };
    for _ in 0..20 {
        g.wait(1);
        if status(&g).weak {
            break;
        }
    }
    assert!(status(&g).weak);
    g.press(0, Command::Use);
    assert_eq!(g.actor.pack.items.belt[0], None);
    assert!((3600..=6000).contains(&status(&g).remaining));
    // Skip the long treatment, then advance the conversion on a real tick.
    let mut checkpoint = serde_json::to_value(&g.life).unwrap();
    checkpoint["recovery"]["patients"][id.to_string()]["cure"]["left"] = 1.into();
    g.life = serde_json::from_value(checkpoint).unwrap();
    g.reload();
    g.world.get(1671, 66, 2790);
    g.wait(1);
    assert_eq!(cure_job_entity(&g, id).villager(), Some(look));
    g.wait(21);
    assert_eq!(
        cure_job_entity(&g, id).villager().unwrap().profession,
        Unemployed
    );
    g.world.set(1672, 67, 2790, Block::Composter);
    g.wait(20);
    g.reload();
    assert_eq!(
        cure_job_entity(&g, id).villager(),
        Some(Outfit {
            profession: Farmer,
            ..look
        })
    );
    assert_eq!(g.life.world_time(), 3000);
}
