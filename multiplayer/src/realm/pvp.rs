use super::*;
use rustcraft_survival::life::combat::contact;
use std::collections::BTreeSet;

pub(super) fn melee(
    online: &mut BTreeMap<Id, Connected>,
    actors: &mut BTreeMap<Id, Explorer>,
    members: &BTreeSet<Id>,
    layer: &mut Layer,
) {
    // Arrow hits are resolved with terrain, creatures and shields in the
    // world step using this same membership snapshot.
    for &source in members {
        let player = &online[&source];
        let actor = &actors[&source];
        let attack = matches!(player.input.command, Some(Command::Attack));
        // A jab is resolved once by the normal action pass, including
        // every peer and creature intersecting its clipped segment.
        if attack
            && player.player.slot < actor.pack.items.belt.len()
            && (actor.charging_spear(player.player.slot)
                || actor.pack.items.belt[player.player.slot].is_some_and(|s| {
                    rustcraft_survival::life::combat::spear::profile(s.id).is_some()
                }))
        {
            continue;
        }
        if !(attack || matches!(player.input.edit, Some(Edit::Mine(_))))
            || matches!(actor.mount, Some(rustcraft_survival::life::Ride::Craft(t)) if layer.life.fleet.rowing(t))
            || actor.vitals.health == 0
            || !matches!(actor.station, Station::Closed)
        {
            continue;
        }
        let view = actor.aiming_player(&player.player);
        let origin = view.eye();
        let dir = view.forward();
        let wall = view
            .target(&mut layer.world)
            .and_then(|h| {
                rustcraft_voxel::player::surface_distance(
                    &mut layer.world,
                    h.cell.to_array(),
                    origin.to_array(),
                    dir.to_array(),
                )
            })
            .unwrap_or(4.);
        let limit = layer
            .life
            .creature_target(origin.to_array(), dir.to_array(), wall)
            .map_or(wall, |(_, d)| d);
        let nearest = members
            .iter()
            .filter(|&&id| {
                id != source
                    && actors[&id].vitals.health > 0
                    && !(matches!(actor.mount, Some(rustcraft_survival::life::Ride::Horse(_)))
                        && actor.mount == actors[&id].mount)
            })
            .filter_map(|&id| {
                let d = contact(
                    origin.to_array(),
                    dir.to_array(),
                    online[&id].player.feet,
                    0.4,
                    online[&id].player.height() + 0.1,
                )?;
                // A second player can occupy the same spawn. Ignore a box
                // containing the camera so both can mine out of it.
                (d > 0. && d < limit).then_some((id, d))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1));
        let Some((target, _)) = nearest else {
            continue;
        };
        let slot = player.player.slot;
        let disables_shield = actor.melee_disables_shield(slot);
        let feet = online[&target].player.feet;
        let input = &mut online.get_mut(&source).unwrap().input;
        // A peer intercepts the mine or attack before act_from can
        // lower a spyglass or cancel the serving on the final bite.
        if actor.using_spyglass(slot) {
            input.command = Some(Command::CancelWeapon);
        } else if attack {
            input.command = None;
        }
        actors.get_mut(&source).unwrap().interrupt_meal();
        input.edit = None;
        if !attack {
            continue;
        }
        let attacker = actors.get_mut(&source).unwrap();
        attacker.swing = 6;
        let held = attacker.pack.items.belt[slot];
        let spells = held
            .map(rustcraft_survival::Stack::active_spells)
            .unwrap_or_default();
        let damage = attacker.strike_damage(
            held.map_or(0, |s| s.id),
            // This pass precedes tick_players, which advances time before
            // the creature/air attack pass for the same simulation step.
            layer.life.time.wrapping_add(1),
            spells.level(16),
        );
        let owner = attacker.owner;
        let defender = actors.get_mut(&target).unwrap();
        let push = defender.gear.knockback_scale();
        if !layer.life.hit_player_melee(
            defender,
            &online[&target].player,
            origin.to_array(),
            damage,
            disables_shield,
            owner,
        ) {
            continue;
        }
        if defender.vitals.health > 0 {
            layer.life.defend_player(defender.owner, owner, feet);
            let knock = 0.4 + f32::from(spells.level(19));
            online
                .get_mut(&target)
                .unwrap()
                .player
                .knockback(&mut layer.world, dir * knock * push);
        }
        let attacker = actors.get_mut(&source).unwrap();
        if attacker.mode != rustcraft_survival::progress::Mode::Creative {
            rustcraft_survival::wear_on_hit(&mut attacker.pack.items.belt[slot], layer.life.time);
            attacker.vitals.exhaust(0.1);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rustcraft_voxel::Block;
    #[test]
    fn world_resolves_pvp_before_the_wall_and_the_raised_shield_only_once() -> anyhow::Result<()> {
        use rustcraft_survival::{Stack, life::combat::SHIELD};
        for (pvp, guard, left, expected) in [
            (false, false, false, 20),
            (true, true, false, 20),
            (true, true, true, 20),
            (true, false, false, 13),
        ] {
            let dir = tempfile::tempdir()?;
            let mut realm = Realm::open(dir.path(), "Archers", None)?;
            let a = [1; 32];
            let b = [2; 32];
            realm.join(a, "One".into(), 2)?;
            realm.join(b, "Two".into(), 2)?;
            realm.configure(crate::host::RuleOptions {
                pvp: Some(pvp),
                difficulty: Some(rustcraft_survival::Difficulty::Normal),
                ..Default::default()
            });
            let layer = realm.layers.get_mut(&Dimension::Overworld).unwrap();
            for x in 0..=4 {
                for y in 109..=114 {
                    layer.world.set(
                        x,
                        y,
                        0,
                        if y == 109 || x == 3 {
                            Block::Stone
                        } else {
                            Block::Air
                        },
                    );
                }
            }
            for (id, x) in [(a, 0.5), (b, 2.5)] {
                realm
                    .online
                    .get_mut(&id)
                    .unwrap()
                    .player
                    .relocate([x, 110., 0.5]);
            }
            if guard {
                let defender = realm.explorers.get_mut(&b).unwrap();
                defender.pack.items.belt[0] = Some(Stack::one(if left { 267 } else { SHIELD }));
                defender.gear.offhand = left.then_some(Stack::one(SHIELD));
                realm.input(
                    &b,
                    Input {
                        yaw: -std::f32::consts::FRAC_PI_2,
                        command: Some(Command::Use),
                        ..Default::default()
                    },
                )?;
            }
            for _ in 0..6 {
                realm.step();
            }
            let owner = realm.explorers[&a].owner;
            realm
                .layers
                .get_mut(&Dimension::Overworld)
                .unwrap()
                .life
                .throw_item([0.5, 111., 0.5], [5., 0., 0.], 262, Some(owner));
            for _ in 0..8 {
                realm.step();
                assert_eq!(realm.explorers[&a].vitals.health, 20);
                assert_eq!(
                    realm.explorers[&b].vitals.health, expected,
                    "pvp {pvp}, guard {guard}"
                );
                if left {
                    assert_eq!(
                        realm.explorers[&b].pack.items.belt[0],
                        Some(Stack::one(267))
                    );
                    assert_eq!(realm.explorers[&b].gear.offhand.unwrap().meta, 8);
                } else if guard {
                    assert_eq!(realm.explorers[&b].pack.items.belt[0].unwrap().meta, 8);
                }
            }
            if left {
                let scene = realm.frame(&a, &mut Default::default())?.decode_scene()?;
                let peer = &scene.frame.peers[0];
                assert_eq!(peer.weapon_pose, None);
                assert_eq!(peer.held, Some(Stack::one(267)));
                let shield = peer.offhand.unwrap();
                assert_eq!(shield.stack, Stack::one(SHIELD));
                assert_eq!(shield.pose, Some(0));
                assert!(Frame::from_scene(scene).is_some());
            }
        }
        Ok(())
    }

    #[test]
    fn spear_held_use_hits_on_a_sprint_without_an_attack_packet() -> anyhow::Result<()> {
        use rustcraft_survival::Stack;
        for (pvp, sprint, release, offhand) in [
            (true, true, false, false),
            (true, false, false, false),
            (true, true, true, false),
            (false, true, false, false),
            (true, true, false, true),
            (true, false, false, true),
            (true, true, true, true),
            (false, true, false, true),
        ] {
            let dir = tempfile::tempdir()?;
            let mut realm = Realm::open(dir.path(), "Charge", None)?;
            let [a, b] = [[1; 32], [2; 32]];
            for (id, x, name) in [(a, 0.5, "Runner"), (b, 6.5, "Target")] {
                realm.join(id, name.into(), 2)?;
                realm
                    .online
                    .get_mut(&id)
                    .unwrap()
                    .player
                    .relocate([x, 110., 0.5]);
            }
            realm.configure(crate::host::RuleOptions {
                pvp: Some(pvp),
                ..Default::default()
            });
            let layer = realm.layers.get_mut(&Dimension::Overworld).unwrap();
            for x in -1..=10 {
                for y in 109..=114 {
                    layer
                        .world
                        .set(x, y, 0, if y == 109 { Block::Stone } else { Block::Air });
                }
            }
            let runner = realm.explorers.get_mut(&a).unwrap();
            if offhand {
                runner.gear.offhand = Some(Stack::one(536));
            } else {
                runner.pack.items.belt[0] = Some(Stack::one(536));
            }
            for tick in 0..22 {
                realm.input(
                    &a,
                    Input {
                        yaw: std::f32::consts::FRAC_PI_2,
                        movement: [0, i8::from(tick >= 13)],
                        sprint,
                        command: match tick {
                            0 => Some(Command::Use),
                            12 if release => Some(Command::ReleaseWeapon),
                            _ => None,
                        },
                        ..Default::default()
                    },
                )?;
                realm.step();
            }
            let hit = pvp && sprint && !release;
            let frame = realm.frame(&b, &mut Default::default())?;
            let view = frame.decode_scene()?;
            let runner = view
                .frame
                .peers
                .iter()
                .find(|p| p.name == "Runner")
                .unwrap();
            let active = (!release).then_some(21);
            assert_eq!(runner.weapon_pose, if offhand { None } else { active });
            assert_eq!(
                runner.offhand.map(|s| (s.stack.id, s.pose)),
                offhand.then_some((536, active))
            );
            assert!(Frame::from_scene(view).is_some());
            if offhand {
                for (id, pose) in [(536, 0), (536, 25), (536, 37), (535, u8::MAX), (1, 21)] {
                    let mut invalid = frame.decode_scene()?;
                    let left = invalid.frame.peers[0].offhand.as_mut().unwrap();
                    left.stack.id = id;
                    left.pose = Some(pose);
                    assert!(Frame::from_scene(invalid).is_none());
                }
            }
            assert!(realm.online[&a].player.feet[0] > 2.);
            assert_eq!(
                realm.explorers[&b].vitals.health,
                if hit { 14 } else { 20 },
                "{pvp} {sprint} {release} {offhand}"
            );
            let runner = &realm.explorers[&a];
            assert_eq!(
                if offhand {
                    runner.gear.offhand
                } else {
                    runner.pack.items.belt[0]
                }
                .unwrap()
                .meta,
                u64::from(hit)
            );
            assert_eq!(realm.online[&b].player.feet[0] > 6.8, hit);
        }
        Ok(())
    }

    #[test]
    fn observers_can_decode_the_same_frame_that_ends_a_spear_charge() -> anyhow::Result<()> {
        use rustcraft_survival::Stack;
        let dir = tempfile::tempdir()?;
        let mut realm = Realm::open(dir.path(), "Release", None)?;
        let [a, b] = [[1; 32], [2; 32]];
        for (id, name) in [(a, "Runner"), (b, "Observer")] {
            realm.join(id, name.into(), 2)?;
            realm
                .online
                .get_mut(&id)
                .unwrap()
                .player
                .relocate([1.5, 110., 0.5]);
        }
        for left in [false, true] {
            for age in [63, 148, 238, 62] {
                for command in [Command::Toss, Command::ReleaseWeapon, Command::CancelWeapon] {
                    let layer = realm.layers.get_mut(&Dimension::Overworld).unwrap();
                    let actor = realm.explorers.get_mut(&a).unwrap();
                    let player = &mut realm.online.get_mut(&a).unwrap().player;
                    let aim = Aim {
                        feet: player.feet,
                        direction: [0., 0., 1.],
                        slot: 0,
                        hit: None,
                        can_place: false,
                    };
                    actor.pack.items.belt[0] = (!left).then_some(Stack::one(536));
                    actor.gear.offhand = left.then_some(Stack::one(536));
                    let life = &mut layer.life;
                    let w = &mut layer.world;
                    life.act_from(w, actor, aim, false, Some(Command::Use), Some(player));
                    life.time += age;
                    life.tick_avatar(w, actor, player, false);
                    assert!(actor.charging_spear(0) && actor.weapon_pose.is_some());
                    life.act_from(w, actor, aim, false, Some(command), Some(player));
                    let keep = left && matches!(command, Command::Toss);
                    let scene = realm.frame(&b, &mut Default::default())?.decode_scene()?;
                    let peer = &scene.frame.peers[0];
                    assert!(peer.valid());
                    assert!(peer.weapon_pose.is_none());
                    assert_eq!(peer.offhand.and_then(|s| s.pose).is_some(), keep);
                    assert_eq!(realm.explorers[&a].charging_spear(0), keep);
                    assert!(Frame::from_scene(scene).is_some());
                    // A toss of an empty main hand leaves the offhand in use.
                    if keep {
                        let layer = realm.layers.get_mut(&Dimension::Overworld).unwrap();
                        let actor = realm.explorers.get_mut(&a).unwrap();
                        layer.life.act(
                            &mut layer.world,
                            actor,
                            aim,
                            false,
                            Some(Command::CancelWeapon),
                        );
                    }
                }
            }
        }
        Ok(())
    }

    #[test]
    fn spear_lunge_survives_the_wire_and_stops_at_a_wall_even_with_pvp_off() -> anyhow::Result<()> {
        use rustcraft_survival::{Stack, enchant};
        let spells = (0..4096)
            .filter_map(|seed| enchant::roll(536, 28, seed))
            .find(|s| s.names().count() == 1 && s.level(enchant::LUNGE) == 3)
            .unwrap();
        for pvp in [false, true] {
            let dir = tempfile::tempdir()?;
            let mut realm = Realm::open(dir.path(), "Dash", None)?;
            let id = [1; 32];
            realm.join(id, "Runner".into(), 2)?;
            realm
                .online
                .get_mut(&id)
                .unwrap()
                .player
                .relocate([0.5, 110., 0.5]);
            realm.configure(crate::host::RuleOptions {
                pvp: Some(pvp),
                ..Default::default()
            });
            let layer = realm.layers.get_mut(&Dimension::Overworld).unwrap();
            for x in -1..=5 {
                for y in 109..=114 {
                    layer.world.set(
                        x,
                        y,
                        0,
                        if y == 109 || x == 2 {
                            Block::Stone
                        } else {
                            Block::Air
                        },
                    );
                }
            }
            let mut spear = Stack::one(536);
            spear.enchant(spells);
            realm.explorers.get_mut(&id).unwrap().pack.items.belt[0] = Some(spear);
            realm.input(
                &id,
                Input {
                    yaw: std::f32::consts::FRAC_PI_2,
                    pitch: 0.,
                    command: Some(Command::Attack),
                    ..Default::default()
                },
            )?;
            realm.step();
            let frame = realm.frame(&id, &mut Default::default())?;
            let received = Frame::from_scene(frame.decode_scene()?).unwrap();
            let launch = received.player.launch_velocity().unwrap();
            assert!((launch[0] - 27.48).abs() < 0.001);
            let mut invalid = frame.decode_scene()?;
            invalid.frame.elixirs.launch = Some([36., 0., 0.]);
            assert!(Frame::from_scene(invalid).is_none());
            let held = realm.explorers[&id].pack.items.belt[0].unwrap();
            assert_eq!((held.spells(), held.damage()), (spells, 1));
            for _ in 0..4 {
                realm.step();
            }
            let body = &realm.online[&id].player;
            assert!((1.3..=1.711).contains(&body.feet[0]));
            assert!(body.launch_velocity().is_none());
        }
        Ok(())
    }

    #[test]
    fn spear_jab_obeys_host_rules_blind_spot_wall_and_full_cooldown() -> anyhow::Result<()> {
        use rustcraft_survival::Stack;
        for (pvp, wall) in [(false, false), (true, true), (true, false)] {
            let dir = tempfile::tempdir()?;
            let mut realm = Realm::open(dir.path(), "Reach", None)?;
            let [a, b, c, d] = [[1; 32], [2; 32], [3; 32], [4; 32]];
            for (id, x, name) in [
                (a, 0.5, "One"),
                (b, 1.5, "Two"),
                (c, 3., "Three"),
                (d, 4.8, "Four"),
            ] {
                realm.join(id, name.into(), 4)?;
                realm
                    .online
                    .get_mut(&id)
                    .unwrap()
                    .player
                    .relocate([x, 110., 0.5]);
            }
            realm.configure(crate::host::RuleOptions {
                pvp: Some(pvp),
                ..Default::default()
            });
            let layer = realm.layers.get_mut(&Dimension::Overworld).unwrap();
            for x in 0..=6 {
                for y in 109..=114 {
                    layer.world.set(
                        x,
                        y,
                        0,
                        if y == 109 || wall && x == 4 {
                            Block::Stone
                        } else {
                            Block::Air
                        },
                    );
                }
            }
            realm.explorers.get_mut(&a).unwrap().pack.items.belt[0] = Some(Stack::one(536));
            for _ in 0..2 {
                realm.input(
                    &a,
                    Input {
                        yaw: std::f32::consts::FRAC_PI_2,
                        pitch: 0.,
                        command: Some(Command::Attack),
                        ..Default::default()
                    },
                )?;
                realm.step();
                assert_eq!(realm.explorers[&b].vitals.health, 20);
                assert_eq!(realm.explorers[&c].vitals.health, if pvp { 17 } else { 20 });
                assert_eq!(
                    realm.explorers[&d].vitals.health,
                    if pvp && !wall { 17 } else { 20 }
                );
                let used = realm.explorers[&a].pack.items.belt[0].unwrap().meta;
                assert_eq!(used, u64::from(pvp) + u64::from(pvp && !wall));
            }
        }
        Ok(())
    }

    #[test]
    fn spear_contacts_guard_and_creative_without_losing_the_far_target() -> anyhow::Result<()> {
        use rustcraft_survival::{Stack, life::combat::SHIELD, progress::Mode};
        for (guard, left) in [(true, false), (true, true), (false, false)] {
            let dir = tempfile::tempdir()?;
            let mut realm = Realm::open(dir.path(), "Pierce", None)?;
            let [a, b, c] = [[1; 32], [2; 32], [3; 32]];
            for (id, x, name) in [(a, 0.5, "One"), (b, 3., "Two"), (c, 4.8, "Three")] {
                realm.join(id, name.into(), 4)?;
                realm
                    .online
                    .get_mut(&id)
                    .unwrap()
                    .player
                    .relocate([x, 110., 0.5]);
            }
            realm.configure(crate::host::RuleOptions {
                pvp: Some(true),
                ..Default::default()
            });
            let layer = realm.layers.get_mut(&Dimension::Overworld).unwrap();
            for x in 0..=6 {
                for y in 109..=114 {
                    layer
                        .world
                        .set(x, y, 0, if y == 109 { Block::Stone } else { Block::Air });
                }
            }
            realm.explorers.get_mut(&a).unwrap().pack.items.belt[0] = Some(Stack::one(536));
            if guard {
                let defender = realm.explorers.get_mut(&b).unwrap();
                defender.pack.items.belt[0] = Some(Stack::one(if left { 267 } else { SHIELD }));
                defender.gear.offhand = left.then_some(Stack::one(SHIELD));
                realm.input(
                    &b,
                    Input {
                        yaw: -std::f32::consts::FRAC_PI_2,
                        command: Some(Command::Use),
                        ..Default::default()
                    },
                )?;
            } else {
                realm.explorers.get_mut(&b).unwrap().mode = Mode::Creative;
            }
            for _ in 0..6 {
                realm.step();
            }
            realm.input(
                &a,
                Input {
                    yaw: std::f32::consts::FRAC_PI_2,
                    command: Some(Command::Attack),
                    ..Default::default()
                },
            )?;
            realm.step();
            assert_eq!(realm.explorers[&b].vitals.health, 20);
            assert_eq!(realm.explorers[&c].vitals.health, 17);
            assert_eq!(realm.explorers[&a].pack.items.belt[0].unwrap().meta, 2);
            if left {
                assert_eq!(realm.explorers[&b].gear.offhand.unwrap().meta, 4);
                assert_eq!(
                    realm.explorers[&b].pack.items.belt[0],
                    Some(Stack::one(267))
                );
            } else if guard {
                assert_eq!(realm.explorers[&b].pack.items.belt[0].unwrap().meta, 4);
            }
        }
        Ok(())
    }

    #[test]
    fn host_rules_limit_melee_reach_and_survive_restart() -> anyhow::Result<()> {
        let dir = tempfile::tempdir()?;
        let mut realm = Realm::open(dir.path(), "Duel", None)?;
        let a = [1; 32];
        let b = [2; 32];
        realm.join(a, "One".into(), 2)?;
        realm.join(b, "Two".into(), 2)?;
        let overworld = Dimension::Overworld;
        let layer = realm.layers.get_mut(&overworld).unwrap();
        for x in 0..=4 {
            for y in 109..=114 {
                layer
                    .world
                    .set(x, y, 0, if y == 109 { Block::Stone } else { Block::Air });
            }
        }
        realm
            .online
            .get_mut(&a)
            .unwrap()
            .player
            .relocate([0.5, 110., 0.5]);
        realm
            .online
            .get_mut(&b)
            .unwrap()
            .player
            .relocate([3.5, 110., 0.5]);
        let swing = Input {
            yaw: std::f32::consts::FRAC_PI_2,
            pitch: 0.,
            command: Some(Command::Attack),
            ..Default::default()
        };
        realm.configure(crate::host::RuleOptions {
            pvp: Some(false),
            difficulty: Some(rustcraft_survival::Difficulty::Peaceful),
            ..Default::default()
        });
        realm.input(&a, swing)?;
        realm.step();
        assert_eq!(realm.explorers[&b].vitals.health, 20);
        realm.configure(crate::host::RuleOptions {
            pvp: Some(true),
            ..Default::default()
        });
        realm
            .layers
            .get_mut(&overworld)
            .unwrap()
            .world
            .set(2, 111, 0, Block::Stone);
        realm.input(&a, swing)?;
        realm.step();
        assert_eq!(realm.explorers[&b].vitals.health, 20);
        realm
            .layers
            .get_mut(&overworld)
            .unwrap()
            .world
            .set(2, 111, 0, Block::Air);
        realm.input(&a, swing)?;
        realm.step();
        assert_eq!(realm.explorers[&b].vitals.health, 19);
        let owner = realm.explorers[&a].owner;
        realm.explorers.get_mut(&b).unwrap().vitals = Default::default();
        realm.layers.get_mut(&overworld).unwrap().life.throw_item(
            [3.5, 111., 0.5],
            [1., 0., 0.],
            262,
            Some(owner),
        );
        realm.step();
        assert_eq!(realm.explorers[&b].vitals.health, 18);
        let tick = realm.layers[&overworld].life.time;
        realm.set_time(13_000);
        assert_eq!(realm.layers[&overworld].life.time, tick);
        realm.checkpoint().write()?;
        drop(realm);
        let reopened = Realm::open(dir.path(), "Other", None)?;
        assert_eq!(reopened.explorers[&b].vitals.health, 18);
        assert_eq!(reopened.layers[&overworld].life.world_time(), 13_000);
        assert_eq!(
            reopened.layers[&overworld].life.rules.difficulty,
            rustcraft_survival::Difficulty::Peaceful
        );
        Ok(())
    }

    fn melee_arena(path: &std::path::Path) -> anyhow::Result<Realm> {
        let mut realm = Realm::open(path, "Wear", None)?;
        let a = [1; 32];
        let b = [2; 32];
        realm.join(a, "First".into(), 2)?;
        realm.join(b, "Second".into(), 2)?;
        let layer = realm.layers.get_mut(&Dimension::Overworld).unwrap();
        for x in 0..=4 {
            for y in 109..=114 {
                layer
                    .world
                    .set(x, y, 0, if y == 109 { Block::Stone } else { Block::Air });
            }
        }
        realm
            .online
            .get_mut(&a)
            .unwrap()
            .player
            .relocate([0.5, 110., 0.5]);
        Ok(realm)
    }

    #[test]
    fn directional_player_guards_stop_only_frontal_hits_and_axes_lower_either_hand()
    -> anyhow::Result<()> {
        use rustcraft_survival::{
            CraftGrid, Stack,
            life::{Aim, combat::SHIELD},
        };
        let (a, b) = ([1; 32], [2; 32]);
        let mut grid = CraftGrid::default();
        let banner = Stack::ominous_banner();
        grid.slots[0] = Some(Stack::one(SHIELD));
        grid.slots[1] = Some(banner);
        let shield = grid.result(false).unwrap();
        for offhand in [false, true] {
            for (id, damage) in [(276, 7u8), (258, 9u8)] {
                for front in [false, true] {
                    let dir = tempfile::tempdir()?;
                    let mut realm = melee_arena(dir.path())?;
                    let layer = realm.layers.get_mut(&Dimension::Overworld).unwrap();
                    let weapon = Stack::one(id);
                    realm.explorers.get_mut(&a).unwrap().pack.items.belt[0] = Some(weapon);
                    let actor = realm.explorers.get_mut(&b).unwrap();
                    if offhand {
                        actor.pack.items.belt[0] = Some(Stack::one(267));
                        actor.gear.offhand = Some(shield);
                    } else {
                        actor.pack.items.belt[0] = Some(shield);
                    }
                    // Turn between raising and impact. The attack must use the
                    // latest look direction, even before the next avatar tick.
                    let sign = if front { 1. } else { -1. };
                    let aim = Aim {
                        feet: [3.5, 110., 0.5],
                        direction: [sign, 0., 0.],
                        hit: None,
                        slot: 0,
                        can_place: false,
                    };
                    layer
                        .life
                        .act(&mut layer.world, actor, aim, false, Some(Command::Use));
                    layer.life.time += 6;
                    realm.online.get_mut(&b).unwrap().player.yaw =
                        -sign * std::f32::consts::FRAC_PI_2;
                    let before = serde_json::to_value(&realm.explorers[&a].vitals)?;
                    contact_swing(&mut realm, a, b);
                    let actor = &realm.explorers[&b];
                    let held = if offhand {
                        actor.gear.offhand
                    } else {
                        actor.pack.items.belt[0]
                    }
                    .unwrap();
                    assert_eq!(held.shield_banner(), Some(banner));
                    assert_eq!(held.damage(), if front { u16::from(damage + 1) } else { 0 });
                    assert_eq!(actor.vitals.health, if front { 20 } else { 20 - damage });
                    assert_eq!(actor.weapon_pose.is_some(), !front || id != 258);
                    let attacker = &realm.explorers[&a];
                    assert_eq!(
                        attacker.pack.items.belt[0].unwrap().damage(),
                        if front {
                            0
                        } else if id == 258 {
                            2
                        } else {
                            1
                        }
                    );
                    if front {
                        assert_eq!(serde_json::to_value(&attacker.vitals)?, before);
                        assert_eq!(realm.online[&b].player.feet, aim.feet);
                    }
                }
            }
        }
        Ok(())
    }

    #[test]
    fn refused_melee_does_not_spend_the_last_use_but_armor_can_absorb_a_real_hit()
    -> anyhow::Result<()> {
        use rustcraft_survival::{Stack, progress::Mode};
        let dir = tempfile::tempdir()?;
        let (a, b) = ([1; 32], [2; 32]);
        let mut realm = melee_arena(dir.path())?;
        let swing = |realm: &mut Realm| contact_swing(realm, a, b);
        let last = Stack {
            meta: 249,
            ..Stack::one(292)
        };
        let three = Stack { meta: 247, ..last };
        realm.explorers.get_mut(&a).unwrap().pack.items.belt[0] = Some(three);
        realm.explorers.get_mut(&b).unwrap().gear.armor[0] = Some(Stack::one(310));
        swing(&mut realm);
        // Armor absorbed the health loss. Both tools paid for the hit.
        assert_eq!(realm.explorers[&b].vitals.health, 20);
        assert_eq!(realm.explorers[&b].gear.armor[0].unwrap().damage(), 1);
        assert_eq!(realm.explorers[&a].pack.items.belt[0], Some(last));
        swing(&mut realm);
        assert_eq!(realm.explorers[&b].gear.armor[0].unwrap().damage(), 1);
        assert_eq!(
            realm.explorers[&a].pack.items.belt[0],
            Some(last),
            "recovery rejected the hit"
        );
        let defender = realm.explorers.get_mut(&b).unwrap();
        defender.vitals = Default::default();
        defender.mode = Mode::Creative;
        swing(&mut realm);
        assert_eq!(
            realm.explorers[&a].pack.items.belt[0],
            Some(last),
            "Creative target"
        );
        realm.explorers.get_mut(&b).unwrap().mode = Mode::Survival;
        swing(&mut realm);
        assert_eq!(realm.explorers[&b].gear.armor[0].unwrap().damage(), 2);
        assert!(realm.explorers[&a].pack.items.belt[0].is_none());
        Ok(())
    }

    #[test]
    fn a_hit_rechecks_each_players_changed_gear_before_the_frame() -> anyhow::Result<()> {
        use rustcraft_survival::{
            Stack,
            life::{AchievementEdit, AchievementSelection::Only},
            progress::Goal,
        };
        let dir = tempfile::tempdir()?;
        let (a, b) = ([1; 32], [2; 32]);
        let mut realm = melee_arena(dir.path())?;
        realm
            .online
            .get_mut(&b)
            .unwrap()
            .player
            .relocate([3.5, 110., 0.5]);
        realm.configure(crate::host::RuleOptions {
            pvp: Some(true),
            ..Default::default()
        });
        for (id, item, goal) in [(a, 257, Goal::IronPick), (b, 310, Goal::DiamondArmor)] {
            let actor = realm.explorers.get_mut(&id).unwrap();
            let stack = Stack::one(item);
            if id == a {
                actor.pack.items.belt[0] = Some(stack);
            } else {
                actor.gear.armor[0] = Some(stack);
            }
            actor.received_item(stack);
            let edit = AchievementEdit {
                grant: false,
                selection: Only(goal, None),
            };
            assert_eq!(edit.apply(actor), Ok(1));
        }
        realm.step();
        assert!(!realm.explorers[&a].journal.has(Goal::IronPick));
        assert!(!realm.explorers[&b].journal.has(Goal::DiamondArmor));
        realm.input(
            &a,
            Input {
                yaw: std::f32::consts::FRAC_PI_2,
                pitch: 0.,
                command: Some(Command::Attack),
                ..Default::default()
            },
        )?;
        realm.step();
        assert!(realm.explorers[&a].pack.items.belt[0].unwrap().damage() > 0);
        assert!(realm.explorers[&b].gear.armor[0].unwrap().damage() > 0);
        for (id, goal, other) in [
            (a, Goal::IronPick, Goal::DiamondArmor),
            (b, Goal::DiamondArmor, Goal::IronPick),
        ] {
            assert!(realm.explorers[&id].journal.has(goal));
            assert!(!realm.explorers[&id].journal.has(other));
        }
        Ok(())
    }

    #[test]
    fn fatal_melee_checks_the_current_hand_before_the_avatar_tick() -> anyhow::Result<()> {
        use rustcraft_survival::Stack;
        let (a, b) = ([1; 32], [2; 32]);
        let charm = Some(Stack::one(705));
        for selected in [4, 8] {
            let dir = tempfile::tempdir()?;
            let mut realm = Realm::open(dir.path(), "Rescue", None)?;
            realm.join(a, "First".into(), 2)?;
            realm.join(b, "Second".into(), 2)?;
            let layer = realm.layers.get_mut(&Dimension::Overworld).unwrap();
            for x in 0..=4 {
                for y in 109..=114 {
                    layer
                        .world
                        .set(x, y, 0, if y == 109 { Block::Stone } else { Block::Air });
                }
            }
            realm
                .online
                .get_mut(&a)
                .unwrap()
                .player
                .relocate([0.5, 110., 0.5]);
            realm.explorers.get_mut(&a).unwrap().pack.items.belt[0] = Some(Stack::one(276));
            let defender = realm.explorers.get_mut(&b).unwrap();
            defender.vitals.health = 1;
            defender.pack.items.belt[4] = charm;
            defender.gear.offhand = charm;
            // Start with a stale selection opposite to the incoming frame.
            defender.select_hand(12 - selected);
            realm.online.get_mut(&b).unwrap().player.slot = selected;
            contact_swing(&mut realm, a, b);
            realm.checkpoint().write()?;
            // Combat precedes the host clock and avatar updates. Observe
            // the cue on the first published frame after the hit.
            realm.step();
            let now = realm.layers[&Dimension::Overworld].life.time;
            assert_eq!(realm.explorers[&b].interaction.rescue, Some(now));
            let frame = realm.frame(&a, &mut Default::default())?;
            assert!(
                frame
                    .peers
                    .iter()
                    .any(|peer| peer.gesture.rescue == Some(now))
            );
            drop(realm);
            let mut restored = Realm::open(dir.path(), "reload", None)?;
            restored.join(a, "First".into(), 2)?;
            restored.join(b, "Second".into(), 2)?;
            let target = &restored.explorers[&b];
            assert_eq!(target.interaction.rescue, None);
            assert_eq!(target.vitals.health, 1);
            assert_eq!(target.gear.absorption(), 8);
            assert_eq!(target.pack.items.belt[4].is_some(), selected != 4);
            assert_eq!(target.gear.offhand.is_some(), selected == 4);
            assert_eq!(restored.explorers[&a].gear.absorption(), 0);
        }
        Ok(())
    }

    fn contact_swing(realm: &mut Realm, a: [u8; 32], b: [u8; 32]) {
        let members = BTreeSet::from([a, b]);
        // Test the host's contact pass directly so movement and natural healing
        // cannot obscure which of two successive swings landed.

        let source = realm.online.get_mut(&a).unwrap();
        source.input.command = Some(Command::Attack);
        source.player.yaw = std::f32::consts::FRAC_PI_2;
        source.player.pitch = 0.;
        source.player.slot = 0;
        realm
            .online
            .get_mut(&b)
            .unwrap()
            .player
            .relocate([3.5, 110., 0.5]);
        melee(
            &mut realm.online,
            &mut realm.explorers,
            &members,
            realm.layers.get_mut(&Dimension::Overworld).unwrap(),
        );
        assert!(realm.online[&a].input.command.is_none());
    }

    #[test]
    fn a_level_attack_clears_a_glider_but_a_low_attack_connects() -> anyhow::Result<()> {
        let dir = tempfile::tempdir()?;
        let mut realm = melee_arena(dir.path())?;
        let [a, b] = [[1; 32], [2; 32]];
        let members = BTreeSet::from([a, b]);
        let layer = realm.layers.get_mut(&Dimension::Overworld).unwrap();
        let target = &mut realm.online.get_mut(&b).unwrap().player;
        target.relocate([3.5, 110.2, 0.5]);
        assert!(
            target
                .glide_step(&mut layer.world, true, false, false)
                .unwrap()
                .airborne
        );
        for pitch in [0., -0.36] {
            let source = realm.online.get_mut(&a).unwrap();
            source.input.command = Some(Command::Attack);
            source.player.yaw = std::f32::consts::FRAC_PI_2;
            source.player.pitch = pitch;
            melee(&mut realm.online, &mut realm.explorers, &members, layer);
            assert_eq!(realm.online[&a].input.command.is_none(), pitch < 0.);
        }
        Ok(())
    }

    #[test]
    fn a_held_sharpness_book_only_grants_damage_after_transfer_to_a_sword() -> anyhow::Result<()> {
        use rustcraft_survival::{Stack, creative};
        let (_, book) = creative::selection("enchanted_book_sharpness_5").unwrap();
        let mut sword = Stack::one(276);
        sword.enchant(book.spells());
        assert_eq!(book.spells().level(16), 5);
        for (item, health) in [(book, 19), (sword, 8)] {
            let dir = tempfile::tempdir()?;
            let (a, b) = ([1; 32], [2; 32]);
            let mut realm = melee_arena(dir.path())?;
            realm.explorers.get_mut(&a).unwrap().pack.items.belt[0] = Some(item);
            contact_swing(&mut realm, a, b);
            assert_eq!(realm.explorers[&b].vitals.health, health, "{item:?}");
            assert_eq!(
                realm.explorers[&a].pack.items.belt[0].unwrap().spells(),
                book.spells()
            );
        }
        Ok(())
    }

    #[test]
    fn hot_rejoin_starts_the_same_recharge_as_a_checkpoint() -> anyhow::Result<()> {
        let dir = tempfile::tempdir()?;
        let mut realm = Realm::open(dir.path(), "Rejoin", None)?;
        let id = [3; 32];
        realm.join(id, "One".into(), 1)?;
        let actor = realm.explorers.get_mut(&id).unwrap();
        actor.pack.items.belt[0] = Some(rustcraft_survival::Stack::one(272));
        assert_eq!(actor.strike_damage(272, 1, 0), 5);
        realm.leave(&id);
        realm
            .layers
            .get_mut(&Dimension::Overworld)
            .unwrap()
            .life
            .time = 100;
        realm.join(id, "One".into(), 1)?;
        let actor = realm.explorers.get_mut(&id).unwrap();
        assert_eq!(actor.strike_damage(272, 101, 0), 1);
        assert_eq!(actor.strike_damage(272, 113, 0), 5);
        Ok(())
    }

    #[test]
    fn host_teleport_preserves_partial_charge_even_at_tick_zero() -> anyhow::Result<()> {
        for (from, to) in [(50_000, 100), (100, 50_000), (100, 0)] {
            let dir = tempfile::tempdir()?;
            let mut realm = Realm::open(dir.path(), "Transfer", None)?;
            let [a, b] = [[1; 32], [2; 32]];
            realm.join(a, "One".into(), 2)?;
            realm.join(b, "Two".into(), 2)?;
            realm
                .explorers
                .get_mut(&b)
                .unwrap()
                .journey
                .teleported(Dimension::End);
            realm
                .layers
                .get_mut(&Dimension::Overworld)
                .unwrap()
                .life
                .time = from;
            realm.layers.get_mut(&Dimension::End).unwrap().life.time = to;
            let actor = realm.explorers.get_mut(&a).unwrap();
            actor.pack.items.belt[0] = Some(rustcraft_survival::Stack::one(272));
            assert_eq!(actor.strike_damage(272, from - 6, 0), 5);
            realm.teleport_to(a, b)?;
            let actor = realm.explorers.get_mut(&a).unwrap();
            // Eight ticks total. A fresh clock gives one point, a stale one five.
            assert_eq!(actor.strike_damage(272, to + 2, 0), 3);
        }
        Ok(())
    }

    #[test]
    fn host_uses_the_attackers_cooldown_when_switching_opponents() -> anyhow::Result<()> {
        let dir = tempfile::tempdir()?;
        let mut realm = Realm::open(dir.path(), "Duel", None)?;
        let [a, b, c] = [[1; 32], [2; 32], [3; 32]];
        for (id, name) in [(a, "One"), (b, "Two"), (c, "Three")] {
            realm.join(id, name.into(), 3)?;
        }
        let layer = realm.layers.get_mut(&Dimension::Overworld).unwrap();
        for x in 0..=4 {
            for y in 109..=114 {
                layer
                    .world
                    .set(x, y, 0, if y == 109 { Block::Stone } else { Block::Air });
            }
        }
        realm
            .online
            .get_mut(&a)
            .unwrap()
            .player
            .relocate([0.5, 110., 0.5]);
        realm.explorers.get_mut(&a).unwrap().pack.items.belt[0] =
            Some(rustcraft_survival::Stack::one(272));
        contact_swing(&mut realm, a, b);
        assert_eq!(realm.explorers[&b].vitals.health, 15);
        realm
            .layers
            .get_mut(&Dimension::Overworld)
            .unwrap()
            .life
            .time += 6;
        contact_swing(&mut realm, a, c);
        assert_eq!(realm.explorers[&c].vitals.health, 18);

        // Cross the boundary both ways. Seven elapsed ticks deal two
        // points and eight deal three, so a one-tick offset changes both.
        let layer = realm.layers.get_mut(&Dimension::Overworld).unwrap();
        layer.life.time += 1 + 7;
        let attacker = realm.explorers.get_mut(&a).unwrap();
        assert_eq!(attacker.strike_damage(272, layer.life.time, 0), 2);
        layer.life.time += 7;
        realm.explorers.get_mut(&b).unwrap().vitals = Default::default();
        contact_swing(&mut realm, a, b);
        assert_eq!(realm.explorers[&b].vitals.health, 17);
        realm.checkpoint().write()?;
        drop(realm);
        let reopened = Realm::open(dir.path(), "Duel", None)?;
        assert_eq!(reopened.explorers[&c].vitals.health, 18);
        assert_eq!(
            reopened.explorers[&a].pack.items.belt[0].unwrap().damage(),
            3
        );
        Ok(())
    }
}
