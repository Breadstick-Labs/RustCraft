use rustcraft_voxel::{Generator, World, portals};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

type Pos = [i32; 3];

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct PortalEyes {
    inserted: BTreeSet<Pos>,
    #[serde(skip)]
    checked: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InsertResult {
    Invalid,
    Duplicate,
    Added,
    Opened(Pos),
}

impl PortalEyes {
    pub fn generated(seed: u64) -> Self {
        Self::generate(Generator::CURRENT, seed)
    }
    fn generate(generator: Generator, seed: u64) -> Self {
        let mut eyes = Self::default();
        let mut entropy = seed ^ 0x3283093bd;
        for [x, z] in generator.strongholds(seed) {
            for side in [-2, 2] {
                for offset in -1..=1 {
                    for p in [[x + side, 25, z + offset], [x + offset, 25, z + side]] {
                        entropy = entropy
                            .wrapping_mul(6364136223846793005)
                            .wrapping_add(1442695040888963407);
                        if (entropy >> 32).is_multiple_of(10) {
                            eyes.inserted.insert(p);
                        }
                    }
                }
            }
        }
        eyes
    }
    pub(crate) fn for_world(w: &mut World) -> Self {
        let mut eyes = if w.generator().structures() {
            Self::generate(w.generator(), w.seed())
        } else {
            Self::default()
        };
        // A placed frame does not inherit the generated socket at that coordinate.
        eyes.inserted.retain(|&p| w.edited_block(p).is_none());
        w.set_frame_eyes(eyes.positions().copied());
        eyes.checked = true;
        eyes
    }

    pub(crate) fn reconcile(&mut self, w: &mut World) {
        if !self.checked {
            // Older saves can still show an eye over air. Inspect persisted
            // edits once without loading remote strongholds.
            self.inserted.retain(|&p| match w.edited_block(p) {
                Some(block) => block.launch_id() == 120,
                None => w.generator().structures(),
            });
            w.set_frame_eyes(self.positions().copied());
            self.checked = true;
        }
    }

    pub(crate) fn forget(&mut self, p: Pos) {
        self.inserted.remove(&p);
    }

    pub fn positions(&self) -> impl Iterator<Item = &Pos> {
        self.inserted.iter()
    }
    pub fn filled(&self, pos: Pos) -> bool {
        self.inserted.contains(&pos)
    }
    pub fn insert(&mut self, w: &mut World, p: Pos) -> InsertResult {
        let result = self.fill_frame(w, p);
        if let InsertResult::Opened(center) = result {
            portals::open_end(w, center);
        }
        result
    }

    /// Record the eye and identify the opening before changing its terrain.
    /// During play Life needs the original blocks to release their contents.
    pub(crate) fn fill_frame(&mut self, w: &mut World, p: Pos) -> InsertResult {
        if w.get(p[0], p[1], p[2]).launch_id() != 120 {
            return InsertResult::Invalid;
        }
        self.reconcile(w);
        if !self.inserted.insert(p) {
            return InsertResult::Duplicate;
        }
        w.insert_frame_eye(p);
        if let Some((center, _)) = portals::end_frame_where(w, p, |cell| self.filled(cell)) {
            for cell in portals::end_interior(center) {
                self.forget(cell);
            }
            return InsertResult::Opened(center);
        }
        InsertResult::Added
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct FlyingEye {
    pub position: [f32; 3],
    destination: [f32; 3],
    spawn: [f32; 3],
    age: u8,
    pub recoverable: bool,
}
impl FlyingEye {
    pub fn throw(seed: u64, origin: [f32; 3], sequence: u64) -> Self {
        Self::toward(Generator::CURRENT, seed, origin, sequence)
    }
    pub(crate) fn toward(generator: Generator, seed: u64, origin: [f32; 3], sequence: u64) -> Self {
        let nearest = generator
            .strongholds(seed)
            .min_by(|a, b| {
                let d = |p: [i32; 2]| {
                    (p[0] as f64 - f64::from(origin[0])).powi(2)
                        + (p[1] as f64 - f64::from(origin[2])).powi(2)
                };
                d(*a).total_cmp(&d(*b))
            })
            .unwrap();
        let dx = nearest[0] as f32 - origin[0];
        let dz = nearest[1] as f32 - origin[2];
        let far = dx.hypot(dz);
        let destination = if far > 12. {
            [
                origin[0] + 12. * dx / far,
                origin[1] + 8.,
                origin[2] + 12. * dz / far,
            ]
        } else {
            [nearest[0] as f32 + 0.5, 25., nearest[1] as f32 + 0.5]
        };
        let mut r = sequence ^ seed;
        r ^= r >> 30;
        r = r.wrapping_mul(0xbf58476d1ce4e5b9);
        r ^= r >> 27;
        Self {
            position: origin,
            destination,
            spawn: origin,
            age: 0,
            recoverable: !r.is_multiple_of(5),
        }
    }
    /// True when the flight is finished and the caller should remove the entity.
    pub fn tick(&mut self) -> bool {
        self.age = self.age.saturating_add(1);
        let t = (f32::from(self.age) / 65.).min(1.);
        let smooth = t * t * (3. - 2. * t);
        for i in 0..3 {
            self.position[i] = self.spawn[i] + (self.destination[i] - self.spawn[i]) * smooth;
        }
        self.age >= 80
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rustcraft_voxel::Block;
    #[test]
    fn locator_and_prefilled_frames_follow_the_saved_generator() {
        let seed = 3905553;
        let [x, z] = Generator::Watersheds.strongholds(seed).nth(60).unwrap();
        let origin = [x as f32 + 5., 77., z as f32 - 1.];
        let new = FlyingEye::toward(Generator::Watersheds, seed, origin, 77);
        assert_eq!(new.destination, [x as f32 + 0.5, 25., z as f32 + 0.5]);
        let old = FlyingEye::toward(Generator::Trials, seed, origin, 77);
        assert_eq!(old.destination[1], 85.);
        assert_eq!(new.recoverable, old.recoverable);
        let mut w = World::with_generator(seed, Generator::Watersheds);
        let (_, frames) = portals::end_frame(&mut w, [x + 2, 25, z]).unwrap();
        assert!(
            frames
                .iter()
                .all(|p| w.get(p[0], p[1], p[2]) == Block::EndPortalFrame)
        );
        let modern = PortalEyes::for_world(&mut w);
        let old = PortalEyes::for_world(&mut World::with_generator(seed, Generator::Trials));
        // The frame rolls stay in layout order even where a new ring
        // rotates. Check each original socket at both world positions.
        assert!(!old.inserted.is_empty());
        assert!(old.inserted.is_disjoint(&modern.inserted));
        for ([ox, oz], [nx, nz]) in Generator::Trials
            .strongholds(seed)
            .zip(Generator::Watersheds.strongholds(seed))
        {
            for side in [-2, 2] {
                for offset in -1..=1 {
                    for [dx, dz] in [[side, offset], [offset, side]] {
                        assert_eq!(
                            old.inserted.contains(&[ox + dx, 25, oz + dz]),
                            modern.inserted.contains(&[nx + dx, 25, nz + dz])
                        );
                    }
                }
            }
        }
        assert!(modern.inserted.len() > 36);
        for generator in [
            Generator::Void,
            Generator::WatershedsWilderness,
            Generator::CopperVeinsWilderness,
        ] {
            assert!(
                PortalEyes::for_world(&mut World::with_generator(seed, generator))
                    .inserted
                    .is_empty()
            );
        }
    }

    #[test]
    fn end_frame_alignment_survives_reload_and_rejects_mixed_and_sideways_rings() {
        let center = [-16, 115, 15];
        let mut w = World::with_generator(1, Generator::Void);
        for inward in [true, false] {
            for wrong in [None, Some(1), Some(2)] {
                let mut eyes = PortalEyes::default();
                w.set(-16, 115, 15, Block::Air);
                for i in 0..12 {
                    let side = i / 3;
                    let offset = i % 3 - 1;
                    let [x, z] =
                        [[offset, -2], [2, offset], [offset, 2], [-2, offset]][side as usize];
                    let p = [center[0] + x, center[1], center[2] + z];
                    let turn = (side
                        + if inward { 2 } else { 0 }
                        + if i == 5 { wrong.unwrap_or(0) } else { 0 })
                        % 4;
                    let [dx, dz] = [[0., 1.], [-1., 0.], [0., -1.], [1., 0.]][turn as usize];
                    let b = Block::EndPortalFrame.facing([dx, 0., dz]);
                    assert_eq!(b.end_frame_turn(), Some(turn as u8));
                    assert_eq!(b.emission(), 1);
                    assert_eq!(crate::placement::pick(b), Some(crate::Stack::one(120)));
                    w.set(p[0], p[1], p[2], b);
                    let expected = if i == 11 && wrong.is_none() {
                        InsertResult::Opened(center)
                    } else {
                        InsertResult::Added
                    };
                    assert_eq!(eyes.insert(&mut w, p), expected);
                    if i == 10 {
                        let mut bytes = Vec::new();
                        w.snapshot().write_to(&mut bytes).unwrap();
                        w = World::from_bytes(&bytes).unwrap();
                        eyes = serde_json::from_slice(&serde_json::to_vec(&eyes).unwrap()).unwrap();
                        eyes.reconcile(&mut w);
                        assert_eq!(eyes.positions().count(), 11);
                    }
                }
                assert_eq!(w.get(-16, 115, 15) == Block::EndPortal, wrong.is_none());
            }
        }
    }

    #[test]
    fn filling_a_socket_raises_only_the_center_and_restores_it_on_reload() {
        use rustcraft_voxel::player::{Player, selection_bounds, standing_on};
        let mut world = World::with_generator(1, Generator::Void);
        let socket = [8, 110, 8];
        let frame = Block::EndPortalFrameEast;
        world.set(8, 110, 8, frame);
        let mut eyes = PortalEyes::default();
        let top = |w: &mut World| selection_bounds(w, socket).unwrap().max[1];
        let rim = [8.5, 110.8125, 8.5];
        assert_eq!(top(&mut world), 13);
        assert_eq!(standing_on(&mut world, socket), Some(rim));
        // A player saved on the old three-quarter rim rises before
        // moving. A foot touching only the rim stays there after filling.
        let mut center = Player::from_pose([8.5, 110.75, 8.5], 0., 0., 0);
        center.step(&mut world, Default::default(), false, 1. / 60.);
        assert_eq!(center.feet, rim);
        assert_eq!(eyes.insert(&mut world, socket), InsertResult::Added);
        assert_eq!(top(&mut world), 16);
        assert!(center.obstructed_by_edit(&world));
        assert!(!center.can_occupy_loaded_at(&world, rim));
        let mut edge = center;
        edge.feet[0] = 7.94;
        assert!(!edge.obstructed_by_edit(&world));
        edge.step(&mut world, Default::default(), false, 1. / 60.);
        assert_eq!(edge.feet[1], rim[1]);
        center.step(&mut world, Default::default(), false, 1. / 60.);
        assert_eq!(center.feet, [8.5, 111., 8.5]);
        assert!(center.grounded());
        assert_eq!(standing_on(&mut world, socket), Some(center.feet));
        assert_eq!(world.edited_block(socket), Some(frame));

        let mut bytes = Vec::new();
        world.snapshot().write_to(&mut bytes).unwrap();
        let mut world = World::from_bytes(&bytes).unwrap();
        let mut loaded: PortalEyes =
            serde_json::from_slice(&serde_json::to_vec(&eyes).unwrap()).unwrap();
        loaded.reconcile(&mut world);
        assert_eq!(top(&mut world), 16);
        assert_eq!(standing_on(&mut world, socket), Some(center.feet));
        world.set(8, 110, 8, Block::Air);
        world.set(8, 110, 8, frame);
        assert_eq!(top(&mut world), 13);
        world.set_frame_eyes([socket]);
        assert_eq!(top(&mut world), 16);
        world.set_frame_eyes([]);
        assert_eq!(top(&mut world), 13);
    }

    #[test]
    fn a_shared_frame_opens_the_ring_with_all_twelve_eyes() {
        use Block::*;

        let mut w = World::with_generator(1, Generator::Void);
        let mut eyes = PortalEyes::default();
        // The west ring faces out and the east ring faces in.
        for offset in -1..=1 {
            w.set(-2, 100, offset, EndPortalFrameWest);
            w.set(offset, 100, -2, EndPortalFrameNorth);
            w.set(offset, 100, 2, EndPortalFrameSouth);
            w.set(2, 100, offset, EndPortalFrameEast);
            w.set(4 + offset, 100, -2, EndPortalFrameSouth);
            w.set(4 + offset, 100, 2, EndPortalFrameNorth);
            w.set(6, 100, offset, EndPortalFrameWest);
        }
        let shared = [2, 100, 0];
        let (west, _) = portals::end_frame(&mut w, [-2, 100, 0]).unwrap();
        let (east, frames) = portals::end_frame(&mut w, [6, 100, 0]).unwrap();
        for p in frames.into_iter().filter(|&p| p != shared) {
            assert_eq!(eyes.insert(&mut w, p), InsertResult::Added);
        }
        assert_eq!(eyes.insert(&mut w, shared), InsertResult::Opened(east));
        assert_eq!(eyes.insert(&mut w, shared), InsertResult::Duplicate);
        for (center, expected) in [(west, Air), (east, EndPortal)] {
            for [x, y, z] in portals::end_interior(center) {
                assert_eq!(w.get(x, y, z), expected);
            }
        }
    }

    #[test]
    fn twelve_distinct_frames_open_three_by_three_surface() {
        let seed = 239;
        let mut w = World::new(seed);
        let [x, z] = w.generator().strongholds(seed).next().unwrap();
        let (_, frames) = portals::end_frame(&mut w, [x + 2, 25, z]).unwrap();
        let mut eyes = PortalEyes::default();
        assert_eq!(eyes.insert(&mut w, frames[0]), InsertResult::Added);
        assert_eq!(eyes.insert(&mut w, frames[0]), InsertResult::Duplicate);
        for p in &frames[1..11] {
            assert_eq!(eyes.insert(&mut w, *p), InsertResult::Added);
        }
        assert_eq!(w.get(x, 25, z), Block::Air);
        let inner = [x + 1, 25, z];
        w.set(x + 1, 25, z, Block::EndPortalFrame);
        assert_eq!(eyes.insert(&mut w, inner), InsertResult::Added);
        assert_eq!(
            eyes.insert(&mut w, frames[11]),
            InsertResult::Opened([x, 25, z])
        );
        assert!(!eyes.filled(inner));
        assert!(frames.into_iter().all(|frame| eyes.filled(frame)));
        for dx in -1..=1 {
            for dz in -1..=1 {
                assert_eq!(w.get(x + dx, 25, z + dz), Block::EndPortal);
            }
        }
    }
    #[test]
    fn throw_points_toward_nearest_stronghold_and_can_be_recovered() {
        let mut eye = FlyingEye::throw(32, [0., 65., 0.], 20);
        for _ in 0..79 {
            assert!(!eye.tick());
        }
        assert!(eye.tick());
        assert!((eye.position[0].hypot(eye.position[2]) - 12.).abs() < 0.01);
        assert!((eye.position[1] - 73.).abs() < 0.01);
    }
}
