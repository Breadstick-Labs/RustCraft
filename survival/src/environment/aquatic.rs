//! Aquatic growth shares the fluid grid. Removing a plant reveals its source,
//! except when a sponge takes the water itself.
use super::{Block, Cell, Environment, World, add, get, plants};
use crate::placement;
use rustcraft_voxel::CoralForm;

const DOWN: Cell = [0, -1, 0];
const UP: Cell = [0, 1, 0];

fn is_kelp(b: Block) -> bool {
    matches!(b.launch_id(), 4279 | 4280)
}

fn fresh_tip(w: &World, t: u64, p: Cell) -> Block {
    Block::kelp((plants::roll(w.seed(), t, p) % 25) as u8)
}

fn floor(w: &mut World, p: Cell, plant: Block) -> bool {
    let below = add(p, DOWN);
    let base = get(w, below);
    if is_kelp(plant) && is_kelp(base) {
        return true;
    }
    if plant.requires_water() && base == Block::MagmaBlock {
        return false;
    }
    if matches!(plant, Block::Seagrass | Block::TallSeagrass)
        && rustcraft_voxel::lighting::opacity(base) != 15
    {
        return false;
    }
    placement::supports(w, below, plant, DOWN)
}

fn add_face(w: &mut World, p: Cell, face: Cell) -> Option<Block> {
    if !w.contains_y(p[1]) {
        return None;
    }
    let old = get(w, p);
    let mask = match old {
        Block::Air | Block::Water => 0,
        _ => old.lichen_faces()?,
    };
    let bit = 1 << Block::LICHEN_FACES.iter().position(|&d| d == face)?;
    if mask & bit != 0 || !placement::supports(w, add(p, face), Block::GlowLichen, face) {
        return None;
    }
    Some(Block::lichen(
        mask | bit,
        old.water_material().is_water_source(),
    ))
}

pub(crate) fn aquatic_placement(
    w: &mut World,
    t: u64,
    hit: Cell,
    p: Cell,
    plant: Block,
) -> Option<Block> {
    if !w.contains_y(p[1]) {
        return None;
    }
    let old = get(w, p);
    if plant == Block::GlowLichen {
        let face = std::array::from_fn(|i| hit[i] - p[i]);
        return add_face(w, p, face);
    }
    if !floor(w, p, plant) {
        return None;
    }
    match plant {
        Block::Kelp if old.is_water_source() || old == Block::FallingWater => {
            Some(fresh_tip(w, t, p))
        }
        Block::Seagrass if old.is_water_source() => Some(plant),
        Block::SeaPickle if old == Block::Air || old.is_water_source() => {
            Some(plant.with_waterlogged(old.is_water_source()))
        }
        Block::SeaPickle => {
            let count = old.pickle_count()?;
            (count < 4).then(|| Block::sea_pickle(count + 1, old.is_waterlogged()))
        }
        _ => None,
    }
}

fn live_coral(w: &mut World, p: Cell) -> bool {
    get(w, add(p, DOWN))
        .coral()
        .is_some_and(|c| c.alive() && c.form() == CoralForm::Cube)
}

impl Environment {
    /// Keep the stalk continuous on direct edits as well as harvest. Remove
    /// segments top-down so even a build-height stalk uses bounded stack space.
    pub(super) fn edit_aquatic(&mut self, w: &mut World, t: u64, p: Cell, old: Block, new: Block) {
        if old.launch_id() == 4283 && new.launch_id() != 4283 {
            let (direction, partner) = if old == Block::TallSeagrass {
                (UP, Block::TallSeagrassUpper)
            } else {
                (DOWN, Block::TallSeagrass)
            };
            let other = add(p, direction);
            if get(w, other) == partner {
                self.set(w, t, other, Block::Water);
            }
        }
        if is_kelp(old) == is_kelp(new) {
            return;
        }
        let below = add(p, DOWN);
        if is_kelp(new) {
            if get(w, below).kelp_age().is_some() {
                self.set(w, t, below, Block::KelpPlant);
            }
            return;
        }
        if get(w, below) == Block::KelpPlant {
            self.set(w, t, below, fresh_tip(w, t, below));
        }
        let mut end = p;
        while end[1] + 1 < w.max_y() && is_kelp(get(w, add(end, UP))) {
            end[1] += 1;
        }
        while end[1] > p[1] {
            let b = get(w, end);
            self.uproot(w, t, end, b);
            end[1] -= 1;
        }
    }

    pub(super) fn check_aquatic(&mut self, w: &mut World, t: u64, p: Cell, b: Block) {
        if let Some(mask) = b.lichen_faces() {
            let mut remaining = mask;
            for (bit, d) in Block::LICHEN_FACES.into_iter().enumerate() {
                if mask & (1 << bit) != 0 && !placement::supports(w, add(p, d), b, d) {
                    remaining &= !(1 << bit);
                }
            }
            if mask != remaining {
                self.set(w, t, p, Block::lichen(remaining, b.is_waterlogged()));
            }
            return;
        }
        let supported = match b {
            Block::TallSeagrassUpper => get(w, add(p, DOWN)) == Block::TallSeagrass,
            Block::TallSeagrass => floor(w, p, b) && get(w, add(p, UP)) == Block::TallSeagrassUpper,
            _ => floor(w, p, b),
        };
        if !supported {
            self.uproot(w, t, p, b);
        } else if is_kelp(b) {
            let stem = is_kelp(get(w, add(p, UP)));
            if stem != (b == Block::KelpPlant) {
                let pose = if stem {
                    Block::KelpPlant
                } else {
                    fresh_tip(w, t, p)
                };
                self.set(w, t, p, pose);
            }
        }
    }

    pub(super) fn grow_kelp(&mut self, w: &mut World, t: u64, p: Cell, age: u8) -> bool {
        let above = add(p, UP);
        w.contains_y(above[1])
            && get(w, above).is_water()
            && floor(w, p, Block::Kelp)
            && self.set(w, t, above, Block::kelp(age + 1))
    }

    pub(super) fn feed_aquatic(&mut self, w: &mut World, t: u64, mut p: Cell, b: Block) -> bool {
        if is_kelp(b) {
            while get(w, p) == Block::KelpPlant {
                p[1] += 1;
            }
            return get(w, p)
                .kelp_age()
                .is_some_and(|age| self.grow_kelp(w, t, p, age));
        }
        if b == Block::Seagrass {
            let above = add(p, UP);
            return get(w, above) == Block::Water
                && floor(w, p, b)
                && self.set(w, t, p, Block::TallSeagrass)
                && self.set(w, t, above, Block::TallSeagrassUpper);
        }
        if let Some(mask) = b.lichen_faces() {
            // For each occupied face, try an inside corner, a continuation
            // on the same plane and the exposed side of an outside corner.
            let mut choices = Vec::new();
            for (bit, d) in Block::LICHEN_FACES.into_iter().enumerate() {
                if mask & (1 << bit) == 0 || !placement::supports(w, add(p, d), b, d) {
                    continue;
                }
                for (side_bit, side) in Block::LICHEN_FACES.into_iter().enumerate() {
                    if mask & (1 << side_bit) != 0 || side == d || side == d.map(|v| -v) {
                        continue;
                    }
                    let next = add(p, side);
                    for (q, face) in [(p, side), (next, d), (add(next, d), side.map(|v| -v))] {
                        if let Some(growth) = add_face(w, q, face) {
                            choices.push((q, growth));
                            break;
                        }
                    }
                }
            }
            if choices.is_empty() {
                return false;
            }
            let index = (plants::roll(w.seed(), t, p) % choices.len() as u64) as usize;
            let (q, growth) = choices[index];
            return self.set(w, t, q, growth);
        }
        if b.pickle_count().is_some() && b.is_waterlogged() && live_coral(w, p) {
            let mut changed = self.set(w, t, p, Block::sea_pickle(4, true));
            for x in -2i32..=2 {
                let range = 2 - x.abs();
                for z in -range..=range {
                    for y in [-1, 0] {
                        let q = add(p, [x, y, z]);
                        if get(w, q) == Block::Water && live_coral(w, q) {
                            let bits = plants::roll(w.seed(), t, q);
                            if bits.is_multiple_of(6) {
                                changed |= self.set(
                                    w,
                                    t,
                                    q,
                                    Block::sea_pickle(1 + (bits / 6 % 3) as u8, true),
                                );
                            }
                        }
                    }
                }
            }
            return changed;
        }
        false
    }

    /// Outside the warm-reef route a source over a solid floor produces
    /// seagrass only when a second water cell leaves room above it.
    pub(crate) fn seed_seagrass(&mut self, w: &mut World, t: u64, p: Cell) -> bool {
        let suitable = |w: &mut World, q| {
            get(w, q) == Block::Water
                && get(w, add(q, UP)).is_water()
                && floor(w, q, Block::Seagrass)
        };
        if !suitable(w, p) || !self.set(w, t, p, Block::Seagrass) {
            return false;
        }
        for x in -2..=2 {
            for z in -2..=2 {
                let q = add(p, [x, 0, z]);
                if plants::roll(w.seed(), t, q).is_multiple_of(4) && suitable(w, q) {
                    self.set(w, t, q, Block::Seagrass);
                }
            }
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Block::*;
    const P: Cell = [15, 110, 0];

    #[test]
    fn seabed_kelps_random_tick_stops_at_25_even_with_room_to_grow() {
        let mut w = World::new(71);
        let mut env = Environment::default();
        w.set(15, 109, 0, Stone);
        w.set(15, 110, 0, Block::kelp(24));
        w.set(15, 111, 0, WaterFlow7);
        w.set(15, 112, 0, Water);
        let tick = (1..1000)
            .find(|&t| plants::roll(w.seed(), t, P) % 100 < 14)
            .unwrap();
        for t in 1..=tick {
            env.plant_tick(&mut w, t, 6000, P);
        }
        assert_eq!(get(&mut w, P), KelpPlant);
        assert_eq!(w.get(15, 111, 0), Block::kelp(25));
        for t in tick + 1..tick + 100 {
            env.plant_tick(&mut w, t, 6000, add(P, UP));
        }
        assert_eq!(w.get(15, 112, 0), Water);
        assert!(env.feed_aquatic(&mut w, tick + 100, P, KelpPlant));
        assert_eq!(w.get(15, 112, 0), Block::kelp(25));
    }

    #[test]
    fn seabed_only_wet_plants_irrigate_the_last_in_range_plot() {
        let mut w = World::new(72);
        let plot = [11, 110, 0];
        for b in [
            Kelp,
            KelpPlant,
            Seagrass,
            TallSeagrass,
            TallSeagrassUpper,
            WetGlowLichen,
            GlowLichen,
            WetSeaPickle4,
            SeaPickle4,
        ] {
            let mut env = Environment::default();
            w.set(11, 110, 0, Farmland);
            w.set(15, 110, 0, b);
            env.plant_tick(&mut w, 1, 6000, plot);
            assert_eq!(
                env.growth.get(&plot).copied(),
                b.is_waterlogged().then_some(7),
                "{b:?}"
            );
        }
    }

    #[test]
    fn seabed_pickle_spread_stays_in_two_level_diamond() {
        let mut w = World::new(66);
        let mut env = Environment::default();
        for (x, y, z, base) in [
            (15, 110, 0, TubeCoralBlock),
            (17, 110, 0, TubeCoralBlock),
            (16, 109, -1, TubeCoralBlock),
            (17, 110, 1, TubeCoralBlock),
            (15, 111, 1, TubeCoralBlock),
            (14, 110, 0, DeadTubeCoralBlock),
        ] {
            w.set(x, y - 1, z, base);
            w.set(x, y, z, Water);
        }
        w.set(15, 110, 0, WetSeaPickle);
        for t in 1..100 {
            env.fertilize_at(&mut w, t, P);
        }
        assert_eq!(get(&mut w, P), WetSeaPickle4);
        for (x, y, z) in [(17, 110, 0), (16, 109, -1)] {
            let spread = w.get(x, y, z);
            assert!(matches!(spread.pickle_count(), Some(1..=3)) && spread.is_waterlogged());
        }
        for (x, y, z) in [(17, 110, 1), (15, 111, 1), (14, 110, 0)] {
            assert_eq!(w.get(x, y, z), Water);
        }
    }
}
