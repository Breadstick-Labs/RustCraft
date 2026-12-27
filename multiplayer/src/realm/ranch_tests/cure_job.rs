use super::*;
use rustcraft_survival::life::villagers::{
    Origin, Outfit,
    Profession::{Cleric, Farmer, Unemployed},
};
use serde_json::json;

fn resume_cure(game: &mut Realm, workstation: Block) -> Result<(u64, Outfit)> {
    let owner = game.explorers[&FIRST].owner;
    let id = pen(game, Creature::Zombie, workstation);
    let life = &mut game.layers.get_mut(&Dimension::Overworld).unwrap().life;
    life.rules.advance_time = false;
    life.set_world_time(3000);
    let outfit = Outfit {
        origin: Origin::Savanna,
        profession: Cleric,
    };
    life.entities.last_mut().unwrap().form = rustcraft_survival::life::Form::Infected(outfit);
    let mut saved = serde_json::to_value(&*life)?;
    // Resume the last tick of an existing treatment, with the original save layout.
    saved["recovery"] = json!({
        "patients":{(id.to_string()):{"cure":{"owner":owner,"left":1},
        "gear":{"items":[null,null,null,null,null],"taken":0,"remainder":0}}},
        "grateful":{},"dizzy":{},"cages":[]
    });
    *life = serde_json::from_value(saved)?;
    Ok((id, outfit))
}

#[test]
fn visitors_see_cure_and_new_job_across_restart() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut game = Realm::open(dir.path(), "42", None)?;
    let mut views = join(&mut game)?;
    let (id, outfit) = resume_cure(&mut game, Block::Composter)?;
    for (steps, profession) in [(1, Cleric), (1, Unemployed), (20, Farmer)] {
        if profession == Unemployed {
            game.checkpoint().write()?;
            drop(game);
            game = Realm::open(dir.path(), "ignored", None)?;
            views = join(&mut game)?;
        }
        for _ in 0..steps {
            game.step();
        }
        for (key, view) in &mut views {
            let f = Frame::from_scene(game.frame(key, view)?.decode_scene()?).unwrap();
            let e = f.entities.iter().find(|e| e.id == id).unwrap();
            assert_eq!(
                e.villager(),
                Some(Outfit {
                    profession,
                    ..outfit
                })
            );
            assert_eq!(e.health, 20);
            assert!(f.village.patient(id).is_none());
            assert_eq!(f.village.grateful.contains(&id), *key == FIRST);
        }
    }
    Ok(())
}

#[test]
fn visitors_keep_distinct_prices_after_a_neighbor_hears_about_a_cure() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut game = Realm::open(dir.path(), "42", None)?;
    let mut views = join(&mut game)?;
    let (patient, _) = resume_cure(&mut game, Block::BrewingStand)?;
    let dim = Dimension::Overworld;
    let layer = game.layers.get_mut(&dim).unwrap();
    let (life, w) = (&mut layer.life, &mut layer.world);
    life.entity([2.5, 116., -1.5], Body::Creature(Creature::Villager), 20);
    let neighbor = life.entities.last().unwrap().id;
    w.set(2, 116, -3, Block::BrewingStand);
    for x in [0, 2] {
        for (x, z) in [(x - 1, -2), (x + 1, -2), (x, -1)] {
            w.set(x, 116, z, Block::Stone);
        }
        w.set(x, 118, -2, Block::Stone);
    }
    for _ in 0..24 {
        game.step();
    }
    let price = |frame: &Frame, id| {
        let e = frame.entities.iter().find(|e| e.id == id).unwrap();
        frame
            .village
            .market_offer(e, 0, Some(Stack::one(367)))
            .unwrap()
            .cost
            .count
    };
    assert_eq!(price(&game.frame(&FIRST, &mut views[0].1)?, neighbor), 32);
    for meeting in 1..=12 {
        let life = &mut game.layers.get_mut(&dim).unwrap().life;
        life.set_world_time(10_000);
        life.time = meeting * 1200 - 1;
        game.step();
        if price(&game.frame(&FIRST, &mut views[0].1)?, neighbor) == 31 {
            break;
        }
    }
    for stage in 0..3 {
        if stage == 1 {
            game.checkpoint().write()?;
            drop(game);
            game = Realm::open(dir.path(), "restored", None)?;
            views = join(&mut game)?;
        }
        if stage == 2 {
            game.layers.get_mut(&dim).unwrap().life.time += 24_000;
        }
        for (key, baseline) in &mut views {
            let f = Frame::from_scene(game.frame(key, baseline)?.decode_scene()?).unwrap();
            let rescued = *key == FIRST;
            assert_eq!(f.village.grateful.contains(&patient), rescued);
            assert!(!f.village.grateful.contains(&neighbor));
            assert_eq!(price(&f, patient), if rescued { 26 } else { 32 });
            assert_eq!(
                price(&f, neighbor),
                if rescued && stage < 2 { 31 } else { 32 }
            );
        }
    }
    Ok(())
}
