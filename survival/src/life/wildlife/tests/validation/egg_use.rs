//! Exercise the actual hand dispatch and checkpoint boundary. The cage
//! membership tests separately cover regional ages, equipment and riders.
use super::*;
use crate::{eggs, travel::Dimension};
mod offspring;

#[test]
fn every_spawn_egg_reaches_its_expected_body_and_pick_policy_after_reload() {
    let (_, mut w) = arena();
    let aim = Aim {
        feet: point(0, 4),
        direction: [0., -0.375, -0.927],
        slot: 2,
        hit: Some(([0, Y - 1, 0], [0, Y, 0])),
        can_place: true,
    };
    for egg in eggs::all().map(Some).chain([None]) {
        let mut life = Life::default();
        let mut actor = Explorer::default();
        let stack = Stack {
            meta: u64::from(egg.map_or(eggs::DRAGON, |entry| entry.meta)),
            ..Stack::one(383)
        };
        // A command egg can be spent after a grant. Picking a resident
        // cannot give it back. Ordinary eggs are also Creative choices.
        let command = eggs::command_only(stack.meta);
        assert_eq!(stack.creative_copyable(), !command, "{stack:?}");
        actor.gear.offhand = Some(stack);
        life.act(&mut w, &mut actor, aim, false, Some(Command::Use));
        assert_eq!(actor.gear.offhand, None, "{stack:?}");
        assert_eq!(actor.pack.items.belt[aim.slot], None, "{stack:?}");

        let saved = serde_json::to_vec(&(life, actor)).unwrap();
        let (life, actor): (Life, Explorer) = serde_json::from_slice(&saved)
            .unwrap_or_else(|error| panic!("{stack:?} failed to reload: {error}"));
        crate::migration::validate_world(
            Dimension::Overworld,
            &life,
            &Default::default(),
            [&actor].into_iter(),
        )
        .unwrap_or_else(|error| panic!("{stack:?} invalid after reload: {error}"));

        let Some(egg) = egg else {
            assert!(life.entities.is_empty());
            let encounter = life.encounter.view(aim.feet);
            assert!(encounter.dragon.is_none());
            assert_eq!(encounter.summons.len(), 1);
            continue;
        };
        let first = life.entities.first().unwrap_or_else(|| panic!("{egg:?}"));
        assert!(matches!(first.body, Body::Creature(k) | Body::Young(k) if k == egg.kind));
        assert_eq!(first.zombie_villager().is_some(), egg.infected());
        assert_eq!(matches!(first.body, Body::Young(Frog)), egg.tadpole());
        assert_eq!(life.pick_egg(0), (!command).then_some(stack), "{egg:?}");
        let view = life.visible(aim.feet);
        assert!(view.iter().any(|v| v.id == first.id), "{egg:?}");
        assert!(view.iter().all(|v| v.valid_for_play()), "{egg:?}");
    }
}

#[test]
fn peaceful_hatches_keep_the_same_residents_as_a_difficulty_change() {
    let (_, mut w) = arena();
    let site = [0, Y, 0];
    let face = [0, 1, 0];
    for kind in [
        CamelHusk,
        Piglin,
        Shulker,
        SulfurCube,
        ZombieHorse,
        ZombieNautilus,
        Zombie,
        Wither,
    ] {
        let egg = kind.egg().unwrap();
        let mut life = Life::default();
        life.rules.difficulty = Difficulty::Peaceful;
        life.rules.spawn_animals = false;
        life.rules.spawn_monsters = false;
        assert!(!life.hatch_at(&mut w, egg, site, face), "{kind:?}");
        life.rules.spawn_monsters = true;
        let allowed = !matches!(kind, Zombie | Wither);
        assert_eq!(life.may_spawn(kind), allowed, "{kind:?} cage");
        assert_eq!(life.hatch_at(&mut w, egg, site, face), allowed, "{kind:?}");
        assert_eq!(life.entities.len(), usize::from(allowed), "{kind:?}");
        if allowed {
            let mut restored = reload(&life);
            restored.rules.spawn_monsters = false;
            ticks(&mut restored, &mut w, point(6, 0), 1);
            assert!(
                restored.entities.iter().any(|e| e.id == life.entities[0].id
                    && e.health > 0
                    && matches!(e.body, Body::Creature(k) | Body::Young(k) if k == kind)),
                "{kind:?} lost after reload"
            );
        }
    }
}

#[test]
fn peaceful_rejections_keep_both_hands_and_configured_cages_unchanged() {
    let (_, mut w) = arena();
    let hit = [0, Y, 0];
    let aim = Aim {
        feet: point(0, 3),
        direction: [0., -0.35, -0.94],
        slot: 2,
        hit: Some((hit, [0, Y, 1])),
        can_place: true,
    };
    for block in [Block::Stone, Block::EmptySpawner, Block::TrialSpawner] {
        let mut life = Life::default();
        life.rules.difficulty = Difficulty::Peaceful;
        assert!(life.change(&mut w, hit, block));
        if block != Block::Stone {
            // Start with an assigned occupant. Another egg would change
            // the saved occupant even when the block pose remains the same.
            let mut setter = Explorer::default();
            setter.pack.items.belt[aim.slot] = Stack::checked(383, 91, 1);
            let out = life.act(&mut w, &mut setter, aim, false, Some(Command::Use));
            assert_eq!(out.changed, Some(hit));
            assert!(setter.pack.items.belt[aim.slot].is_none());
        }
        let pose = w.block_state(hit);
        for egg in [Zombie.egg().unwrap(), eggs::ZOMBIE_VILLAGER, eggs::WITHER] {
            for (mode, offhand) in [(Mode::Survival, false), (Mode::Creative, true)] {
                let mut actor = Explorer {
                    mode,
                    ..Default::default()
                };
                let stack = Stack {
                    meta: egg.meta.into(),
                    ..Stack::one(383)
                };
                actor.pack.items.belt[aim.slot] = (!offhand).then_some(stack);
                actor.gear.offhand = offhand.then_some(stack);
                let out = life.act(&mut w, &mut actor, aim, false, Some(Command::Use));
                assert_eq!(out.changed, None, "{block:?} {egg:?} {mode:?}");
                assert_eq!(actor.pack.items.belt[aim.slot], (!offhand).then_some(stack));
                assert_eq!(actor.gear.offhand, offhand.then_some(stack));
                assert!(!actor.journal.used.contains_key(&383));
                assert!(life.entities.is_empty());
                assert_eq!(w.block_state(hit), pose);
            }
        }
        if block != Block::Stone {
            assert_eq!(reload(&life).configured_egg(hit, pose).unwrap().kind, Sheep);
        }
    }
}

#[test]
fn peaceful_residents_still_need_population_room() {
    let (_, mut w) = arena();
    let mut life = Life::default();
    life.rules.difficulty = Difficulty::Peaceful;
    for _ in 0..256 {
        add(&mut life, Cow, 18, 0);
    }
    assert!(!life.hatch_at(&mut w, Piglin.egg().unwrap(), [0, Y, 0], [0, 1, 0]));
    life.entities.pop();
    assert!(life.hatch_at(&mut w, Piglin.egg().unwrap(), [0, Y, 0], [0, 1, 0]));
}
