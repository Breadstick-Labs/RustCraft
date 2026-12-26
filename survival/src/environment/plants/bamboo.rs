//! Stems have no separate growth counter. The leaves, thickness and
//! growth stop of each section are part of that cell's saved state.
use super::*;

fn tip(w: &mut World, mut p: Cell) -> Cell {
    while p[1] + 1 < w.max_y() && get(w, add(p, UP)).launch_id() == 203 {
        p[1] += 1;
    }
    p
}

impl Environment {
    pub(crate) fn place_bamboo(
        &mut self,
        w: &mut World,
        t: u64,
        p: Cell,
        occupants: FarmOccupants<'_>,
    ) -> bool {
        if !(w.min_y() + 1..w.max_y()).contains(&p[1]) {
            return false;
        }
        let old = get(w, p);
        if old.is_fluid() || !crate::placement::replaceable(old) {
            return false;
        }
        let root = add(p, DOWN);
        let base = get(w, root);
        if base.launch_id() == 203 {
            return self.add_section(w, t, root, occupants, true);
        }
        base.bamboo_soil() && self.set(w, t, p, Block::BambooShoot)
    }

    pub(super) fn tick_bamboo(
        &mut self,
        w: &mut World,
        t: u64,
        hour: u64,
        p: Cell,
        occupants: FarmOccupants<'_>,
    ) {
        let above = add(p, UP);
        if above[1] >= w.max_y()
            || !roll(w.seed(), t, p).is_multiple_of(3)
            || get(w, p).stalk().is_some_and(|(_, _, stop)| stop)
            || get(w, above) != Block::Air
        {
            return;
        }
        let sky = if crate::travel::Dimension::of(w) == crate::travel::Dimension::Overworld {
            (self.weather.daylight(hour) * 15.).round() as u8
        } else {
            0
        };
        if w.light_at(above, sky) >= 9 {
            self.add_section(w, t, p, occupants, false);
        }
    }

    pub(in crate::environment) fn feed_bamboo(
        &mut self,
        w: &mut World,
        t: u64,
        p: Cell,
        occupants: FarmOccupants<'_>,
    ) -> bool {
        let top = tip(w, p);
        if !self.add_section(w, t, top, occupants, false) {
            return false;
        }
        if roll(w.seed(), t, p) & 1 == 0 {
            self.add_section(w, t, add(top, UP), occupants, false);
        }
        true
    }

    fn add_section(
        &mut self,
        w: &mut World,
        t: u64,
        top: Cell,
        occupants: FarmOccupants<'_>,
        manual: bool,
    ) -> bool {
        let next = add(top, UP);
        let old = get(w, top);
        if next[1] >= w.max_y()
            || get(w, next) != Block::Air
            || !plant_supported(w, top, old)
            || (!manual && old.stalk().is_some_and(|(_, _, stopped)| stopped))
            || occupants.blocks(next, Block::Bamboo)
            || (old == Block::BambooShoot && occupants.blocks(top, Block::Bamboo))
        {
            return false;
        }
        // Only the transition to a four-high stem changes thickness below
        // the crown. Looking down at most 16 cells also bounds hand stacking.
        let mut height = 2;
        while height <= 16
            && top[1] - w.min_y() >= height - 1
            && get(w, [top[0], top[1] + 1 - height, top[2]]).launch_id() == 203
        {
            height += 1;
        }
        if height > 16 && !manual {
            return false;
        }
        let thick = height >= 4 || old.stalk().is_some_and(|(thick, _, _)| thick);
        let stop = height >= 16 || (height >= 12 && mix(roll(w.seed(), t, top)).is_multiple_of(4));
        for depth in 0..height.min(4) {
            let cell = [next[0], next[1] - depth, next[2]];
            let leaves = match (height, depth) {
                (2, 0) | (3 | 4, 1) | (5.., 2) => 1,
                (3.., 0) | (5.., 1) => 2,
                _ => 0,
            };
            let state = Block::bamboo(thick, leaves, depth == 0 && stop);
            if get(w, cell) != state {
                self.set(w, t, cell, state);
            }
        }
        true
    }

    pub(in crate::environment) fn cut_bamboo_above(&mut self, w: &mut World, t: u64, p: Cell) {
        let top = tip(w, p);
        // Top down avoids a recursive fall through a tall, hand-built pole.
        for y in (p[1] + 1..=top[1]).rev() {
            let q = [p[0], y, p[2]];
            self.set(w, t, q, Block::Air);
            self.detached.push((q, Stack::one(203)));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Block::*;
    #[test]
    fn stalks_require_light_nine_clear_space_and_an_eligible_tick() {
        let mut w = World::with_generator(64, rustcraft_voxel::Generator::End);
        let mut env = Environment::default();
        let p = [15, 100, 0];
        w.set(15, 99, 0, Dirt);
        assert!(env.place_bamboo(&mut w, 0, p, Default::default()));
        let yes = (0..100)
            .find(|&t| roll(64, t, p).is_multiple_of(3))
            .unwrap();
        let no = (0..100)
            .find(|&t| !roll(64, t, p).is_multiple_of(3))
            .unwrap();
        let above = add(p, UP);
        w.set(21, 101, 0, Torch);
        assert_eq!(w.light_at(above, 0), 8);
        env.plant_tick(&mut w, yes, 0, p);
        assert_eq!(get(&mut w, above), Air);
        w.set(20, 101, 0, Torch);
        assert_eq!(w.light_at(above, 0), 9);
        env.plant_tick(&mut w, no, 0, p);
        assert_eq!(get(&mut w, above), Air);
        let in_way = FarmOccupants {
            user: Some([15.5, 100., 0.5]),
            ..Default::default()
        };
        env.advance_plant(&mut w, yes, 0, p, in_way, 0);
        assert_eq!(get(&mut w, above), Air);
        assert!(!env.feed_near(&mut w, yes, p, in_way));
        env.plant_tick(&mut w, yes, 0, p);
        assert_eq!(get(&mut w, p), Bamboo);
        assert_eq!(get(&mut w, above), BambooSmall);
        env.plant_tick(&mut w, yes, 0, p);
        assert_eq!(w.get(15, 102, 0), Air);
        w.set(15, 102, 0, Stone);
        assert!(!env.fertilize(&mut w, p));
    }

    #[test]
    fn thickness_and_leaf_crown_survive_a_cut_and_drop_every_detached_section() {
        let mut w = World::new(24);
        let mut env = Environment::default();
        for (i, soil) in [
            Grass,
            Dirt,
            Podzol,
            CoarseDirt,
            RootedDirt,
            MossBlock,
            PaleMossBlock,
            Gravel,
            Sand,
            RedSand,
            Mycelium,
            Mud,
            MuddyMangroveRoots,
            MuddyMangroveRootsX,
            MuddyMangroveRootsZ,
        ]
        .into_iter()
        .enumerate()
        {
            let x = i as i32 - 18;
            w.set(x, 97, 0, soil);
            for height in 1..=9 {
                assert!(env.place_bamboo(&mut w, 0, [x, 97 + height, 0], Default::default()));
                let forms = (98..=97 + height)
                    .map(|y| w.get(x, y, 0))
                    .collect::<Vec<_>>();
                if height == 1 {
                    assert_eq!(forms, [BambooShoot]);
                    continue;
                }
                assert!(forms.iter().all(|b| b.stalk().unwrap().0 == (height >= 4)));
                let leaves = forms.iter().filter(|b| b.stalk().unwrap().1 != 0).count();
                assert_eq!(
                    leaves,
                    match height {
                        2 => 1,
                        3 | 4 => 2,
                        _ => 3,
                    }
                );
            }
            let before = w.get(x, 104, 0);
            assert!(env.set(&mut w, 1, [x, 105, 0], Air));
            assert_eq!(env.detached.pop(), Some(([x, 106, 0], Stack::one(203))));
            assert_eq!(w.get(x, 104, 0), before);
            assert!(env.set(&mut w, 2, [x, 97, 0], Stone));
            assert_eq!(env.detached.len(), 7);
            assert!(env.detached.drain(..).all(|(_, s)| s == Stack::one(203)));
            assert!((98..=106).all(|y| w.get(x, y, 0) == Air));
        }
    }

    #[test]
    fn bone_meal_grows_one_or_two_sections_and_respects_world_and_stem_limits() {
        let mut w = World::new(91);
        let mut env = Environment::default();
        let mut sizes = std::collections::BTreeSet::new();
        for x in -10..10 {
            let p = [x, 97, 0];
            w.set(x, 96, 0, Grass);
            assert!(env.place_bamboo(&mut w, 0, p, Default::default()));
            for t in 0..20 {
                let before = tip(&mut w, p)[1];
                if !env.fertilize_at(&mut w, t, p) {
                    break;
                }
                sizes.insert(tip(&mut w, p)[1] - before);
            }
            let high = tip(&mut w, p);
            assert!((12..=16).contains(&(high[1] + 1 - p[1])));
            assert!(get(&mut w, high).stalk().unwrap().2);
            assert!(!env.fertilize(&mut w, high));
        }
        assert_eq!(sizes.into_iter().collect::<Vec<_>>(), [1, 2]);
        for generator in [Generator::Tall, Generator::Natural] {
            let mut w = World::with_generator(91, generator);
            let ceiling = w.max_y();
            let p = [10, ceiling - 1, 0];
            w.set(10, ceiling - 2, 0, Dirt);
            assert!(env.place_bamboo(&mut w, 0, p, Default::default()));
            assert!(!env.fertilize(&mut w, p));
            assert!(!env.place_bamboo(&mut w, 0, add(p, UP), Default::default()));
        }
    }

    #[test]
    fn stem_thickness_and_growth_stop_count_sections_below_zero() {
        let mut w = World::with_generator(91, Generator::Tall);
        for root in [w.min_y() + 1, -8] {
            let mut env = Environment::default();
            let p = [10, root, 0];
            w.set(10, root - 1, 0, Dirt);
            for y in root..=root + 16 {
                w.set(10, y, 0, Air);
            }
            assert!(env.place_bamboo(&mut w, 0, p, Default::default()));
            for t in 0..16 {
                if !env.fertilize_at(&mut w, t, p) {
                    break;
                }
            }
            let high = tip(&mut w, p);
            assert!((12..=16).contains(&(high[1] - root + 1)));
            assert!(get(&mut w, p).stalk().unwrap().0);
            assert!(get(&mut w, high).stalk().unwrap().2);
        }
    }

    #[test]
    fn flood_harvests_only_shoots() {
        for form in [BambooShoot, Bamboo, ThickBambooLarge] {
            let mut w = World::new(20);
            let mut env = Environment::default();
            w.set(15, 109, 0, Dirt);
            w.set(15, 110, 0, form);
            assert!(env.set(&mut w, 0, [15, 111, 0], Water));
            for t in 1..=8 {
                env.tick(&mut w, t, &[[16., 110., 0.]]);
            }
            assert_eq!(w.get(15, 110, 0).is_water(), form == BambooShoot);
            assert_eq!(env.detached.len(), usize::from(form == BambooShoot));
            if form != BambooShoot {
                assert_eq!(w.get(15, 110, 0), form);
            }
        }
    }
}
