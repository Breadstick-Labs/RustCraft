//! Loose blocks leave the terrain once and only write back on landing.
//! Store fractional progress with the world so a checkpoint can't lose a column.
use super::*;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(super) struct Falling {
    origin: Cell,
    id: u16,
    bottom: f32,
    speed: f32,
}

pub(super) fn loose(b: Block) -> bool {
    matches!(b, Block::Sand | Block::Gravel | Block::DragonEgg)
}

pub(super) fn unsupported(b: Block) -> bool {
    b.is_fluid() || matches!(b.launch_id(), 0 | 50 | 51 | 75 | 76)
}

pub(super) fn nearby(players: &[Point], p: Cell) -> bool {
    players
        .iter()
        .any(|pos| (p[0] as f32 - pos[0]).abs() < 144. && (p[2] as f32 - pos[2]).abs() < 144.)
}

impl Environment {
    pub(crate) fn falling_blocks(&self) -> impl Iterator<Item = (Point, u16, u16)> + '_ {
        self.falling.iter().map(|f| {
            let [x, _, z] = f.origin;
            let descent = (f.speed / 0.98 * 1024.).round() as u16;
            (
                [x as f32 + 0.5, f.bottom + 0.5, z as f32 + 0.5],
                f.id,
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
            if loose(b)
                && p[1] > 0
                && unsupported(get(w, add(p, [0, -1, 0])))
                && self.set(w, t, p, Block::Air)
            {
                // Removing the bottom block wakes the next *supported* layer.
                // It must see the gap for a full update before it, too, falls.
                self.falling.push(Falling {
                    origin: p,
                    id: b.launch_id(),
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
                if matches!(material.launch_id(), 50 | 75 | 76) {
                    self.detached.push(([x, y, z], Stack::one(f.id)));
                    return false;
                }
                if !unsupported(material) || (y == 0 && next == 0.) {
                    let p = [x, y + i32::from(!unsupported(material)), z];
                    let block = Block::from_launch_id(f.id).filter(|&b| loose(b));
                    if p[1] >= HEIGHT as i32
                        || !crate::placement::replaceable(get(w, p))
                        || !block.is_some_and(|b| self.set(w, t, p, b))
                    {
                        // A player filled the landing space while it was moving.
                        self.detached.push((p, Stack::one(f.id)));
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
