//! Shared support and collision rules for pointed dripstone, icicles and sulfur.
//! Neighbors from the other material never extend, join or fall with this run.
use super::*;
use Block::{Air, Water};

impl Environment {
    /// Join only on a new, non-sneaking placement or growth. Two free
    /// tips intentionally left apart must survive later neighbor updates.
    pub(crate) fn join_spikes(&mut self, w: &mut World, t: u64, p: Cell, b: Block) {
        let Some((down, 0)) = b.spike_profile() else {
            return;
        };
        let q = add(p, [0, if down { -1 } else { 1 }, 0]);
        let other = get(w, q);
        if other.launch_id() == b.launch_id() && other.spike_profile() == Some((!down, 0)) {
            self.set(w, t, p, b.spike_pose(down, 1, b.is_waterlogged()));
            self.set(w, t, q, b.spike_pose(!down, 1, other.is_waterlogged()));
        }
    }

    pub(super) fn update_spike(
        &mut self,
        w: &mut World,
        t: u64,
        p: Cell,
        b: Block,
        down: bool,
        profile: u8,
    ) {
        let same = |neighbor: Block| {
            if b.launch_id() != neighbor.launch_id() {
                return None;
            }
            neighbor.spike_profile()
        };
        let anchor = b.support().unwrap();
        let back = add(p, anchor);
        let step = [0, -anchor[1], 0];
        if !crate::placement::supports(w, back, b, anchor) {
            self.release_spikes(w, t, p, b, down);
            return;
        }
        let ahead = add(p, step);
        let next = match same(get(w, ahead)) {
            Some((direction, thickness)) if direction == down => {
                if thickness < 2 {
                    2
                } else if same(get(w, back)).is_some() {
                    3
                } else {
                    4
                }
            }
            Some((_, 1)) if profile == 1 => 1,
            _ => 0,
        };
        let current = b.spike_pose(down, next, b.is_waterlogged());
        if b != current {
            self.set(w, t, p, current);
        }
        self.schedule_fluid(w, t, p, current);
    }

    pub(super) fn release_spikes(&mut self, w: &mut World, t: u64, p: Cell, b: Block, down: bool) {
        let step = [0, if down { -1 } else { 1 }, 0];
        let same = |neighbor: Block| {
            b.launch_id() == neighbor.launch_id()
                && neighbor.spike_profile().is_some_and(|s| s.0 == down)
        };
        // Release the entire unsupported run together. The opposite
        // side of a joined column is independently supported.
        let mut length = 0;
        while same(get(w, add(p, [0, length * step[1], 0]))) {
            length += 1;
        }
        let mut q = p;
        loop {
            let segment = get(w, q);
            if !same(segment)
                || !self.set(w, t, q, if segment.is_waterlogged() { Water } else { Air })
            {
                break;
            }
            if down {
                self.falling_spike(q, b.launch_id(), length as u16);
            } else {
                self.detached.push((q, Stack::one(b.launch_id())));
            }
            q = add(q, step);
        }
    }

    pub(crate) fn spike_damage(&self, feet: Point, radius: f32, height: f32) -> Option<u8> {
        self.spike_impacts
            .iter()
            .filter_map(|&([x, y, z], damage)| {
                ((feet[0] - x as f32 - 0.5).abs() < radius + 0.49
                    && (feet[2] - z as f32 - 0.5).abs() < radius + 0.49
                    && feet[1] < y as f32 + 0.98
                    && feet[1] + height > y as f32)
                    .then_some(damage)
            })
            .max()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Block::*;

    #[test]
    fn unlike_spikes_neither_join_nor_support_each_other() {
        for (low, high) in [
            (SulfurSpike, HangingPointedDripstone),
            (PointedDripstone, HangingSulfurSpike),
            (PointedDripstone, HangingIcicle),
            (SulfurSpike, HangingIcicle),
            (Icicle, HangingPointedDripstone),
            (Icicle, HangingSulfurSpike),
        ] {
            let mut w = World::new(91);
            let mut env = Environment::default();
            let p = [15, 108, -16];
            let q = [15, 109, -16];
            w.set(15, 107, -16, Stone);
            w.set(15, 110, -16, Stone);
            env.set(&mut w, 0, p, low);
            env.set(&mut w, 0, q, high);
            env.join_spikes(&mut w, 1, p, low);
            env.join_spikes(&mut w, 1, q, high);
            for cell in [p, q] {
                env.update(&mut w, 2, cell, Default::default());
            }
            assert_eq!((get(&mut w, p), get(&mut w, q)), (low, high));
            let wet = low.spike_pose(true, 0, true);
            env.set(&mut w, 3, p, wet);
            assert!(!crate::placement::supports(&mut w, q, wet, [0, 1, 0]));
            env.update(&mut w, 4, p, Default::default());
            assert_eq!((get(&mut w, p), get(&mut w, q)), (Water, high));
            assert_eq!(env.falling.len(), 1);
            let saved = serde_json::to_vec(&env).unwrap();
            let mut env: Environment = serde_json::from_slice(&saved).unwrap();
            for t in 5..65 {
                env.tick_gravity(&mut w, t, &[[15.5, 108., -15.5]]);
            }
            assert_eq!(env.detached, vec![(p, Stack::one(low.launch_id()))]);
            assert_eq!(get(&mut w, q), high);
        }
    }

    #[test]
    fn spikes_require_tagged_lengths_and_keep_their_impact_damage() {
        for (id, expected) in [(4249, 8), (4252, 24), (4388, 24)] {
            let mut env = Environment::default();
            env.falling_spike([16, 106, -16], id, 1);
            let saved = serde_json::to_value(&env).unwrap();
            for bad in [
                serde_json::json!(0),
                serde_json::json!(385),
                serde_json::Value::Null,
            ] {
                let mut invalid = saved.clone();
                invalid["falling"][0]["spike_length"] = bad;
                assert!(serde_json::from_value::<Environment>(invalid).is_err());
            }
            let mut numeric = saved.clone();
            numeric["falling"][0]["id"] = id.into();
            assert!(serde_json::from_value::<Environment>(numeric).is_err());
            let mut restored: Environment = serde_json::from_value(saved).unwrap();
            let mut world = World::new(91);
            world.set(16, 100, -16, Stone);
            let feet = [16.5, 101., -15.5];
            for t in 0..60 {
                restored.tick_gravity(&mut world, t, &[feet]);
            }
            assert_eq!(restored.spike_damage(feet, 0.3, 1.8), Some(expected));
            assert_eq!(restored.detached, vec![([16, 101, -16], Stack::one(id))]);
        }
    }
}
