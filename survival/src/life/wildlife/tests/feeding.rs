//! Use the same crosshair, held stack and block ray as both graphical clients.
use super::*;
use crate::progress::Mode;
mod nautilus;
mod nursery;
mod validation;

fn stack(id: u16, count: u8) -> Option<Stack> {
    Some(Stack {
        count,
        ..Stack::one(id)
    })
}

fn reload<T: Serialize + serde::de::DeserializeOwned>(value: &T) -> T {
    serde_json::from_slice(&serde_json::to_vec(value).unwrap()).unwrap()
}

fn point_use(life: &mut Life, w: &mut World, actor: &mut Explorer, p: &Player) {
    press(life, w, actor, p, Command::Use);
}

fn press(
    life: &mut Life,
    w: &mut World,
    actor: &mut Explorer,
    p: &Player,
    cmd: Command,
) -> Outcome {
    let held = actor.pack.items.belt[p.slot];
    let target = crate::placement::target(w, p, held);
    let look = Aim {
        feet: p.feet,
        direction: p.forward().into(),
        slot: p.slot,
        hit: target.map(|t| t.hit),
        can_place: target.is_some_and(|t| t.clear_of(p)),
    };
    life.act_from(w, actor, look, false, Some(cmd), Some(p))
}

#[test]
fn feeding_targets_the_visible_animal_and_not_a_nearer_neighbor_or_the_gate_behind_it() {
    let (mut life, mut w) = arena();
    let (mut farmer, mut p) = player(9, 0);
    p.yaw = 0.;
    p.pitch = -0.4;
    farmer.pack.items.belt[0] = Some(Stack::one(296));
    let side = add(&mut life, Creature::Cow, 1, -1);
    life.entities[0].at[0] = 1.18;
    let center = add(&mut life, Creature::Cow, 0, -2);
    w.set(0, Y, -3, Block::FenceGate);
    assert_eq!(p.target(&mut w).unwrap().cell.to_array(), [0, Y, -3]);
    point_use(&mut life, &mut w, &mut farmer, &p);
    assert!(life.environment.love.contains_key(&center));
    let scene = life.visible(p.feet);
    assert_eq!(
        scene.iter().find(|e| e.id == center).unwrap().mob_signal(),
        MobSignal::Affection
    );
    assert_eq!(
        scene.iter().find(|e| e.id == side).unwrap().mob_signal(),
        MobSignal::Rest
    );
    assert!(!life.environment.love.contains_key(&side));
    assert_eq!(w.get(0, Y, -3), Block::FenceGate);
    assert!(farmer.pack.items.belt[0].is_none());
}

#[test]
fn a_partner_can_be_fed_at_the_near_face_even_if_its_center_is_out_of_reach() {
    let (mut life, mut w) = arena();
    let (mut farmer, mut p) = player(9, 0);
    p.yaw = 0.;
    p.pitch = -0.2;
    p.sneaking = true;
    let id = add(&mut life, Creature::Cow, 0, -4);
    farmer.pack.items.belt[0] = Some(Stack::one(296));
    point_use(&mut life, &mut w, &mut farmer, &p);
    assert!(life.environment.love.contains_key(&id));
}

#[test]
fn chickens_follow_and_accept_seeds_but_a_wall_stops_the_action() {
    for seeds in [295, 361, 362] {
        let (mut life, mut w) = arena();
        let (mut farmer, mut p) = player(10, 0);
        p.yaw = 0.;
        p.pitch = -0.55;
        let id = add(&mut life, Creature::Chicken, 0, -2);
        farmer.pack.items.belt[0] = Some(Stack::one(seeds));
        w.set(0, Y, -1, Block::Stone);
        w.set(0, Y + 1, -1, Block::Stone);
        let obstruction = p.target(&mut w).unwrap().cell.to_array();
        assert_eq!(
            life.feeding_target(&mut w, &p, Some(obstruction), seeds),
            None
        );
        point_use(&mut life, &mut w, &mut farmer, &p);
        assert!(!life.environment.love.contains_key(&id));
        assert_eq!(farmer.pack.items.belt[0], Some(Stack::one(seeds)));
        w.set(0, Y, -1, Block::Air);
        w.set(0, Y + 1, -1, Block::Air);
        for _ in 0..5 {
            life.tick_players(&mut w, [(&farmer, &p)]);
        }
        assert_eq!(life.brains[&id].plan.goal, Goal::Follow);
        let surface = p.target(&mut w).map(|h| h.cell.to_array());
        assert_eq!(
            life.feeding_target(&mut w, &p, surface, seeds),
            Some(Creature::Chicken)
        );
        assert!(life.feeding_target(&mut w, &p, surface, 366).is_none());
        point_use(&mut life, &mut w, &mut farmer, &p);
        assert!(life.environment.love.contains_key(&id));
        assert!(farmer.pack.items.belt[0].is_none());
    }
}

#[test]
fn a_held_feed_never_uses_the_background_even_after_turning_or_loading() {
    let (empty, mut w) = arena();
    for behind in [
        Block::Stone,
        Block::Chest,
        Block::Dispenser,
        Block::FenceGate,
        Block::Bed,
    ] {
        w.set(0, Y, -3, behind);
        for mode in [Mode::Survival, Mode::Creative] {
            for save in [false, true] {
                let mut life = empty.clone();
                let sheep = add(&mut life, Creature::Sheep, 0, -2);
                life.entities
                    .iter_mut()
                    .find(|e| e.id == sheep)
                    .unwrap()
                    .set_shorn(true);
                let (mut farmer, mut p) = player(11, 0);
                farmer.mode = mode;
                p.pitch = if behind == Block::Bed { -0.45 } else { -0.4 };
                p.yaw = 0.;
                farmer.pack.items.belt[0] = stack(124, 4);
                assert_eq!(
                    p.target(&mut w).unwrap().cell.to_array(),
                    [0, Y, -3],
                    "{behind:?}"
                );
                let count = if mode == Mode::Creative { 4 } else { 3 };
                for t in 0..=8 {
                    if t > 0 {
                        life.tick_players(&mut w, [(&farmer, &p)]);
                        life.tick_actor(&mut w, &mut farmer, p.feet, false);
                    }
                    if t % 4 == 0 {
                        let cmd = if t == 0 {
                            Command::Use
                        } else {
                            Command::RepeatUse
                        };
                        if t == 8 {
                            p.yaw = std::f32::consts::FRAC_PI_2;
                        }
                        let outcome = press(&mut life, &mut w, &mut farmer, &p, cmd);
                        assert!(outcome.changed.is_none(), "{behind:?}, tick {t}");
                        assert_eq!(life.environment.love[&sheep], 600);
                        assert_eq!(w.get(0, Y, -3), behind);
                        assert_eq!(farmer.pack.items.belt[0], stack(124, count));
                        assert!(matches!(farmer.station, Station::Closed));
                        assert_eq!(farmer.interaction.activity, Activity::Idle);
                        if t == 0 {
                            assert_eq!(farmer.interaction.message(life.time), Some(Feedback::Fed));
                        }
                        if save {
                            life = reload(&life);
                            farmer = reload(&farmer);
                        }
                    }
                }
                p.yaw = 0.;
                point_use(&mut life, &mut w, &mut farmer, &p);
                assert_eq!(farmer.interaction.message(life.time), Some(Feedback::Ready));
                assert_eq!(farmer.pack.items.belt[0], stack(124, count));
                assert_eq!(farmer.journal.used[&124], 1);
                assert_eq!(life.entities.len(), 1);
            }
        }
    }
}

#[test]
fn only_placement_intent_repeats_and_its_lifetime_is_the_selected_stack() {
    for mode in [Mode::Survival, Mode::Creative] {
        let (mut life, mut w) = arena();
        let (mut actor, mut p) = player(4, 0);
        actor.mode = mode;
        actor.pack.items.belt[0] = stack(1, 4);
        p.yaw = 0.;
        p.pitch = -0.5;
        assert!(
            press(&mut life, &mut w, &mut actor, &p, Command::RepeatUse)
                .changed
                .is_none()
        );
        p.pitch = 0.;
        assert!(p.target(&mut w).is_none());
        point_use(&mut life, &mut w, &mut actor, &p);
        p.pitch = -0.5;
        for i in 1..=2 {
            assert!(
                press(&mut life, &mut w, &mut actor, &p, Command::RepeatUse)
                    .changed
                    .is_some()
            );
            assert_eq!(
                actor.pack.items.belt[0],
                stack(1, if mode == Mode::Creative { 4 } else { 4 - i })
            );
            p.yaw += std::f32::consts::FRAC_PI_2;
        }
        assert_eq!(actor.journal.used[&1], 2);
        let mut restored = reload(&actor);
        assert!(
            press(&mut life, &mut w, &mut restored, &p, Command::RepeatUse)
                .changed
                .is_none()
        );
        actor.pack.items.belt[0] = stack(124, 4);
        assert!(
            press(&mut life, &mut w, &mut actor, &p, Command::RepeatUse)
                .changed
                .is_none()
        );
        point_use(&mut life, &mut w, &mut actor, &p);
        assert_eq!(actor.journal.used[&124], 1);
        p.slot = 1;
        actor.pack.items.belt[1] = stack(124, 4);
        p.yaw += std::f32::consts::FRAC_PI_2;
        assert!(
            press(&mut life, &mut w, &mut actor, &p, Command::RepeatUse)
                .changed
                .is_none()
        );
    }
}

#[test]
fn placement_repeats_never_cancel_bed_rest_or_start_a_meal() {
    let (mut life, mut w) = arena();
    let (mut actor, mut p) = player(4, 0);
    actor.pack.items.belt[0] = stack(124, 3);
    w.set(0, Y, -2, Block::Bed);
    p.yaw = 0.;
    p.pitch = -0.6;
    point_use(&mut life, &mut w, &mut actor, &p);
    assert!(actor.interaction.resting());
    for _ in 0..REST_TICKS {
        life.tick_players(&mut w, [(&actor, &p)]);
        life.tick_actor(&mut w, &mut actor, p.feet, false);
        press(&mut life, &mut w, &mut actor, &p, Command::RepeatUse);
    }
    assert_eq!(actor.bed, Some([0, Y, -2]));
    assert_eq!(actor.pack.items.belt[0], stack(124, 3));
    actor.vitals.food = 10;
    actor.pack.items.belt[0] = stack(366, 3);
    p.pitch = 0.;
    press(&mut life, &mut w, &mut actor, &p, Command::RepeatUse);
    assert_eq!(actor.interaction.activity, Activity::Idle);
}

#[test]
fn a_juvenile_in_front_receives_the_food_once_and_does_not_pair() {
    let (mut life, mut w) = arena();
    let (mut actor, mut p) = player(3, 0);
    let adult = add(&mut life, Creature::Sheep, 0, -3);
    life.entity(point(0, -2), Body::Young(Creature::Sheep), 6);
    let child = life.entities[1].id;
    life.entities[1].paint(13);
    p.yaw = 0.;
    p.pitch = -0.46;
    actor.pack.items.belt[0] = stack(124, 3);
    point_use(&mut life, &mut w, &mut actor, &p);
    assert_eq!(actor.interaction.message(life.time), Some(Feedback::Grew));
    press(&mut life, &mut w, &mut actor, &p, Command::RepeatUse);
    assert_eq!(actor.pack.items.belt[0], stack(124, 2));
    assert!(life.environment.love.is_empty());
    life = reload(&life);
    assert_eq!(mob(&life, child).age, 2400);
    assert!(matches!(mob(&life, adult).body, Body::Creature(_)));
    life.entities[1].age = DAY as u32 - 1;
    w.set(0, Y + 1, -2, Block::Stone);
    life.tick(&mut w, &[]);
    assert!(matches!(mob(&life, child).body, Body::Young(_)));
    w.set(0, Y + 1, -2, Block::Air);
    life.tick(&mut w, &[]);
    assert!(matches!(
        mob(&life, child).body,
        Body::Creature(Creature::Sheep)
    ));
    assert_eq!(mob(&life, child).health, 6);
    assert_eq!(mob(&life, child).form.coat(), 13);
}

#[test]
fn two_feeders_get_one_safe_birth_after_an_approach_across_a_save() {
    let (mut life, mut w) = arena();
    let (mut first, mut p) = player(7, 0);
    let (mut second, mut q) = player(11, 0);
    let (mut spectator, r) = player(15, 0);
    for viewer in [&mut p, &mut q] {
        viewer.yaw = 0.;
        viewer.pitch = -0.4;
    }
    let left = add(&mut life, Creature::Sheep, 0, -2);
    let right = add(&mut life, Creature::Sheep, 8, -2);
    life.entities[0].form = Form::Wool {
        dye: 6,
        shorn: true,
    };
    life.entities[1].paint(14);
    first.pack.items.belt[0] = stack(124, 2);
    second.pack.items.belt[0] = stack(296, 2);
    point_use(&mut life, &mut w, &mut first, &p);
    point_use(&mut life, &mut w, &mut second, &q);
    assert_eq!(second.interaction.message(0), Some(Feedback::Ready));
    assert_eq!(second.pack.items.belt[0], stack(296, 2));
    q.feet = point(8, 0);
    point_use(&mut life, &mut w, &mut second, &q);
    assert_eq!(second.interaction.message(0), Some(Feedback::Fed));
    assert_eq!(first.pack.items.belt[0], stack(124, 1));
    assert_eq!(second.pack.items.belt[0], stack(296, 1));
    for t in 1..=50 {
        life.tick_players(&mut w, [(&second, &q), (&first, &p), (&spectator, &r)]);
        for (a, feet) in [
            (&mut first, p.feet),
            (&mut second, q.feet),
            (&mut spectator, r.feet),
        ] {
            life.tick_actor(&mut w, a, feet, false);
        }
        if t == 25 {
            assert_eq!(life.brains[&left].plan.goal, Goal::Court);
            assert!(mob(&life, left).at[0] > 2.);
            assert!(mob(&life, right).at[0] < 7.);
            life = reload(&life);
            life.entities.reverse();
        }
        assert_eq!(life.entities.len(), if t == 50 { 3 } else { 2 });
    }
    let child = &life.entities[2];
    assert!(matches!(child.body, Body::Young(Creature::Sheep)));
    assert!(matches!(child.form.coat(), 6 | 14));
    assert_eq!(child.at[1], Y as f32);
    assert_eq!(child.age, 0);
    assert!(dist(mob(&life, left).at, mob(&life, right).at) <= 2.25);
    for a in [&first, &second] {
        assert_eq!(a.interaction.message(life.time), Some(Feedback::Born));
    }
    assert_eq!(spectator.interaction.message(life.time), None);
    assert!(life.environment.love.is_empty());
    assert_eq!(life.environment.cooldown[&left], 6050);
    assert_eq!(life.environment.cooldown[&right], 6050);
    life = reload(&life);
    p.feet[0] = mob(&life, left).at[0];
    life.time = 6049;
    point_use(&mut life, &mut w, &mut first, &p);
    assert_eq!(
        first.interaction.message(life.time),
        Some(Feedback::Recovering)
    );
    assert_eq!(first.pack.items.belt[0], stack(124, 1));
    life.time += 1;
    point_use(&mut life, &mut w, &mut first, &p);
    assert_eq!(first.interaction.message(life.time), Some(Feedback::Fed));
    assert_eq!(first.pack.items.belt[0], None);
    assert_eq!(life.environment.love[&left], 6650);
    assert_eq!(life.entities.len(), 3);
}

#[test]
fn a_partition_prevents_pairing_and_removing_it_restarts_the_search() {
    for death in [false, true] {
        let (mut life, mut w) = arena();
        let (mut farmer, mut p) = player(5, 0);
        let (_, mut q) = player(8, 2);
        for z in -6..4 {
            for y in Y..=Y + 1 {
                w.set(1, y, z, Block::Stone);
            }
        }
        farmer.pack.items.belt[0] = stack(296, 4);
        for (x, viewer) in [(0, &mut p), (2, &mut q)] {
            add(&mut life, Creature::Cow, x, -2);
            viewer.yaw = 0.;
            viewer.pitch = -0.4;
            point_use(&mut life, &mut w, &mut farmer, viewer);
        }
        let mut other = farmer.clone();
        other.owner = 8;
        for _ in 0..60 {
            life.tick_players(&mut w, [(&farmer, &p), (&other, &q)]);
        }
        assert_eq!(life.entities.len(), 2);
        assert_eq!(life.environment.love.len(), 2);
        for z in -6..4 {
            for y in Y..=Y + 1 {
                w.set(1, y, z, Block::Air);
            }
        }
        ticks(&mut life, &mut w, p.feet, 49);
        assert_eq!(life.entities.len(), 2);
        if death {
            life.entities[0].health = 0;
        }
        life.tick(&mut w, &[p.feet]);
        let visible = life.visible(p.feet);
        // The deceased cow also leaves a collectible. Never count that as a mate.
        let cows: Vec<_> = life
            .entities
            .iter()
            .filter(|e| matches!(e.body, Body::Creature(Creature::Cow)))
            .collect();
        assert_eq!(cows.len(), if death { 1 } else { 2 });
        assert_eq!(
            life.entities
                .iter()
                .filter(|e| matches!(e.body, Body::Young(Creature::Cow)))
                .count(),
            usize::from(!death)
        );
        if death {
            assert!(
                life.entities
                    .iter()
                    .any(|e| matches!(e.body, Body::Drop(s) if s.id == 363))
            );
            assert_eq!(life.courting_animals(&visible), [cows[0].id]);
        } else {
            assert!(life.courting_animals(&visible).is_empty());
        }
        assert_eq!(life.environment.cooldown.len(), if death { 0 } else { 2 });
    }
}

#[test]
fn removing_an_earlier_entity_during_the_same_step_preserves_both_parents() {
    let (mut life, mut w) = arena();
    for x in [0, 1] {
        let id = add(&mut life, Creature::Cow, x, 0);
        life.environment.love.insert(id, 600);
    }
    ticks(&mut life, &mut w, point(10, 0), 49);
    let first = add(&mut life, Creature::Creeper, 10, 1);
    life.entities.rotate_right(1);
    life.legacy_fuses.insert(first, 29);
    life.prepare_creepers(true).unwrap();
    life.tick(&mut w, &[point(10, 0)]);
    assert!(!life.entities.iter().any(|e| e.id == first));
    assert_eq!(life.environment.cooldown.len(), 2);
    assert_eq!(
        life.entities
            .iter()
            .filter(|e| matches!(e.body, Body::Young(Creature::Cow)))
            .count(),
        1
    );
}

#[test]
fn older_saves_without_pair_progress_choose_the_nearest_eligible_mate_once() {
    let (mut life, mut w) = arena();
    let first = add(&mut life, Creature::Pig, 0, -2);
    let far = add(&mut life, Creature::Pig, 4, -2);
    let near = add(&mut life, Creature::Pig, 2, -2);
    for id in [first, far, near] {
        life.environment.love.insert(id, 600);
    }
    let mut old = serde_json::to_value(life).unwrap();
    old.as_object_mut().unwrap().remove("families");
    let mut life: Life = serde_json::from_value(old).unwrap();
    life.entities.reverse();
    ticks(&mut life, &mut w, point(10, 0), 100);
    assert_eq!(life.entities.len(), 4);
    assert_eq!(life.environment.cooldown[&first], 6050);
    assert_eq!(life.environment.cooldown[&near], 6050);
    assert_eq!(life.environment.love[&far], 600);
    life.time = 599;
    life.tick(&mut w, &[]);
    assert!(life.environment.love.is_empty());
}

#[test]
fn tame_heal_and_feed_are_distinct_visiting_and_owner_actions_even_when_hungry() {
    for mode in [Mode::Survival, Mode::Creative] {
        let (mut life, mut w) = arena();
        let (mut owner, mut p) = player(9, 0);
        let (mut guest, _) = player(10, 0);
        owner.mode = mode;
        // Aim at the upper face, above the ordinary body bounds.
        p.pitch = -0.25;
        p.yaw = 0.;
        let id = add(&mut life, Creature::Wolf, 0, -2);
        life.entities[0].health = 8;
        owner.vitals.food = 10;
        guest.vitals.food = 10;
        owner.pack.items.belt[0] = stack(366, 3);
        point_use(&mut life, &mut w, &mut owner, &p);
        assert_eq!(owner.interaction.message(life.time), Some(Feedback::Fed));
        assert!(!owner.interaction.eating());
        assert_eq!(
            owner.pack.items.belt[0],
            stack(366, if mode == Mode::Creative { 3 } else { 2 })
        );
        assert_eq!(mob(&life, id).health, 8);
        assert!(life.environment.love.remove(&id).is_some());

        owner.pack.items.belt[0] = stack(352, 2);
        while mix(life.time ^ id).is_multiple_of(3) {
            life.time += 1;
        }
        point_use(&mut life, &mut w, &mut owner, &p);
        assert_eq!(owner.interaction.message(life.time), Some(Feedback::Taming));
        assert!(!life.environment.owner.contains_key(&id));
        while !mix(life.time ^ id).is_multiple_of(3) {
            life.time += 1;
        }
        point_use(&mut life, &mut w, &mut owner, &p);
        assert_eq!(owner.interaction.message(life.time), Some(Feedback::Tamed));
        assert_eq!(life.environment.owner[&id], owner.owner);
        assert_eq!(
            owner.pack.items.belt[0],
            if mode == Mode::Creative {
                stack(352, 2)
            } else {
                None
            }
        );
        assert_eq!(mob(&life, id).health, 40);
        life.entities[0].health = 16;
        life = reload(&life);
        guest.pack.items.belt[0] = stack(366, 1);
        point_use(&mut life, &mut w, &mut guest, &p);
        assert_eq!(guest.interaction.message(life.time), Some(Feedback::Healed));
        assert!(!guest.interaction.eating());
        assert_eq!(guest.pack.items.belt[0], None);
        assert_eq!(mob(&life, id).health, 28);

        owner.pack.items.belt[0] = stack(366, 3);
        point_use(&mut life, &mut w, &mut owner, &p);
        assert_eq!(owner.interaction.message(life.time), Some(Feedback::Healed));
        assert_eq!(mob(&life, id).health, 40);
        assert!(life.environment.love.is_empty());
        point_use(&mut life, &mut w, &mut owner, &p);
        assert_eq!(
            owner.interaction.message(life.time),
            Some(Feedback::FedSittingWolf)
        );
        assert_eq!(
            owner.interaction.last_sound,
            Some((life.time, ActionSound::Feed))
        );
        assert!(life.environment.sitting.contains(&id));
        let until = life.environment.love[&id];
        life.time += 1;
        guest.pack.items.belt[0] = stack(366, 1);
        point_use(&mut life, &mut w, &mut guest, &p);
        assert_eq!(
            guest.interaction.message(life.time),
            Some(Feedback::WolfFull)
        );
        assert!(life.environment.sitting.contains(&id));
        assert_eq!(guest.pack.items.belt[0], stack(366, 1));
        assert_eq!(life.environment.love[&id], until);
        point_use(&mut life, &mut w, &mut owner, &p);
        assert_eq!(owner.interaction.message(life.time), Some(Feedback::Ready));
        assert_eq!(
            owner.interaction.last_sound,
            Some((life.time - 1, ActionSound::Feed))
        );
        assert!(!life.environment.sitting.contains(&id));
        assert_eq!(
            owner.pack.items.belt[0],
            stack(366, if mode == Mode::Creative { 3 } else { 1 })
        );
        assert!(!owner.interaction.eating());
        assert_eq!(owner.vitals.food, 10);
    }
}

#[test]
fn healthy_owned_wolves_raise_a_pup_even_with_different_owners() {
    for same in [true, false] {
        let (mut life, mut w) = arena();
        let (mut first, mut p) = player(4, 0);
        let (mut second, mut q) = player(if same { 4 } else { 7 }, 3);
        for (actor, viewer, x) in [(&mut first, &mut p, 0), (&mut second, &mut q, 3)] {
            let id = add(&mut life, Creature::Wolf, x, -2);
            if x != 0 {
                // Blue plus the first parent's default red yields purple.
                life.families.collars.insert(id, 4);
            }
            life.entities.last_mut().unwrap().health = 40;
            life.environment.owner.insert(id, actor.owner);
            actor.pack.items.belt[0] = stack(320, 1);
            viewer.yaw = 0.;
            viewer.pitch = -0.5;
            point_use(&mut life, &mut w, actor, viewer);
        }
        assert_eq!(life.environment.love.len(), 2);
        for _ in 0..50 {
            if same {
                life.tick_players(&mut w, [(&first, &p)]);
            } else {
                life.tick_players(&mut w, [(&first, &p), (&second, &q)]);
            }
        }
        life = reload(&life);
        assert_eq!(life.entities.len(), 3);
        assert_eq!(life.encounter.view(p.feet).rewards.len(), 1);
        {
            let pup = life.entities[2].id;
            assert!(matches!(mob(&life, pup).body, Body::Young(Creature::Wolf)));
            assert_eq!(mob(&life, pup).health, 40);
            assert_eq!(life.environment.owner[&pup], 4);
            assert_eq!(life.families.collars[&pup], 5);
            life.entities[2].age = DAY as u32 - 1;
            life.tick_players(&mut w, [(&first, &p)]);
            assert!(matches!(
                mob(&life, pup).body,
                Body::Creature(Creature::Wolf)
            ));
            assert_eq!(life.environment.owner[&pup], 4);
            assert_eq!(mob(&life, pup).health, 40);
        }
    }
}

#[test]
fn a_full_day_of_growth_preserves_age_across_an_unloaded_column() {
    let (mut life, mut w) = arena();
    life.entity(point(8, -2), Body::Young(Creature::Chicken), 4);
    let id = life.entities[0].id;
    let pos = rustcraft_voxel::ChunkPos::at(8, -2);
    w.unload(pos);
    for _ in 1..DAY {
        life.tick(&mut w, &[]);
    }
    assert_eq!(mob(&life, id).age, 23_999);
    life = reload(&life);
    life.tick(&mut w, &[]);
    assert_eq!(mob(&life, id).age, 24_000);
    assert!(w.loaded(pos).is_none());
    life.tick(&mut w, &[point(8, 0)]);
    assert!(matches!(
        mob(&life, id).body,
        Body::Creature(Creature::Chicken)
    ));
    assert_eq!(mob(&life, id).health, 4);
}

#[test]
fn creative_milking_keeps_the_container_and_the_result() {
    for (kind, tool, product) in [
        (Creature::Cow, 325, 335),
        (Creature::Mooshroom, 325, 335),
        (Creature::Mooshroom, 281, 282),
    ] {
        let (mut life, mut w) = arena();
        let (mut a, mut p) = player(5, 0);
        a.mode = Mode::Creative;
        a.pack.items.belt[0] = stack(tool, 1);
        p.yaw = 0.;
        p.pitch = -0.4;
        add(&mut life, kind, 0, -2);
        w.set(0, Y, -3, Block::Dispenser);
        point_use(&mut life, &mut w, &mut a, &p);
        assert_eq!(a.pack.items.belt[0], stack(tool, 1));
        assert_eq!(a.pack.items.belt[1], stack(product, 1));
        assert_eq!(life.entities.len(), 1);
    }
}

#[test]
fn a_lodged_arrow_can_fill_the_last_slot_and_hide_a_feeding_target() {
    let (mut life, mut w) = arena();
    let (mut farmer, mut p) = player(4, 0);
    p.yaw = 0.;
    p.pitch = -0.4;
    farmer.pack.items.belt[0] = stack(296, 3);
    w.set(1, Y + 1, 0, Block::Log);
    life.entity(
        [0.5, Y as f32 + 1.25, 0.5],
        Body::Missile {
            arrow: true,
            velocity: [1., 0., 0.],
        },
        1,
    );
    life.tick(&mut w, &[p.feet]);
    assert!(life.entities.is_empty());
    let cow = add(&mut life, Creature::Cow, 0, -2);
    // Nearby bodies to the side fill the view without crossing the aim ray.
    for _ in 1..Life::VIEW_LIMIT {
        add(&mut life, Creature::Chicken, -1, 0);
    }
    let frame = life.visible(p.feet);
    assert_eq!(frame.len(), Life::VIEW_LIMIT);
    assert!(frame.iter().any(|e| e.arrow_sample().is_some()));
    assert!(frame.iter().all(|e| e.id != cow));
    assert_eq!(life.feeding_target(&mut w, &p, None, 296), None);
    point_use(&mut life, &mut w, &mut farmer, &p);
    assert_eq!(farmer.pack.items.belt[0], stack(296, 3));
    assert!(!life.environment.love.contains_key(&cow));

    life.entities.pop();
    assert!(life.visible(p.feet).iter().any(|e| e.id == cow));
    assert_eq!(
        life.feeding_target(&mut w, &p, None, 296),
        Some(Creature::Cow)
    );
    point_use(&mut life, &mut w, &mut farmer, &p);
    assert_eq!(farmer.pack.items.belt[0], stack(296, 2));
    assert!(life.environment.love.contains_key(&cow));
}

#[test]
fn a_full_frame_prioritizes_nearby_bodies_and_never_feeds_a_hidden_one() {
    let (mut life, mut w) = arena();
    let (mut farmer, mut p) = player(4, 0);
    p.yaw = 0.;
    p.pitch = -0.4;
    farmer.pack.items.belt[0] = stack(296, 3);
    for _ in 0..1500 {
        life.drop_stack(point(1, 0), Stack::one(3));
    }
    let cow = add(&mut life, Creature::Cow, 0, -2);
    let view = |l: &Life| {
        l.visible(p.feet)
            .into_iter()
            .map(|e| e.id)
            .collect::<Vec<_>>()
    };
    let ids = view(&life);
    assert_eq!(ids.len(), 512);
    assert_eq!(ids[0], cow);
    life.entities.reverse();
    assert_eq!(view(&life), ids);
    point_use(&mut life, &mut w, &mut farmer, &p);
    assert!(life.environment.love.contains_key(&cow));
    life.environment.love.clear();
    // Even more than a frame of nearer animals. None intersect the ray.
    for _ in 0..512 {
        add(&mut life, Creature::Chicken, 1, 0);
    }
    assert!(!view(&life).contains(&cow));
    assert!(life.feeding_target(&mut w, &p, None, 296).is_none());
    point_use(&mut life, &mut w, &mut farmer, &p);
    assert_eq!(farmer.pack.items.belt[0], stack(296, 2));
    assert!(life.environment.love.is_empty());
}

#[test]
fn follower_sidestep_needs_level_support_and_clearance_in_both_orders() {
    for obstacle in [Block::Air, Block::Dispenser, Block::Piston, Block::Chest] {
        let (mut life, mut w) = arena();
        let (mut farmer, p) = player(23, 0);
        farmer.pack.items.belt[0] = stack(296, 2);
        for x in [-1, 1] {
            for z in -6..=1 {
                if obstacle == Block::Air {
                    for y in Y - 4..Y {
                        w.set(x, y, z, Block::Air);
                    }
                } else {
                    w.set(x, Y, z, obstacle);
                }
            }
        }
        let first = add(&mut life, Creature::Cow, 0, -2);
        let second = add(&mut life, Creature::Cow, 0, -2);
        let mut reverse = life.clone();
        reverse.entities.reverse();
        for _ in 0..80 {
            life.tick_players(&mut w, [(&farmer, &p)]);
            reverse.tick_players(&mut w, [(&farmer, &p)]);
            for id in [first, second] {
                let pos = mob(&life, id).at;
                assert_eq!(pos, mob(&reverse, id).at);
                assert_eq!(pos[1], p.feet[1]);
                assert_eq!(pos[0].floor(), 0.);
                let animal = Mob::unowned(Creature::Cow, pos, false);
                assert!(terrain::fits(&mut w, animal, pos));
            }
        }
        let d = dist(mob(&life, first).at, mob(&life, second).at);
        assert!(d > 1., "{obstacle:?} {d}");
    }
}
