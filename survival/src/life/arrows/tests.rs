use super::*;

mod bow;
mod crossbow;
mod tridents;

const FEET: Point = [0.5, 112., 0.5];
const START: Point = [0.5, 113.75, 0.5];
const SPEED: Point = [3., -0.5, 0.];

#[test]
fn a_new_arrow_does_not_inherit_future_bonuses_from_a_save() {
    let (mut w, l) = range();
    let mut saved = serde_json::to_value(l).unwrap();
    saved["arrow_flights"] = serde_json::json!({
        "1": {"bow": 5, "deflected": null, "pending": null, "source": null}
    });
    let mut l: Life = serde_json::from_value(saved).unwrap();
    l.rules.pvp = true;
    let id = l.launch_projectile(START, [1.25, 0., 0.], 262, Some(11));
    assert_eq!(id, 1);
    assert_eq!(
        l.hit_arrows(&mut w, &[(12, [1.5, 112., 0.5])]),
        [(12, 3, None)]
    );
}

fn range() -> (World, Life) {
    let mut w = World::new(77);
    for x in -3..=4 {
        for y in 112..=116 {
            w.set(x, y, 0, Block::Air);
        }
    }
    w.set(2, 113, 0, Block::Log);
    let life = Life {
        time: 50,
        ..Life::default()
    };
    (w, life)
}

fn shoot(w: &mut World, life: &mut Life, physical: bool) -> u64 {
    let id = life.launch_projectile(START, SPEED, 262, Some(3));
    life.drawn_arrows.insert(id, (true, physical));
    life.tick(w, &[FEET]);
    assert_eq!(life.lodged_arrows.len(), 1);
    id
}

#[test]
fn only_an_actual_shaft_can_keep_an_impact_or_return_ammunition() {
    let (mut w, mut l) = range();
    shoot(&mut w, &mut l, true);
    let admitted = |life: &Life| {
        Life::check_custody(
            [(crate::travel::Dimension::Overworld, life)].into_iter(),
            std::iter::empty(),
        )
        .is_ok()
    };
    assert!(admitted(&l));
    let original = l.lodged_arrows[0].clone();
    for body in [
        Body::Creature(Creature::Pig),
        Body::Young(Creature::Pig),
        Body::Drop(Stack::one(264)),
        Body::Thrown {
            item: 344,
            velocity: SPEED,
        },
        Body::Missile {
            arrow: false,
            velocity: SPEED,
        },
    ] {
        let e = &mut l.lodged_arrows[0].arrow;
        e.body = body;
        e.form = Form::Natural;
        assert!(!admitted(&l), "{body:?}");
    }
    l.lodged_arrows[0] = original;
    l.lodged_arrows[0].arrow.health = u16::MAX;
    assert!(!admitted(&l));
    l.lodged_arrows[0].arrow.health = 1;
    for body in [
        Body::Missile {
            arrow: true,
            velocity: SPEED,
        },
        Body::Shot {
            kind: ShotKind::Trident,
            velocity: SPEED,
        },
    ] {
        let shot = &mut l.lodged_arrows[0];
        shot.arrow.body = body;
        shot.arrow.form = Form::Natural;
        shot.recoverable = true;
        assert!(!admitted(&l));
        l.lodged_arrows[0].recoverable = false;
        assert!(admitted(&l));
    }
}

#[test]
fn contact_respects_partial_blocks_and_negative_faces() {
    let (mut w, _) = range();
    w.set(2, 113, 0, Block::Slab);
    assert!(contact(&mut w, START, [3., 0., 0.]).is_none());
    let top = contact(&mut w, [2.5, 115., 0.5], [0., -3., 0.]).unwrap();
    assert_eq!(top.at, [2.5, 113.5, 0.5]);
    w.set(-2, 113, 0, Block::Stone);
    let back = contact(&mut w, START, [-3., 0., 0.]).unwrap();
    assert_eq!(back.at, [-1., 113.75, 0.5]);
    w.set(2, 113, 0, Block::Fence);
    let post = contact(&mut w, [0.5, 114.25, 0.5], [3., 0., 0.]).unwrap();
    assert_eq!(post.at, [2.375, 114.25, 0.5]);
}

#[test]
fn only_views_advance_the_contact_clock_and_flight_stays_fixed() {
    let (mut w, mut life) = range();
    let id = shoot(&mut w, &mut life, true);
    let flight = life.lodged_arrows[0].arrow.arrow_sample().unwrap();
    for elapsed in 0..=270 {
        let still = &life.lodged_arrows[0].arrow;
        assert_eq!(still.form.fire_ticks(), 0);
        assert_eq!(still.as_view().arrow_impact_age(), None);
        let shot = life.visible(FEET).into_iter().find(|e| e.id == id).unwrap();
        assert_eq!(shot.arrow_sample(), Some(flight));
        assert_eq!(shot.arrow_impact_age(), Some(elapsed.min(254) as u8));
        if elapsed == 3 {
            life = serde_json::from_slice(&serde_json::to_vec(&life).unwrap()).unwrap();
        }
        life.tick_lodged(&w);
    }
}

#[test]
fn embedded_pose_is_persistent_inert_and_collected_once() {
    let (mut w, mut life) = range();
    let old = serde_json::to_value(&life).unwrap();
    assert!(old.get("lodged_arrows").is_none());
    life = serde_json::from_value(old).unwrap();
    let id = shoot(&mut w, &mut life, true);
    assert!(life.entities.iter().all(|e| e.id != id));
    let mut bad = serde_json::to_value(&life).unwrap();
    bad["lodged_arrows"][0]["arrow"]["kit"] = (1 << 19).into();
    assert!(serde_json::from_value::<Life>(bad).is_err());
    let pickup = [1.6, 112., 0.5];
    let mut player = Explorer::default();
    life.tick_actor(&mut w, &mut player, pickup, false);
    assert_eq!(player.vitals.health, 20);
    assert_eq!(life.lodged_arrows.len(), 1);
    let saved = serde_json::to_vec(&life).unwrap();
    life = serde_json::from_slice(&saved).unwrap();
    for _ in 0..20 {
        life.tick(&mut w, &[FEET]);
        for observer in [FEET, [5., 112., -4.]] {
            let shots = life.visible(observer);
            let mut matching = shots.iter().filter(|e| e.id == id);
            let shot = matching.next().unwrap();
            assert!(matching.next().is_none());
            assert_eq!(shot.at, [2., 113.5, 0.5]);
            assert!(matches!(shot.body,Body::Thrown{item:262,velocity} if velocity==SPEED));
        }
    }
    life.tick_actor(&mut w, &mut player, pickup, false);
    life.tick_actor(&mut w, &mut player, pickup, false);
    assert_eq!(player.vitals.health, 20);
    assert!(life.lodged_arrows.is_empty());
    assert_eq!(life.collections(&player, pickup).len(), 1);
    assert_eq!(
        player
            .pack
            .items
            .belt
            .iter()
            .flatten()
            .find(|s| s.id == 262)
            .unwrap()
            .count,
        1
    );
}

#[test]
fn expiry_and_support_loss_never_duplicate_ammo() {
    for physical in [true, false] {
        let (mut w, mut life) = range();
        shoot(&mut w, &mut life, physical);
        let mut timed = life.clone();
        for _ in 1..LIFETIME {
            timed.tick_lodged(&w);
        }
        assert_eq!(timed.lodged_arrows.len(), 1);
        timed.tick_lodged(&w);
        assert!(timed.lodged_arrows.is_empty() && timed.entities.is_empty());
        w.set(2, 113, 0, Block::Air);
        life.tick_lodged(&w);
        life.tick_lodged(&w);
        assert!(life.lodged_arrows.is_empty());
        assert_eq!(
            life.entities
                .iter()
                .filter(|e| matches!(e.body,Body::Drop(s) if s.id==262))
                .count(),
            usize::from(physical)
        );
    }
}

#[test]
fn creative_and_skeleton_hits_never_supply_survival_ammunition() {
    for skeleton in [true, false] {
        let (mut w, mut life) = range();
        if skeleton {
            life.entity(
                START,
                Body::Missile {
                    arrow: true,
                    velocity: SPEED,
                },
                1,
            );
            life.tick(&mut w, &[FEET]);
            assert!(
                matches!(life.lodged_arrows[0].arrow.body,Body::Missile {arrow:true, velocity} if velocity==SPEED)
            );
        } else {
            shoot(&mut w, &mut life, false);
        }
        let pickup = [1.6, 112., 0.5];
        let mut actor = Explorer::default();
        for _ in 0..12 {
            life.tick(&mut w, &[FEET]);
            life.tick_actor(&mut w, &mut actor, pickup, false);
        }
        assert_eq!(actor.vitals.health, 20);
        assert_eq!(life.lodged_arrows.len(), 1);
        actor.mode = crate::progress::Mode::Creative;
        life.tick_actor(&mut w, &mut actor, pickup, false);
        assert_eq!(life.lodged_arrows.len(), usize::from(skeleton));
        assert!(life.collections(&actor, pickup).is_empty());
        assert!(!actor.pack.items.belt.iter().flatten().any(|s| s.id == 262));
    }
}

#[test]
fn only_arrows_lodge_and_slow_in_water() {
    let (mut w, mut life) = range();
    w.set(1, 113, 0, Block::Water);
    life.launch_projectile(START, [1., 0., 0.], 262, None);
    life.launch_projectile(START, [1., 0., 0.], 332, None);
    life.tick(&mut w, &[FEET]);
    assert!(matches!(
        life.entities[0].body,
        Body::Thrown {
            velocity: [0.6, -0.05, 0.],
            ..
        }
    ));
    assert!(matches!(
        life.entities[1].body,
        Body::Thrown {
            velocity: [1., -0.025, 0.],
            ..
        }
    ));
    life.tick(&mut w, &[FEET]);
    assert_eq!(life.lodged_arrows.len(), 1);
    assert!(life.entities.is_empty());
}

#[test]
fn swept_faces_agree_with_pvp_and_do_not_snag_an_outgoing_arrow() {
    for (support, blocked) in [(Block::Slab, false), (Block::Log, true)] {
        let (mut w, mut life) = range();
        life.rules.pvp = true;
        w.set(2, 113, 0, support);
        life.launch_projectile(START, [3., 0., 0.], 262, Some(3));
        let hits = life.hit_arrows(&mut w, &[(5, [3., 112., 0.5])]);
        assert_eq!(hits.is_empty(), blocked);
        life.tick(&mut w, &[FEET]);
        assert_eq!(life.lodged_arrows.len(), usize::from(blocked));
        assert!(life.entities.is_empty());
    }
    let (mut w, _) = range();
    assert!(contact(&mut w, [2., 113.5, 0.5], [-1., 0., 0.]).is_none());
    assert!(contact(&mut w, START, [f32::INFINITY, 0., 0.]).is_none());
}

#[test]
fn dispenser_ammo_waits_for_inventory_space() {
    let (mut w, mut life) = range();
    let id = life.launch_projectile(START, SPEED, 262, None);
    for _ in 0..=SETTLE {
        life.tick(&mut w, &[FEET]);
    }
    let mut actor = Explorer::default();
    actor.pack.items.belt.fill(Some(Stack::one(261)));
    actor.pack.items.bag.fill(Some(Stack::one(261)));
    let pickup = [1.6, 112., 0.5];
    life.tick_actor(&mut w, &mut actor, pickup, false);
    assert!(life.collections(&actor, pickup).is_empty());
    assert_eq!(life.lodged_arrows[0].arrow.id, id);
    actor.pack.items.belt[1] = None;
    life.tick_actor(&mut w, &mut actor, pickup, false);
    assert_eq!(actor.pack.items.belt[1], Some(Stack::one(262)));
    assert!(life.lodged_arrows.is_empty());
    assert_eq!(life.collections(&actor, pickup).len(), 1);
}

#[test]
fn dormant_support_checks_never_reload_terrain_or_reset_the_saved_expiry() {
    let (mut w, mut life) = range();
    let id = shoot(&mut w, &mut life, true);
    let column = rustcraft_voxel::ChunkPos::at(2, 0);
    w.unload(column);
    let count = w.loaded_count();
    for _ in 0..LIFETIME - 2 {
        life.tick_lodged(&w);
    }
    assert_eq!(w.loaded_count(), count);
    assert!(w.loaded(column).is_none());
    let saved = serde_json::to_vec(&life).unwrap();
    let mut restored: Life = serde_json::from_slice(&saved).unwrap();
    assert_eq!(restored.lodged_arrows[0].arrow.id, id);
    assert_eq!(w.get(2, 113, 0), Block::Log);
    restored.tick_lodged(&w);
    assert_eq!(restored.lodged_arrows[0].settled, LIFETIME - 1);
    restored.tick_lodged(&w);
    assert!(restored.lodged_arrows.is_empty() && restored.entities.is_empty());
    // A partial replacement no longer supports a point above its top.
    let (mut w, mut life) = range();
    life.launch_projectile(START, [3., 0., 0.], 262, None);
    life.tick(&mut w, &[FEET]);
    assert_eq!(life.lodged_arrows[0].arrow.at[1], 113.75);
    w.set(2, 113, 0, Block::Slab);
    life.tick_lodged(&w);
    assert!(life.lodged_arrows.is_empty());
    assert_eq!(life.entities.len(), 1);
}

#[test]
fn wooden_buttons_recheck_lodged_ammo_after_reload_pickup_and_expiry() {
    let mount = [1, 0, 0];
    let cell = [1, 113, 0];
    let pickup = [1.6, 112., 0.5];
    for skeleton in [false, true] {
        let (mut w, mut life) = range();
        let button = Block::from_item(206, 12).unwrap().attached(mount).unwrap();
        w.set(1, 113, 0, button);
        life.machines.edit(&mut w, cell, SPEED, mount);
        if skeleton {
            life.entity(
                START,
                Body::Missile {
                    arrow: true,
                    velocity: SPEED,
                },
                1,
            );
            life.tick(&mut w, &[FEET]);
        } else {
            shoot(&mut w, &mut life, true);
        }
        assert_eq!(life.lodged_arrows[0].arrow.at, [2., 113.5, 0.5]);
        life.tick(&mut w, &[FEET]);
        let first = life.time;
        assert_eq!(life.machines.signal(cell), 15);
        let down = w.get(1, 113, 0);
        assert_ne!(down, button);
        assert_eq!(down.mining_state(), button);

        // Reload immediately before a recheck. The still-lodged arrow must
        // renew for a complete second cycle without another activation.
        for _ in 1..30 {
            life.tick(&mut w, &[FEET]);
        }
        life = serde_json::from_slice(&serde_json::to_vec(&life).unwrap()).unwrap();
        life.tick(&mut w, &[FEET]);
        assert_eq!(life.time, first + 30);
        assert_eq!(life.machines.signal(cell), 15);
        assert_eq!(w.get(1, 113, 0), down);
        assert!(
            life.machines
                .audible_devices(life.time, pickup)
                .all(|e| e.tick != life.time)
        );
        let mut actor = Explorer::default();
        life.tick_actor(&mut w, &mut actor, pickup, false);
        life.tick_actor(&mut w, &mut actor, pickup, false);
        assert_eq!(
            life.collections(&actor, pickup).len(),
            usize::from(!skeleton)
        );
        assert_eq!(life.lodged_arrows.len(), usize::from(skeleton));
        if skeleton {
            life.lodged_arrows[0].settled = LIFETIME - 1;
        }
        life.tick(&mut w, &[FEET]);
        assert!(life.lodged_arrows.is_empty());
        // No shot remains. Persist the timer independently of its source.
        life = serde_json::from_slice(&serde_json::to_vec(&life).unwrap()).unwrap();
        while life.time < first + 59 {
            life.tick(&mut w, &[FEET]);
        }
        assert_eq!(life.machines.signal(cell), 15);
        life.tick(&mut w, &[FEET]);
        assert_eq!(life.time, first + 60);
        assert_eq!(life.machines.signal(cell), 0);
        assert_eq!(w.get(1, 113, 0), button);
        assert_eq!(
            life.machines
                .audible_devices(life.time, pickup)
                .filter(|e| e.tick == life.time && e.at == cell)
                .count(),
            1
        );
    }
}

#[test]
fn an_arrow_drops_with_the_switch_once_when_its_support_breaks() {
    let (mut w, mut life) = range();
    let mount = [1, 0, 0];
    let p = [1, 113, 0];
    let item = Stack {
        id: 206,
        meta: 7,
        count: 1,
    };
    let button = crate::placement::block(item)
        .unwrap()
        .attached(mount)
        .unwrap();
    w.set(1, 113, 0, button);
    life.machines.edit(&mut w, p, SPEED, mount);
    shoot(&mut w, &mut life, true);
    life.tick(&mut w, &[FEET]);
    assert_eq!(life.machines.signal(p), 15);
    assert!(
        life.environment
            .set(&mut w, life.time, [2, 113, 0], Block::Air)
    );
    life.tick(&mut w, &[FEET]);
    assert!(life.lodged_arrows.is_empty());
    assert_eq!(w.get(1, 113, 0), Block::Air);
    assert_eq!(life.machines.signal(p), 0);
    for want in [item, Stack::one(262)] {
        assert_eq!(
            life.entities
                .iter()
                .filter(|e| matches!(e.body, Body::Drop(s) if s==want))
                .count(),
            1,
            "{want:?}"
        );
    }
    life.time += 30;
    life.step_machines(&mut w, &[]);
    assert_eq!(w.get(1, 113, 0), Block::Air);
    assert_eq!(life.machines.signal(p), 0);
    assert!(
        life.machines
            .audible_devices(life.time, FEET)
            .all(|e| e.at != p)
    );
}
