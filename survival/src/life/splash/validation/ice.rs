use super::*;
use crate::alchemy::ICE_BALL;
const FORWARD: Point = [0., 0., -1.];

fn player(feet: Point) -> Player {
    let mut p = Player::new(1438);
    p.relocate(feet);
    p.yaw = 0.;
    p.pitch = 0.;
    p
}

fn release(l: &mut Life, w: &mut World, a: &mut Explorer, p: &Player) {
    let aim = Aim {
        feet: p.feet,
        direction: FORWARD,
        ..AIM
    };
    l.act_from(w, a, aim, false, Some(Command::Use), Some(p));
}

fn shot(l: &Life) -> (u64, Point) {
    let e = l
        .entities
        .iter()
        .find(|e| l.alchemy.payloads.contains_key(&e.id))
        .unwrap();
    let Body::Thrown {
        item: 332,
        velocity,
    } = e.body
    else {
        panic!("missing snowball carrier")
    };
    assert_eq!(l.alchemy.payloads[&e.id], Stack::one(ICE_BALL));
    (e.id, velocity)
}

#[test]
fn inherited_motion_changes_damage_on_contact_and_cannot_survive_a_warp() {
    let mut w = arena();
    for (name, direction, run, expected) in [
        ("standing", 0., false, 2),
        ("walking", 1., false, 3),
        ("running", 1., true, 3),
        ("retreating", -1., false, 2),
    ] {
        let mut a = Explorer::default();
        let mut l = Life::default();
        let mut p = player(AIM.feet);
        a.move_player(&mut w, &mut p, [0., direction], false, false, run);
        let motion = p.throw_motion();
        assert_eq!(reload(&p).throw_motion(), [0.; 3]);
        assert!(serde_json::to_value(p).unwrap().get("sweep").is_none());
        a.owner = 421;
        a.pack.items.belt[0] = Some(Stack {
            count: 2,
            ..Stack::one(ICE_BALL)
        });
        release(&mut l, &mut w, &mut a, &p);
        assert_eq!(a.pack.items.belt[0], Some(Stack::one(ICE_BALL)));
        let (id, velocity) = shot(&l);
        assert!((velocity[2] - motion[2] + 1.5).abs() < 0.026);
        let feet = [p.feet[0], p.feet[1], p.feet[2] - 1.5];
        l.entity(feet, Body::Creature(Creature::Blaze), 20);
        let target = l.next_id;
        let mut l = reload(&l);
        assert_eq!(shot(&l), (id, velocity));
        l.step_machines(&mut w, &[p.feet]);
        let mob = l.entities.iter().find(|e| e.id == target).unwrap();
        assert_eq!(20 - mob.health, expected, "{name} {motion:?} {velocity:?}");
        assert!(mob.at[2] < feet[2] - 0.3);
        assert_eq!(l.impacts.len(), 1);
        assert_eq!(l.impacts[0].item, ICE_BALL);
        assert_eq!(l.impacts[0].owner, Some(a.owner));
        assert!(l.alchemy.payloads.is_empty());
        assert!(!l.throwers.contains_key(&id));
        assert!(l.lodged_arrows.is_empty());
        record(
            "elixir_ice",
            name,
            json!({
                "source":590, "carrier":332, "motion":motion, "velocity":velocity,
                "damage":20 - mob.health,"knockback":feet[2] - mob.at[2],
                "target":"Blaze","spent":1,"reload":true
            }),
        );
        let mut corrected = p;
        corrected.feet[0] += 10.;
        assert_eq!(corrected.throw_motion(), [0.; 3]);
        p.relocate(AIM.feet);
        assert_eq!(p.throw_motion(), [0.; 3]);
    }
}

#[test]
fn camera_and_inventory_gates_do_not_mint_ice_projectiles() {
    let mut w = arena();
    let mut a = Explorer::default();
    let mut p = player(AIM.feet);
    let mut l = Life::default();
    a.mode = Mode::Creative;
    a.flying = true;
    a.move_player(&mut w, &mut p, [0., 1.], false, false, false);
    assert!(p.throw_motion()[2] < -0.5);
    a.pack.items.belt[0] = Some(Stack {
        meta: 1,
        ..Stack::one(ICE_BALL)
    });
    release(&mut l, &mut w, &mut a, &p);
    assert!(l.entities.is_empty());
    a.pack.items.belt[0] = Some(Stack::one(ICE_BALL));
    release(&mut l, &mut w, &mut a, &p);
    assert_eq!(a.pack.items.belt[0], Some(Stack::one(ICE_BALL)));
    let (id, v) = shot(&l);
    assert!(v[2] < -2.);
    let visible = l.visible(p.feet);
    let view = l.elixir_view(p.feet, &visible, &a, []);
    assert_eq!(view.projectile(id), Some(Stack::one(ICE_BALL)));
    assert!(view.valid(&visible, 0, l.time));
    let mut invalid = view.clone();
    invalid.shots[0].1.count = 2;
    assert!(!invalid.valid(&visible, 0, l.time));
    invalid.shots[0].1 = Stack::one(SPECTRAL);
    assert!(!invalid.valid(&visible, 0, l.time));
    let mut invalid = serde_json::to_value(&l).unwrap();
    invalid["alchemy"][1]["payloads"][id.to_string()]["count"] = json!(2);
    assert!(serde_json::from_value::<Life>(invalid).is_err());
}

#[test]
fn the_first_swept_hit_wins_and_old_snowballs_stay_harmless() {
    for wall in [false, true] {
        let mut w = arena();
        let mut l = Life::default();
        let at = [0.5, 112.75, 0.5];
        if wall {
            w.set(0, 112, -1, Block::Stone);
        }
        for z in [-2.65, -1.55] {
            l.entity([0.5, 112., z], Body::Creature(Creature::Pig), 10);
        }
        let id = l.launch_projectile(at, [0., 0., -3.5], 332, Some(7));
        l.alchemy.payloads.insert(id, Stack::one(ICE_BALL));
        l.step_machines(&mut w, &[AIM.feet]);
        assert_eq!(l.entities[0].health, 10);
        assert_eq!(l.entities[1].health, if wall { 10 } else { 5 });
        assert_eq!(l.impacts.len(), 1);
        assert_eq!(l.impacts[0].at[2] >= 0., wall);
        assert!(l.alchemy.payloads.is_empty());
        record(
            "elixir_ice",
            if wall { "wall" } else { "sweep" },
            json!({"far":l.entities[0].health,"near":l.entities[1].health,
                "at":l.impacts[0].at, "wall":wall}),
        );
    }

    for body in [332, ICE_BALL] {
        let mut l = Life::default();
        let mut w = arena();
        l.entity([0.5, 112., -0.3], Body::Creature(Creature::Blaze), 20);
        l.launch_projectile([0.5, 112.6, 0.5], [0., 0., -0.8], body, Some(7));
        let mut l = reload(&l);
        l.step_machines(&mut w, &[AIM.feet]);
        assert_eq!(l.entities[0].health, 20);
        assert!(l.alchemy.payloads.is_empty());
    }
}

#[test]
fn player_damage_selects_one_victim_and_respects_pvp_and_death() {
    for (name, pvp, creative, hp, final_hp) in [
        ("pvp", true, false, 20, 18),
        ("safe", false, false, 20, 20),
        ("creative", true, true, 20, 20),
        ("lethal", true, false, 2, 0),
    ] {
        let mut w = arena();
        let mut l = Life::default();
        l.rules.pvp = pvp;
        let mut a = Explorer::default();
        let mut b = Explorer::default();
        a.owner = 1;
        b.owner = 2;
        b.vitals.health = hp;
        if creative {
            b.mode = Mode::Creative;
        }
        let mut p = player(AIM.feet);
        let mut other = player([0.5, 112., -0.8]);
        a.pack.items.belt[0] = Some(Stack::one(ICE_BALL));
        release(&mut l, &mut w, &mut a, &p);
        l.tick_players(&mut w, [(&a, &p), (&b, &other)]);
        l.tick_avatar(&mut w, &mut a, &mut p, false);
        l.tick_avatar(&mut w, &mut b, &mut other, false);
        assert_eq!(a.vitals.health, 20);
        assert_eq!(b.vitals.health, final_hp, "{name}");
        assert_eq!(other.feet[2] < -1., hp != final_hp);
        assert_eq!(b.journal.deaths, u32::from(final_hp == 0));
        assert!(l.alchemy.ice_hits.is_empty());
        record(
            "elixir_ice",
            name,
            json!({
                "pvp":pvp, "creative":creative, "health":[hp,b.vitals.health],
                "owner":a.vitals.health,"deaths":b.journal.deaths
            }),
        );
    }
}

#[test]
fn a_lethal_ice_ball_resolves_the_thrower_at_impact() {
    use crate::progress::Goal;
    for connected in [true, false] {
        let mut w = arena();
        let mut l = Life::default();
        l.rules.pvp = true;
        let mut shooter = Explorer {
            owner: 1,
            ..Default::default()
        };
        let mut victim = Explorer {
            owner: 2,
            ..Default::default()
        };
        let mut first = Explorer {
            owner: 3,
            ..Default::default()
        };
        let mut p = player([0.5, 112., -0.8]);
        victim.vitals.health = 2;
        assert!(l.hit_player_from(&mut victim, p.feet, 1, false, Some(first.owner)));
        shooter.pack.items.belt[0] = Some(Stack::one(ICE_BALL));
        release(&mut l, &mut w, &mut shooter, &player(AIM.feet));
        let roster = [first.owner, victim.owner, shooter.owner];
        l.set_combat_roster(roster.into_iter().take(if connected { 3 } else { 2 }));
        l.tick_players(&mut w, [(&victim, &p)]);
        l.tick_avatar(&mut w, &mut victim, &mut p, false);
        assert_eq!(victim.vitals.health, 0);
        assert!(victim.journal.has(Goal::Adventure));
        l.deliver_progress(&mut shooter);
        l.deliver_progress(&mut first);
        assert_eq!(shooter.journal.has(Goal::Adventure), connected);
        assert_eq!(first.journal.has(Goal::Adventure), !connected);
    }
}

#[test]
fn a_returning_ball_can_hit_the_thrower_even_when_pvp_is_disabled() {
    let mut w = arena();
    let mut l = Life::default();
    l.rules.pvp = false;
    let mut a = Explorer::default();
    let mut p = player(AIM.feet);
    // A low-speed upward throw also exercises a release inside owner zero.
    let id = l.launch_projectile([0.5, 113.52, 0.5], [0., 0.5, 0.], 332, Some(a.owner));
    l.alchemy.payloads.insert(id, Stack::one(ICE_BALL));
    for i in 0..50 {
        l.tick_players(&mut w, [(&a, &p)]);
        l.tick_avatar(&mut w, &mut a, &mut p, false);
        if i == 0 {
            assert_eq!(a.vitals.health, 20);
            assert!(l.impacts.is_empty());
        }
        if !l.impacts.is_empty() {
            break;
        }
    }
    assert_eq!(a.vitals.health, 19);
    assert_eq!(l.impacts.len(), 1);
    assert_eq!(l.impacts[0].owner, Some(a.owner));
    assert!(l.time > 15);
    record(
        "elixir_ice",
        "return",
        json!({"pvp":false,"tick":l.time,"health":a.vitals.health}),
    );
}

#[test]
fn a_real_dispenser_spends_one_ball_and_preserves_the_thrown_item_across_reload() {
    let mut w = arena();
    let mut l = Life::default();
    let station = [0, 112, 0];
    let lever = [0, 113, 0];
    for (p, b) in [(station, Block::Dispenser), (lever, Block::Lever)] {
        w.set(p[0], p[1], p[2], b);
        l.machines.edit(&mut w, p, FORWARD, [0, -1, 0]);
    }
    assert!(l.machines.load_dispenser(&mut w, station, ICE_BALL, 0, 16));
    l.machines.interact(&mut w, lever, 0);
    let bystander = [0.5, 112., 2.5];
    for _ in 0..6 {
        l.tick(&mut w, &[bystander]);
        if !l.alchemy.payloads.is_empty() {
            break;
        }
    }
    let (id, velocity) = shot(&l);
    assert!(!l.throwers.contains_key(&id));
    assert!((velocity[2] + 1.089).abs() < 0.114);
    let mut l = reload(&l);
    l.entity([0.5, 112., -2.55], Body::Creature(Creature::Pig), 10);
    let victim = l.next_id;
    l.step_machines(&mut w, &[bystander]);
    let entity = l.entities.iter().find(|e| e.id == victim).unwrap();
    assert_eq!(entity.health, 8);
    assert_eq!(l.impacts.len(), 1);
    assert_eq!(l.impacts[0].owner, None);
    assert_eq!(l.impacts[0].item, ICE_BALL);
    assert!(l.alchemy.payloads.is_empty());
    record(
        "elixir_ice",
        "dispenser",
        json!({"source":590,"velocity":velocity,
        "damage":10 - entity.health,"owner":l.impacts[0].owner,"reload":true}),
    );
}

fn airborne_bottle(l: &Life, stack: Stack, owner: Option<u64>) -> (Point, Point) {
    assert_eq!(l.alchemy.payloads.len(), 1);
    let shot = l
        .entities
        .iter()
        .find(|e| l.alchemy.payloads.get(&e.id) == Some(&stack))
        .unwrap();
    assert_eq!(l.throwers.get(&shot.id).copied(), owner);
    let Body::Thrown {
        item: 373,
        velocity,
    } = shot.body
    else {
        panic!("bottle carrier missing")
    };
    (shot.at, velocity)
}

#[test]
fn a_glider_throws_from_the_low_eye_with_inherited_motion() {
    let mut w = arena();
    let mut l = Life::default();
    let mut a = Explorer::default();
    a.gear.armor[1] = Some(Stack::one(842));
    let mut p = player([0.5, 112.4, 0.5]);
    p.reconcile_launch(Some([0., -1., -12.]));
    a.move_player(&mut w, &mut p, [0.; 2], true, false, false)
        .apply(&mut a);
    let motion = p.throw_motion();
    assert!(p.gliding() && motion[2] < -0.5);
    let stack = Formula::find(Kind::NightVision, Grade::Long)
        .unwrap()
        .stack(Delivery::Splash);
    a.pack.items.belt[0] = Some(stack);
    release(&mut l, &mut w, &mut a, &p);
    let (start, velocity) = airborne_bottle(&l, stack, Some(a.owner));
    assert_eq!(start[1], p.eye().y - 0.1);
    let speed = 0.5 / 20.0_f32.to_radians().sin().hypot(1.);
    assert!((velocity[2] - motion[2] + speed).abs() < 0.01);
}

#[test]
fn splash_and_lingering_share_player_motion_and_dispenser_spread() {
    let recipe = Formula::find(Kind::NightVision, Grade::Long).unwrap();
    for delivery in [Delivery::Splash, Delivery::Lingering] {
        let stack = recipe.stack(delivery);
        let mut first = None;
        for (name, direction, run) in [
            ("standing", 0., false),
            ("walking", 1., false),
            ("running", 1., true),
            ("retreating", -1., false),
            ("relocated", 1., true),
        ] {
            let mut w = arena();
            let mut l = Life::default();
            let mut a = Explorer {
                owner: 811,
                ..Default::default()
            };
            let mut p = player(AIM.feet);
            a.move_player(&mut w, &mut p, [0., direction], false, false, run);
            if name == "relocated" {
                p.relocate(AIM.feet);
            }
            let motion = p.throw_motion();
            assert_eq!(motion == [0.; 3], matches!(name, "standing" | "relocated"));
            a.pack.items.belt[0] = Some(stack);
            release(&mut l, &mut w, &mut a, &p);
            assert_eq!(a.pack.items.belt[0], None);
            let (start, v) = airborne_bottle(&l, stack, Some(a.owner));
            assert_eq!(
                (start, v),
                airborne_bottle(&reload(&l), stack, Some(a.owner))
            );
            let mut eye = p.eye().to_array();
            eye[1] -= 0.1;
            assert_eq!(start, eye);
            let up = 20.0_f32.to_radians().sin();
            let scale = 0.5 / up.hypot(1.);
            let nominal = [0., up * scale, -scale];
            let relative: Point = std::array::from_fn(|i| v[i] - motion[i]);
            let baseline = *first.get_or_insert(relative);
            assert_ne!(relative, nominal);
            for i in 0..3 {
                assert!((relative[i] - nominal[i]).abs() < 0.5 * 0.0172275);
                assert!((relative[i] - baseline[i]).abs() < 1e-6);
            }
            record(
                "elixir_launch",
                format!("{}-{name}", stack.id),
                json!({"stack":[stack.id,stack.meta],"at":start,"motion":motion,"velocity":v,"reload":true}),
            );
        }
        let mut w = arena();
        let mut l = Life::default();
        let station = [0, 112, 0];
        let lever = [0, 113, 0];
        for (p, b) in [(station, Block::Dispenser), (lever, Block::Lever)] {
            w.set(p[0], p[1], p[2], b);
            l.machines.edit(&mut w, p, FORWARD, [0, -1, 0]);
        }
        assert!(
            l.machines
                .load_dispenser(&mut w, station, stack.id, stack.meta, 1)
        );
        l.machines.interact(&mut w, lever, 0);
        for _ in 0..8 {
            l.tick(&mut w, &[[0.5, 112., 2.5]]);
            if !l.alchemy.payloads.is_empty() {
                break;
            }
        }
        let (at, v) = airborne_bottle(&l, stack, None);
        assert_eq!((at, v), airborne_bottle(&reload(&l), stack, None));
        let start = [0.5, 112.6, -0.2];
        let mut initial = v.map(|x| x / 0.99);
        initial[1] += 0.05;
        let nominal = [0., 0., -1.375];
        assert_ne!(initial, nominal);
        for i in 0..3 {
            assert!((at[i] - start[i] - v[i]).abs() < 1e-5);
            assert!((initial[i] - nominal[i]).abs() < 1.375 * 3. * 0.0172275);
        }
        record(
            "elixir_launch",
            format!("{}-dispenser", stack.id),
            json!({"stack":[stack.id,stack.meta],"at":at,"velocity":v,"initial":initial,"reload":true}),
        );
    }
}

#[test]
fn dripleaf_bends_only_at_the_first_projectile_surface() {
    use rustcraft_voxel::Tilt;
    for (item, payload) in [
        (332, Some(Stack::one(ICE_BALL))),
        (
            373,
            Some(Stack {
                id: 373,
                meta: 16384,
                count: 1,
            }),
        ),
        (373, Some(Stack::one(LINGERING))),
        (373, Some(Stack::one(BREATH))),
        (262, None),
        (332, None),
        (344, None),
        (368, None),
    ] {
        for wet in [false, true] {
            for (y, obstacle) in [(112.85, false), (112.85, true), (112.4, false)] {
                let mut w = arena();
                let mut life = Life::default();
                let at = [0.5, y, 0.5];
                w.set(0, 112, -2, Block::big_leaf(1, Tilt::Flat, wet));
                if obstacle {
                    w.set(0, 112, -1, Block::Stone);
                }
                let id = life.launch_projectile(at, [0., 0., -3.5], item, Some(71));
                if let Some(stack) = payload {
                    life.alchemy.payloads.insert(id, stack);
                }
                life.step_machines(&mut w, &[[2.5, 112., 2.5]]);
                let pose = if obstacle || y < 112.5 {
                    Tilt::Flat
                } else {
                    Tilt::Full
                };
                assert_eq!(
                    w.get(0, 112, -2),
                    Block::big_leaf(1, pose, wet),
                    "{item} {payload:?} {y} {obstacle} {wet}"
                );
            }
        }
        if payload.is_some() || item == 262 {
            let mut w = arena();
            let mut life = Life::default();
            w.set(0, 112, -2, Block::BigDripleaf);
            life.entity([0.5, 112., -0.55], Body::Creature(Creature::Pig), 10);
            let id = life.launch_projectile([0.5, 112.8, 0.5], [0., 0., -3.5], item, Some(71));
            if let Some(stack) = payload {
                life.alchemy.payloads.insert(id, stack);
            }
            life.step_machines(&mut w, &[[2.5, 112., 2.5]]);
            assert_eq!(w.get(0, 112, -2), Block::BigDripleaf, "{item} {payload:?}");
        }
    }
}

fn ordinary_ball(life: &Life, item: u16) -> (u64, Point, Point) {
    life.entities
        .iter()
        .find_map(|e| match e.body {
            Body::Thrown { item: id, velocity } if id == item && e.health > 0 => {
                Some((e.id, e.at, velocity))
            }
            _ => None,
        })
        .expect("ordinary projectile in flight")
}

#[test]
fn offhand_throws_inherit_motion_and_keep_their_flight_on_reload() {
    let mut w = arena();
    for item in [332, 344, 368] {
        let mut l = Life::default();
        let mut p = player(AIM.feet);
        let mut a = Explorer {
            owner: 61,
            ..Default::default()
        };
        a.move_player(&mut w, &mut p, [0., 1.], false, false, true);
        let motion = p.throw_motion();
        assert!(motion[2] < 0.);
        a.gear.offhand = Some(Stack::one(item));
        release(&mut l, &mut w, &mut a, &p);
        assert_eq!(a.gear.offhand, None);
        let (id, at, velocity) = ordinary_ball(&l, item);
        let mut eye = p.eye().to_array();
        eye[1] -= 0.1;
        assert_eq!(at, eye);
        for i in 0..3 {
            assert!((velocity[i] - motion[i] - FORWARD[i] * 1.5).abs() < 0.026);
        }
        let mut l = reload(&l);
        assert_eq!(l.throwers[&id], a.owner);
        l.step_machines(&mut w, &[p.feet]);
        let (after, position, next) = ordinary_ball(&l, item);
        assert_eq!(after, id);
        let mut expected = velocity;
        expected[1] -= 0.03;
        assert_eq!(next, expected.map(|v| v * 0.99));
        assert_eq!(position, std::array::from_fn(|i| at[i] + next[i]));

        let mut old = Life::default();
        old.throw_item(at, FORWARD, item, Some(a.owner));
        let mut old = reload(&old);
        old.step_machines(&mut w, &[p.feet]);
        let (_, previous, legacy) = ordinary_ball(&old, item);
        assert_eq!(previous, [at[0], at[1], at[2] - 0.66]);
        assert_eq!(legacy, [0., -0.025, -0.66]);
    }
}

#[test]
fn a_fast_throw_stops_at_the_nearer_wall_and_a_pearl_lands_on_this_side() {
    let mut w = arena();
    w.set(0, 113, -1, Block::Stone);
    for item in [332, 344, 368] {
        let mut l = Life::default();
        let p = player(AIM.feet);
        let mut a = Explorer {
            owner: 41,
            ..Default::default()
        };
        a.pack.items.belt[0] = Some(Stack::one(item));
        release(&mut l, &mut w, &mut a, &p);
        let (id, ..) = ordinary_ball(&l, item);
        l.entity([0.5, 112., -1.5], Body::Creature(Creature::Blaze), 20);
        let blaze = l.next_id;
        let mut l = reload(&l);
        l.step_machines(&mut w, &[p.feet]);
        assert_eq!(l.impacts.len(), 1);
        let hit = &l.impacts[0];
        assert_eq!((hit.item, hit.owner), (item, Some(a.owner)));
        assert!((0.0..0.001).contains(&hit.at[2]));
        assert!(!l.arrow_flights.contains_key(&id) && !l.throwers.contains_key(&id));
        assert_eq!(
            l.entities.iter().find(|e| e.id == blaze).unwrap().health,
            20
        );
        if item == 368 {
            let feet = l.arrivals[&a.owner];
            assert!((0.3..=0.51).contains(&feet[2]));
            assert!(rustcraft_voxel::player::can_occupy_loaded(&w, feet));
        } else {
            assert!(l.arrivals.is_empty());
        }
    }
}

fn dispense_ball(item: u16) -> (Life, World) {
    let mut w = arena();
    let mut l = Life::default();
    let station = [0, 112, 0];
    let lever = [0, 113, 0];
    for (p, b) in [(station, Block::Dispenser), (lever, Block::Lever)] {
        w.set(p[0], p[1], p[2], b);
        l.machines.edit(&mut w, p, FORWARD, [0, -1, 0]);
    }
    assert!(l.machines.load_dispenser(&mut w, station, item, 0, 16));
    assert!(l.machines.interact(&mut w, lever, 0));
    for _ in 0..5 {
        l.tick(&mut w, &[[0.5, 112., 2.5]]);
    }
    assert!(l.machines.dispenser_stacks(station).next().is_none());
    (l, w)
}

#[test]
fn dispenser_balls_start_at_the_nozzle_and_use_their_own_speed() {
    for item in [332, 344] {
        let (l, _) = dispense_ball(item);
        let (id, at, velocity) = ordinary_ball(&l, item);
        assert!(!l.throwers.contains_key(&id));
        assert!((velocity[2] + 1.089).abs() < 0.114);
        for (i, start) in [0.5, 112.6, -0.2].into_iter().enumerate() {
            assert!((at[i] - velocity[i] - start).abs() < 0.001);
        }
    }
}

#[test]
fn new_snowballs_deal_three_damage_only_to_blazes() {
    for (item, kind, hp) in [
        (332, Creature::Blaze, 17),
        (332, Creature::Zombie, 20),
        (344, Creature::Blaze, 20),
        (368, Creature::Blaze, 20),
    ] {
        let mut l = Life::default();
        let mut w = arena();
        let mut a = Explorer {
            owner: 61,
            ..Default::default()
        };
        let p = player(AIM.feet);
        a.pack.items.belt[0] = Some(Stack::one(item));
        release(&mut l, &mut w, &mut a, &p);
        l.entity([0.5, 112., -0.5], Body::Creature(kind), 20);
        let target = l.next_id;
        let mut l = reload(&l);
        l.step_machines(&mut w, &[p.feet]);
        assert_eq!(l.impacts.len(), 1);
        assert_eq!(
            l.entities.iter().find(|e| e.id == target).unwrap().health,
            hp
        );
    }
}

#[test]
fn only_an_owned_snowball_pays_blaze_kill_credit_and_rods_once() {
    for owned in [false, true] {
        let mut a = Explorer {
            owner: 61,
            ..Default::default()
        };
        let (mut l, mut w) = if owned {
            let mut l = Life::default();
            let mut w = arena();
            a.gear.offhand = Some(Stack::one(332));
            release(&mut l, &mut w, &mut a, &player(AIM.feet));
            (l, w)
        } else {
            dispense_ball(332)
        };
        let (_, [x, _, z], _) = ordinary_ball(&l, 332);
        l.entity([x, 112., z - 1.], Body::Creature(Creature::Blaze), 3);
        let victim = l.entities.last().unwrap().clone();
        // Both sources face a winning draw so zero really detects an
        // unowned shot and two detects a duplicated reward.
        l.time = (l.time..l.time + 32)
            .find(|&t| crate::life::loot::player_drop(&victim, t, 0, &l.burning).is_some())
            .unwrap();
        let mut l = reload(&l);
        for _ in 0..2 {
            l.step_machines(&mut w, &[AIM.feet]);
            l.record_progress(&mut a, AIM.feet);
            assert_eq!(a.journal.kills, u32::from(owned));
            assert!(!l.entities.iter().any(|e| e.id == victim.id && e.health > 0));
            let rods: usize = l
                .entities
                .iter()
                .filter_map(|e| match e.body {
                    Body::Drop(s) if s.id == 369 => Some(usize::from(s.count)),
                    _ => None,
                })
                .sum();
            assert_eq!(rods, usize::from(owned));
        }
    }
}
