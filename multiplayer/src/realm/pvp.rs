use super::*;
use rustcraft_survival::life::combat::contact;
use std::collections::BTreeSet;

pub(super) fn melee(
    online: &mut BTreeMap<Id, Connected>,
    actors: &mut BTreeMap<Id, Explorer>,
    members: &BTreeSet<Id>,
    layer: &mut Layer,
) {
    let active: Vec<_> = members
        .iter()
        .filter(|id| actors[*id].vitals.health > 0)
        .map(|id| (actors[id].owner, online[id].player.feet))
        .collect();
    for (owner, damage) in layer.life.hit_arrows(&mut layer.world, &active) {
        if let Some(id) = members.iter().find(|id| actors[*id].owner == owner) {
            layer.life.hit_player(
                actors.get_mut(id).unwrap(),
                online[id].player.feet,
                damage,
                true,
            );
        }
    }
    for &source in members {
        let player = &online[&source];
        let actor = &actors[&source];
        let attack = matches!(player.input.command, Some(Command::Attack));
        if !(attack || matches!(player.input.edit, Some(Edit::Mine(_))))
            || actor.vitals.health == 0
            || !matches!(actor.station, Station::Closed)
        {
            continue;
        }
        let origin = player.player.eye();
        let dir = player.player.forward();
        let wall = player
            .player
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
        input.edit = None;
        if !attack {
            continue;
        }
        input.command = None;
        let attacker = actors.get_mut(&source).unwrap();
        attacker.swing = 6;
        let held = attacker.pack.items.belt[slot];
        let base: u8 = match held.map(|s| s.id) {
            Some(268 | 283) => 4,
            Some(272) => 5,
            Some(267) => 6,
            Some(276) => 7,
            _ => 1,
        };
        let mut damage = base
            .saturating_add(attacker.gear.strength())
            .saturating_add(held.map_or(0, |s| s.spells().level(16)));
        if attacker
            .gear
            .active(rustcraft_survival::alchemy::Effect::Weakness)
            .is_some()
        {
            damage = damage.saturating_sub(2);
        }
        damage = attacker.melee_damage(damage);
        if attacker.mode != rustcraft_survival::progress::Mode::Creative {
            rustcraft_survival::wear_tool(
                &mut attacker.pack.items.belt[slot],
                held.map_or(0, |s| rustcraft_survival::contact_wear(s.id, false)),
            );
            attacker.vitals.exhaust(0.1);
        }
        let defender = actors.get_mut(&target).unwrap();
        let health = defender.vitals.health;
        layer.life.hit_player(defender, feet, damage, false);
        if defender.vitals.health < health {
            let knock = 0.4 + f32::from(held.map_or(0, |s| s.spells().level(19)));
            online
                .get_mut(&target)
                .unwrap()
                .player
                .knockback(&mut layer.world, dir * knock);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rustcraft_voxel::Block;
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
}
