//! Queries for the authoritative simulation and renderer. Never load
//! neighboring columns just to check a distant structure.
use crate::Stack;
use rustcraft_voxel::{Block, World, lighting};

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub struct Beacon {
    pub tier: u8,
    /// 0 unset, 1 Speed, 2 Haste, 3 Resistance, 4 Jump Boost, 5 Strength.
    pub primary: u8,
    /// 0 none, 1 primary II, 2 Regeneration.
    pub secondary: u8,
}

pub fn payment(s: Stack) -> bool {
    matches!(s.id, 264..=266 | 388 | 644) && s.meta == 0 && s.valid()
}

impl Beacon {
    /// Decode the saved selection without reading the pyramid or sky.
    /// A placed beacon can retain its effects while the beam is inactive.
    pub fn configuration(block: Block) -> Option<Self> {
        if block.launch_id() != 4380 {
            return None;
        }
        if block == Block::Beacon {
            return Some(Self::default());
        }
        let code = (block.state_id() - Block::BeaconSpeed.state_id()) as u8;
        Some(Self {
            tier: 0,
            primary: code % 5 + 1,
            secondary: code / 5,
        })
    }

    pub fn permits(self, primary: u8, secondary: u8) -> bool {
        let required = match primary {
            1 | 2 => 1,
            3 | 4 => 2,
            5 => 3,
            _ => return false,
        };
        self.tier >= required && (secondary == 0 || self.tier == 4 && secondary <= 2)
    }

    pub(crate) fn selection(self, primary: u8, secondary: u8) -> Option<Block> {
        if !self.permits(primary, secondary) {
            return None;
        }
        Block::from_state_id(Block::BeaconSpeed.state_id() + u16::from(primary - 1 + secondary * 5))
    }
}

// A loaded station can straddle a column boundary after a host restart.
// Only explicit edits are known across that boundary. Never infer missing
// terrain or activate an unloaded station from the overlay alone.
fn support(world: &World, p: [i32; 3]) -> Option<Block> {
    world.loaded_block(p).or_else(|| world.edited_block(p))
}

fn pyramid(world: &World, [x, y, z]: [i32; 3]) -> u8 {
    for n in 1..=4 {
        for dx in -n..=n {
            for dz in -n..=n {
                if !support(world, [x + dx, y - n, z + dz])
                    .is_some_and(|b| matches!(b.launch_id(), 41 | 42 | 57 | 144 | 4100))
                {
                    return (n - 1) as u8;
                }
            }
        }
    }
    4
}

fn scan(world: &World, at @ [x, y, z]: [i32; 3], mut glass: impl FnMut(i32, Block)) -> Beacon {
    let Some(mut info) = world.loaded_block(at).and_then(Beacon::configuration) else {
        return Beacon::default();
    };
    info.tier = pyramid(world, at);
    if info.tier > 0 {
        for h in y + 1..world.max_y() {
            let b = world.loaded_block([x, h, z]).unwrap();
            if matches!(b.launch_id(), 160 | 253 | 4380) {
                glass(h, b);
            } else if b != Block::Bedrock && lighting::opacity(b) == 15 {
                info.tier = 0;
                break;
            }
        }
    }
    info
}

pub fn beacon(world: &World, at: [i32; 3]) -> Beacon {
    scan(world, at, |_, _| {})
}

/// Ascending segment starts, measured in world Y. Empty if inactive.
pub fn beam(world: &World, at: [i32; 3]) -> Vec<(i32, [u8; 3])> {
    let mut spans = vec![(at[1], [255; 3])];
    let info = scan(world, at, |y, b| {
        let mut color = if b.launch_id() == 4380 {
            [255; 3]
        } else {
            crate::crafting::horse_dye::pigment(Stack {
                meta: u64::from(15 - b.variant()),
                ..Stack::one(351)
            })
            .unwrap()
        };
        if spans.len() > 1 {
            let last = spans.last().unwrap().1;
            color = std::array::from_fn(|i| u8::midpoint(last[i], color[i]));
            if color == last {
                return;
            }
        }
        spans.push((y, color));
    });
    if info.tier == 0 {
        spans.clear()
    }
    spans
}

/// Number of frame blocks on the three intersecting perimeter squares.
/// A missing water cell disqualifies the whole structure.
pub fn conduit(world: &World, at @ [x, y, z]: [i32; 3]) -> u8 {
    if world.loaded_block(at) != Some(Block::WetConduit) {
        return 0;
    }
    let mut count = 0;
    for dx in -2i32..=2 {
        for dy in -2i32..=2 {
            for dz in -2i32..=2 {
                let inside = dx.abs().max(dy.abs()).max(dz.abs()) < 2;
                if !inside && dx != 0 && dy != 0 && dz != 0 {
                    continue;
                }
                let b = support(world, [x + dx, y + dy, z + dz]).unwrap_or_default();
                if inside {
                    if !b.water_material().is_water() {
                        return 0;
                    }
                } else if matches!(b.launch_id(), 4111..=4114) {
                    count += 1;
                }
            }
        }
    }
    count
}
