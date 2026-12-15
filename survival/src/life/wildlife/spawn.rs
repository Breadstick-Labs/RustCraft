use super::*;
use rustcraft_voxel::climate::Biome;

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
    pub(crate) fn max_hp(self) -> u8 {
        match self {
            Self::Enderman => 40,
            Self::Skeleton
            | Self::Zombie
            | Self::Creeper
            | Self::Villager
            | Self::Blaze
            | Self::Pigman => 20,
            Self::Spider | Self::Slime | Self::MagmaCube => 16,
            Self::CaveSpider => 12,
            Self::Cow | Self::Mooshroom | Self::Pig | Self::Squid | Self::Ghast => 10,
            Self::Sheep | Self::Wolf | Self::Silverfish => 8,
            Self::Chicken | Self::SnowGolem => 4,
        }
    }
}
impl Life {
    pub(crate) fn spawn_creature(&mut self, at: Point, kind: Creature) {
        self.entity(at, Body::Creature(kind), kind.max_hp());
    }

    pub(in crate::life) fn spawn_local(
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
        let s = w.surface(x, z);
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
                } else if matches!(s.biome, Biome::Forest | Biome::BirchGrove | Biome::Taiga)
                    && h.is_multiple_of(7)
                {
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
                    matches!(e.body, Body::Creature(k) if k == kind)
                        && dist(e.at, center(p)) < 1024.
                })
                .count();
            let enabled = if kind.monster() {
                self.rules.allows_monsters()
            } else {
                self.rules.spawn_animals
            };
            if enabled && close < 3 && (!kind.hostile() || !self.illuminated(w, p)) {
                self.spawn_creature(center(p), kind);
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
                                    matches!(e.body, Body::Creature(k) if k == kind)
                                        && dist(e.at, center(sp)) < 256.
                                })
                                .count()
                                < 4
                        {
                            self.spawn_creature(center(p), kind);
                        }
                        return;
                    }
                }
            }
        }
    }

    pub(in crate::life) fn construct_golem(&mut self, w: &mut World, p: Cell) {
        let [x, y, z] = p;
        if y >= 2 && at(w, [x, y - 1, z]) == Block::Snow && at(w, [x, y - 2, z]) == Block::Snow {
            for yy in y - 2..=y {
                self.change(w, [x, yy, z], Block::Air);
            }
            self.spawn_creature(center([x, y - 2, z]), Creature::SnowGolem);
        }
    }
}
