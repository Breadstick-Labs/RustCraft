//! Resolve the generator's starting point against the current terrain.
//! Choosing a position never changes a block or a saved station.
use super::{Block, HEIGHT, Player, World, blocked, standing_on};

const SIDES: [[i32; 2]; 4] = [[1, 0], [-1, 0], [0, 1], [0, -1]];

fn exposed(world: &mut World, [x, y, z]: [f32; 3]) -> bool {
    SIDES.into_iter().any(|[dx, dz]| {
        (y.floor() as i32 - 1..=(y + HEIGHT - 0.0001).floor() as i32).any(|h| {
            matches!(
                world.get(x.floor() as i32 + dx, h, z.floor() as i32 + dz),
                Block::Fire
                    | Block::SoulFire
                    | Block::MagmaBlock
                    | Block::Lava
                    | Block::FlowingLava
                    | Block::Cactus
            )
        })
    })
}

impl Player {
    /// New arrival or return without a usable bed. Preserve the generator's
    /// column when its original floor is still safe.
    pub fn at_spawn(world: &mut World) -> Self {
        let mut player = Self::in_world(world);
        let [x, y, z] = player.feet.map(|v| v.floor() as i32);
        if let Some(p) = standing_on(world, [x, y - 1, z])
            && !exposed(world, p)
        {
            player.relocate(p);
            return player;
        }

        // Scan at most 17 x 17 columns. Prefer distance in three dimensions
        // over the roof of a tall building or the bottom of a mined shaft.
        // A clear tile by heat is preferable to unsupported air.
        let mut best = None;
        for dx in -8i32..=8 {
            for dz in -8i32..=8 {
                for h in world.min_y()..world.max_y() {
                    let Some(p) = standing_on(world, [x + dx, h, z + dz]) else {
                        continue;
                    };
                    let d = (dx * dx + dz * dz) as f32 + (p[1] - y as f32).powi(2);
                    let rank = (exposed(world, p), d);
                    if best.is_none_or(|(old, _)| rank < old) {
                        best = Some((rank, p));
                    }
                }
            }
        }
        // A completely flooded or empty region can lack any safe support.
        // Keep terrain intact and start above the build limit in that case.
        player.relocate(best.map_or(
            [x as f32 + 0.5, world.max_y() as f32 + 2., z as f32 + 0.5],
            |(_, p)| p,
        ));
        player
    }

    /// Only move a genuinely obstructed visitor. A free airborne or
    /// swimming pose must survive reload. Never cross a sealed wall.
    pub fn recover_obstruction(&mut self, world: &mut World) -> bool {
        if !self.obstructed_by_edit(world) || !blocked(world, self.feet.into()) {
            return false;
        }
        // A blocked initial checkpoint can use the full spawn search.
        // Unrelated saved positions only get an adjacent step or recenter.
        if self.feet == Self::in_world(world).feet {
            self.relocate(Self::at_spawn(world).feet);
            return true;
        }
        let [x, y, z] = self.feet.map(|v| v.floor() as i32);
        for h in [y - 1, y, y - 2] {
            for [dx, dz] in std::iter::once([0, 0]).chain(SIDES) {
                if let Some(p) = standing_on(world, [x + dx, h, z + dz])
                    && (dx != 0 || dz != 0 || p[1] == self.feet[1])
                    && (p[1] - self.feet[1]).abs() <= 1.
                    && !exposed(world, p)
                {
                    self.relocate(p);
                    return true;
                }
            }
        }
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Generator;

    #[test]
    fn spawn_uses_real_floor_and_headroom_and_respects_edits() {
        let mut w = World::new(77);
        let [x, y, z] = w.generator().spawn(w.seed());
        for dx in -3..=3 {
            for dz in -3..=3 {
                w.set(x + dx, y - 1, z + dz, Block::Stone);
                for dy in 0..=3 {
                    w.set(x + dx, y + dy, z + dz, Block::Air);
                }
            }
        }
        let original = Player::in_world(&w);
        assert_eq!(Player::at_spawn(&mut w).feet, original.feet);
        w.set(x, y - 1, z, Block::Slab);
        let half = Player::at_spawn(&mut w);
        assert_eq!(half.feet[1], y as f32 - 0.5);
        for b in [
            Block::Stone,
            Block::Chest,
            Block::Water,
            Block::Lava,
            Block::Fire,
            Block::Cactus,
            Block::EndPortal,
            Block::NetherPortal,
        ] {
            w.set(x, y + 1, z, b);
            let moved = Player::at_spawn(&mut w);
            assert_ne!(moved.feet, half.feet, "{b:?}");
            assert!(!blocked(&mut w, moved.feet.into()));
            assert!(!exposed(&mut w, moved.feet));
            assert_eq!(w.get(x, y + 1, z), b);
        }
        w.set(x, y + 1, z, Block::Air);
        w.set(x, y - 1, z, Block::Stone);
        w.set(x + 1, y, z, Block::Lava);
        assert_ne!(Player::at_spawn(&mut w).feet, original.feet);
    }

    #[test]
    fn empty_volume_has_a_bounded_non_destructive_fallback() {
        let mut w = World::with_generator(5, Generator::End);
        let [x, _, z] = w.generator().spawn(w.seed());
        for dx in -8..=8 {
            for dz in -8..=8 {
                for y in 0..crate::HEIGHT as i32 {
                    if w.get(x + dx, y, z + dz) != Block::Air {
                        w.set(x + dx, y, z + dz, Block::Air);
                    }
                }
            }
        }
        let mut before = Vec::new();
        w.snapshot().write_to(&mut before).unwrap();
        let p = Player::at_spawn(&mut w);
        assert!(p.feet[1] >= crate::HEIGHT as f32);
        let mut after = Vec::new();
        w.snapshot().write_to(&mut after).unwrap();
        assert_eq!(before, after);
    }

    #[test]
    fn recovery_preserves_free_poses_and_checks_both_sides_of_an_edge() {
        let mut w = World::new(5);
        let mut p = Player::in_world(&w);
        p.relocate([15.9, 115., 0.5]);
        for x in 14..=17 {
            w.set(x, 114, 0, Block::Stone);
            for y in 115..118 {
                w.set(x, y, 0, Block::Air);
            }
        }
        w.set(15, 115, 0, Block::Water);
        assert!(!p.recover_obstruction(&mut w));
        w.set(15, 115, 0, Block::Air);
        w.set(15, 114, 0, Block::Air);
        assert!(!p.recover_obstruction(&mut w));
        w.set(15, 114, 0, Block::Stone);
        w.set(16, 116, 0, Block::Stone);
        assert!(p.recover_obstruction(&mut w));
        assert_eq!(p.feet, [15.5, 115., 0.5]);
        assert!(!p.recover_obstruction(&mut w));
    }
}
