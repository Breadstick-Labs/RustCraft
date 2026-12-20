//! Loose blocks leave the terrain once and only write back on landing.
//! Store fractional progress with the world so a checkpoint can't lose a column.
use super::*;
use rustcraft_voxel::{machines::Machines, player};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(super) struct Falling {
    origin: Cell,
    id: u16,
    #[serde(default)]
    variant: u8,
    bottom: f32,
    speed: f32,
}

impl Falling {
    fn stack(&self) -> Stack {
        Stack {
            meta: u64::from(self.variant),
            ..Stack::one(self.id)
        }
    }
}

pub(super) fn loose(b: Block) -> bool {
    matches!(b, Block::Sand | Block::Gravel | Block::DragonEgg) || b.launch_id() == 252
}

fn unsupported(b: Block) -> bool {
    b.is_fluid() || matches!(b.launch_id(), 0 | 50 | 51 | 75 | 76 | 171)
}

// Powder can also settle in soft, replaceable cells such as a grass tuft.
// Keep the older launch materials' existing support rules.
pub(super) fn falls_through(id: u16, b: Block) -> bool {
    unsupported(b) || (id == 252 && crate::placement::replaceable(b))
}

pub(super) fn nearby(players: &[Point], p: Cell) -> bool {
    players
        .iter()
        .any(|pos| (p[0] as f32 - pos[0]).abs() < 144. && (p[2] as f32 - pos[2]).abs() < 144.)
}

impl Environment {
    /// Powder above water must fall into it. Only sides and the top can
    /// wet a stationary block without displacing the water itself.
    pub(crate) fn beside_water(w: &mut World, p: Cell, b: Block) -> Option<Block> {
        let hardened = b.hardened()?;
        SIDES
            .into_iter()
            .chain([[0, 1, 0]])
            .any(|d| get(w, add(p, d)).water_material().is_water())
            .then_some(hardened)
    }

    /// A stroke can shift a block over air or retract the head beneath it.
    /// Save that support check even if the frame changes haven't been drained.
    pub(crate) fn wake_shifted(&mut self, w: &mut World, t: u64, machines: &Machines) {
        for p in machines.changed_cells() {
            let Some(block) = w.edited_block(p) else {
                continue;
            };
            if loose(block)
                || (block.launch_id() == 171 && get(w, add(p, [0, -1, 0])) == Block::Air)
            {
                self.pending.schedule(t + 1, p);
            } else if unsupported(block) || crate::placement::replaceable(block) {
                let above = add(p, [0, 1, 0]);
                if loose(get(w, above)) {
                    self.pending.schedule(t + 1, above);
                }
            }
        }
    }

    /// A saved position can be buried while the visitor is offline. Prefer
    /// solid footing nearby. Only climb a continuous loose column or grown tree.
    pub(crate) fn clear_landing(w: &mut World, avatar: &mut player::Player) -> bool {
        use rustcraft_voxel::machines::PressureBody;
        let can_bury = |b: Block| loose(b) || b.launch_id() == 251;
        let tree = |b: Block| matches!(b.launch_id(), 17 | 151..=153) || b.natural_leaves();
        let Some((hit, block)) = player::occupied_cells(avatar.feet).find_map(|p| {
            let b = w.edited_block(p)?;
            let dry_plot =
                b == Block::Dirt && (avatar.feet[1] - p[1] as f32 - 15. / 16.).abs() < 0.0001;
            (can_bury(b)
                || (dry_plot
                    || tree(b)
                    || matches!(b, Block::Melon | Block::Pumpkin | Block::Cactus))
                    && PressureBody::Player.intersects(avatar.feet, p, b))
            .then_some((p, b))
        }) else {
            return false;
        };
        let [x, y, z] = avatar.feet.map(|v| v.floor() as i32);
        // A visitor on last night's cactus tip may need a step down.
        for level in [y - 1, y]
            .into_iter()
            .chain((block == Block::Cactus).then_some(y - 2))
        {
            for d in std::iter::once([0; 3]).chain(SIDES) {
                if let Some(feet) = player::standing_on(w, add([x, level, z], d))
                    && (feet[1] - avatar.feet[1]).abs() <= 1.
                {
                    avatar.relocate(feet);
                    return true;
                }
            }
        }
        for level in hit[1]..HEIGHT as i32 {
            let p = [hit[0], level, hit[2]];
            let Some(material) = w.edited_block(p) else {
                break;
            };
            if can_bury(block) {
                if !can_bury(material) {
                    break;
                }
            } else if !tree(block) || !tree(material) || level - hit[1] > 7 {
                break;
            } else if !material.natural_leaves() {
                continue;
            }
            if let Some(feet) = player::standing_on(w, p) {
                avatar.relocate(feet);
                return true;
            }
        }
        false
    }

    pub(crate) fn falling_blocks(&self) -> impl Iterator<Item = (Point, Stack, u16)> + '_ {
        self.falling.iter().map(|f| {
            let [x, _, z] = f.origin;
            let descent = (f.speed / 0.98 * 1024.).round() as u16;
            (
                [x as f32 + 0.5, f.bottom + 0.5, z as f32 + 0.5],
                f.stack(),
                descent,
            )
        })
    }

    pub(super) fn tick_gravity(&mut self, w: &mut World, t: u64, players: &[Point]) {
        for _ in 0..96 {
            let Some(p) = self.gravity.pop(t) else { break };
            if !nearby(players, p) {
                self.gravity.schedule(t + 100, p);
                continue;
            }
            let b = get(w, p);
            if let Some(solid) = Self::beside_water(w, p, b) {
                self.set(w, t, p, solid);
                continue;
            }
            if loose(b)
                && p[1] > 0
                && falls_through(b.launch_id(), get(w, add(p, [0, -1, 0])))
                && self.set(w, t, p, Block::Air)
            {
                // Removing the bottom block wakes the next *supported* layer.
                // It must see the gap for a full update before it, too, falls.
                self.falling.push(Falling {
                    origin: p,
                    id: b.launch_id(),
                    variant: b.variant(),
                    bottom: p[1] as f32,
                    speed: 0.,
                });
            }
        }
        // A lower block landing this tick becomes support for those behind it.
        let mut falling = std::mem::take(&mut self.falling);
        falling.sort_by(|a, b| a.bottom.total_cmp(&b.bottom));
        falling.retain_mut(|f| {
            if !nearby(players, f.origin) {
                return true;
            }
            let [x, _, z] = f.origin;
            f.speed += 0.04;
            let next = (f.bottom - f.speed).max(0.);
            f.speed *= 0.98;
            // Sweep every crossed cell. Tall drops can exceed one block/tick.
            for y in (next.floor() as i32..=f.bottom.floor() as i32).rev() {
                let material = w.get(x, y, z);
                if material.is_lower_slab() || matches!(material.launch_id(), 50 | 75 | 76 | 171) {
                    self.detached.push(([x, y, z], f.stack()));
                    return false;
                }
                // Only entering water stops a falling powder block. It
                // can pass entirely dry beside a waterfall.
                let supported = !falls_through(f.id, material);
                if supported || (f.id == 252 && material.is_water()) || (y == 0 && next == 0.) {
                    let p = [x, y + i32::from(supported), z];
                    let block = Block::from_item(f.id, f.variant.into()).filter(|&b| loose(b));
                    let landing = get(w, p);
                    // Only the final write occupies terrain. A visitor can
                    // still get out of the way during the descent.
                    if p[1] >= HEIGHT as i32
                        || !crate::placement::replaceable(landing)
                        || players
                            .iter()
                            .any(|&feet| player::occupied_cells(feet).any(|q| q == p))
                        || !block.is_some_and(|b| self.set(w, t, p, b))
                    {
                        // A player can fill two cells while this body is in
                        // flight. Keep the item outside the new obstruction.
                        let outlet = if landing.is_solid() {
                            Machines::drop_outlet(w, p, [0, 1, 0]).unwrap_or(p)
                        } else {
                            p
                        };
                        self.detached.push((outlet, f.stack()));
                    }
                    return false;
                }
            }
            f.bottom = next;
            true
        });
        self.falling = falling;
    }
}
