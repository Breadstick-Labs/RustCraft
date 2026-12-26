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
            .filter(|&&id| id != source && actors[&id].vitals.health > 0)
            .filter_map(|&id| {
                let d = contact(
                    origin.to_array(),
                    dir.to_array(),
                    online[&id].player.feet,
                    0.4,
                    1.9,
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
        let feet = online[&target].player.feet;
        let input = &mut online.get_mut(&source).unwrap().input;
        // A peer intercepts the mine or attack before act_from can
        // cancel the serving, including on the final bite.
        actors.get_mut(&source).unwrap().interrupt_meal();
        input.edit = None;
        if !attack {
            continue;
        }
        input.command = None;
        let attacker = actors.get_mut(&source).unwrap();
        attacker.swing = 6;
        let held = attacker.pack.items.belt[slot];
        let damage = attacker.strike_damage(
            held.map_or(0, |s| s.id),
            // This pass precedes tick_players, which advances time before
            // the creature/air attack pass for the same simulation step.
            layer.life.time.wrapping_add(1),
            held.map_or(0, |s| s.spells().level(16)),
        );
        let defender = actors.get_mut(&target).unwrap();
        let health = defender.vitals.health;
        let push = defender.gear.knockback_scale();
        if !layer.life.hit_player(defender, feet, damage, false) {
            continue;
        }
        if defender.vitals.health < health {
            let knock = 0.4 + f32::from(held.map_or(0, |s| s.spells().level(19)));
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
        for (pvp, guard, expected) in [(false, false, 20), (true, true, 20), (true, false, 13)] {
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
                realm.explorers.get_mut(&b).unwrap().pack.items.belt[0] = Some(Stack::one(SHIELD));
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
                if guard {
                    assert_eq!(realm.explorers[&b].pack.items.belt[0].unwrap().meta, 8);
                }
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

    #[test]
    fn refused_melee_does_not_spend_the_last_use_but_armor_can_absorb_a_real_hit()
    -> anyhow::Result<()> {
        use rustcraft_survival::{Stack, progress::Mode};
        let dir = tempfile::tempdir()?;
        let mut realm = Realm::open(dir.path(), "Wear", None)?;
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
        let swing = |realm: &mut Realm| contact_swing(realm, a, b);
        let last = Stack {
            meta: 249,
            ..Stack::one(292)
        };
        let two = Stack { meta: 248, ..last };
        realm.explorers.get_mut(&a).unwrap().pack.items.belt[0] = Some(two);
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
