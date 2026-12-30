//! Placed state is separate from the drop and inventory metadata. Tables keep
//! the append-only material bytes independent of turning, toggling and picking.
use super::Block;

const SIDES: [[i32; 3]; 4] = [[0, 0, -1], [1, 0, 0], [0, 0, 1], [-1, 0, 0]];
impl Block {
    const STONECUTTERS: [Self; 4] = [
        Self::Stonecutter,
        Self::StonecutterEast,
        Self::StonecutterSouth,
        Self::StonecutterWest,
    ];
    const LADDERS: [Self; 4] = [
        Self::Ladder,
        Self::LadderEast,
        Self::LadderSouth,
        Self::LadderWest,
    ];
    const COPPER_LIGHTS: [Self; 4] = [
        Self::CopperWallTorchNorth,
        Self::CopperWallTorchEast,
        Self::CopperWallTorchSouth,
        Self::CopperWallTorchWest,
    ];
    const SOUL_LIGHTS: [Self; 4] = [
        Self::SoulWallTorchNorth,
        Self::SoulWallTorchEast,
        Self::SoulWallTorchSouth,
        Self::SoulWallTorchWest,
    ];
    const LIGHTS: [Self; 4] = [
        Self::WallTorchNorth,
        Self::WallTorchEast,
        Self::WallTorchSouth,
        Self::WallTorchWest,
    ];
    // Red used item metadata 0 before beds could be dyed. Swap it with
    // white so all other colors line up with the wool and dye palette.
    pub const fn bed_wool(metadata: u8) -> u8 {
        match metadata & 15 {
            0 => 14,
            14 => 0,
            other => other,
        }
    }

    // Each color has four foot/head pairs in north, east, south, west
    // order. Only the original red pairs precede the contiguous new ones.
    pub(super) fn bed_state(meta: usize, turn: usize, head: bool) -> Self {
        let start = if meta == 0 {
            Self::BedFootNorth as usize
        } else {
            Self::OrangeBedFootNorth as usize + (meta - 1) * 8
        };
        Self::ALL[start + turn * 2 + usize::from(head)]
    }

    pub const fn is_straw_bed(self) -> bool {
        self.launch_id() == 4173
    }

    pub const fn is_bed(self) -> bool {
        self.launch_id() == 26 || self.is_straw_bed()
    }

    fn bed_pose(self, turn: usize, head: bool) -> Self {
        if self.is_straw_bed() {
            Self::ALL[Self::StrawBedFootNorth as usize + 2 * turn + usize::from(head)]
        } else {
            Self::bed_state(self.variant() as usize, turn, head)
        }
    }

    pub(super) fn bed_offset(self) -> usize {
        if self.is_straw_bed() {
            return self as usize - Self::StrawBedFootNorth as usize;
        }
        debug_assert_eq!(self.launch_id(), 26);
        if self == Self::Bed {
            0 // Legacy single-cell mattress, with no partner.
        } else if self.state_id() >= Self::OrangeBedFootNorth.state_id() {
            8 + self as usize - Self::OrangeBedFootNorth as usize
        } else {
            self as usize - Self::BedFootNorth as usize
        }
    }

    const FURNACES: [[Self; 2]; 4] = [
        [Self::FurnaceNorth, Self::LitFurnaceNorth],
        [Self::FurnaceEast, Self::LitFurnaceEast],
        [Self::Furnace, Self::LitFurnace],
        [Self::FurnaceWest, Self::LitFurnaceWest],
    ];
    const BLAST_FURNACES: [[Self; 2]; 4] = [
        [Self::BlastFurnace, Self::LitBlastFurnace],
        [Self::BlastFurnaceEast, Self::LitBlastFurnaceEast],
        [Self::BlastFurnaceSouth, Self::LitBlastFurnaceSouth],
        [Self::BlastFurnaceWest, Self::LitBlastFurnaceWest],
    ];
    const SMOKERS: [[Self; 2]; 4] = [
        [Self::Smoker, Self::LitSmoker],
        [Self::SmokerEast, Self::LitSmokerEast],
        [Self::SmokerSouth, Self::LitSmokerSouth],
        [Self::SmokerWest, Self::LitSmokerWest],
    ];
    fn furnace_poses(self) -> Option<&'static [[Self; 2]; 4]> {
        match self.launch_id() {
            61 | 62 => Some(&Self::FURNACES),
            4294 => Some(&Self::BLAST_FURNACES),
            4295 => Some(&Self::SMOKERS),
            _ => None,
        }
    }
    pub fn is_furnace(self) -> bool {
        self.furnace_poses().is_some()
    }
    pub const fn is_lit_furnace(self) -> bool {
        matches!(
            self,
            Self::LitFurnace
                | Self::LitFurnaceEast
                | Self::LitFurnaceNorth
                | Self::LitFurnaceWest
                | Self::LitBlastFurnace
                | Self::LitBlastFurnaceEast
                | Self::LitBlastFurnaceSouth
                | Self::LitBlastFurnaceWest
                | Self::LitSmoker
                | Self::LitSmokerEast
                | Self::LitSmokerSouth
                | Self::LitSmokerWest
        )
    }
    pub fn furnace_front(self) -> Option<[i32; 3]> {
        self.is_furnace().then(|| SIDES[self.rotation()])
    }
    pub fn furnace_state(self, lit: bool) -> Self {
        self.furnace_poses()
            .map_or(self, |poses| poses[self.rotation()][usize::from(lit)])
    }
    /// Clockwise quarter turns from north for the paired mattress.
    pub fn bed_turn(self) -> Option<usize> {
        (self.is_bed() && self != Self::Bed).then(|| self.rotation())
    }
    pub fn is_bed_head(self) -> bool {
        self.is_bed() && self.bed_offset() % 2 == 1
    }
    /// The position and exact state of the other half. Compare both before
    /// removing a neighbor so a partial save cannot erase an unrelated block.
    pub fn bed_partner(self, at: [i32; 3]) -> Option<([i32; 3], Self)> {
        if !self.is_bed() || self == Self::Bed {
            return None;
        }
        let turn = self.rotation();
        let head = self.is_bed_head();
        let sign = if head { -1 } else { 1 };
        Some((
            std::array::from_fn(|i| at[i] + sign * SIDES[turn][i]),
            self.bed_pose(turn, !head),
        ))
    }
    pub const fn is_open_trapdoor(self) -> bool {
        if let Some(p) = self.copper_fixture() {
            return p.hatch && p.open;
        }
        (self.launch_id() == 96 && self.hatch_slot() & 1 != 0)
            || (self.launch_id() == 4275 && self.iron_slot() & 1 != 0)
    }
    /// Direction of the occupied face in the open position.
    pub fn hatch_side(self) -> Option<[i32; 3]> {
        matches!(self.launch_id(), 96 | 229 | 4275).then(|| SIDES[self.rotation()])
    }

    fn door(self) -> Option<(usize, usize)> {
        if let Some(p) = self.copper_fixture() {
            return (!p.hatch).then_some((
                usize::from(p.turn),
                2 * usize::from(p.upper) + usize::from(p.open),
            ));
        }
        if matches!(self.launch_id(), 64 | 71) {
            let slot = self.door_slot();
            return Some(((slot / 4) % 4, slot % 4));
        }
        None
    }
    /// Clockwise quarter turns for a mounted button or lever. Legacy
    /// machine-only attachments have no saved heading on the block.
    pub fn control_turn(self) -> Option<usize> {
        (matches!(self.launch_id(), 178 | 206) || self.mounted_control()).then(|| self.rotation())
    }
    pub fn button_turn(self) -> Option<usize> {
        if self.launch_id() == 69 {
            None
        } else {
            self.control_turn()
        }
    }

    /// Quarter turns clockwise from north for the blade and feed slot.
    pub fn stonecutter_turn(self) -> usize {
        Self::STONECUTTERS
            .iter()
            .position(|&b| b == self)
            .unwrap_or(0)
    }
    /// Clockwise quarter turns from north.
    pub fn loom_turn(self) -> Option<u8> {
        (self.launch_id() == 4293).then(|| (self.state_id() - Self::Loom.state_id()) as u8)
    }

    /// Player-built frames face their builder. Generated and pre-orientation
    /// frames have no mark and accept either alignment of a portal ring.
    pub const fn end_frame_turn(self) -> Option<u8> {
        if self.launch_id() == 120 && self.state_id() != Self::EndPortalFrame.state_id() {
            Some((self.state_id() - Self::EndPortalFrameNorth.state_id()) as u8)
        } else {
            None
        }
    }

    pub(super) fn turn_to(self, turn: usize) -> Self {
        let toward = ((turn + 2) % 4) as u8;
        match self.launch_id() {
            120 => return Self::ALL[Self::EndPortalFrameNorth as usize + usize::from(toward)],
            91 => return Self::jack_o_lantern(toward),
            4256 => return Self::carved_pumpkin(toward),
            4288 => return Self::bell(toward, super::BellMount::Floor, false),
            4290 => return Self::lectern(toward, false, false),
            4293 => {
                return [Self::Loom, Self::LoomEast, Self::LoomSouth, Self::LoomWest]
                    [usize::from(toward)];
            }
            4296..=4298 => return self.with_workshop_pose(0, turn as u8 + 1),
            4299 => return self.with_workshop_pose(0, toward),
            4309..=4316 => {
                let mut statue = self.copper_statue().unwrap();
                statue.turn = toward;
                return statue.block().unwrap();
            }
            4319 => {
                let (_, ominous, state) = self.vault_state().unwrap();
                return Self::vault(toward, ominous, state);
            }
            4327 => return Self::chiseled_bookshelf(toward, self.shelf_mask().unwrap()),
            4354..=4366 => {
                return Self::wood_shelf(
                    self.wood_kind().unwrap().meta,
                    toward,
                    self.shelf_power(),
                    self.is_waterlogged(),
                );
            }
            4328 => {
                return Self::decorated_pot(turn as u8, self.is_waterlogged(), self.pot_cracked());
            }
            4329 => return self.turn_sculk(toward),
            236 | 237 => return self.rotate_home(toward),
            4246 | 4247 => {
                return self.campfire_pose(
                    toward as usize,
                    self.campfire_lit(),
                    self.campfire_signal(),
                    self.is_waterlogged(),
                );
            }
            4192 | 4199 => return self.flower_patch(toward, self.flower_count().unwrap()),
            198 => return Self::litter(toward, self.litter_count().unwrap()),
            200 => return Self::small_leaf(toward, self.small_upper(), self.wet_garden()),
            201 => return Self::big_leaf(toward, self.tilt().unwrap(), self.wet_garden()),
            _ => {}
        }
        if matches!(self.launch_id(), 69 | 77 | 178 | 206) {
            return self.button_at(turn, self.control_powered());
        }
        if self.launch_id() == 149 {
            return Self::STONECUTTERS[(turn + 2) % 4];
        }
        if self.launch_id() == 235 {
            let facing = (turn + 2) % 4;
            return Self::palette(235)[facing * 16 + usize::from(self.variant())];
        }
        if let Some(poses) = self.furnace_poses() {
            return poses[(turn + 2) % 4][usize::from(self.is_lit_furnace())];
        }
        if let Some(mut p) = self.copper_fixture() {
            p.turn = (turn % 4) as u8;
            return p.block().unwrap();
        }
        if self.is_bed() {
            return self.bed_pose(turn, self.is_bed_head());
        }
        if matches!(self.launch_id(), 64 | 71) {
            return self.door_pose(
                turn,
                self.left_hinge(),
                self.is_upper_door(),
                self.is_open_door(),
            );
        }
        if self.launch_id() == 107 {
            return Self::gate(self.gate_slot() / 8, turn, self.is_open_gate());
        }
        if matches!(self.launch_id(), 96 | 4275) {
            return self.mounted_hatch(turn, self.is_upper_hatch());
        }
        self
    }
    /// Connected arms are derived from neighbors. Only the isolated dot
    /// needs a saved shape distinct from regular (cross-shaped) dust.
    pub const fn is_wire_dot(self) -> bool {
        matches!(self, Self::RedstoneDot | Self::LitRedstoneDot)
    }

    pub const fn wire_lit(self) -> bool {
        matches!(self, Self::LitWire | Self::LitRedstoneDot)
    }

    pub const fn wire_state(dot: bool, lit: bool) -> Self {
        match (dot, lit) {
            (false, false) => Self::RedstoneWire,
            (false, true) => Self::LitWire,
            (true, false) => Self::RedstoneDot,
            (true, true) => Self::LitRedstoneDot,
        }
    }

    /// The arrow points toward the output. The delay and any pending edge
    /// remain in the circuit, independent of the visible pose.
    pub fn repeater(output: [i32; 3], powered: bool) -> Self {
        let turn = SIDES.iter().position(|&d| d == output).unwrap_or(2);
        Self::ALL[Self::RepeaterNorth as usize + 4 * usize::from(powered) + turn]
    }

    /// Older repeaters carry their direction only in the saved circuit.
    pub fn repeater_output_face(self) -> Option<[i32; 3]> {
        let pose = (self as usize).checked_sub(Self::RepeaterNorth as usize)?;
        (pose < 8).then(|| SIDES[pose % 4])
    }

    /// A redstone connection visible in the block alone, looking from the
    /// dust towards this component.
    pub fn wire_contact(self, direction: [i32; 3]) -> bool {
        matches!(
            self.circuit_id(),
            28 | 55 | 69 | 70 | 72 | 75
                ..=77 | 84 | 221 | 239 | 247 | 4276 | 4285 | 4287 | 4290 | 4329 | 4332
        ) || self.observer_face() == Some(direction)
            || self
                .repeater_output_face()
                .or_else(|| self.comparator_output_face())
                .is_some_and(|d| d == direction || d == direction.map(|v| -v))
    }

    /// Hook poses are grouped by level, each with the same four wall offsets.
    /// Wire contact is visible even on a slack segment.
    pub fn tripwire_attached(self) -> bool {
        match self.launch_id() {
            247 => self.state_id() >= Self::AttachedHook.state_id(),
            248 => matches!(self, Self::AttachedTripwire | Self::PoweredAttachedTripwire),
            _ => false,
        }
    }

    pub fn tripwire_powered(self) -> bool {
        match self.launch_id() {
            247 => self.state_id() >= Self::PoweredHook.state_id(),
            248 => matches!(self, Self::PoweredTripwire | Self::PoweredAttachedTripwire),
            _ => false,
        }
    }

    pub fn with_tripwire_state(self, attached: bool, powered: bool) -> Self {
        match self.launch_id() {
            247 => {
                let level = if powered { 2 } else { usize::from(attached) };
                Self::ALL[Self::TripwireHook as usize + 4 * level + self.rotation()]
            }
            248 => {
                Self::ALL
                    [Self::Tripwire as usize + 2 * usize::from(powered) + usize::from(attached)]
            }
            _ => self,
        }
    }

    pub fn attached(self, offset: [i32; 3]) -> Option<Self> {
        if self.spike_profile().is_some() {
            return matches!(offset, [0, 1 | -1, 0])
                .then(|| self.spike_pose(offset[1] > 0, 0, self.is_waterlogged()));
        }
        if let Some(age) = self.cocoa_age() {
            let turn = SIDES.iter().position(|&d| d == offset)?;
            return Some(Self::cocoa(turn as u8, age));
        }
        if let Some(mut banner) = self.banner() {
            banner.wall = offset != [0, -1, 0];
            if banner.wall {
                banner.rotation = SIDES.iter().position(|&d| d == offset)? as u8 * 4;
            }
            return banner.block();
        }
        if let Some((turn, _, powered)) = self.bell_state() {
            use super::BellMount::*;
            return Some(match offset {
                [0, -1, 0] => Self::bell(turn, Floor, powered),
                [0, 1, 0] => Self::bell(turn, Ceiling, powered),
                _ => Self::bell(
                    SIDES.iter().position(|&d| d == offset)? as u8,
                    SingleWall,
                    powered,
                ),
            });
        }
        if self.launch_id() == 4299 {
            let (mount, turn) = match offset {
                [0, -1, 0] => (0, self.rotation() as u8),
                [0, 1, 0] => (2, self.rotation() as u8),
                _ => (1, SIDES.iter().position(|&d| d == offset)? as u8 + 2),
            };
            return Some(self.with_workshop_pose(mount, turn));
        }
        if let Some((_, large)) = self.shelf() {
            let side = SIDES.iter().position(|&d| d == offset)?;
            return Some(Self::shelf_mushroom((side as u8 + 2) % 4, large));
        }
        // Heads keep their pose even if the clicked block is removed later.
        if let Some(head) = self.head() {
            if offset == [0, -1, 0] {
                return self.head_pose(head.rotation, false, head.powered);
            }
            let rotation = (super::signs::side(offset)? + 8) % 16;
            return self.head_pose(rotation, true, head.powered);
        }
        if self.launch_id() == 4334 {
            return Self::sculk_vein([offset], self.is_waterlogged());
        }
        if let Some(coral) = self.coral() {
            return coral.attached(offset);
        }
        if self.chain_axis().is_some() {
            let axis = match offset {
                [-1 | 1, 0, 0] => 0,
                [0, -1 | 1, 0] => 1,
                [0, 0, -1 | 1] => 2,
                _ => return None,
            };
            return self.with_chain_axis(axis);
        }
        if let Some(axis) = offset.iter().position(|&d| d != 0)
            && self.root_axis().is_some()
        {
            return Some(
                [
                    Self::MuddyMangroveRootsX,
                    Self::MuddyMangroveRoots,
                    Self::MuddyMangroveRootsZ,
                ][axis],
            );
        }
        if let Some(axis) = offset.iter().position(|&d| d != 0)
            && let Some(pillar) = self.along(axis)
        {
            return Some(pillar);
        }
        if let Some((_, phase, natural)) = self.heart() {
            return Some(Self::creaking_heart(
                offset.iter().position(|&d| d != 0)?,
                phase,
                natural,
            ));
        }
        if self.resin_faces() != 0 {
            return Some(Self::resin_clump(
                Self::resin_face(offset)?,
                self.is_waterlogged(),
            ));
        }
        if let Some(b) = self.orient_pillar(offset) {
            return Some(b);
        }
        if matches!(self.launch_id(), 69 | 77 | 178 | 206) {
            let pose = match offset {
                [0, -1, 0] => self.rotation(),
                [0, 1, 0] => 8 + self.rotation(),
                _ => 4 + (SIDES.iter().position(|&d| d == offset)? + 2) % 4,
            };
            return Some(self.button_at(pose, self.control_powered()));
        }
        if self.launch_id() == 221 {
            return self.rod_attached(offset);
        }
        if self.is_shulker_box() {
            return Some(self.shulker_pose(offset.map(|v| -v)));
        }
        if self.launch_id() == 4387 {
            return Self::ice_crystal_attached(offset, self.is_waterlogged());
        }
        if self.amethyst_facing().is_some() {
            return self.amethyst_attached(offset);
        }
        if self.launch_id() == 4177 {
            return Self::end_rod_attached(offset);
        }
        if self.lantern_hanging().is_some() {
            return match offset {
                [0, -1 | 1, 0] => Some(self.lantern_pose(offset[1] > 0, self.is_waterlogged())),
                _ => None,
            };
        }
        if matches!(self.circuit_id(), 50 | 75 | 76) && offset == [0, -1, 0] {
            return Self::from_launch_id(self.launch_id());
        }
        let row = match self.launch_id() {
            50 => Self::LIGHTS,
            75 => [
                Self::UnlitRedstoneWallTorchNorth,
                Self::UnlitRedstoneWallTorchEast,
                Self::UnlitRedstoneWallTorchSouth,
                Self::UnlitRedstoneWallTorchWest,
            ],
            76 => [
                Self::RedstoneWallTorchNorth,
                Self::RedstoneWallTorchEast,
                Self::RedstoneWallTorchSouth,
                Self::RedstoneWallTorchWest,
            ],
            223 => Self::COPPER_LIGHTS,
            4176 => Self::SOUL_LIGHTS,
            65 => Self::LADDERS,
            247 => {
                let turn = SIDES.iter().position(|&d| d == offset)?;
                return Some(Self::ALL[self as usize - self.rotation() + turn]);
            }
            96 | 229 | 4275 => {
                let turn = SIDES
                    .iter()
                    .position(|&d| d == offset)
                    .unwrap_or(self.rotation());
                return Some(self.mounted_hatch(turn, offset[1] > 0));
            }
            _ => return Some(self),
        };
        SIDES.iter().position(|&d| d == offset).map(|i| row[i])
    }
    pub fn support(self) -> Option<[i32; 3]> {
        if let Some((turn, mount, _)) = self.bell_state() {
            use super::BellMount::*;
            return Some(match mount {
                Floor => [0, -1, 0],
                Ceiling => [0, 1, 0],
                SingleWall | DoubleWall => SIDES[turn as usize],
            });
        }
        if self.cocoa_age().is_some() {
            return Some(SIDES[self.plant_turn()? as usize]);
        }
        if let Some(banner) = self.banner() {
            // A south-facing banner is anchored to its north neighbor.
            return Some(if banner.wall {
                SIDES[usize::from(banner.rotation / 4)]
            } else {
                [0, -1, 0]
            });
        }
        if let Some((turn, _)) = self.shelf() {
            return Some(SIDES[(turn as usize + 2) % 4]);
        }
        if let Some(coral) = self.coral() {
            return coral.support();
        }
        if let Some(face) = self.amethyst_facing().or_else(|| self.ice_crystal_facing()) {
            return Some(face.map(|v| -v));
        }
        if let Some(hanging) = self
            .lantern_hanging()
            .or_else(|| self.spike_profile().map(|s| s.0))
        {
            return Some([0, if hanging { 1 } else { -1 }, 0]);
        }
        match self.launch_id() {
            _ if matches!(self, Self::Torch | Self::CopperTorch | Self::SoulTorch) => {
                Some([0, -1, 0])
            }
            64 | 71 | 228 if !self.is_upper_door() => Some([0, -1, 0]),
            27 | 28 | 55 | 66 | 70 | 72 | 78 | 93 | 94 | 124 | 171 | 179 | 207 | 208 | 211
            | 4284 => Some([0, -1, 0]),
            4200..=4216 => Some([0, -1, 0]),
            _ if self.mounted_control() || matches!(self.launch_id(), 178 | 206) => {
                Some(match self.button_pose() / 4 {
                    0 => [0, -1, 0],
                    1 => SIDES[(self.rotation() + 2) % 4],
                    _ => [0, 1, 0],
                })
            }
            // Old standing 75/76 may have a wall anchor in their saved circuit.
            75 | 76 if !matches!(self, Self::RedstoneTorch | Self::UnlitRedstoneTorch) => {
                Some(SIDES[self.rotation()])
            }
            50 | 65 | 223 | 247 | 4176 => Some(SIDES[self.rotation()]),
            _ => None,
        }
    }
    pub(crate) fn rotation(self) -> usize {
        if let Some(poses) = self.furnace_poses() {
            return poses.iter().position(|pair| pair.contains(&self)).unwrap();
        }
        match self.launch_id() {
            26 | 4173 => self.bed_offset() % 8 / 2,
            4354..=4366 => self.storage_turn() as usize,
            4309..=4316 => usize::from(self.copper_statue().unwrap().turn),
            96 => self.hatch_slot() / 2 % 4,
            4275 => self.iron_slot() / 4 % 4,
            75 | 76 if !matches!(self, Self::RedstoneTorch | Self::UnlitRedstoneTorch) => {
                (self as usize - Self::RedstoneWallTorchNorth as usize) % 4
            }
            228 | 229 => usize::from(self.copper_fixture().unwrap().turn),
            50 => Self::LIGHTS.iter().position(|&b| b == self).unwrap_or(0),
            4176 => Self::SOUL_LIGHTS
                .iter()
                .position(|&b| b == self)
                .unwrap_or(0),
            223 => Self::COPPER_LIGHTS
                .iter()
                .position(|&b| b == self)
                .unwrap_or(0),
            4288 => self.bell_state().unwrap().0 as usize,
            4290 => self.lectern_state().unwrap().0 as usize,
            247 => (self as usize - Self::TripwireHook as usize) % 4,
            65 => Self::LADDERS.iter().position(|&b| b == self).unwrap_or(0),
            64 | 71 => self.door().map_or(0, |(i, _)| i % 4),
            107 => self.gate_slot() / 2 % 4,
            4296..=4299 => self.workshop_pose().unwrap().1 as usize,
            149 => self.stonecutter_turn(),
            _ if self.mounted_control() || matches!(self.launch_id(), 178 | 206) => {
                self.button_pose() % 4
            }
            _ => 0,
        }
    }
    pub(crate) fn door_state(self, upper: bool, open: bool) -> Self {
        if let Some(mut p) = self.copper_fixture() {
            if !p.hatch {
                p.upper = upper;
            }
            p.open = open;
            return p.block().unwrap();
        }
        if matches!(self.launch_id(), 64 | 71) {
            return self.door_pose(self.rotation(), self.left_hinge(), upper, open);
        }
        if self.launch_id() == 107 {
            return Self::gate(self.gate_slot() / 8, self.rotation(), open);
        }
        if self.launch_id() == 96 {
            if !matches!(self, Self::Trapdoor | Self::OpenTrapdoor) {
                return Self::hatch(
                    self.hatch_slot() / 32,
                    self.rotation(),
                    self.is_upper_hatch(),
                    open,
                    self.wet_fixture(),
                );
            }
            return if open {
                Self::OpenTrapdoor
            } else {
                Self::Trapdoor
            };
        }
        self
    }
    /// Strip transient power, heat and light without conflating direction,
    /// material, color, mounting face or the selected part of a structure.
    pub fn mining_state(self) -> Self {
        match self.launch_id() {
            46 => Self::Tnt,
            51 => Self::Fire,
            94 => self
                .repeater_output_face()
                .map_or(self, |output| Self::repeater(output, false)),
            4246 | 4247 => self.campfire_pose(self.campfire_turn(), false, false, false),
            4284 => Self::comparator(self.comparator_output_face().unwrap(), false, false),
            4285 => Self::DaylightDetector,
            4286 => Self::observer(self.observer_face().unwrap(), false),
            4287 => Self::Target,
            4288 => {
                let (turn, mount, _) = self.bell_state().unwrap();
                Self::bell(turn, mount, false)
            }
            4289 => Self::Composter,
            4290 => Self::lectern(self.lectern_state().unwrap().0, false, false),
            4329 | 4331..=4333 => self.sculk_phase(0),
            27 | 28 => self.rail_power(false),
            55 => Self::wire_state(self.is_wire_dot(), false),
            62 | 4294 | 4295 => self.furnace_state(false),
            117 => Self::BrewingStand,
            210 => Self::hopper(self.outlet().unwrap(), true),
            211 => self.activator_state(false, self.wet_activator()),
            221 => self.rod_power(false),
            228 | 229 => {
                let mut p = self.copper_fixture().unwrap();
                p.open = false;
                p.powered = false;
                p.block().unwrap()
            }
            70 => Self::StonePlate,
            72 | 207 | 208 => self.plate_power(0),
            69 | 77 | 178 | 206 => self.button_power(false),
            179 => Self::PolishedBlackstonePressurePlate,
            64 | 71 | 96 | 107 => self.door_state(self.is_upper_door(), false),
            74 => Self::RedstoneOre,
            75 | 76 => Self::RedstoneTorch
                .attached(self.support().unwrap_or([0, -1, 0]))
                .unwrap(),
            4275 => Self::iron_hatch(
                self.rotation(),
                self.is_upper_hatch(),
                false,
                false,
                self.wet_fixture(),
            ),
            4277 => Self::RedstoneLamp,
            4109 => Self::DeepslateRedstoneOre,
            4248 => Self::PotentSulfur,
            4318 => Self::TrialSpawner,
            4319 => Self::Vault,
            123 => Self::Tideglass,
            _ => self,
        }
    }
    pub fn is_upper_door(self) -> bool {
        self.door().is_some_and(|(_, part)| part >= 2)
    }
    pub fn is_open_door(self) -> bool {
        self.door().is_some_and(|(_, part)| part % 2 == 1)
    }
    pub fn is_open_gate(self) -> bool {
        self.launch_id() == 107 && self.gate_slot() & 1 != 0
    }
}
