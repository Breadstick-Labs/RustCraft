//! Admission paths share one allocation. The entity owns its coat and
//! current hit points. Traits and gear stay keyed by that same identity.
use super::super::{Body, Creature, Life, Mob, Point, World, cell, terrain};
use super::{Coat, Horse, Traits};
use crate::life::Form;
use terrain::TerrainRead::Loaded;

impl Life {
    pub(in crate::life) fn horse_arrival(
        &mut self,
        at: Point,
        young: bool,
        coat: Coat,
        traits: Traits,
    ) {
        let body = if young {
            Body::Young(Creature::Horse)
        } else {
            Body::Creature(Creature::Horse)
        };
        self.equine_arrival(at, body, Form::Horse(coat), Horse::new(traits));
    }

    pub(in crate::life::wildlife) fn equine_arrival(
        &mut self,
        at: Point,
        body: Body,
        form: Form,
        animal: Horse,
    ) {
        self.append_entity(at, body, animal.traits.health);
        self.entities.last_mut().unwrap().form = form;
        self.horses.insert(self.next_id, animal);
    }

    pub(in crate::life::wildlife) fn wild_horse(&mut self, at: Point, young: bool, roll: u64) {
        self.horse_arrival(at, young, Coat::wild(roll), Traits::wild(roll));
    }

    /// Reserve adult bodies in stable identity order. Two foals growing
    /// side by side must not both claim the same extra space on one tick.
    pub(in crate::life::wildlife) fn horse_growth(
        &self,
        w: &mut World,
        players: &[super::super::Observer],
    ) -> std::collections::BTreeMap<u64, Point> {
        use super::super::{DAY, active};
        use rustcraft_voxel::machines::PressureBody;
        let mut growing = std::collections::BTreeMap::new();
        let mut ready = self
            .entities
            .iter()
            .filter(|e| {
                e.health > 0
                    && matches!(e.body, Body::Young(k) if k.horse_mount())
                    && e.age >= DAY as u32 - 1
                    && !self.flowers.locked(e.id)
            })
            .collect::<Vec<_>>();
        ready.sort_unstable_by_key(|e| e.id);
        for e in ready {
            let Body::Young(kind) = e.body else { continue };
            let adult = Mob::unowned(kind, e.at, false);
            let [x, y, z] = cell(e.at);
            let nearby = active(e.at, players);
            if !nearby
                && [-1, 1].into_iter().any(|i| {
                    [-1, 1]
                        .into_iter()
                        .any(|j| w.loaded_block([x + i, y, z + j]).is_none())
                })
            {
                continue;
            }
            let open = |adult: Mob| {
                !self.growth_players.iter().any(|&feet| {
                    adult
                        .pressure_body()
                        .overlaps(adult.at, PressureBody::Player, feet)
                }) && !self.entities.iter().any(|o| {
                    o.health > 0
                        && o.id != e.id
                        && o.collision_body().is_some_and(|mut other| {
                            if let Some(&at) = growing.get(&o.id) {
                                other.young = false;
                                other.at = at;
                            }
                            adult.overlaps(other)
                        })
                })
            };
            // Vehicle seats own the center. Offscreen pens wait for room
            // at the old position without loading adjoining columns.
            let at = if nearby && kind.inherits_horse_traits() && !self.vehicle_passenger(e.id) {
                growth_center(w, adult, open)
            } else {
                (open(adult) && terrain::fits_read(w, adult, e.at, Loaded)).then_some(e.at)
            };
            if let Some(at) = at {
                growing.insert(e.id, at);
            }
        }
        growing
    }
}

/// Expand away from a fence or wall. Keeping the old footprint inside
/// the new body rules out stepping through a barrier or another creature.
fn growth_center(w: &mut World, adult: Mob, open: impl Fn(Mob) -> bool) -> Option<Point> {
    let [x, y, z] = adult.at;
    let r = adult.radius();
    let young = Mob {
        young: true,
        ..adult
    };
    let before = young.radius();
    let mut sides = [Vec::new(), Vec::new()];
    let mut blocked = false;
    let safe = terrain::clear_except(
        w,
        adult,
        adult.at,
        y + adult.height(),
        Loaded,
        |base, part| {
            blocked = true;
            for (axis, values) in [0, 2].into_iter().zip(&mut sides) {
                let origin = base[axis] as f32;
                let low = origin + f32::from(part.min[axis]) / 16.;
                let high = origin + f32::from(part.max[axis]) / 16.;
                let mut left = low - r;
                let mut right = high + r;
                // At distant coordinates an extra step of one float can be
                // wider than the gap. Round outward only on an actual overlap.
                if left + r > low {
                    left = left.next_down();
                }
                if right - r < high {
                    right = right.next_up();
                }
                let old = adult.at[axis];
                for edge in [left, right] {
                    if edge - r <= old - before
                        && edge + r >= old + before
                        && !values.contains(&edge)
                    {
                        values.push(edge);
                    }
                }
            }
            true
        },
    );
    if !safe {
        return None;
    }
    if !blocked {
        return open(adult).then_some(adult.at);
    }

    // A corner may require both axes. Try only faces that touched the
    // adult, then check the entire body and its support at each destination.
    let [mut xs, mut zs] = sides;
    xs.push(x);
    zs.push(z);
    let mut nearest = f32::INFINITY;
    let mut best = None;
    for tx in xs {
        for &tz in &zs {
            let distance = (x - tx).powi(2) + (z - tz).powi(2);
            if distance == 0. || distance >= nearest {
                continue;
            }
            let to = [tx, y, tz];
            let moved = Mob { at: to, ..adult };
            if terrain::walking_landing_read(w, moved, to, 0., 0., false, Loaded).is_some()
                && !moved.touches_heat(w)
                && open(moved)
            {
                best = Some(to);
                nearest = distance;
            }
        }
    }
    best
}
