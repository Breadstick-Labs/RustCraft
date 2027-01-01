//! Nether growth uses the same state ages for placement, chunk updates
//! and harvest. A chain has one growing end even when cut in the middle.
use super::*;
use Block::*;
use rustcraft_voxel::realms::HugeFungus;

fn chance(soil: Block, r: u64) -> Block {
    if soil == CrimsonNylium {
        match r % 99 {
            0..=86 => CrimsonRoots,
            87..=97 => CrimsonFungus,
            _ => WarpedFungus,
        }
    } else {
        match r % 100 {
            0..=84 => WarpedRoots,
            85 => CrimsonRoots,
            86..=98 => WarpedFungus,
            _ => CrimsonFungus,
        }
    }
}

fn up(p: Cell, dy: i32) -> Cell {
    add(p, [0, dy, 0])
}
fn open(w: &mut World, p: Cell) -> bool {
    w.contains_y(p[1]) && get(w, p) == Air
}
fn line(w: &mut World, p: Cell, dy: i32, n: i32) -> i32 {
    (1..=n).take_while(|k| open(w, up(p, k * dy))).count() as i32
}

impl Environment {
    pub(in crate::environment) fn repair_vine(&mut self, w: &mut World, t: u64, p: Cell, b: Block) {
        let dy = b.nether_vine();
        let tip = get(w, up(p, dy)).nether_vine() != dy;
        if tip != b.vine_age().is_some() {
            let age = tip.then(|| (roll(w.seed(), t, p) % 25) as u8);
            self.set(w, t, p, Block::vine_segment(dy, age));
        }
    }
    fn strand(&mut self, w: &mut World, t: u64, p: Cell, dy: i32, n: i32, age: u8) {
        for k in 1..=n {
            self.set(
                w,
                t,
                up(p, k * dy),
                Block::vine_segment(dy, (k == n).then_some(age)),
            );
        }
    }
    pub(super) fn extend_vine(&mut self, w: &mut World, t: u64, mut p: Cell, amount: i32) -> bool {
        let dy = get(w, p).nether_vine();
        if dy == 0 {
            return false;
        }
        while get(w, up(p, dy)).nether_vine() == dy {
            p = up(p, dy);
        }
        let len = line(w, p, dy, amount);
        if len == 0 {
            return false;
        }
        let age = get(w, p).vine_age().unwrap_or(0);
        self.set(w, t, p, Block::vine_segment(dy, None));
        self.strand(w, t, p, dy, len, (age + len as u8).min(25));
        true
    }
    fn inoculate(&mut self, w: &mut World, t: u64, p: Cell, bits: u64) -> bool {
        let mut crimson = false;
        let mut warped = false;
        for dx in -1..=1 {
            for dz in -1..=1 {
                for dy in -1..=1 {
                    match get(w, add(p, [dx, dy, dz])) {
                        CrimsonNylium => crimson = true,
                        WarpedNylium => warped = true,
                        _ => {}
                    }
                }
            }
        }
        if !warped && !crimson {
            return false;
        }
        let soil = if warped && (!crimson || bits & 1 == 0) {
            WarpedNylium
        } else {
            CrimsonNylium
        };
        self.set(w, t, p, soil)
    }
    pub(in crate::environment) fn feed_grove(
        &mut self,
        w: &mut World,
        t: u64,
        p: Cell,
        b: Block,
    ) -> bool {
        let mut bits = roll(w.seed(), t, p);
        if b.nether_vine() != 0 {
            let mut n = 1;
            let mut threshold = 826;
            while n < w.max_y() - w.min_y() && bits % 1000 < threshold {
                n += 1;
                bits = mix(bits.wrapping_add(1));
                threshold = threshold * 826 / 1000;
            }
            return self.extend_vine(w, t, p, n);
        }
        let top = up(p, 1);
        if b == Netherrack {
            return rustcraft_voxel::lighting::passes_sky(get(w, top))
                && self.inoculate(w, t, p, bits);
        }
        if !b.nylium() || !open(w, top) {
            return false;
        }
        // Two independent triangular samples in each axis. The second
        // pass may fill gaps but must not displace the first pass.
        for i in 0..if b == WarpedNylium { 18 } else { 9 } {
            bits = mix(bits.wrapping_add(1));
            let offset = |r: u64| (r % 3) as i32 - (r / 3 % 3) as i32;
            let q = add(top, [offset(bits), 0, offset(bits >> 16)]);
            let plant = if i < 9 {
                chance(b, bits >> 32)
            } else {
                NetherSprouts
            };
            if open(w, q) && plant_supported(w, q, plant) {
                self.set(w, t, q, plant);
            }
        }
        if b == WarpedNylium && (bits >> 48).is_multiple_of(8) {
            self.sprout_vines(w, t, top, bits);
        }
        true
    }
    fn sprout_vines(&mut self, w: &mut World, t: u64, p: Cell, mut bits: u64) {
        for _ in 0..9 {
            bits = mix(bits.wrapping_add(1));
            let mut q = add(
                p,
                [
                    (bits % 7) as i32 - 3,
                    ((bits >> 8) % 3) as i32 - 1,
                    ((bits >> 16) % 7) as i32 - 3,
                ],
            );
            if !open(w, q) {
                continue;
            }
            for _ in 0..32 {
                if !open(w, up(q, -1)) {
                    break;
                }
                q = up(q, -1);
            }
            let base = up(q, -1);
            if matches!(get(w, base), WarpedNylium | Netherrack | WarpedWartBlock) {
                let n = match (bits >> 24) % 21 {
                    0 | 1 => 3,
                    2 | 3 => 2,
                    _ => 1,
                };
                let len = line(w, base, 1, n);
                self.strand(w, t, base, 1, len, 17 + ((bits >> 32) % 9) as u8);
            }
        }
    }
    pub(super) fn grow_fungus(
        &mut self,
        w: &mut World,
        t: u64,
        p: Cell,
        b: Block,
        occupants: FarmOccupants<'_>,
    ) -> bool {
        let soil = if b == CrimsonFungus {
            CrimsonNylium
        } else {
            WarpedNylium
        };
        if get(w, p) != b || get(w, up(p, -1)) != soil {
            return false;
        }
        let bits = roll(w.seed(), t, p);
        let tree = HugeFungus::new(b, mix(bits ^ 0xf179), false).unwrap();
        if p[1] + tree.height >= w.max_y() || bits % 5 >= 2 {
            return true;
        }
        let mut edits = Vec::new();
        let mut drape = Vec::new();
        tree.visit(|d, block| {
            let q = add(p, d);
            if q == p || open(w, q) {
                edits.push((q, block));
                if block == NetherWartBlock && tree.hanging(d) > 0 {
                    drape.push((q, tree.hanging(d)))
                }
            }
        });
        if occupants.blocks_plan(&edits) {
            return true;
        }
        for (q, block) in edits {
            self.set(w, t, q, block);
        }
        for (q, n) in drape {
            let len = line(w, q, -1, n);
            self.strand(w, t, q, -1, len, (len - 1).max(0) as u8);
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rustcraft_voxel::Generator;
    const P: Cell = [15, 108, 15];
    fn garden(b: Block) -> (World, Environment) {
        let mut w = World::with_generator(87, Generator::End);
        w.set(15, 107, 15, b);
        (w, Environment::default())
    }

    #[test]
    fn nylium_needs_a_source_and_decays_only_under_a_cover() {
        for kind in [CrimsonNylium, WarpedNylium] {
            let (mut w, mut env) = garden(Netherrack);
            let p = up(P, -1);
            assert!(!env.fertilize(&mut w, p));
            w.set(16, 107, 16, kind);
            for cover in [Slab, UpperSlab, Farmland, Stonecutter] {
                w.set(15, 108, 15, cover);
                assert!(!env.fertilize(&mut w, p), "{cover:?}");
                assert_eq!(get(&mut w, p), Netherrack);
            }
            w.set(15, 108, 15, Glass);
            assert!(env.fertilize(&mut w, p));
            assert_eq!(get(&mut w, p), kind);
            for cover in [Water, Lava, Glass, UpperSlab, PistonHeadUp, Air, kind] {
                w.set(15, 108, 15, cover);
                env.plant_tick(&mut w, 5, 0, p);
                assert_eq!(
                    get(&mut w, p),
                    if cover == kind { Netherrack } else { kind }
                );
            }
            for cover in [SnowLayer, Slab, PistonHeadDown, Farmland] {
                w.set(15, 107, 15, kind);
                w.set(15, 108, 15, cover);
                env.plant_tick(&mut w, 6, 0, p);
                assert_eq!(get(&mut w, p), Netherrack, "{cover:?}");
            }
        }
    }

    #[test]
    fn vegetation_has_two_palettes_and_respects_obstructions() {
        for kind in [CrimsonNylium, WarpedNylium] {
            let (mut w, mut env) = garden(kind);
            let mut found = std::collections::HashSet::new();
            for x in 12..=18 {
                for z in 12..=18 {
                    w.set(x, 107, z, kind);
                }
            }
            for t in 1..=128 {
                w.set(14, 108, 15, Glass);
                assert!(env.fertilize_at(&mut w, t, up(P, -1)));
                assert_eq!(w.get(14, 108, 15), Glass);
                for x in 12..=18 {
                    for z in 12..=18 {
                        let b = w.get(x, 108, z);
                        if b.launch_id() == 158 {
                            found.insert(b.variant());
                            assert!(plant_supported(&mut w, [x, 108, z], b));
                            for y in 108..=110 {
                                w.set(x, y, z, Air);
                            }
                        }
                    }
                }
            }
            assert!(found.contains(&0) && found.contains(&1) && found.contains(&2));
            for i in [3, 4, 6] {
                assert_eq!(found.contains(&i), kind == WarpedNylium, "{i} {kind:?}");
            }
        }
    }

    #[test]
    fn huge_growth_is_safe_across_chunks_occupied_cells_and_the_roof() {
        for (plant, soil, stem) in [
            (CrimsonFungus, CrimsonNylium, CrimsonStem),
            (WarpedFungus, WarpedNylium, WarpedStem),
        ] {
            let (mut w, mut env) = garden(Mud);
            w.set(15, 108, 15, plant);
            assert!(plant_supported(&mut w, P, plant));
            assert!(!env.grow_tree(&mut w, 1, P, plant, Default::default()));
            w.set(15, 107, 15, soil);
            w.set(15, 110, 15, Stone);
            for t in 1..=32 {
                assert!(env.grow_tree(
                    &mut w,
                    t,
                    P,
                    plant,
                    FarmOccupants {
                        user: Some([15.5, 108., 15.5]),
                        ..Default::default()
                    }
                ));
                assert_eq!(get(&mut w, P), plant);
            }
            for t in 1..=32 {
                assert!(env.grow_tree(&mut w, t, P, plant, Default::default()));
                if get(&mut w, P) == stem {
                    break;
                }
            }
            assert_eq!(get(&mut w, P), stem);
            assert_eq!(w.get(15, 110, 15), Stone);
            assert!(env.take_changes().iter().any(|p| p[0] >= 16));
            w.set(15, 126, 15, soil);
            w.set(15, 127, 15, plant);
            for t in 1..=32 {
                env.grow_tree(&mut w, t, [15, 127, 15], plant, Default::default());
                assert_eq!(w.get(15, 127, 15), plant);
            }
        }
    }

    #[test]
    fn a_cut_strand_gains_one_new_tip_and_loses_only_unattached_cells() {
        for dy in [-1, 1] {
            let (mut w, mut env) = garden(Air);
            let start = up(P, -dy);
            let tip = |age| Block::vine_segment(dy, Some(age));
            w.set(15, start[1], 15, Glass);
            assert!(!plant_supported(&mut w, P, tip(0)));
            w.set(15, start[1], 15, Stone);
            env.set(&mut w, 0, P, tip(0));
            let t = (1..500)
                .find(|&t| roll(w.seed(), t, P).is_multiple_of(10))
                .unwrap();
            env.plant_tick(&mut w, t, 0, P);
            assert_eq!(get(&mut w, P), Block::vine_segment(dy, None));
            assert_eq!(get(&mut w, up(P, dy)), tip(1));
            assert!(env.fertilize_at(&mut w, t + 1, P));
            assert_eq!(get(&mut w, up(P, 2 * dy)).nether_vine(), dy);
            env.set(&mut w, t + 2, up(P, dy), Air);
            env.update(&mut w, t + 3, P, Default::default());
            assert!(get(&mut w, P).vine_age().is_some());
            env.update(&mut w, t + 3, up(P, 2 * dy), Default::default());
            assert_eq!(get(&mut w, up(P, 2 * dy)), Air);
            env.set(&mut w, t + 4, P, tip(25));
            env.plant_tick(&mut w, t, 0, P);
            assert_eq!(get(&mut w, P), tip(25));
            let mut bytes = Vec::new();
            w.snapshot().write_to(&mut bytes).unwrap();
            let mut loaded = World::from_bytes(&bytes).unwrap();
            assert_eq!(get(&mut loaded, P), tip(25));
        }
    }
}
