use super::*;

mod sulfur;

fn equip(l: &mut Life, x: i32, item: u16) -> u64 {
    let id = add(l, SulfurCube, x, -2);
    let i = l.entities.len() - 1;
    l.entities[i].health = 8;
    assert!(l.give_block(i, Stack::one(item)));
    id
}

fn fire(l: &mut Life, id: u64, force: f32, height: f32) {
    let e = mob(l, id).clone();
    assert!(l.families.launch_cube(&e, [1., 0., 0.], force, height));
}

#[test]
fn center_impulses_motion_and_immunity_survive_restart() {
    let (base, mut w) = arena();
    for (item, dx, dy) in [
        (1, 0.099, 0.1728),
        (5, 0.495, 0.378),
        (3, 0.33, 0.216),
        (42, 0.0825, 0.063),
        (86, 0.73, 0.216),
        (35, 0.33, 0.432),
        (4171, 0.1325, 0.054),
        (99, 0.033, 0.0216),
        (222, 0.495, 0.324),
        (88, 0.0495, 0.0324),
        (46, 0.33, 0.216),
        (4230, 0.33, 0.216),
        (4172, 0.1325, 0.054),
    ] {
        for (force, h) in [(1., 0.5), (7., 0.5), (1., 0.), (1., 1.)] {
            let mut l = base.clone();
            let id = equip(&mut l, 0, item);
            fire(&mut l, id, force, h);
            let mut resumed = reload(&l);
            for run in [&mut l, &mut resumed] {
                run.tick(&mut w, &[point(0, 5)]);
            }
            let e = mob(&l, id);
            assert_eq!(e.at, mob(&resumed, id).at);
            assert_eq!(e.physical_damage(99), 0);
            let target_x = 0.5 + dx * force.sqrt() * if h == 0. { 1. / 3. } else { 1. };
            let target_y = Y as f32 + dy * force.sqrt() * if h == 1. { 1. / 3. } else { 1. };
            assert!(
                (e.at[0] - target_x).abs() < 0.001,
                "{item} {h} {:?} {target_x}",
                e.at
            );
            assert!(
                (e.at[1] - target_y).abs() < 0.001,
                "{item} {h} {:?} {target_y}",
                e.at
            );
        }
    }
}

#[test]
fn real_hit_reflects_from_solid_wall_and_a_false_badge_does_not_protect() {
    let (mut l, mut w) = arena();
    let (mut a, mut p) = farmer(Survival);
    p.pitch = -0.51;
    let id = equip(&mut l, 0, 5);
    for dy in 0..=4 {
        w.set(0, Y + dy, -4, Block::Stone);
    }
    press(&mut l, &mut w, &mut a, &p, Command::Attack);
    l.tick(&mut w, &[p.feet]);
    let e = mob(&l, id);
    assert_eq!(e.health, 8);
    assert!(e.at[1] > Y as f32 && e.at[2] < -1.6, "{:?}", e.at);
    let mut heard = false;
    for _ in 0..12 {
        l.tick(&mut w, &[p.feet]);
        assert!(mob(&l, id).at[2] >= -2.511);
        let view = l.visible(p.feet).into_iter().find(|e| e.id == id).unwrap();
        heard |= matches!(view.cube_pulse(), Some(crate::life::CubePulse::Land(0)));
        assert_eq!(view.form, Form::Sulfur(crate::life::Swallowed::Wood));
        assert!(mob(&l, id).as_view().cube_pulse().is_none());
    }
    assert!(heard);
    assert!(mob(&l, id).at[2] > -1.5);
    let fake = add(&mut l, SulfurCube, 6, -2);
    l.entities.last_mut().unwrap().form = Form::Sulfur(crate::life::Swallowed::Tnt);
    l.tick(&mut w, &[p.feet]);
    assert_eq!(mob(&l, fake).physical_damage(3), 3);
    assert_eq!(mob(&l, fake).form, Form::Natural);
}

#[test]
fn armed_tnt_blocks_all_transfers_then_detonates_once_after_active_ticks() {
    let (mut l, mut w) = arena();
    let (mut a, mut p) = farmer(Survival);
    p.pitch = -0.51;
    let id = equip(&mut l, 0, 46);
    a.pack.items.belt[0] = Some(Stack::one(259));
    for cmd in [Use, RepeatUse, Use] {
        press(&mut l, &mut w, &mut a, &p, cmd);
    }
    assert_eq!(a.pack.items.belt[0].unwrap().damage(), 1);
    assert_eq!(l.families.primer[&id], 120);
    for item in [359, 325, 35] {
        a.pack.items.belt[0] = Some(Stack::one(item));
        press(&mut l, &mut w, &mut a, &p, Use);
        assert_eq!(a.pack.items.belt[0], Some(Stack::one(item)));
        assert_eq!(l.carried(mob(&l, id)), Some(Stack::one(46)));
    }
    ticks(&mut l, &mut w, point(0, 5), 40);
    l = reload(&l);
    ticks(&mut l, &mut w, point(500, 0), 120);
    assert_eq!(l.families.primer[&id], 80);
    ticks(&mut l, &mut w, point(0, 5), 79);
    let mut view = mob(&l, id).as_view();
    l.signal_view(&mut view, mob(&l, id).age, None);
    assert_eq!(view.mob_signal(), MobSignal::Fuse(29));
    assert_eq!(l.families.primer[&id], 1);
    l = reload(&l);
    l.tick(&mut w, &[point(0, 5)]);
    assert!(
        !l.entities
            .iter()
            .any(|e| e.id == id || matches!(e.body, Body::Young(SulfurCube)))
    );
    assert!(l.families.carried.is_empty() && l.families.primer.is_empty());
    assert!(drops(&l).iter().all(|s| s.id != 46));
    assert!(l.blasts.iter().any(|b| b.power == 3.));
    l.tick(&mut w, &[point(0, 5)]);
    assert!(l.blasts.is_empty());
}

#[test]
fn death_splits_twice_only_at_full_size_and_returns_the_single_swallowed_item() {
    let (mut l, mut w) = arena();
    let id = equip(&mut l, 0, 35);
    fire(&mut l, id, 2., 0.5);
    let mut e = l.entities.remove(0);
    e.health = 0;
    l.finish_creature(&mut w, e, 0);
    l = reload(&l);
    assert_eq!(drops(&l).iter().filter(|s| s.id == 35).count(), 1);
    assert!(l.families.carried.is_empty());
    let children = |l: &Life| {
        l.entities
            .iter()
            .filter(|e| {
                matches!(e.body, Body::Young(SulfurCube))
                    && e.health == 4
                    && e.form == Form::Natural
            })
            .count()
    };
    assert_eq!(children(&l), 2);
    let i = l
        .entities
        .iter()
        .position(|e| matches!(e.body, Body::Young(SulfurCube)))
        .unwrap();
    let mut e = l.entities.remove(i);
    e.health = 0;
    l.finish_creature(&mut w, e, 0);
    assert_eq!(children(&l), 1);
    let i = l
        .entities
        .iter()
        .position(|e| matches!(e.body, Body::Young(SulfurCube)))
        .unwrap();
    let (mut a, _) = farmer(Survival);
    a.pack.items.belt[0] = Some(Stack::one(341));
    assert!(l.pet_use(&mut a, 0, i, 341));
    assert!(a.pack.items.belt[0].is_none() && l.entities[i].age > 0);
    l.entities[i].age = SulfurCube.growth_ticks() - 1;
    let child = l.entities[i].id;
    l.tick(&mut w, &[point(0, 4)]);
    assert!(matches!(mob(&l, child).body, Body::Creature(SulfurCube)));
    assert_eq!(mob(&l, child).health, 8);
}

#[test]
fn active_primer_blocks_poison_and_an_external_blast_can_shorten_a_fresh_fuse() {
    use crate::alchemy::{Dose, Effect};
    let (mut l, mut w) = arena();
    let id = equip(&mut l, 0, 46);
    let safe = equip(&mut l, 3, 5);
    let blast = l.machines.detonate(&mut w, [0, Y, -2], 3, l.time);
    l.apply_blast(&mut w, blast);
    let left = l.families.primer[&id];
    assert!((15..=44).contains(&left));
    assert!(!l.families.prime_cube(id, 120));
    assert!(!l.families.primer.contains_key(&safe));
    for victim in [id, safe] {
        assert_eq!(mob(&l, victim).health, 8);
        l.alchemy.sting(
            victim,
            Dose {
                effect: Effect::Poison,
                ticks: 25,
                amplifier: 0,
                splash: false,
            },
        );
    }
    l = reload(&l);
    l.tick(&mut w, &[point(0, 5)]);
    assert_eq!(mob(&l, id).health, 8);
    assert_eq!(mob(&l, safe).health, 7);
    assert_eq!(l.families.primer[&id], left - 1);
}

#[test]
fn flames_magma_and_redstone_trigger_an_armed_body_but_an_inert_body_can_burn() {
    let (base, _) = arena();
    for source in [Block::Fire, Block::Lava, Block::MagmaBlock, Block::Lever] {
        let (_, mut w) = arena();
        let mut l = base.clone();
        let id = equip(&mut l, 0, 46);
        let unarmed = equip(&mut l, 4, 1);
        if source == Block::Lever {
            let switch = [1, Y, -2];
            w.set(1, Y, -2, source);
            l.machines.edit(&mut w, switch, [0., 0., -1.], [0, -1, 0]);
            l.machines.interact(&mut w, switch, 0);
        } else {
            w.set(0, Y - i32::from(source == Block::MagmaBlock), -2, source);
        }
        l.burning.insert(unarmed, l.time + 100);
        ticks(&mut l, &mut w, point(0, 4), 20);
        assert!(
            matches!(l.families.primer.get(&id), Some(100..=105)),
            "{source:?}"
        );
        assert!(!l.families.primer.contains_key(&unarmed));
        assert_eq!(mob(&l, unarmed).health, 7);
    }
}

#[test]
fn carried_magma_resolves_a_fatal_hit_before_dropping_the_parcel() {
    let (mut life, mut world) = arena();
    equip(&mut life, 0, 4230);
    let id = add(&mut life, CopperGolem, 0, -2);
    life.entities
        .iter_mut()
        .find(|e| e.id == id)
        .unwrap()
        .health = 1;
    let parcel = Stack::one(crate::life::rescue::TOTEM);
    life.copper_cargo.insert(id, parcel);
    life.time = 109;
    let mut life: Life = serde_json::from_slice(&serde_json::to_vec(&life).unwrap()).unwrap();
    life.tick(&mut world, &[point(0, 6)]);
    assert_eq!(mob(&life, id).health, 1);
    assert_eq!(life.copper_golem_cargo(id), None);
    assert!(!life.physical_stacks().any(|s| s == parcel));
    assert!(life.alchemy.fireproof(id));
    // Contact occurs after this step's potion pass. The next pass must
    // still see the first regeneration pulse, including after reload.
    for reload in [false, true] {
        let mut next = if reload {
            serde_json::from_slice(&serde_json::to_vec(&life).unwrap()).unwrap()
        } else {
            life.clone()
        };
        for tick in 1..=26 {
            next.tick(&mut world, &[point(0, 6)]);
            assert_eq!(
                mob(&next, id).health,
                if tick < 26 { 2 } else { 3 },
                "{reload} {tick}"
            );
        }
    }
}

#[test]
fn cold_and_hot_items_contact_water_and_bodies_but_do_not_imply_free_movement() {
    let (mut l, mut w) = arena();
    let id = equip(&mut l, 0, 4230);
    let cow = add(&mut l, Cow, 0, -2);
    let other = equip(&mut l, 0, 1);
    let blaze = add(&mut l, Blaze, 0, -2);
    let (mut a, _) = farmer(Survival);
    l.tick_actor(&mut w, &mut a, point(0, -2), false);
    assert_eq!(a.vitals.health, 19);
    let (mut protected, _) = farmer(Survival);
    let mut boots = Stack::one(313);
    boots.enchant(Stack::one(403).spells());
    protected.gear.armor[3] = Some(boots);
    assert!(protected.frost_walker().is_some());
    l.tick_actor(&mut w, &mut protected, point(0, -2), false);
    assert_eq!(protected.vitals.health, 20);
    assert_eq!(protected.gear.armor[3], Some(boots));
    l.time = 9;
    l.tick(&mut w, &[point(0, 6)]);
    assert_eq!(mob(&l, cow).health, 19);
    assert_eq!(mob(&l, other).health, 8);
    assert_eq!(mob(&l, blaze).health, 20);
    assert_eq!(mob(&l, id).at, point(0, -2));

    let ice = equip(&mut l, 8, 4172);
    w.set(10, Y - 1, -2, Block::Water);
    w.set(10, Y - 1, -1, Block::Water);
    w.set(10, Y, -1, Block::Stone);
    fire(&mut l, ice, 4., 1.);
    ticks(&mut l, &mut w, point(8, 3), 4);
    assert!(mob(&l, ice).at[0] > 9.);
    assert_eq!(w.get(10, Y - 1, -2), Block::FrostedIce);
    assert_eq!(w.get(10, Y - 1, -1), Block::Water);
}

#[test]
fn an_empty_body_approaches_food_then_stops_and_a_wall_blocks_the_offer() {
    let (mut l, mut w) = arena();
    let id = add(&mut l, SulfurCube, 0, -2);
    let (mut a, mut p) = farmer(Survival);
    a.pack.items.belt[0] = Some(Stack::one(35));
    p.feet = point(6, -2);
    for y in Y..=Y + 3 {
        w.set(3, y, -2, Block::Stone);
    }
    l.tick_players(&mut w, [(&a, &p)]);
    assert_ne!(l.brains[&id].plan.goal, Goal::Follow);
    for y in Y..=Y + 3 {
        w.set(3, y, -2, Block::Air);
    }
    for _ in 0..20 {
        l.tick_players(&mut w, [(&a, &p)]);
    }
    assert!(mob(&l, id).at[0] > 1.5, "{:?}", mob(&l, id).at);
    a.pack.items.belt[0] = None;
    l.drop_stack(point(6, -2), Stack::one(1));
    for _ in 0..110 {
        l.tick_players(&mut w, [(&a, &p)]);
        if l.carried(mob(&l, id)).is_some() {
            break;
        }
    }
    assert_eq!(l.carried(mob(&l, id)), Some(Stack::one(1)));
    let x = mob(&l, id).at[0];
    a.pack.items.belt[0] = Some(Stack::one(35));
    p.feet = point(10, -2);
    for _ in 0..30 {
        l.tick_players(&mut w, [(&a, &p)]);
    }
    assert_eq!(mob(&l, id).at[0], x);
}

#[test]
fn an_outlet_applies_the_actual_item_and_can_arm_only_an_explosive_body() {
    for (item, inside, target, wear) in [
        (5, 35, Block::Air, None),
        (259, 46, Block::Air, Some(1)),
        (259, 5, Block::Air, Some(1)),
        (259, 5, Block::Torch, Some(0)),
    ] {
        let (mut l, mut w) = arena();
        w.set(0, Y, -2, target);
        let cube = equip(&mut l, 0, inside);
        let outlet = [0, Y, -1];
        let switch = [0, Y + 1, -1];
        for (at, block) in [(outlet, Block::Dispenser), (switch, Block::Lever)] {
            w.set(at[0], at[1], at[2], block);
            l.machines.edit(&mut w, at, [0., 0., -1.], [0, -1, 0]);
        }
        assert!(l.machines.load_dispenser(&mut w, outlet, item, 0, 1));
        l.machines.interact(&mut w, switch, 0);
        ticks(&mut l, &mut w, point(0, 4), 8);
        let tool = l.machines.take_dispenser_if(outlet, |_, _| true);
        assert_eq!(tool, wear.map(|damage| (259, damage)));
        assert_eq!(l.families.primer.contains_key(&cube), inside == 46);
        if item == 259 {
            assert_eq!(l.carried(mob(&l, cube)), Some(Stack::one(inside)));
            // A non-explosive body leaves the spark for the block at the outlet.
            if inside != 46 && target == Block::Air {
                assert!(w.get(0, Y, -2).fire_age().is_some());
            } else {
                assert_eq!(w.get(0, Y, -2), target);
            }
        } else {
            assert_eq!(l.carried(mob(&l, cube)), Some(Stack::one(item)));
            assert_eq!(drops(&l), [Stack::one(inside)]);
        }
    }
}

#[test]
fn launched_bodies_float_or_sink_and_do_not_load_a_missing_column() {
    let (mut l, mut w) = arena();
    for x in [1, 5] {
        for y in Y - 2..=Y + 1 {
            w.set(x, y, -2, Block::Water);
        }
    }
    let wood = equip(&mut l, 1, 5);
    let stone = equip(&mut l, 5, 1);
    let edge = equip(&mut l, 31, 86);
    for y in Y..Y + 5 {
        w.set(31, y, -2, Block::Air);
    }
    w.set(31, Y - 1, -2, Block::Stone);
    fire(&mut l, edge, 64., 0.5);
    assert!(w.loaded_block([32, Y, -2]).is_none());
    l.tick(&mut w, &[point(10, 4)]);
    assert!(mob(&l, wood).at[1] > Y as f32);
    assert!(mob(&l, stone).at[1] < Y as f32);
    assert!(mob(&l, edge).at[0] < 31.5);
    assert!(w.loaded_block([32, Y, -2]).is_none());
}

#[test]
fn corner_contacts_have_one_age_and_disappear_across_restart() {
    use crate::life::CubePulse::Land;
    let (mut l, mut w) = arena();
    let id = equip(&mut l, 0, 5);
    for dy in 0..=6 {
        for x in -4..=2 {
            w.set(2, Y + dy, x, Block::Stone);
            w.set(x, Y + dy, -4, Block::Stone);
        }
    }
    let cube = mob(&l, id).clone();
    assert!(l.families.launch_cube(&cube, [1., 0., -1.], 4., 0.5));
    let pulse = |l: &Life| {
        l.visible(point(0, 0))
            .into_iter()
            .find(|e| e.id == id)
            .unwrap()
            .cube_pulse()
    };
    for t in 1..=5 {
        l.tick(&mut w, &[point(0, 0)]);
        assert_eq!(
            pulse(&l),
            match t {
                2..=4 => Some(Land(t - 2)),
                _ => None,
            },
            "tick {t} {:?}",
            mob(&l, id).at
        );
        if t == 2 {
            let mut swap = l.clone();
            let i = swap.entities.iter().position(|e| e.id == id).unwrap();
            assert!(!swap.give_block(i, Stack::one(5)));
            assert_eq!(pulse(&swap), Some(Land(0)));
            assert!(swap.give_block(i, Stack::one(1)));
            assert_eq!(pulse(&swap), None);
            swap.families.rebounds.insert(id, swap.time);
            assert_eq!(swap.families.eject(id), Some(Stack::one(1)));
            assert!(!swap.families.rebounds.contains_key(&id));
            let resumed: Life = serde_json::from_slice(&serde_json::to_vec(&l).unwrap()).unwrap();
            assert!(pulse(&resumed).is_none());
            let mut replay = resumed;
            let [x, _, z] = mob(&l, id).at;
            replay.tick(&mut w, &[point(0, 0)]);
            let [after_x, _, after_z] = mob(&replay, id).at;
            assert!(after_x < x && after_z > z);
        }
    }
}

#[test]
fn tempting_food_accelerates_launches_without_turning_a_cube_hostile() {
    use crate::life::CubePulse::{Jump, Land};
    let (base, mut w) = arena();
    for (young, food) in [(false, 35), (true, 341)] {
        let mut l = base.clone();
        let id = add(&mut l, SulfurCube, 0, -2);
        if young {
            l.entities.last_mut().unwrap().body = Body::Young(SulfurCube);
        }
        let (mut a, mut p) = farmer(Survival);
        a.pack.items.belt[0] = Some(Stack::one(food));
        p.feet = point(6, -2);
        let mut landed = None;
        let mut intervals = Vec::new();
        for t in 1..=120 {
            l.tick_players(&mut w, [(&a, &p)]);
            let view = l.visible(p.feet).into_iter().find(|e| e.id == id).unwrap();
            match view.cube_pulse() {
                Some(Land(0)) => landed = Some(t),
                Some(Jump(0)) if t > 1 => intervals.push(t - landed.take().unwrap()),
                _ => {}
            }
            assert!(!matches!(
                view.mob_signal(),
                crate::life::MobSignal::Strike(_)
            ));
        }
        assert!(
            intervals.len() >= 5 && intervals.iter().all(|d| (4..=10).contains(d)),
            "{young} {intervals:?}"
        );
        assert!(
            (5.5..=6.5).contains(&mob(&l, id).at[0]),
            "{young} {:?}",
            mob(&l, id).at
        );
    }
}
