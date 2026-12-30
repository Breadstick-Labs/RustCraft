//! A hanging strip needs either a solid backing or the same strip above.
//! The ceiling panel itself never hangs from another vine.
use super::*;
use rustcraft_voxel::shape;

const TOP: u8 = 1 << 3;
const SIDES_ONLY: u8 = 0b11_0011;

fn face(d: Cell) -> u8 {
    let axis = d.iter().position(|&v| v != 0).unwrap();
    1 << (2 * axis + usize::from(d[axis] > 0))
}

fn backing(w: &mut World, p: Cell, d: Cell) -> bool {
    let q = add(p, d);
    let base = get(w, q);
    if base.stair().is_some() {
        shape::full_face_with(base, d, shape::horizontal(q, |r| get(w, r)))
    } else {
        shape::full_face(base, d)
    }
}

fn supported(w: &mut World, p: Cell, mask: u8) -> u8 {
    let hanging = get(w, add(p, UP)).vine_faces() & SIDES_ONLY;
    let mut keep = mask & hanging;
    for (i, d) in Block::FACE_OFFSETS.into_iter().enumerate() {
        let bit = 1 << i;
        if mask & !keep & bit != 0 && backing(w, p, d) {
            keep |= bit;
        }
    }
    keep
}

/// A clicked backing takes precedence. On a shared cell try the remaining
/// supported faces in view order, never charging for an existing panel.
pub(crate) fn attach_vine(w: &mut World, p: Cell, clicked: Cell, look: [f32; 3]) -> Option<Block> {
    let old = get(w, p).vine_faces();
    let available = supported(w, p, (TOP | SIDES_ONLY) & !old);
    let (i, _) = Block::FACE_OFFSETS
        .into_iter()
        .enumerate()
        .filter(|(i, _)| available & (1 << i) != 0)
        .max_by(|(_, a), (_, b)| {
            let score = |&[x, y, z]: &Cell| {
                if [x, y, z] == clicked {
                    f32::INFINITY
                } else {
                    x as f32 * look[0] + y as f32 * look[1] + z as f32 * look[2]
                }
            };
            score(a).total_cmp(&score(b))
        })?;
    Block::vine(old | 1 << i)
}

pub(super) fn intact(w: &mut World, p: Cell, b: Block) -> bool {
    let mask = b.vine_faces();
    supported(w, p, mask) == mask
}

impl Environment {
    pub(in crate::environment) fn trim_vine(&mut self, w: &mut World, t: u64, p: Cell, b: Block) {
        let mask = b.vine_faces();
        let kept = supported(w, p, mask);
        if kept != mask {
            self.set(w, t, p, Block::vine(kept).unwrap_or(Block::Air));
        }
    }

    pub(super) fn spread_vine(&mut self, w: &mut World, t: u64, p: Cell, b: Block, bits: u64) {
        let mask = b.vine_faces();
        let d @ [x, _, z] = ADJ[(mix(bits) % 6) as usize];
        let next = add(p, d);
        if !w.contains_y(next[1]) {
            return;
        }
        let neighbor = get(w, next);
        if d[1] == 0 && mask & face(d) == 0 {
            if crowded(w, p, b) {
                return;
            }
            if backing(w, p, d) {
                self.set(w, t, p, Block::vine(mask | face(d)).unwrap());
            } else if neighbor == Block::Air {
                // Extend over a continuous wall before wrapping around a corner.
                let sides = [[-z, 0, x], [z, 0, -x]];
                for side in sides {
                    if mask & face(side) != 0 && backing(w, next, side) {
                        self.set(w, t, next, Block::vine(face(side)).unwrap());
                        return;
                    }
                }
                let back = [-x, 0, -z];
                for side in sides {
                    let around = add(next, side);
                    if mask & face(side) != 0
                        && get(w, around) == Block::Air
                        && backing(w, around, back)
                    {
                        self.set(w, t, around, Block::vine(face(back)).unwrap());
                        return;
                    }
                }
                if (bits >> 8).is_multiple_of(20) && backing(w, next, UP) {
                    self.set(w, t, next, Block::vine(TOP).unwrap());
                }
            }
            return;
        }
        let strips = mask & SIDES_ONLY & (bits >> 8) as u8;
        if d == UP {
            if backing(w, p, UP) {
                if mask & TOP == 0 {
                    self.set(w, t, p, Block::vine(mask | TOP).unwrap());
                }
                return;
            }
            if neighbor == Block::Air {
                if strips != 0
                    && !crowded(w, p, b)
                    && let Some(state) = Block::vine(supported(w, next, strips))
                {
                    self.set(w, t, next, state);
                }
                return;
            }
        }
        // Downward growth may join another strand and ignores the local cap.
        let below = add(p, DOWN);
        if strips != 0 && w.contains_y(below[1]) {
            let old = get(w, below);
            if (old == Block::Air || old.vine_faces() != 0) && strips & !old.vine_faces() != 0 {
                self.set(w, t, below, Block::vine(old.vine_faces() | strips).unwrap());
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Block::*;
    const P: Cell = [15, 116, -16];

    #[test]
    fn vine_panels_detach_independently_down_a_hanging_strand() {
        let mut w = World::with_generator(1, Generator::Void);
        let mut env = Environment::default();
        let below = add(P, DOWN);
        let east = add(P, [1, 0, 0]);
        let north = add(P, [0, 0, -1]);
        let above = add(P, UP);
        for p in [east, north, above] {
            env.set(&mut w, 1, p, Stone);
        }
        env.set(&mut w, 1, P, Block::vine(2 | 16 | TOP).unwrap());
        env.set(&mut w, 1, below, Block::vine(2 | 16).unwrap());
        for (p, root, hanging) in [(east, 16 | TOP, 16), (north, TOP, 0), (above, 0, 0)] {
            env.set(&mut w, 2, p, Air);
            for q in [P, below] {
                env.update(&mut w, 3, q, Default::default());
            }
            assert_eq!(get(&mut w, P), Block::vine(root).unwrap_or(Air));
            assert_eq!(get(&mut w, below), Block::vine(hanging).unwrap_or(Air));
        }
        assert!(env.detached.is_empty());
    }

    #[test]
    fn vine_growth_follows_walls_round_corners_and_merges_down_without_overwrite() {
        for (d, support, result, mask) in [
            ([1, 0, 0], [1, 0, -1], [1, 0, 0], 16),
            ([1, 0, 0], [0, 0, -1], [1, 0, -1], 1),
            ([1, 0, 0], [1, 0, 0], [0; 3], 2 | 16),
            (UP, [0, 1, -1], UP, 16),
            (UP, UP, [0; 3], TOP | 16),
            (DOWN, [1, -1, 0], DOWN, 2 | 16),
        ] {
            let mut w = World::with_generator(1, Generator::Void);
            let mut env = Environment::default();
            let b = Block::vine(16).unwrap();
            env.set(&mut w, 0, P, b);
            env.set(&mut w, 0, add(P, [0, 0, -1]), Stone);
            env.set(&mut w, 0, add(P, support), Stone);
            if d == DOWN {
                env.set(&mut w, 0, add(P, DOWN), Block::vine(2).unwrap());
            }
            let bits = (0..)
                .map(|n| (n << 16) | 0xff00)
                .find(|&n| ADJ[(mix(n) % 6) as usize] == d)
                .unwrap();
            env.spread_vine(&mut w, 1, P, b, bits);
            let target = add(P, result);
            assert_eq!(get(&mut w, target).vine_faces(), mask, "{d:?} {support:?}");
            assert!(intact(&mut w, target, Block::vine(mask).unwrap()));
            if result != [0; 3] {
                env.set(&mut w, 2, target, Torch);
                env.spread_vine(&mut w, 3, P, b, bits);
                assert_eq!(get(&mut w, target), Torch);
            }
        }
    }
}
