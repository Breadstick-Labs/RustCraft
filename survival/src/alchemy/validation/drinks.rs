//! Every known bottle goes through ordinary Use. Releasing a hold is a
//! separate command. A splash bottle must never start such a hold.
use super::*;
use crate::{
    alchemy::{Effect, Formula, LINGERING, flask, throwable},
    life::{ActionSound, Aim, Body, Command, Explorer, Life},
    progress::Mode,
};
use rustcraft_voxel::World;

const AIM: Aim = Aim {
    feet: [0.5, 116., 0.5],
    direction: [0., 0., -1.],
    slot: 0,
    hit: None,
    can_place: false,
};

#[test]
fn holding_a_drink_until_the_last_tick_preserves_the_item_and_the_effect() {
    let mut w = World::new(176);
    for stack in live::stacks().into_iter().filter(|s| flask(*s)) {
        let (formula, form) = Formula::read(stack).unwrap();
        let meta = stack.meta;
        let thrown = throwable(stack);
        for mode in [Mode::Survival, Mode::Creative, Mode::Hardcore] {
            let key = format!("{mode:?}/{meta}");
            let creative = mode == Mode::Creative;
            let mut cancelled = 0;
            let mut finished = 0;
            let mut sounds = Vec::new();
            let mut cutoffs = Vec::new();
            let mut replays = 0;
            let mut held = None;
            let mut health = 0;
            let mut ticks = 0;
            let mut count = 0;
            for release in 1..=if thrown { 1 } else { 33 } {
                let mut actor = Explorer::default();
                actor.mode = mode;
                actor.vitals.health = 14;
                actor.pack.items.belt[0] = Some(stack);
                let mut life = Life::default();
                let mut cues = Vec::new();
                let mut active = 0;
                let mut frames = Vec::new();
                for tick in 0..=40 {
                    life.time = 39 + tick;
                    let cmd = if tick == 0 {
                        Some(Command::Use)
                    } else {
                        (tick == release).then_some(Command::EndMeal)
                    };
                    life.act(&mut w, &mut actor, AIM, false, cmd);
                    let gesture = actor.interaction.gesture(life.time);
                    frames.push(gesture);
                    let raised = !thrown && tick < release.min(32);
                    assert_eq!(
                        gesture.meal_tick,
                        raised.then_some(tick as u8),
                        "{key} at {tick}"
                    );
                    active += u8::from(raised);
                    if let Some((time, sound)) = gesture.sound
                        && time == life.time
                    {
                        cues.push((tick, sound));
                        if release == 32 {
                            cutoffs.push(crate::validation::cue_cutoff(gesture, life.time));
                        }
                    }
                    let done = !thrown && release >= 32 && tick >= 32;
                    let expected = if creative || (!done && !thrown) {
                        Some(stack)
                    } else if thrown {
                        None
                    } else {
                        Some(Stack::one(374))
                    };
                    assert_eq!(actor.pack.items.belt[0], expected, "{key} at {tick}");
                    assert_eq!(actor.vitals.food, 20, "{key} at {tick}");
                    let mut hp = 14;
                    let mut effects = Vec::new();
                    if done {
                        for d in formula.doses(form) {
                            match d.effect {
                                Effect::Healing => hp = (hp + (4 << d.amplifier)).min(20),
                                Effect::Harming if !creative => hp -= 6 << d.amplifier,
                                Effect::Harming => (),
                                _ => effects.push(d),
                            }
                        }
                    }
                    assert_eq!(actor.vitals.health, hp, "{key} at {tick}");
                    assert_eq!(actor.gear.effects, effects, "{key} at {tick}");
                    let projectiles = life
                        .entities
                        .iter()
                        .filter(|e| matches!(e.body, Body::Thrown { item: 373, .. }))
                        .count();
                    assert_eq!(projectiles, usize::from(thrown), "{key}");
                    count = projectiles;
                }
                let mut expected_cues = Vec::new();
                if !thrown {
                    for tick in [8, 16, 24] {
                        if release > tick {
                            expected_cues.push((tick, ActionSound::Sip));
                        }
                    }
                    if release >= 32 {
                        expected_cues.push((32, ActionSound::Gulp));
                        finished += 1;
                    } else {
                        cancelled += 1;
                    }
                }
                assert_eq!(cues, expected_cues, "{key} release {release}");
                replays += crate::validation::sparse_cues(39, &frames, &cues);
                if thrown || release == 32 {
                    sounds = cues;
                    held = actor.pack.items.belt[0].map(|s| (s.id, s.meta));
                    health = actor.vitals.health;
                    ticks = active;
                }
            }
            record(
                if stack.id == LINGERING {
                    "mist_use"
                } else {
                    "bottle_use"
                },
                key,
                json!({"meta":meta,"mode":format!("{mode:?}"),
                "thrown":count,"held":held,"health":health,"ticks":ticks,
                "cancelled":cancelled,"finished":finished,"replays":replays,"sounds":sounds,"cutoffs":cutoffs}),
            );
        }
    }
}

#[test]
fn a_different_bottle_in_the_same_slot_cannot_inherit_a_drink() {
    let mut w = World::new(317);
    for replacement in [0, 8194, 8236, 16384, 16389] {
        let mut actor = Explorer::default();
        let mut life = Life::default();
        actor.pack.items.belt[0] = bottle(8193);
        life.act(&mut w, &mut actor, AIM, false, Some(Command::Use));
        for tick in 1..=35 {
            life.time = tick;
            if tick == 31 {
                actor.pack.items.belt[0] = bottle(replacement);
            }
            life.act(&mut w, &mut actor, AIM, false, None);
            assert_eq!(actor.interaction.eating(), tick < 31);
        }
        assert!(life.entities.is_empty() && actor.gear.effects.is_empty());
        assert_eq!(actor.vitals.health, 20);
        assert_eq!(actor.pack.items.belt[0], bottle(replacement));
    }
}

#[test]
fn unregistered_or_oversized_metadata_is_never_a_valid_drink_or_throw() {
    let mut w = World::new(397);
    for meta in [3, 65_536, 65_536 + 8193, 65_536 + 16389, u64::MAX] {
        let mut actor = Explorer::default();
        let mut life = Life::default();
        let stack = Stack {
            meta,
            ..Stack::one(373)
        };
        actor.pack.items.belt[0] = Some(stack);
        for tick in 0..=36 {
            life.time = tick;
            life.act(
                &mut w,
                &mut actor,
                AIM,
                false,
                (tick == 0).then_some(Command::Use),
            );
            assert!(!actor.interaction.eating());
        }
        assert!(actor.gear.effects.is_empty());
        assert_eq!(actor.pack.items.belt[0], Some(stack));
        assert!(life.entities.is_empty());
    }
}

#[test]
fn drinking_slowness_iv_changes_speed_for_exactly_twenty_seconds() {
    use crate::alchemy::{Delivery, Grade, Kind};
    let mut w = World::new(76);
    let mut actor = Explorer::default();
    let mut life = Life::default();
    let formula = Formula::find(Kind::Slowness, Grade::Strong).unwrap();
    actor.pack.items.belt[0] = Some(formula.stack(Delivery::Drink));
    life.act(&mut w, &mut actor, AIM, false, Some(Command::Use));
    for _ in 0..32 {
        assert_eq!(actor.gear.speed(), 1.);
        life.time += 1;
        life.act(&mut w, &mut actor, AIM, false, None);
    }
    assert_eq!(actor.pack.items.belt[0], Some(Stack::one(374)));
    for remaining in (1..=400).rev() {
        if remaining == 200 {
            actor = serde_json::from_slice(&serde_json::to_vec(&actor).unwrap()).unwrap();
        }
        assert_eq!(actor.gear.active(Effect::Slowness), Some(3));
        assert_eq!(actor.gear.effects[0].ticks, remaining);
        assert!((actor.gear.speed() - 0.4).abs() < 1e-6);
        life.time += 1;
        life.tick_actor(&mut w, &mut actor, AIM.feet, false);
    }
    assert_eq!(actor.gear.active(Effect::Slowness), None);
    assert_eq!(actor.gear.speed(), 1.);
}
