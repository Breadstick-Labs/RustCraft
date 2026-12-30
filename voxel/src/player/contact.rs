//! Shared footprint for the controller and Survival. A partial floor may
//! be in the feet cell, and a fence may extend above its own cell.
use super::{Block, HALF, IVec3, Vec3, World, bounds, occupied_block, shape_from};
use serde::{Deserialize, Serialize};

const EPS: f32 = 0.0001;

pub(super) fn floor_below(world: &mut World, p: Vec3, reach: f32) -> Option<(f32, Block)> {
    find_floor(
        |x, y, z| occupied_block(world, x, y, z),
        p,
        reach,
        Floor::First,
    )
    .map(|(top, b, _)| (top, b))
}

/// Keep the supporting cell even when only the edge of a foot overlaps it.
/// When several surfaces share a top, choose the nearest block center
/// so a step or landing sounds the same from either direction.
pub(super) fn landing_support(
    world: &mut World,
    feet: [f32; 3],
) -> (Option<Block>, Option<[i32; 2]>) {
    let p = Vec3::from(feet);
    let Some((_, block, cell)) = find_floor(
        |x, y, z| occupied_block(world, x, y, z),
        p,
        0.,
        Floor::Nearest,
    ) else {
        return (None, None);
    };
    (
        Some(block),
        (block == Block::Farmland).then_some([cell.x, cell.z]),
    )
}

/// With leather boots, a powder surface competes with solid supports
/// under the rest of the footprint. Sampling must not generate terrain.
pub fn powder_support(world: &World, feet: [f32; 3]) -> bool {
    let read = |x, y, z| {
        let p = [x, y, z];
        let b = world.loaded_block(p).unwrap_or(Block::Air);
        (b, world.filled_frame(p, b))
    };
    feet[1].fract() == 0.
        && matches!(
            find_floor(read, feet.into(), 0., Floor::Boots),
            Some((_, Block::PowderSnow, _))
        )
}

#[derive(Clone, Copy, PartialEq)]
enum Floor {
    First,
    Nearest,
    Boots,
}

fn find_floor(
    mut read: impl FnMut(i32, i32, i32) -> (Block, bool),
    p: Vec3,
    reach: f32,
    selection: Floor,
) -> Option<(f32, Block, IVec3)> {
    let (lo, hi) = bounds(p);
    let low = p - Vec3::new(HALF - EPS, reach + EPS, HALF - EPS);
    let high = p + Vec3::new(HALF - EPS, EPS, HALF - EPS);
    let mut best = None;
    let mut consider = |top: f32, block: Block, cell: IVec3| {
        if best.is_none_or(|(previous, _, other)| {
            top > previous
                || (selection != Floor::First && top == previous && closer(p, cell, other))
        }) {
            best = Some((top, block, cell));
        }
    };
    for x in lo.x..=hi.x {
        for z in lo.z..=hi.z {
            for y in (low.y - 1.5).ceil() as i32..=high.y.floor() as i32 {
                let (b, filled) = read(x, y, z);
                if b == Block::Air {
                    continue;
                }
                let cell = IVec3::new(x, y, z);
                if selection == Floor::Boots && b == Block::PowderSnow {
                    if y as f32 + 1. == p.y {
                        consider(p.y, b, cell);
                    }
                    continue;
                }
                if let Some((_, bottom, _)) = b.scaffolding() {
                    for top in [Some(y as f32 + 1.), bottom.then_some(y as f32 + 0.125)]
                        .into_iter()
                        .flatten()
                    {
                        if (low.y..=high.y).contains(&top) {
                            consider(top, b, cell);
                        }
                    }
                    continue;
                }
                let origin = cell.as_vec3();
                let shape = if filled {
                    crate::shape::filled_frame()
                } else {
                    shape_from(|x, y, z| read(x, y, z).0, cell, b, true)
                };
                for part in shape.parts() {
                    let top = y as f32 + f32::from(part.max[1]) / 16.;
                    if top <= high.y && part.overlaps(low - origin, high - origin) {
                        consider(top, b, cell);
                    }
                }
            }
        }
    }
    best
}

// Compare block centers. On an exact tie take the greater Y, then Z, then X.
pub(super) fn closer(p: Vec3, cell: IVec3, other: IVec3) -> bool {
    let distance = |c: IVec3| (p.as_dvec3() - c.as_dvec3() - 0.5).length_squared();
    let a = distance(cell);
    let b = distance(other);
    a < b || (a == b && [cell.y, cell.z, cell.x] > [other.y, other.z, other.x])
}

#[derive(Default, Debug, Clone, Copy)]
pub struct Contact {
    pub water: bool,
    /// Measures touching the player's feet. Not a fluid contact.
    pub cauldron_water: u8,
    pub cauldron_powder: u8,
    /// First loose block touched, so extinguishing spends exactly one.
    pub powder_snow: Option<[i32; 3]>,
    pub lava: bool,
    pub fire: bool,
    pub soul_fire: bool,
    pub wither_rose: bool,
    /// Direct heat only. Campfires never start the burning timer.
    pub campfire_damage: u8,
    pub climbing: bool,
    pub scaffolding: bool,
    pub web: bool,
    /// The oldest bush touching the body. Even a seedling breaks a fall.
    pub sweet_berry_age: Option<u8>,
    pub(super) swimming: bool,
    pub(super) honey_side: bool,
}

impl Contact {
    /// Sample a passenger's body without loading columns beyond the mount's sweep.
    pub fn loaded(world: &World, feet: [f32; 3]) -> Self {
        body_contact(feet, HALF, super::HEIGHT, |p| {
            world.loaded_block(p).unwrap_or(Block::Stone)
        })
    }

    /// Whether the player's stroke intersects water deep enough for swimming.
    pub fn swimming(self) -> bool {
        self.swimming
    }

    pub fn breaks_fall(self) -> bool {
        self.water
            || self.climbing
            || self.web
            || self.powder_snow.is_some()
            || self.sweet_berry_age.is_some()
    }

    /// Powder in a vessel melts to water and loses one measure.
    pub fn quench(self, feet: [i32; 3]) -> Option<([i32; 3], Block)> {
        if let Some(cell) = self.powder_snow {
            return Some((cell, Block::Air));
        }
        let level = self.cauldron_water.max(self.cauldron_powder);
        level.checked_sub(1).map(|n| (feet, Block::cauldron(n)))
    }
}

/// The maximum of the water mesh over the footprint occurs at a corner
/// of the overlap or where the shared triangle edge cuts that rectangle.
fn wet_top(read: &mut impl FnMut([i32; 3]) -> Block, p: Vec3, cell: IVec3, radius: f32) -> f32 {
    let at = p - cell.as_vec3();
    let lo = (at - Vec3::splat(radius - EPS)).max(Vec3::ZERO);
    let hi = (at + Vec3::splat(radius - EPS)).min(Vec3::ONE);
    let corners = crate::water::corners(cell.to_array(), read);
    let h = |x, z| crate::water::height(corners, x, z);
    let mut top = h(lo.x, lo.z)
        .max(h(lo.x, hi.z))
        .max(h(hi.x, lo.z))
        .max(h(hi.x, hi.z));
    let (start, end) = (lo.x.max(lo.z), hi.x.min(hi.z));
    if start <= end {
        top = top.max(h(start, start)).max(h(end, end));
    }
    cell.y as f32 + top
}

pub fn contact(world: &mut World, feet: [f32; 3]) -> Contact {
    body_contact(feet, HALF, super::HEIGHT, |[x, y, z]| world.get(x, y, z))
}

/// Use the shorter flight volume when checking the host's environmental contacts.
pub fn prone_contact(world: &mut World, feet: [f32; 3]) -> Contact {
    body_contact(feet, HALF, super::PRONE_HEIGHT, |[x, y, z]| {
        world.get(x, y, z)
    })
}

/// Intersect an upright body with the water mesh and open basins. The
/// caller chooses whether a sample may load neighboring columns.
pub fn body_contact(
    feet: [f32; 3],
    radius: f32,
    height: f32,
    mut read: impl FnMut([i32; 3]) -> Block,
) -> Contact {
    let p = Vec3::from(feet);
    let (lo, hi) = super::body_bounds(p, radius, height);
    let mut result = Contact::default();
    for x in lo.x..=hi.x {
        for z in lo.z..=hi.z {
            for y in lo.y..=hi.y {
                let b = read([x, y, z]);
                // Check the frame before substituting its contained water.
                if b.scaffolding().is_some()
                    && y == lo.y
                    && x == p.x.floor() as i32
                    && z == p.z.floor() as i32
                {
                    result.scaffolding = true;
                    result.climbing = true;
                }
                if b.is_open_trapdoor()
                    && x == p.x.floor() as i32
                    && z == p.z.floor() as i32
                    && y as f32 <= p.y + 0.5
                {
                    let ladder = read([x, y - 1, z]);
                    if ladder.launch_id() == 65 && ladder.support() == b.hatch_side() {
                        result.climbing = true;
                    }
                }
                match b.water_material().launch_id() {
                    8 | 9 => {
                        if b.is_wall() {
                            let cell = [x, y, z];
                            let wall = crate::shape::wall_stack(cell, &mut read, |_, _| {});
                            let origin = IVec3::from(cell).as_vec3();
                            let extent = Vec3::new(radius - EPS, 0., radius - EPS);
                            if !wall.water().any(|bounds| {
                                bounds.overlaps(
                                    p - origin - extent + Vec3::Y * EPS,
                                    p - origin + extent + Vec3::Y * (height - EPS),
                                )
                            }) {
                                continue;
                            }
                        }
                        if b.stair().is_some() {
                            let cell = [x, y, z];
                            let at = p - IVec3::from(cell).as_vec3();
                            let area = Vec3::new(radius - EPS, 0., radius - EPS);
                            let water = crate::shape::stair_water(
                                b,
                                crate::shape::horizontal(cell, &mut read),
                            );
                            if !water.parts().iter().any(|part| {
                                part.overlaps(
                                    at - area + Vec3::Y * EPS,
                                    at + area + Vec3::Y * (height - EPS),
                                )
                            }) {
                                continue;
                            }
                        }
                        let floor = y as f32
                            + if b.is_lower_slab() || b.is_lower_stair() {
                                0.5
                            } else {
                                0.
                            };
                        if p.y + height <= floor + EPS {
                            continue;
                        }
                        let top = wet_top(&mut read, p, IVec3::new(x, y, z), radius);
                        result.water |= top > p.y + EPS;
                        result.swimming |= floor <= p.y + 0.5 && top > p.y + 0.5;
                    }
                    238 if p.y < y as f32 + 15. / 16. - EPS => {
                        // The controller stops one partial step short of
                        // the inset collision face. Allow the visible rim.
                        let dx = (p.x - (x as f32 + 0.5)).abs();
                        let dz = (p.z - (z as f32 + 0.5)).abs();
                        let face = radius + 7. / 16.;
                        result.honey_side |= dx.max(dz) >= face - EPS && dx.min(dz) < face - EPS;
                    }
                    4178 => {
                        result.powder_snow.get_or_insert([x, y, z]);
                    }
                    118 => {
                        if let Some(water) = crate::shape::cauldron_contents(b) {
                            let at = p - Vec3::new(x as f32, y as f32, z as f32);
                            let lo = Vec3::from_array(water.min.map(|v| f32::from(v) / 16.));
                            let hi = Vec3::from_array(water.max.map(|v| f32::from(v) / 16.));
                            if at.y >= lo.y - EPS
                                && at.y < hi.y
                                && [0, 2].into_iter().all(|i| {
                                    at[i] - radius >= lo[i] - EPS && at[i] + radius <= hi[i] + EPS
                                })
                            {
                                result.lava |= b == Block::LavaCauldron;
                                result.cauldron_water = b.cauldron_level().unwrap_or_default();
                                result.cauldron_powder = b.powder_level().unwrap_or_default();
                            }
                        }
                    }
                    10 | 11 => {
                        result.lava |=
                            wet_top(&mut read, p, IVec3::new(x, y, z), radius) > p.y + EPS
                    }
                    _ if b.is_fire() => {
                        result.fire = true;
                        result.soul_fire |= b == Block::SoulFire;
                    }
                    4246 | 4247 if b.campfire_lit() => {
                        result.campfire_damage = result
                            .campfire_damage
                            .max(if b.launch_id() == 4247 { 2 } else { 1 });
                    }
                    250 if b == Block::WitherRose => result.wither_rose = true,
                    30 => result.web = true,
                    4253 => {
                        result.sweet_berry_age = result.sweet_berry_age.max(b.sweet_berry_age())
                    }
                    65 | 106 | 158 | 199
                        if (b.launch_id() != 158 || b.nether_vine() != 0)
                            && x == p.x.floor() as i32
                            && z == p.z.floor() as i32
                            && y as f32 <= p.y + 0.5 =>
                    {
                        result.climbing = true
                    }
                    _ => {}
                }
            }
        }
    }
    result
}

/// Boots support the footprint from above, never a side or the ceiling.
pub(super) fn powder_below(world: &mut World, p: Vec3, top: f32) -> bool {
    let (lo, hi) = bounds(p);
    (lo.x..=hi.x)
        .any(|x| (lo.z..=hi.z).any(|z| world.get(x, top as i32 - 1, z) == Block::PowderSnow))
}

/// Movement samples just over half a block below the feet, including
/// the block under a carpet or a lower slab.
pub fn soul_surface(world: &World, [x, y, z]: [f32; 3]) -> bool {
    let below = ((y - 0.5).ceil() as i32).saturating_sub(1);
    matches!(
        world.loaded_block([x.floor() as i32, below, z.floor() as i32]),
        Some(Block::SoulSand | Block::SoulSoil)
    )
}

pub fn support(world: &mut World, feet: [f32; 3]) -> Option<Block> {
    landing_support(world, feet).0
}

/// A landing can be followed by a jump before the next actor update.
/// Keep the first touchdown and any earlier interruption until then.
#[derive(Default, Debug, Clone, Copy, Serialize, Deserialize)]
pub struct Descent {
    pub peak: Option<f32>,
    pub interrupted: bool,
    pub touchdown: Option<(f32, bool)>,
    /// The first landing can precede a walk onto a different plot.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub field_landing: Option<[i32; 2]>,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub honey_landing: bool,
    /// Sticky wall contact that actually slowed a descent, even between ticks.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub honey_slide: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub gateway: bool,
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub hay_landing: bool,
    pub wet: bool,
    pub sneaking: bool,
}

impl Descent {
    pub(super) fn observe(&mut self, y: f32, body: Contact) {
        self.wet |= body.water;
        if self.touchdown.is_none() {
            if body.breaks_fall() {
                self.interrupted = true;
                self.peak = Some(y);
            } else {
                self.peak = Some(self.peak.unwrap_or(y).max(y));
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Generator, player::Player};

    #[test]
    fn contained_water_never_counts_as_swimming_or_a_soft_landing() {
        let mut w = World::with_generator(77, Generator::End);
        for level in 1..=3 {
            w.set(-3, 110, -2, Block::cauldron(level));
            for (x, z, inside) in [
                (-2.5, -1.5, true),
                (-2.63, -1.5, false),
                (-2.5, -1.37, false),
            ] {
                let feet = [x, 110.3125, z];
                let body = contact(&mut w, feet);
                assert_eq!(body.cauldron_water, if inside { level } else { 0 });
                assert!(!body.water && !body.swimming && !body.breaks_fall());
                assert!(!w.medium(feet).is_water());
            }
        }
    }

    #[test]
    fn wet_pane_footprint_meets_the_same_surface_as_open_water() {
        let mut w = World::with_generator(77, Generator::End);
        // Stand just outside the pane cell. Only the toe reaches the
        // water, well clear of the post in the middle of the cell.
        for meta in 0..16 {
            let dry = Block::from_item(160, meta).unwrap();
            for (b, wet) in [
                (dry, false),
                (dry.with_pane_water(true), true),
                (Block::Water, true),
            ] {
                w.set(16, 110, 0, b);
                let feet = [15.9, 110., 0.5];
                let body = contact(&mut w, feet);
                assert_eq!(body.water, wet);
                assert_eq!(body.swimming, wet);
                assert_eq!(body.breaks_fall(), wet);
                assert_eq!(w.medium(feet), Block::Air);
                let high = contact(&mut w, [15.9, 110.98, 0.5]);
                assert!(!high.water && !high.swimming && !high.breaks_fall());
            }
        }
    }

    #[test]
    fn sloping_water_uses_the_footprint_but_not_the_air_above_it() {
        let mut w = World::with_generator(77, Generator::End);
        w.set(15, 110, 0, Block::WaterFlow7);
        w.set(16, 110, 0, Block::Water);
        let dry = [15.5, 110.8, 0.5];
        let edge = [15.5, 110.6, 0.5];
        // The center is dry at both levels. At the lower one a toe
        // intersects the sloping last cell before the next chunk.
        assert_eq!(w.medium(edge), Block::Air);
        assert!(contact(&mut w, edge).water);
        assert!(!contact(&mut w, edge).swimming);
        assert!(!contact(&mut w, dry).water);
    }

    #[test]
    fn a_level_join_uses_the_nearest_support_for_both_steps_and_impact() {
        use Block::{HayBlock, Stone};

        let mut w = World::with_generator(77, Generator::End);
        for (west, east) in [(Stone, HayBlock), (HayBlock, Stone)] {
            w.set(15, 110, 8, west);
            w.set(16, 110, 8, east);
            // Halfway between block centers, the greater X wins.
            for (x, expected) in [(15.95, west), (16., east), (16.05, east)] {
                let mut p = Player::from_pose([x, 113., 8.5], 0., 0., 0);
                for _ in 0..20 {
                    p.step(&mut w, Default::default(), false, 0.05);
                    if p.grounded() {
                        break;
                    }
                }
                assert_eq!(p.feet[1], 111.);
                assert_eq!(support(&mut w, p.feet), Some(expected), "{x}");
                let fall = p.take_descent();
                assert!(fall.touchdown.is_some());
                assert_eq!(fall.hay_landing, expected == HayBlock, "{x}");
            }
        }
    }

    #[test]
    fn a_step_between_diagonal_supports_breaks_a_tie_by_z_before_x() {
        let mut w = World::with_generator(77, Generator::End);
        w.set(7, 110, 8, Block::UpperWhiteWoolSlab);
        w.set(8, 110, 7, Block::Stone);
        for (z, expected) in [
            (7.95, Block::Stone),
            (8., Block::UpperWhiteWoolSlab),
            (8.05, Block::UpperWhiteWoolSlab),
        ] {
            assert_eq!(support(&mut w, [8., 111., z]), Some(expected));
        }
    }

    #[test]
    fn a_removed_support_cannot_launch_a_jump_from_the_last_ground_flag() {
        let mut w = World::with_generator(77, Generator::End);
        let mut p = Player::new(w.seed());
        w.set(0, 110, 0, Block::SnowLayer2);
        p.relocate([0.5, 110.125, 0.5]);
        p.step(&mut w, Default::default(), false, 1. / 60.);
        assert!(p.grounded());
        w.set(0, 110, 0, Block::Air);
        p.step(&mut w, Default::default(), true, 1. / 60.);
        assert!(!p.grounded());
        assert!(p.feet[1] < 110.125);
    }

    #[test]
    fn scaffolding_climbs_through_decks_and_descends_through_water() {
        use glam::Vec2;
        let mut w = World::with_generator(77, crate::Generator::End);
        w.set(15, 109, 0, Block::Stone);
        for y in 110..113 {
            w.set(15, y, 0, Block::scaffold(0, false, y == 111));
        }
        let mut p = Player::new(77);
        p.relocate([15.5, 110., 0.5]);
        let mut wet = false;
        for _ in 0..26 {
            let body = contact(&mut w, p.feet);
            assert!(body.climbing, "{:?}", p.feet);
            wet |= body.swimming;
            p.step(&mut w, Vec2::ZERO, true, 0.05);
        }
        assert!(wet && p.feet[1] >= 113.);
        for _ in 0..10 {
            p.step(&mut w, Vec2::ZERO, false, 0.05);
        }
        assert_eq!(p.feet[1], 113.);
        assert!(p.grounded());
        assert_eq!(
            support(&mut w, p.feet),
            Some(Block::scaffold(0, false, false))
        );
        p.sneaking = true;
        for _ in 0..24 {
            p.step(&mut w, Vec2::ZERO, false, 0.05);
        }
        assert_eq!(p.feet[1], 110.);
        assert!(p.grounded());
        p.sneaking = false;
        w.set(16, 110, 0, Block::scaffold(1, true, false));
        p.relocate([16.5, 110.5, 0.5]);
        for _ in 0..12 {
            p.step(&mut w, Vec2::ZERO, false, 0.05);
        }
        assert_eq!(p.feet[1], 110.125);
        assert!(p.grounded());
    }
    #[test]
    fn floating_scaffolding_picks_the_lower_platform_from_below() {
        let mut w = World::with_generator(77, Generator::End);
        let mut p = Player::new(77);
        p.relocate([16.5, 107., 0.5]);
        p.pitch = 1.56;
        for (bottom, expected) in [(false, 0.875), (true, 0.)] {
            w.set(16, 110, 0, Block::scaffold(1, bottom, false));
            let (hit, height) = p.target_height(&mut w).unwrap();
            assert_eq!(hit.cell.to_array(), [16, 110, 0]);
            assert!((height - expected).abs() < 0.001);
        }
    }
}
