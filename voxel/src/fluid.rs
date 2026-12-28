//! Committed liquid state. A loaded block that returns `None` is dry. Use
//! `World::loaded_block` first when missing terrain must defer a decision.
use crate::{Block, World};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FluidKind {
    Water,
    Lava,
}

/// `host` retains the shape and orientation of a waterlogged block. Its
/// open faces and extraction rules still belong to that block.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Fluid {
    pub host: Block,
    pub kind: FluidKind,
    level: u8,
}

impl Fluid {
    /// Horizontal supply cost, or 8 for a fall. Never infer a source from amount.
    pub const fn level(self) -> u8 {
        self.level
    }
    pub const fn is_source(self) -> bool {
        self.level == 0
    }
    pub const fn is_falling(self) -> bool {
        self.level == 8
    }
    pub const fn amount(self) -> u8 {
        8 - self.level % 8
    }

    pub(crate) fn own_height(self) -> f32 {
        f32::from(self.amount()) / 9.
    }

    /// Body contact counts a fall as full even at its leading edge.
    /// Meshes and sight rays interpolate neighboring corners instead.
    pub fn height(self, above: Block) -> f32 {
        if self.is_falling() || above.downward_fluid().is_kind(self.kind) {
            1.
        } else {
            self.own_height()
        }
    }
}

const LAVA: [Block; 9] = [
    Block::Lava,
    Block::LavaFlow1,
    Block::LavaFlow2,
    Block::LavaFlow3,
    Block::LavaFlow4,
    Block::LavaFlow5,
    Block::LavaFlow6,
    Block::LavaFlow7,
    Block::FallingLava,
];

impl Block {
    pub const fn is_lava(self) -> bool {
        matches!(self.launch_id(), 10 | 11)
    }

    pub const fn is_kind(self, kind: FluidKind) -> bool {
        match kind {
            FluidKind::Water => self.is_water(),
            FluidKind::Lava => self.is_lava(),
        }
    }

    /// Like `Block::water`, indices are distance from supply, not amount.
    pub const fn lava(level: u8) -> Self {
        LAVA[level as usize]
    }

    pub const fn lava_level(self) -> Option<u8> {
        match self {
            Self::Lava => Some(0),
            // A pre-depth edit with no matching record remains distinguishable.
            // It cannot be collected or supply another horizontal step.
            Self::FlowingLava => Some(7),
            b if b.is_lava() => Some((b.state_id() - Self::LavaFlow1.state_id()) as u8 + 1),
            _ => None,
        }
    }

    pub const fn fluid(self) -> Option<Fluid> {
        let (kind, level) = if let Some(level) = self.lava_level() {
            (FluidKind::Lava, level)
        } else if let Some(level) = self.water_level() {
            (FluidKind::Water, level)
        } else {
            return None;
        };
        Some(Fluid {
            host: self,
            kind,
            level,
        })
    }
}

impl World {
    /// The surface used for pickup buoyancy and body contact. Never load
    /// an absent column merely because a passive item is near its boundary.
    pub fn loaded_lava_surface(&self, at: [f32; 3]) -> Option<f32> {
        let [x, y, z] = at.map(|c| c.floor() as i32);
        let block = self.loaded_block([x, y, z])?;
        if !block.is_lava() {
            return None;
        }
        Some(y as f32 + block.fluid()?.height(self.loaded_block([x, y + 1, z])?))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Generator;

    #[test]
    fn state_keeps_source_fall_and_host_distinct() {
        for n in 0..=8 {
            for (kind, b) in [
                (FluidKind::Water, Block::water(n)),
                (FluidKind::Lava, Block::lava(n)),
            ] {
                let fluid = b.fluid().unwrap();
                assert_eq!(fluid.kind, kind);
                assert_eq!(fluid.host, b);
                assert_eq!(fluid.level(), n);
                assert_eq!(fluid.amount(), if n == 8 { 8 } else { 8 - n });
                assert_eq!(fluid.is_source(), n == 0);
                assert_eq!(fluid.is_falling(), n == 8);
            }
        }
        for host in [Block::WetSlab, Block::BubbleColumn, Block::BubbleColumnDown] {
            let sample = host.fluid().unwrap();
            assert_eq!(sample.host, host);
            assert!(sample.is_source());
            assert_eq!(sample.kind, FluidKind::Water);
        }
        for dry in [
            Block::Air,
            Block::Stone,
            Block::LavaCauldron,
            Block::cauldron(3),
        ] {
            assert_eq!(dry.fluid(), None);
        }
        let mut w = World::with_generator(1, Generator::End);
        assert!(w.loaded_lava_surface([-0.5, 110., 0.5]).is_none());
        assert_eq!(w.loaded_count(), 0);
        w.set(-1, 110, 0, Block::LavaFlow6);
        assert_eq!(
            w.loaded_lava_surface([-0.5, 110., 0.5]),
            Some(110. + 2. / 9.)
        );
        w.set(-1, 111, 0, Block::FallingLava);
        assert_eq!(w.loaded_lava_surface([-0.5, 110., 0.5]), Some(111.));
        assert_eq!(w.loaded_count(), 1);
    }
}
