use super::*;
use crate::alchemy::ICE_BALL;
use crate::life::splash::cloud::Target;

#[test]
fn full_world_keeps_nearby_effects_independent_of_the_scene_budget() {
    let mut life = Life::default();
    let mut world = arena();
    let source = Formula::find(Kind::Healing, Grade::Base)
        .unwrap()
        .stack(Delivery::Lingering);
    for projectile in 1..=150 {
        life.alchemy.payloads.insert(projectile, source);
        life.impacts.push(Impact {
            projectile,
            item: 373,
            at: [36., 112., 0.5],
            owner: Some(1),
        });
    }
    life.alchemy.payloads.insert(151, Stack::one(BREATH));
    life.impacts.push(Impact {
        projectile: 151,
        item: 373,
        at: AIM.feet,
        owner: None,
    });
    life.release_bottles(&mut world);
    assert_eq!(life.alchemy.clouds.len(), 151);
    life = reload(&life);
    for _ in 0..20 {
        life.release_bottles(&mut world);
    }
    assert_eq!(life.alchemy.clouds.len(), 151);
    let player = Explorer::default();
    let view = life.elixir_view(AIM.feet, &[], &player, std::iter::empty());
    assert_eq!(view.clouds.len(), 128);
    assert!(view.valid(&[], 0, life.time));
    assert!(view.clouds.iter().any(|c| c.source.id == BREATH));
    assert!(life.alchemy.clouds[150].harvest(AIM.feet));
    for _ in 0..600 {
        life.release_bottles(&mut world);
    }
    assert!(life.alchemy.clouds.is_empty());
}

#[test]
fn dense_breath_cooldowns_round_trip_and_keep_target_namespaces_distinct() {
    let mut life = Life::default();
    let mut cloud = Cloud::new(AIM.feet, Stack::one(BREATH), None);
    for _ in 0..20 {
        assert!(cloud.advance());
    }
    for id in 1..=513 {
        assert!(
            cloud
                .expose(Target::Creature(id), AIM.feet, 1., true)
                .is_some()
        );
    }
    assert!(
        cloud
            .expose(Target::Avatar(1), AIM.feet, 1., true)
            .is_some()
    );
    life.alchemy.clouds.push(cloud);
    let mut malformed = serde_json::to_value(&life).unwrap();
    let next = malformed["alchemy"][1]["clouds"][0]["next"]
        .as_array_mut()
        .unwrap();
    next[1] = next[0].clone();
    assert!(serde_json::from_value::<Life>(malformed).is_err());
    let mut stale = serde_json::to_value(&life).unwrap();
    stale["alchemy"][1]["clouds"][0]["next"][0][1] = json!(20);
    assert!(serde_json::from_value::<Life>(stale).is_err());
    life = reload(&life);
    let cloud = &mut life.alchemy.clouds[0];
    for _ in 0..20 {
        for target in [Target::Avatar(1), Target::Creature(513)] {
            assert!(cloud.expose(target, AIM.feet, 1., true).is_none());
        }
        assert!(cloud.advance());
    }
    assert!(
        cloud
            .expose(Target::Creature(513), AIM.feet, 1., true)
            .is_some()
    );
}

#[test]
fn unrelated_drops_do_not_cancel_dragon_fireballs_or_ice_balls() {
    let mut world = arena();
    let mut life = Life::default();
    for _ in 0..300 {
        life.entity([200., 100., 0.], Body::Drop(Stack::one(4)), 1);
    }
    assert_eq!(life.entities.len(), 300);
    life.cast_dragon_fireball([0.5, 115., 0.5], AIM.feet);
    assert_eq!(life.entities.len(), 301);
    let mut player = Explorer::default();
    player.pack.items.belt[0] = Some(Stack::one(ICE_BALL));
    life.act(&mut world, &mut player, AIM, false, Some(Command::Use));
    assert_eq!(life.entities.len(), 302);
    assert_eq!(player.pack.items.belt[0], None);
    assert_eq!(life.alchemy.payloads.len(), 2);
}

#[test]
fn pending_reactions_survive_a_checkpoint_larger_than_one_frame() {
    let mut life = Life::default();
    let mut world = arena();
    for _ in 0..=Life::VIEW_LIMIT {
        life.entity(AIM.feet, Body::Creature(Creature::Pig), 1);
        life.alchemy
            .hatch_creature(life.entities.last().unwrap(), 1);
    }
    let n = Life::VIEW_LIMIT + 1;
    assert_eq!(life.alchemy.reactions.len(), n);
    life = reload(&life);
    life.reactions(&mut world, &[]);
    assert!(life.alchemy.reactions.is_empty());
    assert_eq!(life.entities.len(), 2 * n);
    life.reactions(&mut world, &[]);
    assert_eq!(life.entities.len(), 2 * n);
}
