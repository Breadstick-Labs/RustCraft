//! Click a real surface to place each bed, then pick through the space
//! beneath the frame before aiming at the mattress. Use the same player
//! for all three actions so stale feedback or consumed items are visible.
use super::record;
use crate::{
    Stack,
    life::{Aim, Command, Explorer, Feedback, Life, Outcome, Station},
    placement,
    progress::Mode,
};
use rustcraft_voxel::{Block, World, player::Player};
use serde_json::json;

fn press(
    world: &mut World,
    life: &mut Life,
    actor: &mut Explorer,
    player: &Player,
    cmd: Command,
) -> (Aim, Outcome) {
    life.time += 1;
    let target = placement::target(world, player, actor.pack.items.belt[player.slot]).unwrap();
    let aim = Aim {
        feet: player.feet,
        direction: player.forward().to_array(),
        slot: player.slot,
        hit: Some(target.hit),
        can_place: target.clear_of(player),
    };
    let result = life.act_from(world, actor, aim, false, Some(cmd), Some(player));
    (aim, result)
}

#[test]
fn an_obstructed_bed_can_be_retried_then_used_from_the_same_spot() {
    use Block::{Air, Stone};
    use Mode::{Creative, Hardcore, Survival};
    for (turn, (direction, dx, dz)) in [
        ("north", 0, -1),
        ("east", 1, 0),
        ("south", 0, 1),
        ("west", -1, 0),
    ]
    .into_iter()
    .enumerate()
    {
        for mode in [Survival, Hardcore, Creative] {
            for item in [26, 355] {
                for obstruction in ["ledge", "occupied"] {
                    let mut world = World::new(64);
                    let mut life = Life::default();
                    life.set_world_time(15500);
                    let mut player = Player::new(64);
                    player.relocate([0.5, 116., 0.5]);
                    player.yaw = turn as f32 * std::f32::consts::FRAC_PI_2;
                    player.pitch = -0.78;
                    let foot = [2 * dx, 116, 2 * dz];
                    let head = [3 * dx, 116, 3 * dz];
                    let support = [foot[0], 115, foot[2]];
                    world.set(0, 115, 0, Stone);
                    world.set(foot[0], 115, foot[2], Stone);
                    let ledge = obstruction == "ledge";
                    world.set(head[0], 115, head[2], if ledge { Air } else { Stone });
                    world.set(head[0], 116, head[2], if ledge { Air } else { Stone });
                    let mut actor = Explorer::default();
                    actor.mode = mode;
                    let stack = Some(Stack::one(item));
                    actor.pack.items.belt[0] = stack;
                    let (aim, miss) =
                        press(&mut world, &mut life, &mut actor, &player, Command::Use);
                    assert_eq!(aim.hit, Some((support, foot)));
                    assert!(aim.can_place && miss.changed.is_none());
                    assert_eq!(world.get(foot[0], 116, foot[2]), Air);
                    assert_eq!(actor.pack.items.belt[0], stack);
                    assert!(!actor.journal.used.contains_key(&item));
                    let warning = actor.interaction.message(life.time);
                    assert_eq!(warning, Some(Feedback::BedSite));
                    assert!(actor.interaction.last_sound.is_none());

                    // Holding on the same blocked spot must not restart the hint timer.
                    let original = actor.interaction.notice;
                    life.time += 3;
                    let (_, held) = press(
                        &mut world,
                        &mut life,
                        &mut actor,
                        &player,
                        Command::RepeatUse,
                    );
                    assert!(held.changed.is_none());
                    assert_eq!(actor.interaction.notice, original);
                    assert_eq!(actor.pack.items.belt[0], stack);

                    // The next placement interval succeeds after the site clears.
                    // The original refusal must disappear in Creative too.
                    world.set(head[0], 115, head[2], Stone);
                    world.set(head[0], 116, head[2], Air);
                    life.time += 3;
                    let (_, retry) = press(
                        &mut world,
                        &mut life,
                        &mut actor,
                        &player,
                        Command::RepeatUse,
                    );
                    assert_eq!(retry.changed, Some(foot));
                    assert!(actor.interaction.message(life.time).is_none());
                    let retained = actor.pack.items.belt[0];
                    assert_eq!(retained, if mode == Creative { stack } else { None });
                    let base = world.get(foot[0], 116, foot[2]);
                    let pillow = world.get(head[0], 116, head[2]);
                    assert_eq!(base.bed_partner(foot), Some((head, pillow)));

                    player.slot = 1;
                    actor.pack.items.belt[1] = None;
                    let (low, result) =
                        press(&mut world, &mut life, &mut actor, &player, Command::Use);
                    assert_eq!(low.hit, Some((support, foot)));
                    assert!(result.changed.is_none() && actor.bed.is_none());
                    let hint = actor.interaction.message(life.time);
                    assert_eq!(hint, Some(Feedback::AimBed));
                    assert!(!actor.interaction.resting());
                    assert!(actor.interaction.last_sound.is_none());

                    player.pitch = -0.55;
                    let (high, result) =
                        press(&mut world, &mut life, &mut actor, &player, Command::Use);
                    assert_eq!(high.hit.unwrap().0, foot);
                    assert!(result.changed.is_none() && actor.interaction.resting());
                    assert!(actor.interaction.message(life.time).is_none());
                    assert_eq!(actor.bed, Some(head));
                    assert_eq!(actor.journal.used[&item], 1);
                    record(
                        "bed_placement",
                        format!("{direction}/{mode:?}/{item}/{obstruction}"),
                        json!({"material":26,"item":item,"refusal":warning,"low":hint,
                            "remaining":retained.map_or(0,|s|s.count),"placed":retry.changed,
                            "floor":low.hit.unwrap().0,"mattress":high.hit.unwrap().0,
                            "checkpoint":actor.bed,"resting":actor.interaction.resting(),
                            "uses":actor.journal.used[&item]}),
                    );
                }
            }
        }
    }
}

#[test]
fn looking_under_a_bed_does_not_redirect_a_station_click() {
    let mut world = World::new(64);
    let mut life = Life::default();
    let mut actor = Explorer::default();
    let mut player = Player::new(64);
    player.relocate([0.5, 116., 0.5]);
    player.yaw = 0.;
    player.pitch = -0.78;
    world.set(0, 115, -2, Block::CraftingTable);
    world.set(0, 116, -2, Block::BedFootNorth);
    world.set(0, 116, -3, Block::BedHeadNorth);
    let (low, _) = press(&mut world, &mut life, &mut actor, &player, Command::Use);
    assert_eq!(low.hit.unwrap().0, [0, 115, -2]);
    assert!(matches!(actor.station, Station::Table([0, 115, -2])));
    assert!(actor.interaction.message(life.time).is_none());
    assert!(actor.bed.is_none());
}
