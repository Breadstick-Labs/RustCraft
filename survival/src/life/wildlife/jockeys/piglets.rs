//! The ordered links share the lowest survivor's identity. Each additional Piglin
//! sits on the one below it, never on a second side-by-side seat.
use super::*;

const HEIGHTS: [f32; 3] = [0.6875, 1.48, 2.2725];

const RIDER_HEIGHTS: [f32; 2] = [0.7925, 1.585];

pub(in crate::life::wildlife) fn nursery(m: Mob) -> bool {
    m.young && matches!(m.kind, Hoglin | Zoglin | Piglin | Pigman)
}

pub(super) fn position(kind: Creature, base: Point, level: usize) -> Option<Point> {
    let heights = match kind {
        Hoglin | Zoglin => &HEIGHTS[..],
        Piglin | Pigman => &RIDER_HEIGHTS[..],
        _ => return None,
    };
    heights.get(level).map(|&height| above(base, height))
}

fn clear(w: &mut World, at: Point) -> bool {
    let rider = Mob::unowned(Piglin, at, true);
    rider.loaded_footprint(w, at) && terrain::fits_read(w, rider, at, terrain::TerrainRead::Loaded)
}

pub(in crate::life::wildlife) fn clear_stack(
    w: &mut World,
    at: Point,
    id: u64,
    kind: Creature,
    links: &[Jockey],
) -> bool {
    links
        .iter()
        .filter(|j| j.mount == id)
        .enumerate()
        .all(|(level, _)| position(kind, at, level).is_some_and(|p| clear(w, p)))
}

// Preserve the remaining active steps, including an approach interrupted
// by a save. Never apply an old ride to a replacement entity.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub(in crate::life::wildlife) enum Play {
    Wait(#[serde(deserialize_with = "read_timer::<800, _>")] u16),
    Seek(#[serde(deserialize_with = "read_timer::<120, _>")] u16),
    Ride(#[serde(deserialize_with = "read_timer::<600, _>")] u16),
}

fn read_timer<'de, const MAX: u16, D: serde::Deserializer<'de>>(d: D) -> Result<u16, D::Error> {
    let n = u16::deserialize(d)?;
    if (1..=MAX).contains(&n) {
        Ok(n)
    } else {
        Err(serde::de::Error::custom("invalid piglin play duration"))
    }
}

impl Play {
    fn wait(draw: u64) -> Self {
        Self::Wait(200 + (draw % 601) as u16)
    }

    fn step(self, riding: bool, draw: u64) -> Self {
        match self {
            Self::Ride(n) if riding && n > 1 => Self::Ride(n - 1),
            Self::Wait(n) if !riding && n > 1 => Self::Wait(n - 1),
            Self::Wait(_) if !riding => Self::Seek(120),
            Self::Seek(n) if !riding && n > 1 => Self::Seek(n - 1),
            _ => Self::wait(draw),
        }
    }
}

impl Life {
    // Each run of survivors keeps its own bottom member. A missing rider
    // is a break in the chain, never a vacancy for a higher rider to fill.
    // Leave zero-health entities linked until the casualty sweep takes them.
    pub(super) fn split_nurseries(&mut self) {
        let mut promoted = BTreeSet::new();
        for group in self.jockeys.chunk_by_mut(|a, b| a.mount == b.mount) {
            // A single passenger cannot carry anyone above a gap.
            if group.len() < 2 {
                continue;
            }
            let mut detached = !self.entities.iter().any(|e| e.id == group[0].mount);
            let mut base = None;
            let mut level = 0;
            for j in group {
                let Some(e) = self.entities.iter_mut().find(|e| e.id == j.rider) else {
                    detached = true;
                    base = None;
                    continue; // Leave the victim's link for the caller.
                };
                let Body::Young(kind @ (Piglin | Pigman)) = e.body else {
                    break;
                };
                if !detached {
                    continue;
                }
                if let Some((id, species, at)) = base {
                    let Some(seat) = position(species, at, level) else {
                        break;
                    };
                    j.mount = id;
                    e.at = seat;
                    level += 1;
                } else {
                    base = Some((e.id, kind, e.at));
                    level = 0;
                    promoted.insert(e.id);
                    if let Some(b) = self.brains.get_mut(&e.id) {
                        b.play = None;
                        b.navigation.clear_route();
                    }
                }
            }
        }
        if !promoted.is_empty() {
            self.jockeys.retain(|j| !promoted.contains(&j.rider));
        }
    }

    pub(super) fn leave_hoglin(
        &mut self,
        rider: u64,
        mut seats: Option<&mut BTreeMap<u64, u64>>,
    ) -> bool {
        let Some(i) = self.jockeys.iter().position(|j| j.rider == rider) else {
            return false;
        };
        let mount = self.jockeys[i].mount;
        if !unique(&self.entities, mount)
            .is_some_and(|e| matches!(e.body, Body::Young(Hoglin | Zoglin | Piglin | Pigman)))
        {
            return false;
        }
        let count = self.jockeys[i..]
            .iter()
            .take_while(|j| j.mount == mount)
            .count();
        for j in self.jockeys.drain(i..i + count) {
            if let Some(s) = &mut seats {
                s.remove(&j.rider);
            }
            if let Some(b) = self.brains.get_mut(&j.rider) {
                b.play = None;
                b.navigation.clear_route();
            }
        }
        true
    }

    pub(in crate::life::wildlife) fn piglin_play(
        &mut self,
        w: &mut World,
        mobs: &[(usize, Mob)],
        seats: &mut BTreeMap<u64, u64>,
    ) -> BTreeMap<u64, Plan> {
        let mut plans = BTreeMap::new();
        let mut calves: Option<Vec<Mob>> = None;
        for &(index, me) in mobs {
            if me.kind != Piglin
                || !me.young
                || self.passengers.contains_key(&me.id)
                || self.jockeys.iter().any(|j| j.mount == me.id)
            {
                continue;
            }
            let draw = mix(w.seed() ^ me.id.rotate_left(23) ^ u64::from(self.entities[index].age));
            let riding = seats.contains_key(&me.id);
            let brain = self
                .brains
                .entry(me.id)
                .or_insert_with(|| Brain::new(me, self.time));
            let play = brain
                .play
                .unwrap_or_else(|| Play::wait(draw))
                .step(riding, draw);
            brain.play = Some(play);
            if riding {
                if !matches!(play, Play::Ride(_)) {
                    self.leave_hoglin(me.id, Some(seats));
                }
                continue;
            }
            if !matches!(play, Play::Seek(_))
                || brain.inspecting_gold()
                || brain.alarm.is_some_and(|a| a.until > self.time)
            {
                continue;
            }
            // Share the candidate list across seekers. Check the remaining
            // seats again for each approach, including arrivals this tick.
            let candidates = calves.get_or_insert_with(|| {
                mobs.iter()
                    .filter_map(|&(_, m)| {
                        (m.kind == Hoglin
                            && m.young
                            && !self.passengers.contains_key(&m.id)
                            && !self.leads.iter().any(|l| l.holds(m.id)))
                        .then_some(m)
                    })
                    .collect()
            });
            let Some((calf, level, d)) = candidates
                .iter()
                .filter_map(|&m| {
                    let d = dist(m.at, me.at);
                    if d >= 16. * 16. {
                        return None;
                    }
                    let level = self.jockeys.iter().filter(|j| j.mount == m.id).count();
                    if level >= HEIGHTS.len()
                        || !terrain::loaded_sight(
                            w,
                            above(me.at, me.eye_height()),
                            above(m.at, m.eye_height()),
                        )
                    {
                        return None;
                    }
                    Some((m, level, d))
                })
                .min_by(|a, b| a.2.total_cmp(&b.2).then(a.0.id.cmp(&b.0.id)))
            else {
                continue;
            };
            if d >= 1. {
                plans.insert(me.id, Plan::go(Goal::Follow, calf.at, 0.16).within(0.6));
                continue;
            }
            let at = position(calf.kind, calf.at, level).unwrap();
            if !clear(w, at)
                || !self.clear_of_travelers(w, Mob::unowned(Piglin, at, true), &self.growth_players)
            {
                continue;
            }
            let end = self
                .jockeys
                .iter()
                .rposition(|j| j.mount == calf.id)
                .map_or(self.jockeys.len(), |i| i + 1);
            self.jockeys.insert(
                end,
                Jockey {
                    mount: calf.id,
                    rider: me.id,
                },
            );
            seats.insert(me.id, calf.id);
            self.entities[index].at = at;
            let brain = self.brains.get_mut(&me.id).unwrap();
            brain.play = Some(Play::Ride(200 + (mix(draw) % 401) as u16));
            brain.navigation.clear_route();
        }
        plans
    }
}
