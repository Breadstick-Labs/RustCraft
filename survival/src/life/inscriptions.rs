//! Signs keep the material and mount in the block state. Only a dependent
//! sign has an attachment entry. Side beams remain when their anchor goes.
use super::*;
use rustcraft_voxel::{
    shape,
    signs::{Board, Mount, ordinary_support, side},
};

fn turn(direction: Point, step: u8) -> u8 {
    let [x, _, z] = direction;
    if x == 0. && z == 0. {
        return 0;
    }
    let angle = x.atan2(-z) * (8. / std::f32::consts::PI);
    let steps = (angle / f32::from(step)).round() as i8;
    (steps * step as i8).rem_euclid(16) as u8
}

// A narrow underside must cover the center of the lower face. An upper
// slab, open hatch or horizontal chain leaves a gap above the hanging loop.
fn ceiling(w: &mut World, h: Cell, base: Block) -> Option<Mount> {
    if base.sign().is_some_and(|s| s.mount.hanging()) {
        return Some(Mount::Converging);
    }
    if !base.is_solid() || base.launch_id() == 18 {
        return None;
    }
    let neighbors = shape::horizontal(h, |q| at(w, q));
    if shape::full_face_with(base, [0, 1, 0], neighbors) {
        return Some(Mount::Parallel);
    }
    shape::at(base, neighbors, true)
        .parts()
        .iter()
        .any(|part| {
            part.min[1] == 0
                && [0, 2]
                    .into_iter()
                    .all(|i| part.min[i] <= 7 && part.max[i] >= 9)
        })
        .then_some(Mount::Converging)
}

pub(super) fn supported(w: &mut World, p: Cell, h: Cell) -> bool {
    let Some(s) = at(w, p).sign() else {
        return false;
    };
    let base = at(w, h);
    match s.mount {
        Mount::Wall | Mount::Post => ordinary_support(base),
        Mount::Converging | Mount::Parallel => ceiling(w, h, base).is_some(),
        Mount::Bracket => true,
    }
}

fn orient(
    w: &mut World,
    h: Cell,
    delta: Cell,
    aim: Aim,
    hanging: bool,
    sneak: bool,
) -> Option<(Mount, u8)> {
    let base = at(w, h);
    if !hanging {
        if !ordinary_support(base) {
            return None;
        }
        return if delta == [0, 1, 0] {
            Some((Mount::Post, turn(aim.direction, 1)))
        } else {
            Some((Mount::Wall, side(delta)?))
        };
    }
    if delta == [0, -1, 0] {
        let mount = ceiling(w, h, base)?;
        return if sneak || mount == Mount::Converging {
            Some((Mount::Converging, turn(aim.direction, 1)))
        } else {
            Some((Mount::Parallel, turn(aim.direction, 4)))
        };
    }
    let mut rotation = side(delta)?;
    if !base
        .sign()
        .is_some_and(|s| s.mount == Mount::Bracket && s.rotation % 8 == rotation % 8)
        && (!base.is_solid()
            || base.launch_id() == 18
            || !shape::full_face_with(base, delta.map(|n| -n), shape::horizontal(h, |q| at(w, q))))
    {
        return None;
    }
    // The beam runs along the attachment axis. Its face looks toward
    // the player, independently of which end touched the support.
    let [dx, _, dz] = delta;
    if dz as f32 * aim.direction[0] - dx as f32 * aim.direction[2] < 0. {
        rotation = (rotation + 8) % 16;
    }
    Some((Mount::Bracket, rotation))
}

impl Life {
    pub(super) fn place_sign(
        &mut self,
        w: &mut World,
        a: &mut Explorer,
        aim: Aim,
        player: Option<&Player>,
    ) -> Outcome {
        let mut out = Outcome::default();
        let Some((h, p)) = aim.hit else {
            return out;
        };
        let Some(held) = a.pack.items.belt[aim.slot] else {
            return out;
        };
        if !aim.can_place
            || !held.valid()
            || !a.item_set.allows(held)
            || !(0..HEIGHT as i32).contains(&p[1])
            || dist(aim.feet, center(h)) > 36.
            || dist(aim.feet, center(p)) > 36.
            || !aim.direction.iter().all(|v| v.is_finite())
        {
            return out;
        }
        let site = at(w, p);
        if !crate::placement::replaceable(site) || (site.is_fluid() && !site.is_water()) {
            return out;
        }
        let delta = std::array::from_fn(|i| p[i].saturating_sub(h[i]));
        let Some((mount, rotation)) = orient(
            w,
            h,
            delta,
            aim,
            held.id == 600,
            player.is_some_and(|p| p.sneaking),
        ) else {
            return out;
        };
        let board = Board {
            kind: held.meta as u8,
            mount,
            rotation,
            wet: site == Block::Water,
        };
        let Some(mut block) = board.block() else {
            return out;
        };
        if !a.item_set.supports_inscriptions() {
            // Historical oak placement carries only an attachment.
            if site != Block::Air || !at(w, h).is_solid() {
                return out;
            }
            block = match mount {
                Mount::Wall => Block::WallSign,
                Mount::Post => Block::StandingSign,
                _ => return out,
            };
        }
        let occupants = FarmOccupants {
            players: &self.growth_players,
            entities: &self.entities,
            user: Some(player.map_or(aim.feet, |p| p.feet)),
        };
        if mount == Mount::Bracket
            && self.placement_blocked(occupants, p, &shape::at(block, [Block::Air; 4], true))
        {
            return out;
        }
        if self.change(w, p, block) {
            self.furnishings.signs.insert(p, Default::default());
            if mount != Mount::Bracket {
                self.furnishings.attachments.insert(p, h);
            }
            self.open_sign(a, p, false);
            a.journal.use_item(held.id);
            if a.mode != crate::progress::Mode::Creative {
                consume(&mut a.pack.items.belt[aim.slot]);
            }
            out.changed = Some(p);
        }
        out
    }

    pub(super) fn detach_sign(&mut self, w: &mut World, p: Cell) {
        if self.furnishings.attachments.remove(&p).is_none() {
            return;
        }
        self.reconcile_station(p, Block::Air);
        let old = at(w, p);
        let fluid = if old.is_waterlogged() {
            Block::Water
        } else {
            Block::Air
        };
        if old.is_sign()
            && let Some(stack) = crate::placement::pick(old)
            && self.environment.set(w, self.time, p, fluid)
        {
            self.drop_stack(center(p), stack);
        }
    }

    pub(super) fn release_signs(&mut self, w: &mut World, h: Cell, displaced: bool) {
        if self.furnishings.attachments.is_empty() {
            return;
        }
        for axis in 0..3 {
            for direction in [-1, 1] {
                let mut p = h;
                p[axis] += direction;
                // A new block or piston head can already fill the old support cell.
                if self.furnishings.attachments.get(&p) == Some(&h)
                    && (displaced || !supported(w, p, h))
                {
                    self.detach_sign(w, p);
                }
            }
        }
    }
}
