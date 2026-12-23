//! One resolver for hand placement, neighbor updates and falling frames.
use super::{Block, Cell, Player, World, replaceable, support, supports};

/// Only an upright transmits support at zero cost. An adjacent run costs
/// one step even if its frame rests directly on the ground. Neighbor changes
/// are scheduled through Environment::set until distances stop changing.
pub(crate) fn scaffold_state(w: &mut World, [x, y, z]: Cell, wet: bool) -> Block {
    let below = [x, y - 1, z];
    let upright = w.get(x, y - 1, z).scaffolding();
    let mut distance = if let Some((d, _, _)) = upright {
        d
    } else if w.contains_y(y - 1) && supports(w, below, Block::Scaffolding, support::FLOOR) {
        0
    } else {
        7
    };
    if distance > 1 {
        for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
            if let Some((d, _, _)) = w.get(x + dx, y, z + dz).scaffolding() {
                distance = distance.min(d + 1);
            }
        }
    }
    Block::scaffold(distance, distance > 0 && upright.is_none(), wet)
}

fn extension(hit: Cell, adjacent: Cell, [dx, dy, dz]: [f32; 3], player: Option<&Player>) -> Cell {
    let inside = player.is_some_and(|p| p.eye().floor().as_ivec3().to_array() == hit);
    let horizontal = if dx.abs() > dz.abs() {
        [dx.signum() as i32, 0, 0]
    } else {
        [0, 0, dz.signum() as i32]
    };
    if player.is_some_and(|p| p.sneaking) {
        if !inside {
            return std::array::from_fn(|i| adjacent[i] - hit[i]);
        }
        if dy.abs() > dx.abs().max(dz.abs()) {
            return [0, dy.signum() as i32, 0];
        }
        return horizontal;
    }
    let bridge = if inside {
        dy < -std::f32::consts::FRAC_1_SQRT_2
    } else {
        adjacent[1] > hit[1]
    };
    if bridge { horizontal } else { [0, 1, 0] }
}

pub(crate) fn scaffold_edit(
    w: &mut World,
    (hit, adjacent): (Cell, Cell),
    look: [f32; 3],
    player: Option<&Player>,
) -> Option<(Cell, Block)> {
    let extending = w.get(hit[0], hit[1], hit[2]).scaffolding().is_some();
    let mut p = adjacent;
    if extending {
        let step = extension(hit, adjacent, look, player);
        if step == [0; 3] {
            return None;
        }
        p = hit;
        let mut crossed = 0;
        loop {
            p = std::array::from_fn(|i| p[i] + step[i]);
            if !w.contains_y(p[1]) {
                return None;
            }
            if w.get(p[0], p[1], p[2]).scaffolding().is_none() {
                break;
            }
            crossed += 1;
            if step[1] == 0 && crossed > 6 {
                return None;
            }
        }
    }
    if !w.contains_y(p[1]) {
        return None;
    }
    let old = w.get(p[0], p[1], p[2]);
    if !replaceable(old) {
        return None;
    }
    let next = scaffold_state(w, p, old.is_water_source());
    (extending || !matches!(next.scaffolding(), Some((7, _, _)))).then_some((p, next))
}

#[cfg(test)]
mod tests;
