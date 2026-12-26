use super::*;
use rustcraft_survival::life::Jockey;

fn nursery(game: &mut Realm) -> (u64, Vec<Jockey>) {
    let mount = pen(game, Creature::Hoglin, Block::Air);
    let life = &mut game.layers.get_mut(&Dimension::Overworld).unwrap().life;
    let calf = life.entities.last_mut().unwrap();
    calf.body = Body::Young(Creature::Hoglin);
    calf.health = 40;
    let mut links = Vec::new();
    for h in [0.6875, 1.48, 2.2725] {
        life.entity([0.5, 116. + h, -1.5], Body::Young(Creature::Piglin), 16);
        let rider = life.entities.last().unwrap().id;
        links.push(Jockey { mount, rider });
    }
    (mount, links)
}

#[test]
fn hoglin_three_seats_survive_restart_until_the_calf_grows() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut game = Realm::open(dir.path(), "42", None)?;
    let mut views = join(&mut game)?;
    let (mount, links) = nursery(&mut game);
    let life = &mut game.layers.get_mut(&Dimension::Overworld).unwrap().life;
    let mut disk = serde_json::to_value(&*life)?;
    let calf = disk["entities"]
        .as_array_mut()
        .unwrap()
        .iter_mut()
        .find(|e| e["id"] == mount)
        .unwrap();
    calf["age"] = serde_json::json!(23999);
    disk["jockeys"] = serde_json::json!(links);
    *life = serde_json::from_value(disk)?;
    assert!(life.valid_horses());
    for step in 0..4 {
        if step == 2 {
            game.step();
        } else if step != 0 {
            game.checkpoint().write()?;
            drop(game);
            game = Realm::open(dir.path(), "restored", None)?;
            views = join(&mut game)?;
        }
        for (id, view) in &mut views {
            let f = game.frame(id, view)?;
            let scene = Frame::from_scene(f.decode_scene()?).expect("valid piglin passengers");
            let calf = scene.entities.iter().find(|e| e.id == mount).unwrap();
            if step >= 2 {
                assert!(matches!(calf.body, Body::Creature(Creature::Hoglin)));
                assert!(scene.horses.jockeys.is_empty());
                continue;
            }
            assert!(matches!(calf.body, Body::Young(Creature::Hoglin)));
            assert_eq!(scene.horses.jockeys, links);
            reject_invalid_seats(&f, &links)?;
        }
    }
    Ok(())
}

#[test]
fn staggered_conversions_reach_both_observers_across_restarts() -> Result<()> {
    use Creature::{Hoglin, Piglin, Pigman, Zoglin};
    let dir = tempfile::tempdir()?;
    let mut game = Realm::open(dir.path(), "42", None)?;
    let mut views = join(&mut game)?;
    let (mount, links) = nursery(&mut game);
    // Initialize the normal Overworld exposure clocks, then stage a
    // checkpoint in which each occupant changes on a different tick.
    game.step();
    let life = &mut game.layers.get_mut(&Dimension::Overworld).unwrap().life;
    let base = life.entities.iter().find(|e| e.id == mount).unwrap().at;
    for (j, h) in links.iter().zip([0.6875, 1.48, 2.2725]) {
        life.entities
            .iter_mut()
            .find(|e| e.id == j.rider)
            .unwrap()
            .at = [base[0], base[1] + h, base[2]];
    }
    let mut disk = serde_json::to_value(&*life)?;
    disk["jockeys"] = serde_json::json!(links);
    let order = [links[1].rider, mount, links[2].rider, links[0].rider];
    for (i, id) in order.into_iter().enumerate() {
        let brain = &mut disk["brains"][id.to_string()];
        assert_eq!(brain["herd"]["outside"], 1);
        brain["herd"]["outside"] = serde_json::json!(300 - i);
        if id != mount {
            brain["play"] = serde_json::json!({"Ride":500});
        }
    }
    *life = serde_json::from_value(disk)?;
    assert!(life.valid_horses());
    for step in 0..=order.len() {
        if step != 0 {
            game.step();
            game.checkpoint().write()?;
            drop(game);
            game = Realm::open(dir.path(), "restored", None)?;
            views = join(&mut game)?;
        }
        for (id, view) in &mut views {
            let wire = game.frame(id, view)?;
            let scene = Frame::from_scene(wire.decode_scene()?)
                .unwrap_or_else(|| panic!("invalid scene at conversion step {step}"));
            assert_eq!(scene.horses.jockeys, links);
            for (i, who) in order.into_iter().enumerate() {
                let e = scene.entities.iter().find(|e| e.id == who).unwrap();
                let expected = match (who == mount, i < step) {
                    (true, false) => Hoglin,
                    (true, true) => Zoglin,
                    (false, false) => Piglin,
                    (false, true) => Pigman,
                };
                assert!(matches!(e.body, Body::Young(k) if k == expected));
            }
            reject_invalid_seats(&wire, &links)?;
        }
    }
    Ok(())
}

fn reject_invalid_seats(wire: &Frame, links: &[Jockey]) -> Result<()> {
    for invalid in 0..7 {
        let mut bad = wire.decode_scene()?;
        let find = |id| bad.frame.entities.iter().position(|e| e.id == id).unwrap();
        let m = find(links[0].mount);
        let r = find(links[1].rider);
        match invalid {
            0 | 1 => {
                let e = &mut bad.frame.entities[if invalid == 0 { m } else { r }];
                let Body::Young(k) = e.body else {
                    panic!("expected juvenile")
                };
                e.body = Body::Creature(k);
            }
            2 => bad.frame.entities[r].at[1] += 0.25,
            3 => bad.frame.horses.jockeys.swap(0, 1),
            4 => bad.frame.horses.jockeys[1] = links[0],
            5 => bad.frame.horses.jockeys.push(*links.last().unwrap()),
            _ => bad.frame.entities[r].body = Body::Young(Creature::Zombie),
        }
        assert!(Frame::from_scene(bad).is_none(), "accepted {invalid}");
    }
    Ok(())
}

#[test]
fn surviving_riders_share_a_new_base_in_both_views_after_restart() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut game = Realm::open(dir.path(), "42", None)?;
    let mut views = join(&mut game)?;
    let (mount, links) = nursery(&mut game);
    let life = &mut game.layers.get_mut(&Dimension::Overworld).unwrap().life;
    let mut disk = serde_json::to_value(&*life)?;
    disk["jockeys"] = serde_json::json!(links);
    *life = serde_json::from_value(disk)?;
    assert!(life.valid_horses());
    // A converted group keeps riding without play timers.
    for e in &mut life.entities {
        if e.id == mount {
            e.body = Body::Young(Creature::Zoglin);
            e.health = 0;
        } else if links.iter().any(|j| j.rider == e.id) {
            e.body = Body::Young(Creature::Pigman);
        }
    }
    game.step();
    let survivors = links[1..]
        .iter()
        .map(|j| Jockey {
            mount: links[0].rider,
            rider: j.rider,
        })
        .collect::<Vec<_>>();
    for restart in [false, true] {
        if restart {
            game.checkpoint().write()?;
            drop(game);
            game = Realm::open(dir.path(), "restored", None)?;
            views = join(&mut game)?;
            game.step();
        }
        assert_eq!(views.len(), 2);
        for (id, view) in &mut views {
            let wire = game.frame(id, view)?;
            let scene = Frame::from_scene(wire.decode_scene()?).expect("detached passengers");
            assert!(!scene.entities.iter().any(|e| e.id == mount && e.health > 0));
            assert_eq!(scene.horses.jockeys, survivors);
            reject_invalid_seats(&wire, &survivors)?;
        }
    }
    Ok(())
}
