//! Meadow plants keep each cell in the world. Never store a second inventory
//! item or hidden growth timer for the top half.
use super::*;
use Block::*;

pub(super) fn supported(w: &mut World, p: Cell, b: Block) -> bool {
    let soil = add(p, DOWN);
    let ground = get(w, soil);
    if b.meadow_half() == Some(true) {
        return ground.meadow_partner(soil) == Some((p, b));
    }
    if b == CactusFlower {
        return matches!(ground, Cactus | Farmland) || crate::placement::supports(w, soil, b, DOWN);
    }
    garden_soil(ground)
        || ground == Mud
        || ground.root_axis().is_some()
        || b.dry_grass()
            && (matches!(ground, Sand | RedSand) || matches!(ground.launch_id(), 159 | 172))
}

impl Environment {
    pub(super) fn grow_double(&mut self, w: &mut World, t: u64, p: Cell, low: Block) -> bool {
        let (above, upper) = low.meadow_partner(p).unwrap();
        w.contains_y(above[1])
            && get(w, above) == Air
            && self.set(w, t, p, low)
            && self.set(w, t, above, upper)
    }

    pub(in crate::environment) fn feed_meadow(
        &mut self,
        w: &mut World,
        t: u64,
        p: Cell,
        b: Block,
    ) -> bool {
        if let Some((other, expected)) = b.meadow_partner(p)
            && (get(w, other) != expected || !supported(w, other, expected))
        {
            return false;
        }
        match b {
            GrassTuft => self.grow_double(w, t, p, DoubleTallGrass),
            Fern => self.grow_double(w, t, p, LargeFern),
            ShortDryGrass => self.set(w, t, p, TallDryGrass),
            TallDryGrass | FireflyBush | RedShrub => {
                let next = if b == TallDryGrass { ShortDryGrass } else { b };
                let start = (roll(w.seed(), t, p) % 24) as usize;
                // Try each adjacent column at the same elevation or one step
                // above or below. Only empty, supported cells are candidates.
                for i in 0..24 {
                    let slot = (start + i) % 24;
                    let index = (slot / 3) as i32;
                    let index = if index >= 4 { index + 1 } else { index };
                    let q = add(p, [index % 3 - 1, (slot % 3) as i32 - 1, index / 3 - 1]);
                    if (w.min_y() + 1..w.max_y()).contains(&q[1])
                        && get(w, q) == Air
                        && supported(w, q, next)
                    {
                        return self.set(w, t, q, next);
                    }
                }
                false
            }
            _ if b.launch_id() == 4192 && b.flower_count().unwrap() < 4 => self.set(
                w,
                t,
                p,
                b.flower_patch(b.plant_turn().unwrap(), b.flower_count().unwrap() + 1),
            ),
            _ if b.flower_count().is_some() || b.bee_plant() && b.meadow_half().is_some() => {
                self.detached.push((p, Stack::one(b.launch_id())));
                true
            }
            _ => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn meadow_soil_and_center_support_are_species_specific() {
        let mut w = World::new(43);
        for soil in [
            Grass,
            Dirt,
            Mycelium,
            RootedDirt,
            CoarseDirt,
            Podzol,
            MossBlock,
            PaleMossBlock,
            Mud,
            MuddyMangroveRoots,
            Farmland,
            Sand,
            RedSand,
            Terracotta,
            WhiteTerracotta,
            Cactus,
            Stone,
            Slab,
            Air,
        ] {
            w.set(15, 115, 0, soil);
            for b in (4187..=4199).map(|id| Block::from_launch_id(id).unwrap()) {
                let allowed = match soil {
                    Air | Slab => false,
                    Stone | Cactus => b == CactusFlower,
                    Sand | RedSand | Terracotta | WhiteTerracotta => {
                        b == CactusFlower || b.dry_grass()
                    }
                    _ => true,
                };
                assert_eq!(
                    supported(&mut w, [15, 116, 0], b),
                    allowed,
                    "{b:?} on {soil:?}"
                );
            }
        }
    }

    #[test]
    fn meadow_cactus_flower_requires_an_open_tip_and_stops_the_stem() {
        let p = [15, 116, 0];
        let mut w = World::new(43);
        let mut env = Environment::default();
        for height in 1..=3 {
            for chance in [9, 10, 24, 25] {
                let tick = (1..10000)
                    .find(|&t| roll(w.seed(), t, p) % 100 == chance)
                    .unwrap();
                for blocked in [false, true] {
                    w.set(15, 116 - height, 0, Sand);
                    for i in 0..height {
                        w.set(15, 116 - i, 0, Cactus);
                    }
                    w.set(15, 117, 0, Air);
                    w.set(16, 117, 0, if blocked { Stone } else { Air });
                    env.growth.insert(p, 15);
                    env.plant_tick(&mut w, tick, 6000, p);
                    let expected = if !blocked && chance < if height == 3 { 25 } else { 10 } {
                        CactusFlower
                    } else if height == 3 {
                        Air
                    } else {
                        Cactus
                    };
                    assert_eq!(w.get(15, 117, 0), expected);
                    if expected == CactusFlower {
                        for t in 0..50 {
                            env.plant_tick(&mut w, t, 6000, p);
                        }
                        assert_eq!(w.get(15, 117, 0), CactusFlower);
                    }
                }
            }
        }
    }
}
