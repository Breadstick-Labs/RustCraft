//! A saddle grants the seat. The rider's rod grants steering on this tick.
//! The rod's wear belongs to its hand, the boost to the animal.
use super::{Horse, collision};
use crate::{
    life::{
        Creature, Entity, Explorer, Life, Point, Ride, cell,
        wildlife::{
            Brain, Mob, Senses,
            terrain::{TerrainRead, above, on_lava},
        },
    },
    progress::Mode,
};
use rustcraft_voxel::World;

impl Life {
    pub(in crate::life) fn lava_strider(&self, w: &World, a: &Explorer) -> Option<u64> {
        let Ride::Horse(id) = a.mount? else {
            return None;
        };
        let (kind, at) = self.mounted_at(id, a.owner)?;
        (kind == Creature::Strider && on_lava(w, at)).then_some(id)
    }

    pub(in crate::life) fn boost_strider(&mut self, a: &mut Explorer, slot: usize) -> bool {
        let Some(Ride::Horse(id)) = a.mount else {
            return false;
        };
        if !a.held(slot).is_some_and(|s| s.id == 707 && s.valid())
            || self.arrivals.contains_key(&a.owner)
            || a.interaction.resting()
        {
            return false;
        }
        let Some((Creature::Strider, at)) = self.mounted_at(id, a.owner) else {
            return false;
        };
        let brain = self.brains.entry(id).or_insert_with(|| {
            Brain::new(
                Mob {
                    id,
                    ..Mob::unowned(Creature::Strider, at, false)
                },
                self.time,
            )
        });
        if brain.start_boost(id, self.time) {
            if a.mode != Mode::Creative {
                let hand = a.held_mut(slot);
                let before = *hand;
                crate::equipment::use_steering_rod(hand, self.time);
                if *hand != before {
                    a.achieve(crate::progress::Goal::BoostStrider);
                }
            }
            a.journal.use_item(707);
        }
        true
    }
}

impl Horse {
    pub(in crate::life::wildlife) fn strider_rider(&mut self, now: u64) -> Option<u64> {
        let seat = self.seat?;
        if now.saturating_sub(seat.last) > 5 {
            self.dismount(seat.owner);
            return None;
        }
        Some(seat.owner)
    }

    // A human seated on the upper Strider moves with both animals. Sweep
    // the additional volume through the same rise, walk and descent.
    pub(in crate::life::wildlife) fn strider_passage(
        &self,
        w: &mut World,
        from: Point,
        to: Point,
    ) -> bool {
        if self.rider().is_none() {
            return true;
        }
        let seat = collision::seat(Creature::Strider);
        let mut p = above(from, seat);
        let target = above(to, seat);
        let axes = if to[1] > from[1] {
            [1, 0, 2]
        } else {
            [0, 2, 1]
        };
        for axis in axes {
            let d = target[axis] - p[axis];
            if collision::sweep_in(w, p, collision::RIDER, axis, d, TerrainRead::Loaded) != Some(d)
            {
                return false;
            }
            p[axis] = target[axis];
        }
        true
    }

    pub(in crate::life::wildlife) fn drive_strider(
        &mut self,
        w: &mut World,
        e: &mut Entity,
        s: &Senses,
        brain: &mut Brain,
        speed: f32,
    ) -> bool {
        let Some(rider) = self
            .strider_rider(s.now)
            .and_then(|owner| s.player(owner))
            .filter(|p| p.holds(707))
        else {
            return false;
        };
        brain.steer(s, rider);
        brain.navigation.clear_route();
        brain.next_thought = s.now.saturating_add(1);
        // Convert the warm and cold movement attributes to blocks per tick.
        let warm = on_lava(w, e.at);
        let attribute = if warm {
            self.traits.speed * 0.55
        } else {
            self.traits.speed * 0.66 * 0.35
        };
        let stride = 2.2 * attribute * brain.boost_factor(s.now) * speed;
        let [dx, _, dz] = rider.gaze;
        let distance = dx.hypot(dz).max(0.001);
        let mut limit = |at, axis, d| collision::rider_limit(w, Mob { at, ..s.me }, axis, d);
        for (axis, d) in [(0, dx), (2, dz)] {
            collision::step_with(&mut e.at, axis, d / distance * stride, 1., &mut limit);
        }
        // Settle onto solid shores or the lava surface. The rider and the
        // mount must both clear a rise, even in shallow flowing lava.
        let float = matches!(
            w.loaded_block(cell(e.at)),
            Some(b) if b.is_lava()
        );
        let dy = if float {
            (e.at[1].floor() + 1. - e.at[1]).min(0.24)
        } else if on_lava(w, above(e.at, -0.24)) {
            (e.at[1].floor() - e.at[1]).max(-0.24)
        } else {
            -0.24
        };
        e.at[1] += collision::rider_limit(w, Mob { at: e.at, ..s.me }, 1, dy);
        if e.at[1] < w.min_y() as f32 - 64. {
            e.health = 0;
        }
        true
    }
}
