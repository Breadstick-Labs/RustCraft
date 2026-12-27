use super::*;
use rustcraft_voxel::{lighting, shape};

pub(super) const SEAT: f32 = 0.065;

impl Life {
    // Only the newly admitted spider draws a rider. Its own clearance
    // controls entry, even in a tunnel shorter than the seated pair.
    pub(in crate::life::wildlife) fn try_spider_jockey(&mut self, w: &World, draw: u64) {
        if !mix(draw ^ 0x57a1_ada1).is_multiple_of(100) || !self.may_spawn(Skeleton) {
            return;
        }
        let Some(spider) = self.entities.last() else {
            return;
        };
        let Some(mount) = vehicle(spider).filter(|m| m.kind == Spider) else {
            return;
        };
        let id = spider.id;
        let rider = Mob::unowned(Skeleton, above(mount.at, SEAT), false);
        if !mount.loaded_footprint(w, mount.at)
            || !self.clear_of_travelers(w, rider, &self.growth_players)
            || self.entities.iter().any(|e| {
                e.id != id && e.health > 0 && e.collision_body().is_some_and(|m| rider.overlaps(m))
            })
        {
            return;
        }
        self.admit_natural(w, rider.at, Skeleton, mix(draw ^ 0x5ca1_05aa));
        self.jockeys.push(Jockey {
            mount: id,
            rider: self.next_id,
        });
    }

    pub(in crate::life::wildlife) fn spider_riders(
        &mut self,
        w: &mut World,
        seats: &mut BTreeMap<u64, u64>,
        players: &[Observer],
    ) {
        if self.jockeys.is_empty() {
            return;
        }
        for e in &mut self.entities {
            // Skeleton trap riders have a horse seat, never a Jockey link.
            if !matches!(e.body, Body::Creature(Skeleton | Stray))
                || !seats.contains_key(&e.id)
                || !self.jockeys.iter().any(|j| j.rider == e.id)
            {
                continue;
            }
            let Some(rider) = e.collision_body() else {
                continue;
            };
            if !rider.in_simulation_range(w, players) || !rider.loaded_footprint(w, e.at) {
                continue;
            }
            if rider.eyes_underwater(w) {
                seats.remove(&e.id);
                self.jockeys.retain(|j| j.rider != e.id);
                let top = above(e.at, Spider.species().dimensions(false)[1] - SEAT);
                if terrain::fits_read(w, rider, top, terrain::TerrainRead::Loaded) {
                    e.at = top;
                }
                continue;
            }
            // A solid ceiling at the eyes hurts only the passenger. Share
            // recovery with other hits, including across a checkpoint.
            let eyes = cell(above(e.at, rider.eye_height()));
            if let Some(block) = w.loaded_block(eyes)
                && lighting::opacity(block) == 15
                && shape::resolve(block, eyes, true, |p| {
                    w.loaded_block(p).unwrap_or(Block::Air)
                })
                .full()
                && combat::creature_hit(&mut self.creature_recovery, e.id, self.time, 1) != 0
            {
                rescue::hands!(self).injure(
                    e,
                    self.alchemy.unarmored_damage(e, 1),
                    &mut self.alchemy,
                );
            }
        }
    }
}
