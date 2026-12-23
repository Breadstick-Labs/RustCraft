use super::*;
use rustcraft_voxel::climate::Biome;

// There is no distinct beach biome. Match the dry, sandy fringe of an
// ocean, excluding frozen and rocky shores. Sample climate only, without
// generating neighboring columns to look for the water.
fn beach(w: &World, [x, y, z]: Cell, biome: Biome) -> bool {
    use Biome::*;
    w.generator() == rustcraft_voxel::Generator::Trials
        && y <= 66
        && !matches!(
            biome,
            IcePlains
                | FrozenRiver
                | Taiga
                | HighPeaks
                | ExtremeHills
                | SandstoneBluffs
                | MushroomShore
                | MushroomIsland
                | River
                | Swamp
                | MangroveSwamp
        )
        && [
            (12, 0),
            (-12, 0),
            (0, 12),
            (0, -12),
            (8, 8),
            (8, -8),
            (-8, 8),
            (-8, -8),
        ]
        .into_iter()
        .any(|(dx, dz)| {
            let s = w.surface(x + dx, z + dz);
            matches!(s.biome, Ocean | WarmOcean) && s.height < 62
        })
}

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
                | Self::Husk
                | Self::Stray
                | Self::Bogged
                | Self::Breeze
                | Self::Shulker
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
            Self::Breeze | Self::Shulker => 30,
            Self::HappyGhast => 20,
            Self::Frog => 10,
            Self::Sniffer => 14,
            Self::Turtle => 30,
            Self::Bogged => 16,
            Self::Husk | Self::Stray => 20,
            Self::Horse => 30, // The individual birth trait sets the actual cap.
            Self::Skeleton
            | Self::Zombie
            | Self::Creeper
            | Self::Villager
            | Self::Blaze
            | Self::Pigman => 20,
            Self::Spider | Self::Slime | Self::MagmaCube => 16,
            Self::CaveSpider => 12,
            Self::Cow
            | Self::Mooshroom
            | Self::Pig
            | Self::Squid
            | Self::GlowSquid
            | Self::Bee
            | Self::Ghast => 10,
            Self::Sheep | Self::Wolf | Self::Silverfish => 8,
            Self::Chicken | Self::SnowGolem => 4,
            Self::Cod | Self::Salmon | Self::TropicalFish | Self::Pufferfish => 3,
        }
    }
}
impl Life {
    /// Breaking a host releases its resident even with natural spawning off.
    pub(in crate::life) fn release_silverfish(&mut self, at: Cell) {
        if self.rules.difficulty != crate::Difficulty::Peaceful {
            self.spawn_creature(center(at), Creature::Silverfish);
        }
    }

    pub(crate) fn spawn_creature(&mut self, at: Point, kind: Creature) {
        if kind == Creature::Horse {
            let draw = mix(self.time.rotate_left(29) ^ self.next_id);
            self.wild_horse(at, false, draw);
        } else {
            self.entity(at, Body::Creature(kind), kind.max_hp());
        }
    }

    pub(crate) fn spawn_position(&self, w: &mut World, p: Cell, kind: Creature) -> Option<Point> {
        let feet = terrain::spawn_point(w, p, kind)?;
        self.unoccupied(kind, feet).then_some(feet)
    }

    fn unoccupied(&self, kind: Creature, feet: Point) -> bool {
        self.room_for(Mob::unowned(kind, feet, false))
    }

    pub(super) fn room_for(&self, candidate: Mob) -> bool {
        !self.entities.iter().filter(|e| e.health > 0).any(|e| {
            e.collision_body()
                .is_some_and(|other| candidate.overlaps(other))
        })
    }

    fn local_count(&self, feet: Point, kind: Creature, radius: f32) -> usize {
        self.entities
            .iter()
            .filter(|e| {
                e.health > 0
                    && matches!(e.body, Body::Creature(k) | Body::Young(k) if k==kind)
                    && dist(e.at, feet) < radius * radius
            })
            .count()
    }

    pub(in crate::life) fn spawn_near(&mut self, w: &mut World, players: &[Point]) {
        if self.entities.len() >= 256
            || (!self.rules.spawn_animals && !self.rules.allows_monsters())
        {
            return;
        }
        let n = self.time / 160;
        let feet = players[n as usize % players.len()];
        let [px, y, pz] = cell(feet);
        // Judge cave activity by the observer's elevation. A hillside in
        // the selected column must not turn a surface visit into a cave.
        let cave = y < w.surface(px, pz).height - 5;
        let h = mix(w.seed().wrapping_add(n.wrapping_mul(6364136223846793005)));
        // Most natural ground is unsuitable for farm stock. Try a few
        // independent sites, admitting at most one group per turn.
        let attempts = if !cave && !self.night() && self.rules.spawn_animals {
            3
        } else {
            1
        };
        let resident_count = self.entities.len();
        for attempt in 0..attempts {
            let draw = if attempt == 0 { h } else { mix(h ^ attempt) };
            let dx = 7 + ((draw >> 12) % 7) as i32;
            let dz = 6 + ((draw >> 16) % 6) as i32;
            let x = px + if draw & 1 == 0 { dx } else { -dx };
            let z = pz + if draw & 2 == 0 { dz } else { -dz };
            self.spawn_local(w, [x, y, z], draw, cave);
            if self.entities.len() > resident_count {
                break;
            }
        }
        // A separate draw keeps the farm, cave and dungeon sequences stable.
        if attempts == 3 && self.entities.len() <= 254 && mix(h ^ 0xb6b0_02eb) % 46 < 5 {
            self.horse_herd(w, feet, h);
        }
        self.underground_school(w, players, feet, h);
        if !cave {
            self.spawn_school(w, feet, h);
        }
        // Cadence is per round of explorers. A global every-third check
        // would always select the first member of a party of three.
        let round = n / players.len() as u64;
        if round.is_multiple_of(3) && (cave || y <= 48) && self.entities.len() < 256 {
            self.spawn_from_cage(w, feet, h);
        }
    }

    pub(super) fn spawn_local(&mut self, w: &mut World, [x, height, z]: Cell, h: u64, cave: bool) {
        let choice = if cave {
            self.cave_candidate(w, x, height, z, h)
        } else {
            self.surface_candidate(w, x, z, h)
        };
        if let Some((kind, pos)) = choice
            && self.local_count(pos, kind, 32.) < 3
        {
            if kind == Creature::Turtle {
                self.turtle_group(w, pos, h);
                return;
            }
            if kind == Creature::Frog {
                let room = 5usize.saturating_sub(self.local_count(pos, kind, 32.));
                let group = (2 + (mix(h) % 4) as usize).min(room);
                for (dx, dz) in [(0, 0), (1, 0), (0, 1), (-1, 0), (0, -1)]
                    .into_iter()
                    .take(group)
                {
                    if self.entities.len() >= 256 {
                        break;
                    }
                    let pos = if (dx, dz) == (0, 0) {
                        pos
                    } else if let Some((Creature::Frog, feet)) =
                        self.surface_candidate(w, x + dx, z + dz, h)
                    {
                        feet
                    } else {
                        continue;
                    };
                    self.spawn_creature(pos, kind);
                    self.entities.last_mut().unwrap().fleece = frogs::variant(w, pos);
                }
                return;
            }
            if kind == Creature::Zombie
                && recovery::natural(h)
                && w.light_at(cell(pos), (self.daylight() * 15.).round() as u8) == 0
            {
                let mob = recovery::infected(pos, h);
                if self.spawn_room(w, mob) {
                    self.spawn_hatchling(w, mob, h);
                }
                return;
            }
            self.spawn_with_fleece(pos, kind, h);
            if kind == Creature::Villager {
                villagers::arrival(w, self.entities.last_mut().unwrap(), true);
            }
        }
    }

    fn turtle_group(&mut self, w: &mut World, pos: Point, h: u64) {
        use Creature::Turtle;
        let limit = (2 + (mix(h) % 4) as usize)
            .min(5usize.saturating_sub(self.local_count(pos, Turtle, 32.)))
            .min(256usize.saturating_sub(self.entities.len()));
        if limit < 2 {
            return;
        }
        // Adults are 1.2 blocks across. Reserve disjoint sites before
        // admitting any member, even if one of the rolls yields a baby.
        let [x, _, z] = cell(pos);
        let mut sites = Vec::with_capacity(limit);
        for (dx, dz) in [
            (0, 0),
            (2, 0),
            (0, 2),
            (-2, 0),
            (0, -2),
            (2, 2),
            (-2, -2),
            (2, -2),
            (-2, 2),
        ] {
            let feet = if (dx, dz) == (0, 0) {
                pos
            } else if let Some((Turtle, feet)) = self.surface_candidate(w, x + dx, z + dz, h) {
                feet
            } else {
                continue;
            };
            if self.spawn_room(w, Mob::unowned(Turtle, feet, false)) {
                sites.push(feet);
                if sites.len() == limit {
                    break;
                }
            }
        }
        if sites.len() >= 2 {
            for feet in sites {
                let body = if mix(h ^ self.next_id.rotate_left(23)).is_multiple_of(20) {
                    Body::Young(Turtle)
                } else {
                    Body::Creature(Turtle)
                };
                self.entity(feet, body, Turtle.max_hp());
            }
        }
    }

    pub(super) fn spawn_with_fleece(&mut self, pos: Point, kind: Creature, h: u64) {
        self.spawn_creature(pos, kind);
        if kind == Creature::Sheep {
            let draw = mix(h ^ self.next_id.rotate_left(19)) % 1000;
            self.entities.last_mut().unwrap().fleece = match draw {
                0..=49 => 15,
                50..=99 => 7,
                100..=149 => 8,
                150..=179 => 12,
                180 => 6,
                _ => 0,
            };
        }
    }

    fn cave_candidate(
        &self,
        w: &mut World,
        x: i32,
        y: i32,
        z: i32,
        h: u64,
    ) -> Option<(Creature, Point)> {
        if !self.rules.allows_monsters() {
            return None;
        }
        let slime =
            mix((x.div_euclid(16) as u64) ^ w.seed() ^ (z.div_euclid(16) as u64).rotate_left(17))
                .is_multiple_of(10);
        ((y - 4).max(w.min_y() + 2)..=(y + 4).min(w.max_y() - 3)).find_map(|level| {
            let p = [x, level, z];
            if at(w, p) != Block::Air {
                return None;
            }
            let kind = if level < 40 && slime {
                Creature::Slime
            } else {
                hostile_kind(h)
            };
            let pos = self.spawn_position(w, p, kind)?;
            (kind == Creature::Slime || !self.illuminated(w, p)).then_some((kind, pos))
        })
    }

    fn surface_candidate(
        &self,
        w: &mut World,
        x: i32,
        z: i32,
        h: u64,
    ) -> Option<(Creature, Point)> {
        use Creature::*;
        // A whole water column permits a squid to change depth. A shallow
        // pool or a farm irrigation channel is not an aquatic habitat.
        if self.rules.spawn_animals
            && h.is_multiple_of(3)
            && let Some(y) = (43..=62)
                .rev()
                .find(|&y| (y - 1..=y + 1).all(|level| w.get(x, level, z) == Block::Water))
        {
            let pos = [x as f32 + 0.5, y as f32, z as f32 + 0.5];
            return self.unoccupied(Squid, pos).then_some((Squid, pos));
        }
        // Don't descend into a cave under water, or select a tree crown.
        // Natural ground is near the generator's surface even under grass,
        // flowers and light snow.
        let s = w.surface(x, z);
        let floor = ((s.height - 5).max(w.min_y() + 1)..=(s.height + 8).min(w.max_y() - 2))
            .rev()
            .find(|&level| {
                let b = w.get(x, level, z);
                b.is_fluid() || (b.is_solid() && b.launch_id() != 18 && b.launch_id() != 17)
            })?;
        let support = w.get(x, floor, z);
        let p = [x, floor + 1, z];
        let kind = if matches!(s.biome, Biome::MushroomIsland | Biome::MushroomShore) {
            if support != Block::Mycelium {
                return None;
            }
            Mooshroom
        } else if support == Block::Gravel
            && (-6..=6).any(|dx| {
                (1..=4).any(|dy| matches!(w.get(x + dx, floor + dy, z).launch_id(), 5 | 102))
            })
        {
            Villager
        } else if self.night() {
            hostile_kind(h)
        } else if self.rules.spawn_animals
            && incubation::sand(support)
            && beach(w, p, s.biome)
            && at(w, p) == Block::Air
        {
            Turtle
        } else if w.generator().is_overworld()
            && matches!(support, Block::Grass | Block::Mud)
            && (s.biome == Biome::MangroveSwamp || s.biome == Biome::Swamp && h.is_multiple_of(5))
        {
            Frog
        } else {
            if support != Block::Grass {
                return None;
            }
            if matches!(s.biome, Biome::Forest | Biome::BirchGrove | Biome::Taiga)
                && h.is_multiple_of(7)
            {
                Wolf
            } else {
                // Avoid coupling a farm species to the rotating player index.
                [Sheep, Cow, Pig, Chicken][(mix(h) % 4) as usize]
            }
        };
        if kind.monster() {
            if !self.rules.allows_monsters() || self.illuminated(w, p) {
                return None;
            }
        } else if !self.rules.spawn_animals
            || (kind != Villager && w.light_at(p, (self.daylight() * 15.).round() as u8) < 9)
        {
            return None;
        }
        self.spawn_position(w, p, kind).map(|at| (kind, at))
    }

    /// One successful cage per scan. A blocked side or a full room
    /// shouldn't prevent another valid adjacent cell or nearby cage.
    pub(in crate::life) fn spawn_from_cage(&mut self, w: &mut World, feet: Point, h: u64) {
        if !self.rules.allows_monsters() {
            return;
        }
        let [px, py, pz] = cell(feet);
        let nether = w.generator().is_nether();
        let sky = if nether {
            0
        } else {
            (self.daylight() * 15.).round() as u8
        };
        let mut cages = Vec::new();
        for x in px - 12..=px + 12 {
            for z in pz - 12..=pz + 12 {
                for y in (py - 6).max(w.min_y() + 1)..=(py + 6).min(w.max_y() - 3) {
                    if w.get(x, y, z) == Block::Spawner {
                        cages.push([x, y, z]);
                    }
                }
            }
        }
        cages.sort_by(|&a, &b| dist(center(a), feet).total_cmp(&dist(center(b), feet)));
        for [x, y, z] in cages {
            let kind = if nether {
                Creature::Blaze
            } else if rustcraft_voxel::strongholds(w.seed())
                .iter()
                .any(|[sx, sz]| x == *sx && y == 25 && z == *sz + 5)
            {
                Creature::Silverfish
            } else if (z - 4..=z + 4).any(|dz| w.get(x, y + 1, dz) == Block::Cobweb) {
                Creature::CaveSpider
            } else if h & 1 == 0 {
                Creature::Zombie
            } else {
                Creature::Skeleton
            };
            // Lava near the chamber permits these two species. A
            // torch at the cage still suppresses both.
            let light = if matches!(kind, Creature::Blaze | Creature::Silverfish) {
                11
            } else {
                7
            };
            if w.light_at([x, y + 1, z], sky) > light
                || self.local_count(center([x, y, z]), kind, 16.) >= 4
            {
                continue;
            }
            for [dx, dz] in [
                [1, 0],
                [-1, 0],
                [0, 1],
                [0, -1],
                [1, 1],
                [-1, 1],
                [1, -1],
                [-1, -1],
                [0, 2],
                [0, -2],
                [2, 0],
                [-2, 0],
            ] {
                let p = [x + dx, y, z + dz];
                if let Some(pos) = self.spawn_position(w, p, kind)
                    && dist(feet, pos) > 2.25
                    && (dx.abs() < 2 && dz.abs() < 2
                        || w.get(x + dx / 2, y, z + dz / 2) == Block::Air)
                    && w.light_at(p, sky) <= light
                {
                    self.spawn_creature(pos, kind);
                    return;
                }
            }
        }
    }

    pub(in crate::life) fn construct_golem(&mut self, w: &mut World, p: Cell) {
        let [x, y, z] = p;
        if y >= w.min_y() + 2
            && at(w, [x, y - 1, z]) == Block::Snow
            && at(w, [x, y - 2, z]) == Block::Snow
        {
            for yy in y - 2..=y {
                self.change(w, [x, yy, z], Block::Air);
            }
            self.spawn_creature(
                [x as f32 + 0.5, (y - 2) as f32, z as f32 + 0.5],
                Creature::SnowGolem,
            );
        }
    }
}

fn hostile_kind(h: u64) -> Creature {
    use Creature::*;
    [Zombie, Skeleton, Creeper, Spider, Enderman][(h % 5) as usize]
}
