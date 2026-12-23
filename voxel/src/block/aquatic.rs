//! Aquatic plants retain source water independently of their selection shape.
//! Only lichen and pickles can survive draining.
use super::Block;

impl Block {
    /// Mask bits in order, pointing from the lichen to its support.
    pub const LICHEN_FACES: [[i32; 3]; 6] = [
        [0, -1, 0],
        [0, 1, 0],
        [0, 0, -1],
        [0, 0, 1],
        [-1, 0, 0],
        [1, 0, 0],
    ];

    pub const fn is_aquatic_plant(self) -> bool {
        matches!(self.launch_id(), 4278..=4283)
    }

    pub const fn requires_water(self) -> bool {
        matches!(self.launch_id(), 4279 | 4280 | 4282 | 4283)
    }

    pub(crate) const fn wet_aquatic(self) -> bool {
        match self.launch_id() {
            4278 => self.state_id() >= Self::WetGlowLichen.state_id(),
            4281 => self.state_id() >= Self::WetSeaPickle.state_id(),
            _ => self.requires_water(),
        }
    }

    pub const fn lichen_faces(self) -> Option<u8> {
        if self.launch_id() == 4278 {
            Some(((self.state_id() - Self::GlowLichen.state_id()) % 63) as u8 + 1)
        } else {
            None
        }
    }

    pub fn lichen(mask: u8, wet: bool) -> Self {
        let faces = mask & 63;
        if faces == 0 {
            return if wet { Self::Water } else { Self::Air };
        }
        let base = if wet {
            Self::WetGlowLichen
        } else {
            Self::GlowLichen
        };
        Self::ALL[base as usize + usize::from(faces - 1)]
    }

    pub const fn kelp_age(self) -> Option<u8> {
        if self.launch_id() == 4279 {
            Some((self.state_id() - Self::Kelp.state_id()) as u8)
        } else {
            None
        }
    }

    pub fn kelp(age: u8) -> Self {
        Self::ALL[Self::Kelp as usize + usize::from(age.min(25))]
    }

    pub const fn pickle_count(self) -> Option<u8> {
        if self.launch_id() == 4281 {
            Some(((self.state_id() - Self::SeaPickle.state_id()) % 4) as u8 + 1)
        } else {
            None
        }
    }

    pub fn sea_pickle(count: u8, wet: bool) -> Self {
        let base = if wet {
            Self::WetSeaPickle
        } else {
            Self::SeaPickle
        };
        Self::ALL[base as usize + usize::from(count.clamp(1, 4) - 1)]
    }
}
