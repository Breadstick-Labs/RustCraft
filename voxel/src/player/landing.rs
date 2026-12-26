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

    /// A standing player may hit a roof that cleared the seat. Keep free
    /// swimmers in place. Try a nearby floor before a water surface and
    /// never dig an exit or cross a wall to reach a more distant column.
    pub fn recover_ejection(&mut self, world: &mut World) -> bool {
        let Some(p) = Self::ejection_landing(self.feet, world) else {
            return false;
        };
        if p == self.feet {
            return false;
        }
        self.relocate(p);
        true
    }

    /// Keep the existing position when clear. A caller that still owns
    /// the seat can defer a dismount if no standing position is safe.
    pub fn ejection_landing(feet: [f32; 3], world: &mut World) -> Option<[f32; 3]> {
        if blocked(world, feet.into()) {
            Self::vehicle_landing(feet, world, true)
        } else {
            Some(feet)
        }
    }

    /// An old save can put an unmounted visitor inside an occupied
    /// cart with no side exit. Try the floor under the seat as well.
    pub fn recover_occupied_seat(&mut self, world: &mut World) -> bool {
        let Some(p) = Self::vehicle_landing(self.feet, world, true) else {
            return false;
        };
        self.relocate(p);
        true
    }

    /// An unmounted visitor at someone else's seat needs a separate
    /// column, even in open water with no solid obstruction.
    pub fn landing_beside_vehicle(&self, world: &mut World) -> Option<[f32; 3]> {
        Self::vehicle_landing(self.feet, world, false)
    }

    fn vehicle_landing(feet: [f32; 3], world: &mut World, allow_origin: bool) -> Option<[f32; 3]> {
        let [x, y, z] = feet.map(|v| v.floor() as i32);
        // Two passengers in one column usually have different nearest sides.
        let mut sides = SIDES;
        let distance = |[dx, dz]: [i32; 2]| {
            ((x + dx) as f32 + 0.5 - feet[0]).powi(2) + ((z + dz) as f32 + 0.5 - feet[2]).powi(2)
        };
        sides.sort_by(|a, b| distance(*a).total_cmp(&distance(*b)));
        for h in [y - 1, y, y - 2] {
            for [dx, dz] in allow_origin.then_some([0, 0]).into_iter().chain(sides) {
                let [u, v] = [x + dx, z + dz];
                if let Some(p) = standing_on(world, [u, h, v])
                    && (p[1] - feet[1]).abs() <= 1.
                    && (dx != 0 || dz != 0 || p[1] <= feet[1])
                    && (h..=(p[1] + HEIGHT).floor() as i32).all(|level| {
                        let block = world.get(u, level, v);
                        !block.campfire_lit()
                            && block.sweet_berry_age().is_none()
                            && block != Block::WitherRose
                    })
                    && !exposed(world, p)
                {
                    return Some(p);
                }
            }
        }
        for [dx, dz] in sides {
            let [u, v] = [x + dx, z + dz];
            for h in [y, y - 1] {
                if !world.contains_y(h - 1)
                    || !world.contains_y(h + 2)
                    || u.unsigned_abs() >= 16_000_000
                    || v.unsigned_abs() >= 16_000_000
                {
                    continue;
                }
                let water = world.get(u, h, v);
                let below = world.get(u, h - 1, v);
                if !water.is_water()
                    || water.is_bubble_column()
                    || water.water_level().is_some_and(|level| level >= 8)
                    || world.get(u, h + 1, v) != Block::Air
                    || world.get(u, h + 2, v) != Block::Air
                    || below.campfire_lit()
                    || matches!(
                        below,
                        Block::MagmaBlock
                            | Block::Lava
                            | Block::FlowingLava
                            | Block::BubbleColumnDown
                            | Block::Cactus
                            | Block::Fire
                            | Block::SoulFire
                    )
                {
                    continue;
                }
                let mut p = [u as f32 + 0.5, h as f32, v as f32 + 0.5];
                p[1] = world.water_surface(p);
                if (p[1] - feet[1]).abs() <= 1. && !blocked(world, p.into()) && !exposed(world, p) {
                    return Some(p);
                }
            }
        }
        None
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
    fn ejection_needs_a_collision_and_an_adjacent_safe_exit() {
        let mut w = World::new(5);
        let mut p = Player::in_world(&w);
        let start = [0.5, 116.3, 0.5];
        p.relocate(start);
        for x in -2..=2 {
            for z in -2..=2 {
                for y in 114..=119 {
                    w.set(x, y, z, if y < 116 { Block::Water } else { Block::Air });
                }
            }
        }
        for y in 116..=119 {
            w.set(0, y, 0, Block::Water);
        }
        assert!(!p.recover_ejection(&mut w));
        assert_eq!(p.feet, start);

        // A roof intersects the standing player. Reject a second low roof,
        // a down-current, a burning campfire and an exposed magma floor.
        w.set(0, 117, 0, Block::Stone);
        w.set(1, 117, 0, Block::Stone);
        w.set(-1, 115, 0, Block::BubbleColumnDown);
        w.set(0, 115, 1, Block::Campfire);
        w.set(0, 115, -1, Block::MagmaBlock);
        assert!(!p.recover_ejection(&mut w));
        assert_eq!(p.feet, start);
        w.set(1, 117, 0, Block::Air);
        assert!(p.recover_ejection(&mut w));
        assert_eq!([p.feet[0], p.feet[2]], [1.5, 0.5]);
        assert!(!blocked(&mut w, p.feet.into()));

        // A dry surface wins when the alternatives are open water.
        p.relocate(start);
        w.set(-1, 115, 0, Block::Stone);
        assert!(p.recover_ejection(&mut w));
        assert_eq!(p.feet, [-0.5, 116., 0.5]);
        assert_eq!(w.get(0, 117, 0), Block::Stone);
    }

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
