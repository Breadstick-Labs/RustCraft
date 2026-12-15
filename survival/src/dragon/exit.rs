//! The exit, reward and egg share a single footprint. Find a usable site
//! before committing any edits, including when the center has been mined.
use rustcraft_voxel::{Block, HEIGHT, World, realms::EXIT};

type Cell = [i32; 3];

fn disk([x, _, z]: Cell) -> impl Iterator<Item = (i32, i32, i32)> {
    (-3..=3).flat_map(move |i| {
        (-3..=3).filter_map(move |j| {
            let d = i * i + j * j;
            (d <= 12).then_some((x + i, z + j, d))
        })
    })
}

fn fits(world: &mut World, center: Cell) -> bool {
    let y = center[1];
    disk(center).all(|(x, z, d)| {
        let floor = world.get(x, y - 1, z);
        (matches!(floor, Block::Air | Block::Bedrock)
            || (floor == Block::EndStone && world.edited_block([x, y - 1, z]).is_none()))
            && (0..=if d == 0 { 4 } else { 2 }).all(|h| world.get(x, y + h, z) == Block::Air)
    })
}

fn site(world: &mut World, players: &[[f32; 3]], x: i32, z: i32) -> Option<Cell> {
    // A tower built by a player must not move the exit high above the
    // island. Only the natural surface sets the starting height.
    let surface = (0..HEIGHT as i32 - 5)
        .rev()
        .find(|&h| {
            disk([x, h, z]).any(|(i, j, _)| {
                world.get(i, h, j) == Block::EndStone && world.edited_block([i, h, j]).is_none()
            })
        })
        .unwrap_or(EXIT[1] - 1);
    let y = (surface + 1..HEIGHT as i32 - 4).find(|&y| fits(world, [x, y, z]))?;
    // A visitor at the center must not be trapped inside the post or
    // sent home by a field that materializes at their feet.
    let occupied = players.iter().any(|&[u, v, w]| {
        (x as f32 + 0.5 - u).abs() < 3.8
            && (z as f32 + 0.5 - w).abs() < 3.8
            && v < y as f32 + 5.0
            && v + 1.8 > y as f32 - 1.0
    });
    (!occupied).then_some([x, y, z])
}

pub(super) fn build(
    world: &mut World,
    players: &[[f32; 3]],
    changed: &mut Vec<Cell>,
) -> Option<[f32; 3]> {
    let [x, _, z] = EXIT;
    // Search the island in a stable order. Full-height builds can force
    // a neighboring location. Never clear them or write half a fountain.
    let center = (0_i32..=4).find_map(|r| {
        (-r..=r).find_map(|dx| {
            (-r..=r)
                .filter(|dz| dx.abs().max(dz.abs()) == r)
                .find_map(|dz| site(world, players, x + 8 * dx, z + 8 * dz))
        })
    })?;
    let [x, y, z] = center;
    let mut set = |x, y, z, block| {
        if world.set(x, y, z, block) {
            changed.push([x, y, z]);
        }
    };
    for (i, j, d) in disk(center) {
        set(i, y - 1, j, Block::Bedrock);
        let field = (1..7).contains(&d);
        set(
            i,
            y,
            j,
            if field {
                Block::EndPortal
            } else {
                Block::Bedrock
            },
        );
    }
    for h in 1..4 {
        set(x, y + h, z, Block::Bedrock);
    }
    set(x, y + 4, z, Block::DragonEgg);
    Some([x as f32 + 0.5, y as f32 + 1., z as f32 + 0.5])
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::dragon::{Dragon, Phase};
    use rustcraft_voxel::Generator;

    #[test]
    fn a_crowd_never_gets_buried_and_a_blocked_finish_survives_reload() {
        let mut world = World::with_generator(92, Generator::End);
        let mut visitors = Vec::new();
        for x in -4..=4 {
            for z in -4..=4 {
                let [u, h, v] = site(&mut world, &[], 8 * x, 8 * z).unwrap();
                visitors.push([u as f32 + 0.5, h as f32, v as f32 + 0.5]);
            }
        }
        let mut d = Dragon::new(92);
        d.health = 0;
        d.phase = Phase::Dying(199);
        let delayed = d.tick(&mut world, &visitors);
        assert!(delayed.changes.is_empty() && delayed.experience.is_none());
        assert_eq!(d.phase, Phase::Dying(200));
        let mut d: Dragon = serde_json::from_slice(&serde_json::to_vec(&d).unwrap()).unwrap();
        let released = visitors.pop().unwrap();
        let mut rewards = Vec::new();
        for _ in 0..60 {
            let tick = d.tick(&mut world, &visitors);
            if let Some((reward, xp)) = tick.experience {
                assert_eq!(xp, 20000);
                assert_eq!(tick.changes.len(), 78);
                rewards.push(reward);
            }
        }
        assert_eq!(rewards, [[released[0], released[1] + 1., released[2]]]);
        assert_eq!(d.phase, Phase::Finished);
    }
}
