use super::*;
use rustcraft_voxel::ChunkPos;

mod caravan;
mod constructs;
mod groups;
mod regional;
pub(super) use regional::regional_coat;
mod schedule;
mod strays;
use schedule::support;
mod habitat;
mod monument;
mod population;
#[cfg(test)]
mod tests;
use groups::Pack;
pub(super) use groups::{open_water, soil};
pub(super) use monument::guardian_water;
pub(super) use population::{Area, Category, distant, ready};

pub(super) fn underground_count(w: &World, [x, y, z]: Cell, roll: u64) -> Option<usize> {
    if monument::overrides(w, [x, y, z], Category::Underground) {
        return None;
    }
    habitat::select(w.habitat(x, y, z), Category::Underground, false, roll).map(|g| g.count(roll))
}

fn fox_find(draw: u64) -> Option<Stack> {
    Some(Stack::one(match draw % 100 {
        0 => 388,       // emerald
        1..=3 => 344,   // egg
        4..=5 => 586,   // rabbit's foot
        6..=7 => 415,   // rabbit hide
        8..=11 => 296,  // wheat
        12..=15 => 334, // leather
        16..=19 => 288, // feather
        _ => return None,
    }))
}

impl Creature {
    pub fn monster(self) -> bool {
        self.species().population == super::super::species::Population::Monster
    }

    /// The spawn population also contains residents that survive a switch
    /// to Peaceful. Use the same distinction for existing and new bodies.
    pub(super) fn allowed_in_peaceful(self) -> bool {
        use Creature::*;
        !self.monster()
            || matches!(
                self,
                Piglin | SulfurCube | Shulker | ZombieNautilus | ZombieHorse | CamelHusk
            )
    }

    /// Residents that always prevent nearby sleep, even without a target.
    /// Zombified piglins depend on the identity of the sleeper.
    pub fn hostile(self) -> bool {
        use Creature::*;
        self.monster()
            && !matches!(
                self,
                CamelHusk
                    | Ghast
                    | Hoglin
                    | MagmaCube
                    | Phantom
                    | Pigman
                    | Shulker
                    | Slime
                    | SulfurCube
                    | ZombieHorse
                    | ZombieNautilus
            )
    }

    pub(crate) fn max_hp(self) -> u16 {
        self.species().health
    }
}
impl Life {
    pub(super) fn difficulty_allows(&self, kind: Creature) -> bool {
        self.rules.difficulty != Difficulty::Peaceful || kind.allowed_in_peaceful()
    }

    // A category turn can draw a peaceful resident from a monster table.
    // The server switch still controls the whole table, even in Peaceful.
    pub(super) fn monster_enabled(&self, kind: Creature) -> bool {
        self.rules.spawn_monsters && self.difficulty_allows(kind)
    }

    /// Breaking a host releases its resident even with natural spawning off.
    pub(in crate::life) fn release_silverfish(&mut self, at: Cell) {
        if self.rules.difficulty != crate::Difficulty::Peaceful {
            self.spawn_creature(center(at), Creature::Silverfish);
        }
    }

    pub(crate) fn spawn_creature(&mut self, at: Point, kind: Creature) {
        self.spawn_with_roll(at, kind, self.time.rotate_left(29) ^ self.next_id);
    }

    fn spawn_with_roll(&mut self, at: Point, kind: Creature, roll: u64) {
        if kind == Creature::Horse {
            let draw = mix(self.time.rotate_left(29) ^ self.next_id);
            self.wild_horse(at, false, draw);
        } else if kind.inherits_horse_traits() {
            // Wild pack animals vary in health. Their speed and jump start
            // at fixed values until breeding passes on the parents' traits.
            let animal = horses::Horse::with_stock_movement(horses::Traits::wild_health(roll));
            self.equine_arrival(at, Body::Creature(kind), Form::Natural, animal);
        } else if matches!(kind, Creature::Slime | Creature::MagmaCube) {
            self.cube_arrival(self.wild_cube(kind, at, roll));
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

    pub(super) fn spawn_regional(
        &mut self,
        pos: Point,
        kind: Creature,
        h: u64,
        region: rustcraft_voxel::climate::Habitat,
    ) {
        self.spawn_with_roll(pos, kind, h);
        if kind == Creature::Panda {
            self.families.wild_panda(
                self.entities.last_mut().unwrap(),
                mix(h ^ self.next_id.rotate_left(19)),
            );
        } else if kind == Creature::Fox
            && let Some(item) = fox_find(mix(h ^ self.next_id.rotate_left(19)))
        {
            self.families.carried.insert(self.next_id, item);
        }
        if kind == Creature::Sheep {
            let draw = mix(h ^ self.next_id.rotate_left(19));
            self.entities
                .last_mut()
                .unwrap()
                .paint(regional::wool(region, draw));
        }
    }

    pub(super) fn hatch_adult(
        &mut self,
        w: &World,
        pos: Point,
        kind: Creature,
        roll: u64,
        region: rustcraft_voxel::climate::Habitat,
    ) {
        self.spawn_regional(pos, kind, roll, region);
        let draw = mix(roll ^ self.next_id.rotate_left(19));
        match kind {
            Creature::Cat => {
                let full = (self.world_time() / DAY).is_multiple_of(8);
                let hut = strays::workroom(w, cell(pos)).is_some();
                self.entities.last_mut().unwrap().form = strays::coat(draw, hut, full);
            }
            Creature::Cow
            | Creature::Chicken
            | Creature::Rabbit
            | Creature::Goat
            | Creature::Parrot
            | Creature::Fox
            | Creature::Frog
            | Creature::Axolotl
            | Creature::Llama
            | Creature::TraderLlama
            | Creature::ZombieNautilus => {
                regional::paint_coat(self.entities.last_mut().unwrap(), kind, region, draw);
            }
            _ => {}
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
        // Discover the same columns as the old full-volume scan, including
        // unedited generator cages, without probing thousands of air cells.
        let lo = ChunkPos::at(px - 12, pz - 12);
        let hi = ChunkPos::at(px + 12, pz + 12);
        for x in lo.x..=hi.x {
            for z in lo.z..=hi.z {
                w.column(ChunkPos { x, z });
            }
        }
        let mut cages = w
            .spawners_near(feet)
            .filter_map(|(p @ [x, y, z], b)| {
                (b == Block::Spawner
                    && x.abs_diff(px) <= 12
                    && z.abs_diff(pz) <= 12
                    && y.abs_diff(py) <= 6
                    && y > w.min_y()
                    && y <= w.max_y() - 3)
                    .then_some(p)
            })
            .collect::<Vec<_>>();
        cages.sort_unstable_by(|&a, &b| {
            dist(center(a), feet)
                .total_cmp(&dist(center(b), feet))
                .then_with(|| [a[0], a[2], a[1]].cmp(&[b[0], b[2], b[1]]))
        });
        for p @ [x, y, z] in cages {
            // The mineshaft test can touch a neighboring column.
            if !nether {
                for dz in [-4, 4] {
                    w.column(ChunkPos::at(x, z + dz));
                }
            }
            let Some(cages::Choice::Site(kind)) = self.cage_choice(w, p, Block::Spawner, h) else {
                continue;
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
                    self.roll_horde(h);
                    return;
                }
            }
        }
    }
}
