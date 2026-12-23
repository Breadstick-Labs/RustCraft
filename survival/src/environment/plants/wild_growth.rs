//! Chorus support, branching and the two kinds of mushroom growth.
use super::*;
use Block::*;

fn rooted(b: Block) -> bool {
    matches!(b, EndStone | ChorusPlant)
}

pub(super) fn supported(w: &mut World, p: Cell, b: Block) -> bool {
    let below = get(w, add(p, DOWN));
    if b.chorus_age().is_some() {
        return rooted(below)
            || below == Air
                && SIDES
                    .iter()
                    .filter(|&&d| get(w, add(p, d)) == ChorusPlant)
                    .count()
                    == 1;
    }
    let mut anchored = rooted(below);
    for d in SIDES {
        let q = add(p, d);
        if get(w, q) == ChorusPlant {
            if below != Air && get(w, add(p, UP)) != Air {
                return false;
            }
            anchored |= rooted(get(w, add(q, DOWN)));
        }
    }
    anchored
}

fn clear(w: &mut World, p: Cell, except: Cell) -> bool {
    w.contains_y(p[1])
        && get(w, p) == Air
        && SIDES.iter().all(|&d| {
            let q = add(p, d);
            q == except || get(w, q) == Air
        })
}

impl Environment {
    pub(crate) fn hit_chorus(&mut self, w: &mut World, t: u64, p: Cell) -> bool {
        if w.loaded_block(p).is_some_and(|b| b.chorus_age().is_some()) && self.set(w, t, p, Air) {
            self.detached.push((p, Stack::one(4301)));
            return true;
        }
        false
    }

    pub(super) fn grow_chorus(
        &mut self,
        w: &mut World,
        t: u64,
        p: Cell,
        age: u8,
        occupants: FarmOccupants<'_>,
    ) {
        let above = add(p, UP);
        if !w.contains_y(above[1]) || get(w, above) != Air {
            return;
        }
        let mut below = add(p, DOWN);
        let mut height = 0;
        while height < 5 && get(w, below) == ChorusPlant {
            height += 1;
            below = add(below, DOWN);
        }
        let unbranched = u64::from(get(w, below) == EndStone);
        let mut bits = roll(w.seed(), t, p);
        let upright = height < 2 || bits % (4 + unbranched) >= height;
        let flower = Block::chorus_flower(age);
        if upright
            && clear(w, above, p)
            && get(w, add(above, UP)) == Air
            && !occupants.blocks(above, flower)
        {
            self.set(w, t, p, ChorusPlant);
            self.set(w, t, above, flower);
            return;
        }
        let mut next = Block::chorus_flower(5);
        if age < 4 {
            let bud = Block::chorus_flower(age + 1);
            for _ in 0..((bits >> 8) % 4 + unbranched) {
                bits = mix(bits);
                let q = add(p, SIDES[bits as usize % 4]);
                if clear(w, q, p)
                    && get(w, add(q, DOWN)) == Air
                    && !occupants.blocks(q, bud)
                    && self.set(w, t, q, bud)
                {
                    next = ChorusPlant;
                }
            }
        }
        self.set(w, t, p, next);
    }

    /// Contact strips the skin from both faces. Removing one block must
    /// leave the pores on its neighbor, even after a reload.
    pub(in crate::environment) fn join_stems(&mut self, w: &mut World, t: u64, p: Cell, b: Block) {
        let mut mask = b.stem_pores().unwrap();
        for (face, d) in [[-1, 0, 0], [1, 0, 0], DOWN, UP, [0, 0, -1], [0, 0, 1]]
            .into_iter()
            .enumerate()
        {
            let q = add(p, d);
            if let Some(other) = get(w, q).stem_pores() {
                mask |= 1 << face;
                let updated = other | (1 << (face ^ 1));
                if updated != other {
                    self.set(w, t, q, Block::mushroom_stem(updated));
                }
            }
        }
        if b != Block::mushroom_stem(mask) {
            self.set(w, t, p, Block::mushroom_stem(mask));
        }
    }

    pub(in crate::environment) fn grow_mushroom(
        &mut self,
        w: &mut World,
        t: u64,
        p: Cell,
        b: Block,
        occupants: FarmOccupants<'_>,
    ) -> bool {
        let floor = get(w, add(p, DOWN));
        if !(garden_soil(floor) || floor.nylium() || floor == Mud || floor.root_axis().is_some()) {
            return false;
        }
        let bits = roll(w.seed(), t, p);
        if bits % 5 >= 2 {
            return true;
        }
        let mut plan = rustcraft_voxel::realms::huge_mushroom(b, mix(bits)).unwrap();
        let height = 1 + plan.iter().map(|(d, _)| d[1]).max().unwrap();
        if !w.contains_y(p[1] + height) {
            return true;
        }
        let open = |block: Block| block == Air || block.is_leaves();
        for y in 1..=height {
            let radius = if b == BrownMushroom && y >= height - 1 {
                3
            } else {
                0
            };
            for x in -radius..=radius {
                for z in -radius..=radius {
                    if !open(get(w, add(p, [x, y, z]))) {
                        return true;
                    }
                }
            }
        }
        // Red caps can grow around existing walls. Check occupants before
        // committing any of the edits, including the replacement stem.
        plan.retain(|&(d, _)| d == [0; 3] || open(get(w, add(p, d))));
        for (d, _) in &mut plan {
            *d = add(p, *d);
        }
        if !occupants.blocks_plan(&plan) {
            for (d, block) in plan {
                self.set(w, t, d, block);
            }
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const BASE: Cell = [15, 100, 15];
    fn test_plot(soil: Block) -> (World, Environment) {
        let mut w = World::with_generator(87, Generator::TallEnd);
        w.set(15, 99, 15, soil);
        (w, Environment::default())
    }

    #[test]
    fn wild_growth_chorus_stalls_branches_ages_and_cascades() {
        let (mut w, mut env) = test_plot(EndStone);
        env.set(&mut w, 0, BASE, ChorusFlower);
        assert!(!env.fertilize_at(&mut w, 0, BASE));
        let top = add(BASE, UP);
        w.set(15, 101, 15, Stone);
        env.plant_tick(&mut w, 1, 0, BASE);
        assert_eq!(get(&mut w, BASE), ChorusFlower);
        w.set(15, 101, 15, Air);
        env.plant_tick(&mut w, 2, 0, BASE);
        assert_eq!(get(&mut w, BASE), ChorusPlant);
        assert_eq!(get(&mut w, top), ChorusFlower);
        w.set(15, 103, 15, Stone);
        env.plant_tick(&mut w, 3, 0, top);
        assert_eq!(get(&mut w, top), ChorusPlant);
        let branches: Vec<_> = SIDES
            .map(|d| add(top, d))
            .into_iter()
            .filter(|&q| get(&mut w, q) == ChorusFlower1)
            .collect();
        assert!(!branches.is_empty());
        for &q in &branches {
            assert!(supported(&mut w, q, ChorusFlower1));
        }
        let q = branches[0];
        env.set(&mut w, 4, q, ChorusFlower4);
        env.set(&mut w, 4, add(q, [0, 2, 0]), Stone);
        env.plant_tick(&mut w, 4, 0, q);
        assert_eq!(get(&mut w, q), DeadChorusFlower);
        assert!(!DeadChorusFlower.ticks_as_plant());
        env.set(&mut w, 5, add(BASE, DOWN), Air);
        for t in 6..12 {
            env.tick(&mut w, t, &[[15., 100., 13.]])
        }
        for p in branches.into_iter().chain([BASE, top]) {
            assert_eq!(get(&mut w, p), Air, "{p:?}");
        }
        assert!(env.detached.iter().all(|(_, s)| *s == Stack::one(650)));
        env.set(&mut w, 12, BASE, DeadChorusFlower);
        assert!(env.hit_chorus(&mut w, 13, BASE));
        assert!(!env.hit_chorus(&mut w, 13, BASE));
        assert_eq!(env.detached.last(), Some(&(BASE, Stack::one(4301))));
    }

    #[test]
    fn wild_growth_end_feature_stays_supported_across_seams() {
        let (mut w, _) = test_plot(EndStone);
        for seed in 0..128 {
            let cells = rustcraft_voxel::realms::chorus_tree(seed);
            let h = cells.iter().map(|(d, _)| d[1]).max().unwrap() + 1;
            assert!((5..=22).contains(&h));
            assert!(cells.iter().any(|&(_, b)| b == DeadChorusFlower));
            for &(d, b) in &cells {
                let [x, y, z] = add(BASE, d);
                w.set(x, y, z, b);
            }
            for &(d, b) in &cells {
                assert!(supported(&mut w, add(BASE, d), b), "{seed} {d:?} {b:?}");
            }
            for (d, _) in cells {
                let [x, y, z] = add(BASE, d);
                w.set(x, y, z, Air);
            }
        }
    }

    #[test]
    fn wild_growth_stem_skin_is_only_removed_on_the_joined_faces() {
        let (mut w, mut env) = test_plot(Stone);
        env.set(&mut w, 0, BASE, MushroomStem);
        for (face, d) in [[-1, 0, 0], [1, 0, 0], DOWN, UP, [0, 0, -1], [0, 0, 1]]
            .into_iter()
            .enumerate()
        {
            let q = add(BASE, d);
            env.set(&mut w, 1, q, MushroomStem);
            assert_eq!(get(&mut w, q).stem_pores(), Some(1 << (face ^ 1)));
            env.set(&mut w, 2, q, Air);
            assert_eq!(
                get(&mut w, BASE).stem_pores(),
                Some(((2u16 << face) - 1) as u8)
            );
        }
    }

    #[test]
    fn wild_growth_huge_caps_clearance_and_old_bone_meal_guard() {
        for (b, cap) in [
            (RedMushroom, RedMushroomBlock),
            (BrownMushroom, BrownMushroomBlock),
        ] {
            let (mut w, mut env) = test_plot(Mycelium);
            env.set(&mut w, 0, BASE, b);
            assert!(!env.feed_near_for(&mut w, 1, BASE, Default::default(), crate::ItemSet::Chest));
            let t = (1..100).find(|&t| roll(w.seed(), t, BASE) % 5 < 2).unwrap();
            w.set(15, 102, 15, Stone);
            assert!(env.fertilize_at(&mut w, t, BASE));
            assert_eq!(get(&mut w, BASE), b);
            w.set(15, 102, 15, Air);
            assert!(env.feed_near(
                &mut w,
                t,
                BASE,
                FarmOccupants {
                    user: Some([15.5, 101., 15.5]),
                    ..Default::default()
                }
            ));
            assert_eq!(get(&mut w, BASE), b);
            assert!(env.fertilize_at(&mut w, t, BASE));
            assert_eq!(get(&mut w, BASE).stem_pores(), Some(8));
            assert_eq!(w.get(15, 101, 15).stem_pores(), Some(12));
            let y = (104..=112).find(|&y| w.get(15, y, 15) == cap).unwrap();
            assert_eq!(w.get(16, y, 16), cap);
            assert_eq!(w.get(18, y, 18), Air);
            assert_eq!(
                w.get(17, y - 2, 15),
                if b == RedMushroom { cap } else { Air }
            );
            assert_eq!(w.get(18, y, 15), if b == BrownMushroom { cap } else { Air });
        }
    }
}
