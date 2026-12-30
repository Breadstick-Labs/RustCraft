//! Seats and item frames are attached to a face. The terrain stays usable
//! and provides the same hit and reach check on the host and local game.
use super::*;
use crate::furnishings::{Cushion, ItemFrame, near};
use rustcraft_voxel::{player::standing_on, shape};

#[cfg(test)]
mod tests;

fn support(w: &mut World, p: Cell, normal: [i8; 3]) -> bool {
    if !w.contains_y(p[1]) || at(w, p) != Block::Air {
        return false;
    }
    let back = normal.map(|v| -i32::from(v));
    let h = std::array::from_fn(|i| p[i] + back[i]);
    shape::full_face_with(at(w, h), back, shape::horizontal(h, |q| at(w, q)))
}

// Cover the entire cushion footprint with one flat face. Lower slabs can
// hold it at half height. A narrow fence post or open stair cannot.
fn seat_height(w: &mut World, p: Cell) -> Option<u8> {
    let [x, y, z] = p;
    if !w.contains_y(y) || at(w, p) != Block::Air || !w.contains_y(y - 1) {
        return None;
    }
    let h = [x, y - 1, z];
    let block = at(w, h);
    if block.is_fluid()
        || block.is_waterlogged()
        || matches!(block, Block::MagmaBlock | Block::Cactus)
    {
        return None;
    }
    let shape = shape::at(block, shape::horizontal(h, |q| at(w, q)), true);
    let top = shape.parts().iter().map(|b| b.max[1]).max()?;
    (top <= 16
        && shape.parts().iter().any(|b| {
            b.max[1] == top && [0, 2].into_iter().all(|i| b.min[i] <= 1 && b.max[i] >= 15)
        }))
    .then_some(top)
}

impl Life {
    pub(super) fn frame_on_face(&self, (support, cell): (Cell, Cell)) -> Option<ItemFrame> {
        self.furnishings
            .frames
            .get(&cell)
            .copied()
            .filter(|frame| frame.support(cell) == support)
    }

    pub(super) fn cushion_seat(&self, p: Cell, owner: u64) -> Option<Point> {
        let c = self.furnishings.cushions.get(&p)?;
        (c.rider == Some(owner)).then(|| c.seated(p))
    }

    fn release_display(&mut self, p: Cell, free: bool) {
        if let Some(c) = self.furnishings.cushions.remove(&p)
            && !free
        {
            self.drop_stack(c.seated(p), c.item());
        }
        if let Some(f) = self.furnishings.frames.remove(&p) {
            if let Some(s) = f.item {
                self.drop_stack(center(p), s);
            }
            if !free {
                self.drop_stack(center(p), f.item_form());
            }
        }
    }

    pub(super) fn furnish_ship(&mut self, w: &mut World, p: Cell, normal: [i8; 3]) {
        let backing = std::array::from_fn(|i| p[i] - i32::from(normal[i]));
        if w.edited_block(p).is_some()
            || w.edited_block(backing).is_some()
            || self.furnishings.cushions.contains_key(&p)
            || self.furnishings.paintings.contains_key(&p)
            || !support(w, p, normal)
        {
            return;
        }
        self.furnishings.frames.entry(p).or_insert(ItemFrame {
            normal,
            glow: false,
            rotation: 0,
            item: Some(Stack::one(842)),
        });
    }

    pub(super) fn check_displays(&mut self, w: &mut World, players: &[Point]) {
        let furnishings = &self.furnishings;
        if furnishings.frames.is_empty() && furnishings.cushions.is_empty() {
            return;
        }
        let mut broken = std::collections::BTreeSet::new();
        for &feet in players {
            for (&p, c) in near(&furnishings.cushions, feet) {
                if seat_height(w, p) != Some(c.height) {
                    broken.insert(p);
                }
            }
            for (&p, f) in near(&furnishings.frames, feet) {
                if !support(w, p, f.normal) {
                    broken.insert(p);
                }
            }
        }
        for p in broken {
            self.release_display(p, false);
        }
    }

    pub(super) fn display_action(
        &mut self,
        w: &mut World,
        a: &mut Explorer,
        aim: Aim,
        cmd: Command,
        player: Option<&Player>,
    ) -> Option<Outcome> {
        let (h, p) = aim.hit?;
        let held = a.held(aim.slot);
        let placing = held.filter(|s| {
            matches!(cmd, Command::Use)
                && (s.is_cushion() || matches!(s.id, 838 | 839))
                && s.valid()
        });
        if self.furnishings.cushions.is_empty()
            && self.furnishings.frames.is_empty()
            && placing.is_none()
        {
            return None;
        }
        if dist(aim.feet, center(h)) > 36.
            || !w.contains_y(h[1])
            || h[0].unsigned_abs().max(h[2].unsigned_abs()) >= 16_000_000
            || h.iter()
                .zip(p)
                .map(|(&x, y)| u64::from(x.abs_diff(y)))
                .sum::<u64>()
                != 1
        {
            return None;
        }
        let normal = std::array::from_fn(|i| (p[i] - h[i]) as i8);
        let free = a.mode == crate::progress::Mode::Creative;
        let seat = self
            .furnishings
            .cushions
            .get(&p)
            .copied()
            .filter(|_| normal == [0, 1, 0]);
        let frame = self.frame_on_face((h, p));
        if seat.is_none() && frame.is_none() && placing.is_none() {
            return None;
        }
        // The terrain ray reaches the backing face even through a resident
        // or vehicle. Let the normal action dispatch handle a nearer target.
        let (eye, reach) = mechanisms::craft_ray(w, aim, player);
        let resident = if matches!(cmd, Command::Attack) {
            let mount = match a.mount {
                Some(Ride::Horse(id)) => Some(id),
                _ => None,
            };
            self.creature_target_except(eye, aim.direction, reach, mount)
                .is_some()
        } else {
            self.animal_target(w, aim, player).is_some()
        };
        if resident
            || self
                .fleet
                .target_except(eye, aim.direction, reach, a.craft_ticket())
                .is_some()
        {
            return None;
        }
        let mut out = Outcome::default();
        if seat.is_some() || frame.is_some() {
            match cmd {
                Command::PickBlock if free => {
                    let picked = seat.map(Cushion::item).or_else(|| {
                        frame.map(|f| {
                            f.item
                                .filter(|s| s.creative_copyable())
                                .unwrap_or_else(|| f.item_form())
                        })
                    })?;
                    if let Some(old) = a.held_mut(aim.slot).replace(picked) {
                        self.discard_home(old);
                    }
                }
                Command::Attack => {
                    if let Some(s) = frame.and_then(|f| f.item) {
                        let display = self.furnishings.frames.get_mut(&p)?;
                        display.item = None;
                        display.rotation = 0;
                        if !free || s.has_payload() {
                            self.drop_stack(center(p), s);
                        }
                    } else {
                        self.release_display(p, free);
                        if a.mount == Some(Ride::Cushion(p)) {
                            a.mount = None;
                            a.reset_fall();
                        }
                    }
                    self.machines
                        .vibrate_from(w, p, self.time, 12, Some(a.owner));
                }
                Command::Use if seat.is_some() => {
                    let seat = seat?;
                    if !player.is_some_and(|p| p.sneaking)
                        && a.mount.is_none()
                        && seat.rider.is_none()
                        && seat_height(w, p) == Some(seat.height)
                        && standing_on(w, h).is_some()
                    {
                        self.furnishings.cushions.get_mut(&p)?.rider = Some(a.owner);
                        a.mount = Some(Ride::Cushion(p));
                        a.reset_fall();
                        out.teleport = Some(seat.seated(p));
                        self.machines
                            .vibrate_from(w, p, self.time, 6, Some(a.owner));
                    }
                }
                Command::Use => {
                    let mut display = frame?;
                    if !support(w, p, display.normal) {
                        return Some(out);
                    }
                    if display.item.is_some() {
                        display.rotation = (display.rotation + 1) % 8;
                    } else {
                        // An empty frame claims the press even with empty hands.
                        // Try the other hand here so the wall behind never acts.
                        let hand = if held.is_none() {
                            super::Hand::Off
                        } else {
                            a.acting
                        };
                        let source = a.stack_in_mut(hand, aim.slot);
                        let Some(s) = source.filter(|&s| {
                            s.valid() && self.exact_home(s) && (!free || s.creative_copyable())
                        }) else {
                            return Some(out);
                        };
                        display.item = Some(Stack { count: 1, ..s });
                        if !free {
                            consume(source);
                        }
                        a.interaction.hand = hand;
                        a.journal.use_item(s.id);
                    }
                    self.furnishings.frames.insert(p, display);
                    self.machines
                        .vibrate_from(w, p, self.time, 3, Some(a.owner));
                }
                _ => return None,
            }
            return Some(out);
        }
        let s = placing?;
        if self.furnishings.occupied(p)
            || !aim.can_place
            || p[0].unsigned_abs().max(p[2].unsigned_abs()) >= 16_000_000
        {
            return Some(out);
        }
        if s.is_cushion() {
            if normal != [0, 1, 0] {
                return Some(out);
            }
            let Some(height) = seat_height(w, p) else {
                return Some(out);
            };
            self.furnishings.cushions.insert(
                p,
                Cushion {
                    color: (s.id - 800) as u8,
                    height,
                    rider: None,
                },
            );
        } else {
            if !support(w, p, normal) {
                return Some(out);
            }
            self.furnishings.frames.insert(
                p,
                ItemFrame {
                    normal,
                    glow: s.id == 839,
                    rotation: 0,
                    item: None,
                },
            );
        }
        a.journal.use_item(s.id);
        if !free {
            consume(a.held_mut(aim.slot));
        }
        self.machines
            .vibrate_from(w, p, self.time, 14, Some(a.owner));
        Some(out)
    }
}
