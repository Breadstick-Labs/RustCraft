use super::*;
use crate::environment::mix;
use rustcraft_voxel::climate::{self, Biome};

impl Creature {
    pub fn monster(self) -> bool {
        self.hostile()
            || matches!(
                self,
                Self::Blaze | Self::Ghast | Self::Pigman | Self::MagmaCube
            )
    }
    pub fn hostile(self) -> bool {
        matches!(
            self,
            Self::Zombie
                | Self::Skeleton
                | Self::Spider
                | Self::CaveSpider
                | Self::Creeper
                | Self::Silverfish
                | Self::Slime
                | Self::Enderman
        )
    }
    fn max_hp(self) -> u8 {
        match self {
            Self::Enderman => 40,
            Self::Skeleton | Self::Zombie | Self::Creeper | Self::Villager => 20,
            Self::Spider => 16,
            Self::Chicken | Self::SnowGolem => 4,
            _ => 10,
        }
    }
}
impl Life {
    pub(super) fn spawn_local(
        &mut self,
        w: &mut World,
        feet: Point,
        x: i32,
        z: i32,
        h: u64,
        n: u64,
    ) {
        if self.entities.len() >= 256 {
            return;
        }
        let s = climate::surface(w.seed(), x.into(), z.into());
        let y_at = feet[1].floor() as i32;
        let in_cave = y_at < s.height - 5;
        let water = (43..=62).rev().find(|&y| at(w, [x, y, z]) == Block::Water);
        let candidate = if let Some(y) = water
            && !in_cave
            && h.is_multiple_of(3)
        {
            Some((Creature::Squid, [x, y, z]))
        } else if in_cave {
            ((y_at - 4).max(2)..=(y_at + 4).min(125))
                .find(|&y| {
                    at(w, [x, y, z]) == Block::Air
                        && at(w, [x, y + 1, z]) == Block::Air
                        && at(w, [x, y - 1, z]).is_solid()
                })
                .map(|y| {
                    let kind = if y < 40
                        && mix((x.div_euclid(16) as u64)
                            ^ w.seed()
                            ^ (z.div_euclid(16) as u64).rotate_left(17))
                        .is_multiple_of(10)
                    {
                        Creature::Slime
                    } else {
                        [
                            Creature::Zombie,
                            Creature::Spider,
                            Creature::Skeleton,
                            Creature::Creeper,
                            Creature::Enderman,
                        ][(h % 5) as usize]
                    };
                    (kind, [x, y, z])
                })
        } else {
            ground(w, x, z).map(|y| {
                let kind = if matches!(s.biome, Biome::MushroomIsland | Biome::MushroomShore) {
                    Creature::Mooshroom
                } else if at(w, [x, y - 1, z]) == Block::Gravel
                    && (-6..=6).any(|dx| {
                        matches!(at(w, [x + dx, y + 2, z]), Block::Planks | Block::GlassPane)
                    })
                {
                    Creature::Villager
                } else if self.night() {
                    [
                        Creature::Zombie,
                        Creature::Skeleton,
                        Creature::Creeper,
                        Creature::Spider,
                        Creature::Enderman,
                    ][(h % 5) as usize]
                } else if matches!(s.biome, Biome::Forest | Biome::Taiga) && h.is_multiple_of(7) {
                    Creature::Wolf
                } else {
                    [
                        Creature::Sheep,
                        Creature::Cow,
                        Creature::Pig,
                        Creature::Chicken,
                    ][(n % 4) as usize]
                };
                (kind, [x, y, z])
            })
        };
        if let Some((kind, p)) = candidate {
            let close = self
                .entities
                .iter()
                .filter(|e| {
                    matches!(e.body,Body::Creature(k) if k==kind) && dist(e.at, center(p)) < 1024.
                })
                .count();
            let enabled = if kind.monster() {
                self.rules.allows_monsters()
            } else {
                self.rules.spawn_animals
            };
            if enabled && close < 3 && (!kind.hostile() || !self.illuminated(w, p)) {
                self.entity(center(p), Body::Creature(kind), kind.max_hp());
            }
        }
        // Only reachable spawners around an active explorer are simulated.
        if self.rules.allows_monsters() && n.is_multiple_of(3) && in_cave {
            let [px, py, pz] = cell(feet);
            for sx in px - 12..=px + 12 {
                for sz in pz - 12..=pz + 12 {
                    for sy in (py - 6).max(1)..=(py + 6).min(125) {
                        let sp = [sx, sy, sz];
                        if at(w, sp) != Block::Spawner
                            || self.illuminated(w, [sp[0], sp[1] + 1, sp[2]])
                        {
                            continue;
                        }
                        let kind = if rustcraft_voxel::strongholds(w.seed())
                            .iter()
                            .any(|[x, z]| (sx - x).abs() < 8 && (sz - z).abs() < 12)
                        {
                            Creature::Silverfish
                        } else if (sz - 4..=sz + 4).any(|z| at(w, [sx, sy + 1, z]) == Block::Cobweb)
                        {
                            Creature::CaveSpider
                        } else if h & 1 == 0 {
                            Creature::Zombie
                        } else {
                            Creature::Skeleton
                        };
                        let p = [sx + 1, sy, sz];
                        if at(w, p) == Block::Air
                            && self
                                .entities
                                .iter()
                                .filter(|e| {
                                    matches!(e.body,Body::Creature(k) if k==kind)
                                        && dist(e.at, center(sp)) < 256.
                                })
                                .count()
                                < 4
                        {
                            self.entity(center(p), Body::Creature(kind), kind.max_hp());
                        }
                        return;
                    }
                }
            }
        }
    }

    pub(super) fn construct_golem(&mut self, w: &mut World, p: Cell) {
        let [x, y, z] = p;
        if y >= 2 && at(w, [x, y - 1, z]) == Block::Snow && at(w, [x, y - 2, z]) == Block::Snow {
            for yy in y - 2..=y {
                self.change(w, [x, yy, z], Block::Air);
            }
            self.entity(
                center([x, y - 2, z]),
                Body::Creature(Creature::SnowGolem),
                4,
            );
        }
    }
    pub(super) fn wildlife_step(&mut self, w: &mut World, players: &[Point]) {
        let mut shoots = Vec::new();
        let creepers: Vec<_> = self
            .entities
            .iter()
            .filter(|e| matches!(e.body, Body::Creature(Creature::Creeper)) && e.health > 0)
            .map(|e| (e.id, e.at))
            .collect();
        let mut arrow_hits = vec![];
        let mut hits = Vec::new();
        let mut snows = Vec::new();
        let now = self.time;
        let enemies: Vec<_> = self
            .entities
            .iter()
            .filter(|e| matches!(e.body,Body::Creature(k)if k.hostile()))
            .map(|e| (e.id, e.at))
            .collect();
        for e in &mut self.entities {
            let Some(&near) = players
                .iter()
                .min_by(|a, b| dist(**a, e.at).total_cmp(&dist(**b, e.at)))
            else {
                continue;
            };
            if dist(e.at, near) > 64. * 64. {
                continue;
            }
            match e.body {
                Body::Creature(Creature::Squid) => {
                    let q = cell(e.at);
                    if at(w, q).is_fluid() {
                        e.at[1] += (62. - e.at[1]).min(0.18);
                    } else if now.is_multiple_of(20) {
                        e.health = e.health.saturating_sub(1);
                    }
                }
                Body::Creature(Creature::Skeleton)
                    if now.is_multiple_of(50) && dist(e.at, near) < 225. =>
                {
                    let origin = [e.at[0], e.at[1] + 1.45, e.at[2]];
                    let delta = [
                        near[0] - origin[0],
                        near[1] + 0.85 - origin[1],
                        near[2] - origin[2],
                    ];
                    let len = delta.iter().map(|d| d * d).sum::<f32>().sqrt().max(0.1);
                    shoots.push((origin, delta.map(|d| d / len * 0.55), true));
                }
                Body::Missile {
                    mut velocity,
                    arrow,
                } => {
                    for (v, d) in e.at.iter_mut().zip(velocity) {
                        *v += d
                    }
                    velocity[1] -= 0.008;
                    e.body = Body::Missile { velocity, arrow };
                    if arrow
                        && !at(w, cell(e.at)).is_solid()
                        && let Some((id, _)) = creepers
                            .iter()
                            .find(|(_, p)| dist([p[0], p[1] + 0.85, p[2]], e.at) < 0.55)
                    {
                        arrow_hits.push(*id);
                        e.health = 0;
                    }
                    if !arrow
                        && let Some((id, _)) = enemies.iter().find(|(_, p)| dist(*p, e.at) < 1.6)
                    {
                        hits.push(*id);
                        e.health = 0;
                    }
                    if at(w, cell(e.at)).is_solid() || e.age > 100 {
                        e.health = 0
                    }
                }
                Body::Creature(Creature::SnowGolem) | Body::Creature(Creature::Wolf) => {
                    let golem = matches!(e.body, Body::Creature(Creature::SnowGolem));
                    let tamed = self.environment.owner.contains_key(&e.id);
                    if !golem && (!tamed || self.environment.sitting.contains(&e.id)) {
                        continue;
                    }
                    if golem && now.is_multiple_of(20) {
                        snows.push(cell(e.at));
                    }
                    if let Some(&(id, pos)) = enemies
                        .iter()
                        .min_by(|a, b| dist(e.at, a.1).total_cmp(&dist(e.at, b.1)))
                    {
                        let r = dist(e.at, pos);
                        if golem && r < 144. && now.is_multiple_of(35) {
                            let origin = [e.at[0], e.at[1] + 1.5, e.at[2]];
                            let target = [pos[0], pos[1] + 0.8, pos[2]];
                            let len = dist(origin, target).sqrt().max(0.1);
                            shoots.push((
                                origin,
                                std::array::from_fn(|i| (target[i] - origin[i]) / len * 0.5),
                                false,
                            ));
                        } else if tamed && r < 4. && now.is_multiple_of(20) {
                            hits.push(id);
                        }
                    }
                }
                Body::Creature(Creature::Enderman) if now.is_multiple_of(160) => {
                    let r = mix(now ^ e.id);
                    let x = e.at[0].floor() as i32 + (r % 13) as i32 - 6;
                    let z = e.at[2].floor() as i32 + ((r >> 16) % 13) as i32 - 6;
                    if let Some(y) = ground(w, x, z) {
                        e.at = center([x, y, z]);
                    }
                }
                _ => {}
            }
        }
        for (pos, velocity, arrow) in shoots {
            self.entity(pos, Body::Missile { velocity, arrow }, 1);
        }
        for id in arrow_hits {
            if let Some(creeper) = self
                .entities
                .iter_mut()
                .find(|e| e.id == id && e.health > 0)
            {
                creeper.health = creeper.health.saturating_sub(4);
                if creeper.health == 0 {
                    let p = creeper.at;
                    let disc = 2256 + (mix(w.seed() ^ now ^ id) % 11) as u16;
                    self.drop_stack(p, Stack::one(disc));
                }
            }
        }
        for id in hits {
            if let Some(e) = self.entities.iter_mut().find(|e| e.id == id) {
                e.health = e.health.saturating_sub(2);
            }
        }
        for p in snows {
            if at(w, p) == Block::Air && at(w, [p[0], p[1] - 1, p[2]]).is_solid() {
                self.change(w, p, Block::SnowLayer);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn aim(x: f32) -> Aim {
        Aim {
            feet: [x, 100., 0.],
            direction: [0., 0., -1.],
            slot: 0,
            hit: None,
            can_place: false,
        }
    }

    #[test]
    fn breeding_and_hostile_loot_are_reachable_through_actor_commands() {
        let mut life = Life::default();
        let mut a = Explorer::default();
        let mut w = World::new(39);
        for x in [0., 2.] {
            life.entity([x, 101., -2.], Body::Creature(Creature::Cow), 10);
        }
        a.pack.items.belt[0] = Some(Stack {
            id: 296,
            meta: 0,
            count: 2,
        });
        for x in [0., 2.] {
            life.act(&mut w, &mut a, aim(x), false, Some(Command::Use));
        }
        assert!(
            life.entities
                .iter()
                .any(|e| matches!(e.body, Body::Young(Creature::Cow)))
        );
        assert!(a.pack.items.belt[0].is_none());
        life.entity([5., 101., -2.], Body::Creature(Creature::Enderman), 1);
        life.act(&mut w, &mut a, aim(5.), false, Some(Command::Attack));
        assert!(
            life.entities
                .iter()
                .any(|e| matches!(e.body,Body::Drop(s) if s.id==368))
        );
    }

    #[test]
    fn only_the_wolfs_owner_can_change_its_sitting_state() {
        let mut life = Life::default();
        let mut w = World::new(9);
        let mut a = Explorer::default();
        life.entity([0., 101., -2.], Body::Creature(Creature::Wolf), 10);
        let id = life.entities[0].id;
        while !mix(life.time ^ id).is_multiple_of(3) {
            life.time += 1;
        }
        a.pack.items.belt[0] = Some(Stack::one(352));
        life.act(&mut w, &mut a, aim(0.), false, Some(Command::Use));
        assert_eq!(life.environment.owner.get(&id), Some(&a.owner));
        life.act(&mut w, &mut a, aim(0.), false, Some(Command::Use));
        assert!(life.environment.sitting.contains(&id));
        life.act(
            &mut w,
            &mut Explorer::default(),
            aim(0.),
            false,
            Some(Command::Use),
        );
        assert!(life.environment.sitting.contains(&id));
        life.act(&mut w, &mut a, aim(0.), false, Some(Command::Use));
        assert!(!life.environment.sitting.contains(&id));
    }
}
