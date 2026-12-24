use super::*;
use rustcraft_voxel::ChunkPos;

mod caravan;
mod groups;
mod regional;
pub(super) use regional::regional_coat;
mod schedule;
mod strays;
use schedule::support;
mod habitat;
mod population;
#[cfg(test)]
mod tests;
use groups::Pack;
pub(super) use population::{Area, Category, distant};

pub(super) fn underground_count(w: &World, [x, y, z]: Cell, roll: u64) -> Option<usize> {
    habitat::select(w.habitat(x, y, z), Category::Underground, false, roll).map(|g| g.count(roll))
}

impl Creature {
    pub fn monster(self) -> bool {
        self.species().population == super::super::species::Population::Monster
    }

    /// The sleep check excludes peaceful mounts and non-aggressive inhabitants.
    pub fn hostile(self) -> bool {
        use Creature::*;
        self.monster()
            && !matches!(
                self,
                Blaze
                    | Ghast
                    | Pigman
                    | MagmaCube
                    | ZombieHorse
                    | ZombieNautilus
                    | CamelHusk
                    | Giant
                    | SulfurCube
            )
    }

    pub(crate) fn max_hp(self) -> u16 {
        self.species().health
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
        } else if matches!(kind, Creature::Slime | Creature::MagmaCube) {
            self.cube_arrival(self.wild_cube(kind, at, self.time.rotate_left(29) ^ self.next_id));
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

    // Visitors and structure residents can arrive inside the ordinary
    // spawn exclusion radius. Their feet alone do not describe the space
    // occupied by someone jumping, climbing, or sitting in a boat.
    pub(super) fn clear_of_travelers(&self, w: &World, mob: Mob, players: &[Point]) -> bool {
        use rustcraft_voxel::machines::PressureBody;
        let body = mob.pressure_body();
        !players.iter().any(|&feet| {
            let feet = w.after_push(feet);
            dist(feet, mob.at) < 1. || body.overlaps(mob.at, PressureBody::Player, feet)
        }) && !self.fleet.views().any(|v| {
            let other = if v.kind.boat() {
                PressureBody::Boat
            } else {
                PressureBody::Cart
            };
            body.overlaps(mob.at, other, v.at)
        })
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

    pub(super) fn spawn_with_fleece(&mut self, pos: Point, kind: Creature, h: u64) {
        if matches!(kind, Creature::Slime | Creature::MagmaCube) {
            self.cube_arrival(self.wild_cube(kind, pos, h));
            return;
        }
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
            } else if y == 25
                && w.generator()
                    .strongholds(w.seed())
                    .any(|[sx, sz]| x == sx && z == sz + 5)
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
