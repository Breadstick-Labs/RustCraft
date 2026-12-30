//! The world carries the visible angle. Only moving leaves need a host timer.
use super::*;
use rustcraft_voxel::{
    Tilt,
    machines::{Machines, PressureBody},
};

#[derive(Debug, Clone, Copy, Serialize, Deserialize)]
pub(super) struct Delay {
    remaining: u8,
    projectile: bool,
}

fn powered(w: &mut World, machines: &Machines, p: Cell) -> bool {
    !machines.is_empty() && machines.adjacent(w, p) > 0
}

impl Environment {
    fn bend(&mut self, w: &mut World, t: u64, p: Cell, b: Block, pose: Tilt, delay: Delay) -> bool {
        let leaf = Block::big_leaf(b.plant_turn().unwrap(), pose, b.is_waterlogged());
        if self.set(w, t, p, leaf) {
            self.tilts.insert(p, delay);
            true
        } else {
            false
        }
    }

    pub(crate) fn leaf_impact(&mut self, w: &mut World, t: u64, p: Cell, machines: &mut Machines) {
        if let Some(b) = w.loaded_block(p)
            && matches!(b.tilt(), Some(Tilt::Flat | Tilt::Unstable | Tilt::Partial))
            && self.bend(
                w,
                t,
                p,
                b,
                Tilt::Full,
                Delay {
                    remaining: 100,
                    projectile: true,
                },
            )
        {
            machines.dripleaf(t, p, false);
        }
    }

    pub(crate) fn leaf_contact(
        &mut self,
        w: &mut World,
        t: u64,
        machines: &Machines,
        feet: Point,
        body: PressureBody,
    ) {
        // Contact is on the thin 15/16 surface, not inside the stem or below it.
        if (feet[1].fract() - 15. / 16.).abs() > 0.001 {
            return;
        }
        let [x, y, z] = feet.map(|v| v.floor() as i32);
        for i in x.saturating_sub(1)..=x.saturating_add(1) {
            for j in z.saturating_sub(1)..=z.saturating_add(1) {
                let p = [i, y, j];
                if let Some(b) = w.loaded_block(p)
                    && b.tilt() == Some(Tilt::Flat)
                    && body.intersects(feet, p, Block::Stone)
                    && !powered(w, machines, p)
                {
                    self.bend(
                        w,
                        t,
                        p,
                        b,
                        Tilt::Unstable,
                        Delay {
                            remaining: 10,
                            projectile: false,
                        },
                    );
                }
            }
        }
    }

    pub(crate) fn advance_leaves(&mut self, w: &mut World, t: u64, machines: &mut Machines) {
        if self.tilts.is_empty() {
            return;
        }
        // Keep the same allocation, and never generate an evicted column for a timer.
        let mut timers = std::mem::take(&mut self.tilts);
        timers.retain(|&p, delay| {
            let Some(b) = w.loaded_block(p) else {
                return w.edited_block(p).is_some_and(|x| {
                    matches!(x.tilt(), Some(Tilt::Unstable | Tilt::Partial | Tilt::Full))
                });
            };
            let Some(pose @ (Tilt::Unstable | Tilt::Partial | Tilt::Full)) = b.tilt() else {
                return false;
            };
            delay.remaining = delay.remaining.saturating_sub(1);
            let next = if !delay.projectile && powered(w, machines, p) {
                Tilt::Flat
            } else if delay.remaining != 0 {
                return true;
            } else {
                match pose {
                    Tilt::Unstable => Tilt::Partial,
                    Tilt::Partial => Tilt::Full,
                    _ => Tilt::Flat,
                }
            };
            let leaf = Block::big_leaf(b.plant_turn().unwrap(), next, b.is_waterlogged());
            if self.set(w, t, p, leaf) && !(pose == Tilt::Unstable && next == Tilt::Flat) {
                machines.dripleaf(t, p, next == Tilt::Flat);
            }
            delay.remaining = if next == Tilt::Full { 100 } else { 10 };
            next != Tilt::Flat
        });
        self.tilts = timers;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rustcraft_voxel::{ChunkPos, machines::DeviceSound};

    #[test]
    fn dripleaf_timers_do_not_load_evicted_columns() {
        let mut env = Environment::default();
        let mut w = World::new(12);
        let mut machines = Machines::default();
        let p = [15, 110, 0];
        let chunk = ChunkPos::at(15, 0);
        w.set(15, 110, 0, Block::BigDripleaf);
        env.leaf_impact(&mut w, 0, p, &mut machines);
        let sounds = |m: &Machines, t| {
            m.audible_devices(t, [15.5, 111., 0.5])
                .filter(|e| e.at == p && e.tick == t)
                .map(|e| e.sound)
                .collect::<Vec<_>>()
        };
        env.leaf_impact(&mut w, 0, p, &mut machines);
        assert_eq!(sounds(&machines, 0), [DeviceSound::Dripleaf(false)]);
        w.unload(chunk);
        for t in 1..=110 {
            env.advance_leaves(&mut w, t, &mut machines);
            assert!(w.loaded(chunk).is_none());
            assert!(sounds(&machines, t).is_empty());
        }
        assert_eq!(w.get(15, 110, 0), Block::BigDripleafFull);
        for t in 111..=210 {
            env.advance_leaves(&mut w, t, &mut machines);
        }
        assert_eq!(w.get(15, 110, 0), Block::BigDripleaf);
        assert!(env.tilts.is_empty());
        assert_eq!(sounds(&machines, 210), [DeviceSound::Dripleaf(true)]);
    }

    #[test]
    fn a_passing_line_allows_tilt_until_the_live_wire_points_at_the_leaf() {
        let mut env = Environment::default();
        let mut w = World::new(12);
        let mut machines = Machines::default();
        let wire = [15, 110, 8];
        let branch = [15, 110, 9];
        let leaf = [16, 110, 8];
        let feet = [16.5, 110.9375, 8.5];
        w.set(16, 109, 8, Block::MossBlock);
        w.set(16, 110, 8, Block::BigDripleaf);
        for [x, y, z] in [wire, branch] {
            w.set(x, y - 1, z, Block::Stone);
            w.set(x, y, z, Block::RedstoneWire);
            machines.edit(&mut w, [x, y, z], [0.; 3], [0, -1, 0]);
        }
        w.set(15, 111, 8, Block::RedstoneBlock);
        machines.tick(&mut w, 0);
        assert_eq!(machines.signal(wire), 15);
        env.leaf_contact(&mut w, 0, &machines, feet, PressureBody::Player);
        assert_eq!(w.loaded_block(leaf), Some(Block::BigDripleafUnstable));

        w.set(15, 110, 9, Block::Air);
        machines.edit(&mut w, branch, [0.; 3], [0, -1, 0]);
        machines.tick(&mut w, 1);
        assert_eq!(machines.signal(wire), 15);
        env.advance_leaves(&mut w, 1, &mut machines);
        env.leaf_contact(&mut w, 1, &machines, feet, PressureBody::Player);
        assert_eq!(w.loaded_block(leaf), Some(Block::BigDripleaf));
        assert!(env.tilts.is_empty());
    }

    #[test]
    fn unrelated_lever_does_not_reload_a_neighbor_for_a_tilting_leaf() {
        use Tilt::*;
        let mut env = Environment::default();
        let mut w = World::new(12);
        let mut machines = Machines::default();
        let p = [-16, 110, 8];
        let edge = ChunkPos::at(-17, 8);
        let lever = [-10, 110, 8];
        w.set(-10, 109, 8, Block::Stone);
        w.set(-10, 110, 8, Block::Lever);
        machines.edit(&mut w, lever, [1., 0., 0.], [0, -1, 0]);
        assert!(machines.interact(&mut w, lever, 0));
        machines.tick(&mut w, 0);
        assert_eq!(machines.signal(lever), 15);
        w.set(-16, 109, 8, Block::MossBlock);
        w.set(-16, 110, 8, Block::BigDripleaf);
        w.unload(edge);
        env.leaf_contact(
            &mut w,
            0,
            &machines,
            [-15.5, 110.9375, 8.5],
            PressureBody::Player,
        );
        for t in 0..=120 {
            if t > 0 {
                env.advance_leaves(&mut w, t, &mut machines);
            }
            let expected = match t {
                0..10 => Unstable,
                10..20 => Partial,
                20..120 => Full,
                _ => Flat,
            };
            assert_eq!(w.loaded_block(p).and_then(Block::tilt), Some(expected));
            assert!(w.loaded(edge).is_none(), "tick {t}");
        }
    }
}
