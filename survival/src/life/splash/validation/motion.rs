use super::*;

fn consume(kind: Kind, grade: Grade) -> Explorer {
    let mut a = Explorer::default();
    for d in Formula::find(kind, grade).unwrap().doses(Delivery::Drink) {
        a.apply(d);
    }
    a
}

fn arc(w: &mut World, a: Explorer, start: f32, jump: bool) -> (f32, usize, u8) {
    let mut actor = a;
    let mut l = Life::default();
    let mut p = Player::new(122);
    p.relocate([0.5, start, 0.5]);
    let mut peak = start;
    for i in 0..650 {
        actor.move_player(w, &mut p, [0., 0.], jump && i == 0, false, false);
        peak = peak.max(p.feet[1]);
        if i % 3 == 2 || p.grounded() {
            let motion = p.take_descent();
            l.time += 1;
            l.tick_motion(w, &mut actor, p.feet, false, motion, None);
        }
        if p.grounded() {
            return (peak, i + 1, actor.vitals.health);
        }
    }
    panic!("landing missing");
}

#[test]
fn motion_changes_real_jump_trajectory_and_fall_damage() {
    let mut w = arena();
    for y in 116..123 {
        w.set(0, y, 0, Block::Air);
    }
    let plain = arc(&mut w, Explorer::default(), 112., true);
    let first = arc(&mut w, consume(Kind::Leaping, Grade::Base), 112., true);
    let second = arc(&mut w, consume(Kind::Leaping, Grade::Strong), 112., true);
    assert!(first.0 > plain.0 && second.0 > first.0);
    let plain_fall = arc(&mut w, Explorer::default(), 120., false);
    let leap_fall = arc(&mut w, consume(Kind::Leaping, Grade::Strong), 120., false);
    let slow_fall = arc(&mut w, consume(Kind::SlowFalling, Grade::Base), 120., false);
    assert_eq!((plain_fall.2, leap_fall.2, slow_fall.2), (15, 17, 20));
    assert!(slow_fall.1 > plain_fall.1 * 2);
    record(
        "elixir_behavior",
        "JumpBoost",
        json!({"peaks":[plain.0,first.0,second.0],"health":[plain_fall.2,leap_fall.2]}),
    );
    record(
        "elixir_behavior",
        "SlowFalling",
        json!({"fall":[plain_fall,slow_fall]}),
    );
}

fn distance(w: &mut World, actor: &Explorer) -> f32 {
    let mut p = Player::new(40);
    p.relocate(AIM.feet);
    p.yaw = 0.;
    for _ in 0..12 {
        actor.move_player(w, &mut p, [0., 1.], false, false, false);
    }
    AIM.feet[2] - p.feet[2]
}

#[test]
fn walking_and_speed_effects_interact_with_webs_in_world() {
    let mut w = arena();
    let normal = distance(&mut w, &Explorer::default());
    let swift = distance(&mut w, &consume(Kind::Swiftness, Grade::Strong));
    let slow = distance(&mut w, &consume(Kind::Slowness, Grade::Strong));
    assert!((swift / normal - 1.4).abs() < 0.001);
    assert!((slow / normal - 0.4).abs() < 0.001);
    w.set(0, 112, 0, Block::Cobweb);
    let plain = distance(&mut w, &Explorer::default());
    let woven = distance(&mut w, &consume(Kind::Weaving, Grade::Base));
    assert!((plain / normal - 0.25).abs() < 0.001);
    assert!((woven / normal - 0.5).abs() < 0.001);
    record(
        "elixir_behavior",
        "Speed",
        json!({"normal":normal,"swift":swift,"slow":slow}),
    );
    record(
        "elixir_behavior",
        "Weaving/motion",
        json!({"normal":normal,"plain":plain,"woven":woven}),
    );
}

#[test]
fn invisible_armor_and_sneaking_change_sight_range() {
    let mut p = Player::new(47);
    let mut actor = consume(Kind::Invisibility, Grade::Base);
    let visible = |a: &Explorer, p: &Player| a.gear.visibility(p.sneaking);
    let bare = visible(&actor, &p);
    assert!((bare - 0.07).abs() < 0.0001);
    actor.gear.armor = [298, 299, 300, 301].map(|id| Some(Stack::one(id)));
    let armored = visible(&actor, &p);
    p.sneaking = true;
    let sneaking = visible(&actor, &p);
    assert!((armored - 0.7).abs() < 0.0001 && (sneaking - 0.56).abs() < 0.0001);
    actor.gear.clear_effects();
    p.sneaking = false;
    assert_eq!(visible(&actor, &p), 1.);
    record(
        "elixir_behavior",
        "Invisibility",
        json!({"bare":bare,"worn":armored,"sneaking":sneaking}),
    );
}

#[test]
fn slime_absorbs_a_landing_and_only_bounces_the_unsneaking_player() {
    let mut w = arena();
    w.set(0, 111, 0, Block::SlimeBlock);
    for y in 112..124 {
        w.set(0, y, 0, Block::Air);
    }
    for sneak in [false, true] {
        let mut l = Life::default();
        let mut a = Explorer::default();
        let mut p = Player::new(14);
        p.relocate([0.5, 120., 0.5]);
        let mut bounced = false;
        let mut peak = 112f32;
        for i in 0..180 {
            a.move_player(&mut w, &mut p, [0., 0.], false, sneak, false);
            if i % 3 == 2 {
                l.time += 1;
                l.tick_motion(&mut w, &mut a, p.feet, false, p.take_descent(), None);
            }
            if p.launch_velocity().is_some() && !bounced {
                let velocity = p.launch_velocity();
                p = reload(&p);
                assert_eq!(p.launch_velocity(), velocity);
                bounced = true;
            }
            if bounced {
                peak = peak.max(p.feet[1]);
            }
        }
        assert_eq!(bounced, !sneak);
        assert_eq!(a.vitals.health, 20);
        if !sneak {
            assert!(peak > 116. && peak < 120.);
        }
        record(
            "elixir_slime",
            format!("bounce/{sneak}"),
            json!({"peak":peak,"health":a.vitals.health,"launch":bounced}),
        );
    }
}

#[test]
fn honey_reduces_damage_after_the_safe_fall_allowance() {
    let mut w = arena();
    for y in 112..=127 {
        w.set(0, y, 0, Block::Air);
    }
    assert_eq!(arc(&mut w, Explorer::default(), 125., false).2, 10);
    w.set(0, 111, 0, Block::HoneyBlock);
    assert_eq!(arc(&mut w, Explorer::default(), 125., false).2, 18);
}

#[test]
fn honey_touchdown_survives_a_save_and_immediate_jump_before_damage() {
    let mut w = arena();
    w.set(0, 111, 0, Block::HoneyBlock);
    for y in 112..128 {
        w.set(0, y, 0, Block::Air);
    }
    let mut player = Player::new(122);
    player.relocate([0.5, 125., 0.5]);
    for _ in 0..60 {
        player.step(&mut w, Default::default(), false, 0.05);
        if player.grounded() {
            break;
        }
    }
    assert!(player.grounded());
    let mut saved: Player = serde_json::from_slice(&serde_json::to_vec(&player).unwrap()).unwrap();
    saved.step(&mut w, Default::default(), true, 0.05);
    assert!(!saved.grounded());
    let mut actor = Explorer::default();
    let mut life = Life::default();
    life.tick_motion(
        &mut w,
        &mut actor,
        saved.feet,
        false,
        saved.take_descent(),
        None,
    );
    assert_eq!(actor.vitals.health, 18);
}

#[test]
fn wild_growth_shelf_rebounds_and_halves_fall_distance() {
    let mut w = arena();
    w.set(0, 111, 1, Block::Stone);
    for y in 116..123 {
        w.set(0, y, 0, Block::Air);
    }
    for large in [false, true] {
        w.set(0, 111, 0, Block::shelf_mushroom(0, large));
        let (_, _, health) = arc(&mut w, Explorer::default(), 120., false);
        assert_eq!(health, 19);
        let a = Explorer::default();
        let mut p = Player::new(122);
        p.relocate([0.5, 120., 0.5]);
        for _ in 0..250 {
            a.move_player(&mut w, &mut p, [0., 0.], false, false, false);
            if p.grounded() {
                break;
            }
        }
        assert_eq!(p.feet[1], 111.625);
        for _ in 0..8 {
            a.move_player(&mut w, &mut p, [0., 0.], false, false, false);
        }
        assert!(p.feet[1] > 112.);
    }
}
