//! A bite belongs to the angler, even when several floats are visible.
use super::super::input;
use rustcraft_survival::{
    furnishings::Furnishings,
    life::{Explorer, Life},
};
use rustcraft_voxel::{World, player::Player};

pub(super) fn reel_hint(
    life: &Life,
    world: &mut World,
    remote: Option<(&Furnishings, &[rustcraft_survival::life::ActorView])>,
    actor: &Explorer,
    player: &Player,
    press: &str,
) -> Option<String> {
    if actor.pack.items.belt[player.slot].is_none_or(|s| s.id != 346)
        && actor.gear.offhand.is_none_or(|s| s.id != 346)
        || input::locked(actor)
        || actor.interaction.resting()
    {
        return None;
    }
    let view = remote.map_or(&life.furnishings, |v| v.0);
    let line = view.lines.get(&actor.owner)?;
    // The host ticks the line before processing a fresh Use. Don't prompt
    // on the final dip if the next tick will reschedule or retire the cast.
    let now = life.time;
    if !line.biting(now)
        || !line.biting(now.checked_add(1)?)
        || now.checked_sub(line.cast)? >= 3000
        || super::rowing(life, actor, player.feet, remote.map(|v| v.1))
    {
        return None;
    }
    // Don't load terrain from the HUD while the host is sending a column.
    if !rustcraft_survival::furnishings::FishingLine::reachable(player.feet, line.float) {
        return None;
    }
    world.loaded_block(line.float.map(|n| n.floor() as i32))?;
    // As with food, using a block or an animal can take priority.
    line.in_water(world)
        .then(|| format!("Bite! {press} to reel in"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::preferences::Preferences;
    use rustcraft_survival::{
        Stack,
        life::{Aim, Body, Command, Ride, Station},
    };
    use rustcraft_voxel::{Block, Generator, vehicles::VehicleKind};

    fn use_rod(life: &mut Life, world: &mut World, actor: &mut Explorer, player: &Player) {
        let aim = Aim {
            feet: player.feet,
            direction: [1., 0., 0.],
            slot: player.slot,
            hit: None,
            can_place: false,
        };
        life.act_from(world, actor, aim, false, Some(Command::Use), Some(player));
    }

    fn cast() -> (Life, World, Explorer, Player) {
        let mut world = World::with_generator(17, Generator::Void);
        for x in 0..=12 {
            for z in -2..=2 {
                world.set(x, 115, z, Block::Water);
            }
        }
        let mut life = Life::default();
        life.rules.spawn_animals = false;
        life.rules.spawn_monsters = false;
        let mut player = Player::new(world.seed());
        player.relocate([0.95, 116., 0.5]);
        player.slot = 2;
        let mut actor = Explorer::default();
        actor.owner = 33;
        actor.pack.items.belt[player.slot] = Some(Stack::one(346));
        use_rod(&mut life, &mut world, &mut actor, &player);
        life.time = life.furnishings.lines[&actor.owner].nibble;
        (life, world, actor, player)
    }

    #[test]
    fn reel_hint_ends_in_time_for_the_next_use_to_land_a_catch() {
        let (mut life, mut world, mut actor, mut player) = cast();
        let line = life.furnishings.lines[&actor.owner];
        let end = line.nibble + line.reel_window();
        for now in line.nibble - 1..=end {
            life.time = now;
            assert_eq!(
                reel_hint(&life, &mut world, None, &actor, &player, "Use").is_some(),
                (line.nibble..end - 1).contains(&now),
            );
        }
        life.time = end - 2;
        life.tick_players(&mut world, [(&actor, &player)]);
        life.tick_avatar_for_action(&mut world, &mut actor, &mut player, false);
        use_rod(&mut life, &mut world, &mut actor, &player);
        assert!(
            life.entities
                .iter()
                .any(|e| matches!(e.body, Body::Drop(_)))
        );
        assert_eq!(actor.pack.items.belt[player.slot].unwrap().damage(), 1);
        assert!(reel_hint(&life, &mut world, None, &actor, &player, "Use").is_none());
    }

    #[test]
    fn reel_hint_uses_only_the_owners_confirmed_line_and_current_use_binding() {
        let (life, mut world, mut actor, mut player) = cast();
        let mut scene = life.furnishing_view(&world, player.feet, &actor);
        let own = scene.lines.remove(&actor.owner).unwrap();
        scene.lines.insert(1, own);
        // A local cast and another player's dipping float cannot fill in
        // for an absent or waiting line in a peer frame.
        assert!(
            reel_hint(
                &life,
                &mut world,
                Some((&scene, &[])),
                &actor,
                &player,
                "Use"
            )
            .is_none()
        );
        let mut waiting = own;
        waiting.nibble += 1;
        scene.lines.insert(actor.owner, waiting);
        assert!(
            reel_hint(
                &life,
                &mut world,
                Some((&scene, &[])),
                &actor,
                &player,
                "Use"
            )
            .is_none()
        );
        scene.lines.insert(actor.owner, own);
        let prefs: Preferences = serde_json::from_value(serde_json::json!({
            "bindings": {"use": "R"},
            "controller": {"bindings": [0,1,2,3,4,5,7,6,8,9,10,11,12,13,14,15]}
        }))
        .unwrap();
        for (press, expected) in [
            (prefs.use_hint(false), "R"),
            (prefs.controller.use_button(), "RT"),
            (prefs.use_hint(true), "Tap Use"),
        ] {
            let hint = reel_hint(
                &life,
                &mut world,
                Some((&scene, &[])),
                &actor,
                &player,
                press,
            )
            .unwrap();
            assert!(hint.ends_with(&format!("{expected} to reel in")));
        }
        player.slot = 1;
        actor.pack.items.belt[1] = Some(Stack::one(1));
        assert!(
            reel_hint(
                &life,
                &mut world,
                Some((&scene, &[])),
                &actor,
                &player,
                "Use"
            )
            .is_none()
        );
        actor.pack.items.belt[1] = Some(Stack::one(346));
        assert!(
            reel_hint(
                &life,
                &mut world,
                Some((&scene, &[])),
                &actor,
                &player,
                "Use"
            )
            .is_some()
        );
        actor.station = Station::Pack;
        assert!(
            reel_hint(
                &life,
                &mut world,
                Some((&scene, &[])),
                &actor,
                &player,
                "Use"
            )
            .is_none()
        );
    }

    #[test]
    fn reel_hint_requires_reachable_resident_water_and_a_live_cast() {
        let (mut life, mut world, actor, mut player) = cast();
        let line = life.furnishings.lines[&actor.owner];
        let cell = line.float.map(|n| n.floor() as i32);
        let mut absent = World::with_generator(17, Generator::Void);
        assert!(reel_hint(&life, &mut absent, None, &actor, &player, "Use").is_none());
        assert!(absent.loaded_block(cell).is_none());
        player.feet = line.float;
        player.feet[0] -= 32.01;
        assert!(reel_hint(&life, &mut world, None, &actor, &player, "Use").is_none());
        player.feet[0] = line.float[0] - 32.;
        assert!(reel_hint(&life, &mut world, None, &actor, &player, "Use").is_some());
        life.time = line.cast + 3000;
        life.furnishings.lines.get_mut(&actor.owner).unwrap().nibble = life.time - 1;
        assert!(reel_hint(&life, &mut world, None, &actor, &player, "Use").is_none());
        life.time -= 1;
        assert!(reel_hint(&life, &mut world, None, &actor, &player, "Use").is_some());
        world.set(cell[0], cell[1], cell[2], Block::Stone);
        assert!(reel_hint(&life, &mut world, None, &actor, &player, "Use").is_none());
    }

    #[test]
    fn reel_hint_only_excludes_the_busy_driver_in_solo_and_remote_boats() {
        let (mut life, mut world, mut actor, mut player) = cast();
        let id = life
            .fleet
            .launch(&mut world, VehicleKind::Boat, [4, 115, 0], [1., 0., 0.])
            .unwrap();
        let front = life.fleet.board(id, life.time).unwrap();
        let rear = life.fleet.board(id, life.time).unwrap();
        let mut peer = Life::default();
        for forward in [1., -1., 0.] {
            life.time += 1;
            life.fleet.control_boat(front, [0., forward], life.time);
            life.fleet
                .tick(&mut world, &mut life.machines, &[player.feet], life.time);
            peer.time = life.time;
            let subjects = life.visible(player.feet);
            for ticket in [front, rear] {
                actor.mount = Some(Ride::Craft(ticket));
                player.relocate(life.fleet.rider_position(ticket).unwrap());
                let view = life.furnishing_view(&world, player.feet, &actor);
                let ready = ticket == rear || forward == 0.;
                for (state, frame) in [(&life, None), (&peer, Some((&view, subjects.as_slice())))] {
                    assert_eq!(
                        reel_hint(state, &mut world, frame, &actor, &player, "Use").is_some(),
                        ready,
                    );
                    let hand =
                        actor.pack.items.belt[player.slot].replace(rustcraft_survival::Stack {
                            meta: 4,
                            ..rustcraft_survival::Stack::one(677)
                        });
                    assert_eq!(
                        super::super::touch_meal(state, &actor, &player, frame.map(|f| f.1)),
                        if ready { "Drink" } else { "" },
                    );
                    actor.pack.items.belt[player.slot] = hand;
                }
            }
        }
    }
}
