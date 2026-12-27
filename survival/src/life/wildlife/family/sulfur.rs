//! A swallowed block changes a hopping resident into a movable body.
//! Its material, momentum and countdown remain authoritative on the host.
use super::*;
use Creature::SulfurCube;

// Expired timers are removed on the turn they reach zero. Silently
// dropping a corrupt fuse would let the player shear live TNT back out.
pub(super) fn read_timers<'de, D: serde::Deserializer<'de>, const MAX: u8>(
    de: D,
) -> Result<BTreeMap<u64, u8>, D::Error> {
    let timers = BTreeMap::<u64, u8>::deserialize(de)?;
    if timers.values().any(|n| !(1..=MAX).contains(n)) {
        return Err(serde::de::Error::custom("invalid sulfur cube timer"));
    }
    Ok(timers)
}

#[derive(Clone, Copy)]
struct Material {
    horizontal: f32,
    lift: f32,
    bounce: f32,
    friction: f32,
    drag: f32,
    floats: bool,
}

impl Swallowed {
    fn material(self) -> Material {
        use Swallowed::*;
        // Unit impulses at a centre strike, followed by restitution,
        // surface friction, air drag and water behavior. Stone rises
        // preferentially, while ice retains horizontal velocity.
        let (horizontal, lift, bounce, friction, drag, floats) = match self {
            Stone => (0.099, 0.1728, 0.6, 0.3, 0.05, false),
            Wood => (0.495, 0.378, 0.9, 0.3, 0.01, true),
            Earth | Magma => (0.33, 0.216, 0.5, 0.3, 0.1, true),
            Metal => (0.0825, 0.063, 0.4, 0.4, 0.1, false),
            Coral => (0.73, 0.216, 0.5, 0.2, 0.01, false),
            Wool => (0.33, 0.432, 1., 0.3, 1.8, true),
            PackedIce | BlueIce => (0.1325, 0.054, 0.1, 0.05, 0.01, false),
            Mushroom => (0.033, 0.0216, 0.1, 0.05, 0.01, false),
            Honeycomb => (0.495, 0.324, 0., 2., 0.01, false),
            SoulSand => (0.0495, 0.0324, 0.2, 1., 0.01, false),
            Tnt => (0.33, 0.216, 0.5, 0.3, 0.3, true),
        };
        Material {
            horizontal,
            lift,
            bounce,
            friction,
            drag,
            floats,
        }
    }
}

impl Families {
    pub(in crate::life) fn eject(&mut self, id: u64) -> Option<Stack> {
        self.flight.remove(&id);
        self.pickup_delay.remove(&id);
        self.rebounds.remove(&id);
        self.primer.remove(&id);
        self.fox_chew.remove(&id);
        self.carried.remove(&id)
    }

    pub(in crate::life) fn equip_cube(&mut self, id: u64, item: Stack, material: Swallowed) {
        self.carried.insert(id, item);
        self.rebounds.remove(&id);
        if material == Swallowed::BlueIce {
            // Schedule the first ground check, preserving momentum if the
            // previous block was already moving. Only idle checks use zero.
            self.flight.entry(id).or_default();
        }
    }

    pub(in crate::life) fn prime_cube(&mut self, id: u64, ticks: u8) -> bool {
        if self.carried.get(&id) != Some(&Stack::one(46)) || self.primer.contains_key(&id) {
            return false;
        }
        self.primer.insert(id, ticks);
        true
    }

    /// Direct hits lower on the body transfer more power into lift.
    /// Keep existing airborne momentum. A hit during the flight can
    /// add lift or reverse the previous horizontal direction.
    pub(in crate::life) fn launch_cube(
        &mut self,
        e: &Entity,
        direction: Point,
        force: f32,
        height: f32,
    ) -> bool {
        if e.health == 0 || !matches!(e.body, Body::Creature(SulfurCube)) {
            return false;
        }
        let Some(group) = self.carried.get(&e.id).and_then(|&s| Swallowed::of(s)) else {
            return false;
        };
        let m = group.material();
        let v = self.flight.entry(e.id).or_default();
        let length = direction[0].hypot(direction[2]).max(0.001);
        let power = force.clamp(0., 64.).sqrt();
        let approach = 1. - (0.5 - height).clamp(0., 0.5) * 4. / 3.;
        let rise = 1. - (height - 0.5).clamp(0., 0.5) * 4. / 3.;
        for axis in [0, 2] {
            v[axis] = ((v[axis] * 0.5)
                + direction[axis] / length * m.horizontal * approach * power)
                .clamp(-5., 5.);
        }
        v[1] = (v[1].max(0.) * 0.5 + m.lift * rise * power).min(4.);
        true
    }
}

// A launched body can cross fire, unlike a walking creature choosing a
// safe path. Resolve real collision shapes without loading new columns.
fn clear(w: &World, me: Mob, dest: Point) -> bool {
    let r = me.radius();
    let [x, y, z] = dest;
    let low = [x - r, y, z - r];
    let high = [x + r, y + me.height(), z + r];
    if y < w.min_y() as f32 || high[1] > w.max_y() as f32 {
        return false;
    }
    let from = cell(low);
    let to = cell(high);
    for x in from[0]..=to[0] {
        for z in from[2]..=to[2] {
            for y in (from[1] - 1).max(w.min_y())..=to[1] {
                let at = [x, y, z];
                let Some(b) = w.loaded_block(at) else {
                    return false;
                };
                if b == Block::Air || y < from[1] && !b.tall_barrier() {
                    continue;
                }
                let shape = rustcraft_voxel::shape::resolve(b, at, true, |p| {
                    w.loaded_block(p).unwrap_or(Block::Air)
                });
                if shape.parts().iter().any(|part| {
                    (0..3).all(|axis| {
                        let d = at[axis] as f32;
                        low[axis] < d + f32::from(part.max[axis]) / 16.
                            && high[axis] > d + f32::from(part.min[axis]) / 16.
                    })
                }) {
                    return false;
                }
            }
        }
    }
    true
}

fn advance(w: &World, me: Mob, pos: &mut Point, v: &mut Point, m: Material) -> bool {
    let wet = w.loaded_block(cell(*pos)).is_some_and(|b| b.is_water());
    let grounded = !clear(w, me, above(*pos, -0.004));
    if grounded && !wet && *v == [0.; 3] {
        return false;
    }
    let mut bounced = false;
    if (v[0] != 0. || v[2] != 0.)
        && rustcraft_voxel::player::body_contact(*pos, me.radius(), me.height(), |p| {
            w.loaded_block(p).unwrap_or(Block::Air)
        })
        .climbing
    {
        v[1] = v[1].max(0.2);
    }
    if wet {
        for speed in &mut *v {
            *speed *= 0.85;
        }
        v[1] += if m.floats { 0.05 } else { -0.03 };
    }
    let steps = (v.iter().map(|n| n.abs()).fold(0., f32::max) * 12.)
        .ceil()
        .clamp(1., 60.) as usize;
    for _ in 0..steps {
        for i in [1, 0, 2] {
            if v[i] == 0. {
                continue;
            }
            let step = v[i] / steps as f32;
            let mut next = *pos;
            next[i] += step;
            if clear(w, me, next) {
                *pos = next;
                continue;
            }
            let mut low = 0.;
            let mut high = 1.;
            for _ in 0..7 {
                let t = (low + high) * 0.5;
                next[i] = pos[i] + step * t;
                if clear(w, me, next) {
                    low = t;
                } else {
                    high = t;
                }
            }
            pos[i] += step * low;
            // One audible contact per tick, even at a corner. Ignore
            // correction of a resting body against the floor.
            bounced |= v[i].abs() > 0.08;
            v[i] *= -m.bounce;
            if v[i].abs() < 0.08 {
                v[i] = 0.;
            }
        }
    }
    let landed = grounded || !clear(w, me, above(*pos, -0.004));
    for axis in [0, 2] {
        v[axis] *= if landed {
            1. - 0.4 * m.friction
        } else {
            1. - 0.09 * m.drag
        };
        if v[axis].abs() < 0.004 {
            v[axis] = 0.;
        }
    }
    if !wet {
        if !landed || v[1] != 0. {
            v[1] = ((v[1] - 0.08) * (1. - 0.02 * m.drag)).max(-3.9);
        }
        if landed && v[1].abs() < 0.08 {
            v[1] = 0.;
        }
    }
    bounced
}

impl Life {
    pub(in crate::life::wildlife) fn move_sulfur(
        &mut self,
        w: &mut World,
        index: usize,
        s: &Senses,
        actions: &mut Vec<Action>,
    ) -> bool {
        let me = s.me;
        let id = me.id;
        let Some(material) = self.carried(&self.entities[index]).and_then(Swallowed::of) else {
            return false;
        };
        self.brains.remove(&id);
        if w.loaded_block(cell(me.at)).is_none() {
            return true;
        }
        if material == Swallowed::Magma && self.time.is_multiple_of(10) {
            for &(other, mob) in s.others {
                if mob.id == id
                    || mob.kind.fireproof()
                    || self.alchemy.fireproof(mob.id)
                    || (mob.kind == SulfurCube && self.families.carried.contains_key(&mob.id))
                {
                    continue;
                }
                if mob.overlaps(me) {
                    let e = &mut self.entities[other];
                    if combat::storm_protected(&self.creature_recovery, e, self.time) {
                        continue;
                    }
                    let damage = self.alchemy.damage(e, 1);
                    crate::life::rescue::hands!(self).burn(e, damage, &mut self.alchemy, self.time);
                }
            }
        }
        let center = cell(above(me.at, 0.49));
        if material == Swallowed::Tnt {
            let burning = self.burning.remove(&id).is_some();
            if let Some(left) = self.families.primer.get_mut(&id) {
                *left = left.saturating_sub(1);
                if *left == 0 {
                    self.families.eject(id);
                    self.entities[index].health = 0;
                    actions.push(Action::Blast(id, center.map(|n| n as f32 + 0.5), 3));
                    return true;
                }
            } else if burning
                || me.touches_heat(w)
                || self.machines.signal(center) > 0
                || self.machines.adjacent(w, center) > 0
            {
                self.families.prime_cube(id, 120);
            }
        }
        let motion = self.families.flight.remove(&id);
        let mut velocity = motion.unwrap_or_default();
        if let Some(point) = s.lead {
            for i in 0..3 {
                velocity[i] += ((point[i] - me.at[i]) * 0.03).clamp(-0.13, 0.13);
            }
        }
        let pos = &mut self.entities[index].at;
        if advance(w, me, pos, &mut velocity, material.material()) {
            self.families.rebounds.insert(id, self.time);
        }
        if velocity != [0.; 3] {
            self.families.flight.insert(id, velocity);
        }
        // Activate on equip, landing and grounded cell changes. A low
        // airborne crossing and an unloaded corner are not support.
        if material == Swallowed::BlueIce
            && (motion == Some([0.; 3]) || pos[1] < me.at[1] || cell(*pos) != cell(me.at))
            && clear(w, me, *pos)
            && !clear(w, me, above(*pos, -0.004))
        {
            let ground = cell(above(*pos, -1.));
            // Source water strictly within three blocks of the centre.
            self.freeze_disk(
                w,
                ground,
                8,
                &s.players
                    .iter()
                    .filter(|p| p.active)
                    .map(|p| p.feet)
                    .collect::<Vec<_>>(),
            );
        }
        true
    }

    pub(in crate::life::wildlife) fn sulfur_destination(
        &self,
        w: &mut World,
        s: &Senses,
    ) -> Option<Plan> {
        if let Some(player) = s.visible_player(w, 10., |p| {
            p.active
                && if s.me.young {
                    p.held == 341
                } else {
                    Swallowed::of(Stack::one(p.held)).is_some()
                }
        }) {
            let speed = if s.me.young { 0.066 } else { 0.095 };
            return Some(Plan::go(Goal::Follow, player.feet, speed).within(1.));
        }
        if s.me.young || self.families.pickup_delay.contains_key(&s.me.id) {
            return None;
        }
        let mut best = None;
        let mut distance = 64.;
        for e in &self.entities {
            let Body::Drop(stack) = e.body else {
                continue;
            };
            let d = dist(s.me.at, e.at);
            if e.health != 0
                && d < distance
                && Swallowed::of(stack).is_some()
                && gifts::visible(w, above(s.me.at, 0.35), e.at)
            {
                distance = d;
                best = Some(Plan::go(Goal::Follow, e.at, 0.10).within(0.32));
            }
        }
        best
    }
}
