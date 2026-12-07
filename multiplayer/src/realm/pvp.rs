use super::*;
use glam::Vec3;
use std::collections::BTreeSet;

/// Entry distance into an axis-aligned box along a normalized ray.
fn intersection(origin: Vec3, dir: Vec3, min: Vec3, max: Vec3) -> Option<f32> {
    let (mut start, mut end) = (0f32, 4f32);
    for axis in 0..3 {
        if dir[axis].abs() < 1e-6 {
            if !(min[axis]..=max[axis]).contains(&origin[axis]) {
                return None;
            }
        } else {
            let a = (min[axis] - origin[axis]) / dir[axis];
            let b = (max[axis] - origin[axis]) / dir[axis];
            start = start.max(a.min(b));
            end = end.min(a.max(b));
        }
    }
    (start <= end).then_some(start)
}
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
        if !matches!(player.input.command, Some(Command::Attack))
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
                let min = h.cell.as_vec3();
                intersection(origin, dir, min, min + Vec3::ONE)
            })
            .unwrap_or(4.);
        let nearest = members
            .iter()
            .filter(|&&id| id != source && actors[&id].vitals.health > 0)
            .filter_map(|&id| {
                let feet = Vec3::from(online[&id].player.feet);
                let d = intersection(
                    origin,
                    dir,
                    feet - Vec3::new(0.3, 0., 0.3),
                    feet + Vec3::new(0.3, 1.8, 0.3),
                )?;
                (d < wall).then_some((id, d))
            })
            .min_by(|a, b| a.1.total_cmp(&b.1));
        let Some((target, _)) = nearest else {
            continue;
        };
        let slot = player.player.slot;
        let feet = online[&target].player.feet;
        online.get_mut(&source).unwrap().input.command = None;
        let attacker = actors.get_mut(&source).unwrap();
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
            rustcraft_survival::wear_tool(&mut attacker.pack.items.belt[slot], 1);
            attacker.vitals.exhaust(0.3);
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
