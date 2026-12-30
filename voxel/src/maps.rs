//! A map stores surveyed ground. Remote or unexplored pixels remain blank.
use crate::{Block, ChunkPos, WIDTH, World};
use serde::{Deserialize, Serialize};

pub const SIZE: i32 = 128;
// Maps created before cartography sampled every eighth block.
const fn original_level() -> u8 {
    3
}
const SCALE: i32 = 1 << original_level();
pub const WINDOW: i32 = 31;

// Reserve the last sixteen display inks for banner flags. They are
// composited into a holder's view, never painted into the saved survey.
const BANNER_INK: u8 = 240;
const MAX_BANNERS: usize = 256;

/// The color in wool order of a flag on the visible chart, if present.
pub fn banner_color(ink: u8) -> Option<u8> {
    ink.checked_sub(BANNER_INK)
}

/// Project a route onto the north-up survey grid. Return offsets from the
/// center in survey cells and range in blocks. Reserve space for the cross
/// at the edge without changing its bearing or disclosing remote terrain.
pub fn route_marker([x, _, z]: [f32; 3], target: [i32; 2]) -> ([f32; 2], u32) {
    let east = target[0] as f32 + 0.5 - x;
    let south = target[1] as f32 + 0.5 - z;
    let radius = east.abs().max(south.abs()).max(1.);
    let edge = WINDOW as f32 / 2. - 1.75;
    let scale = (1. / SCALE as f32).min(edge / radius);
    (
        [east * scale, south * scale],
        east.hypot(south).round() as u32,
    )
}

/// Shared pigment swatches for both concrete families, in wool order.
pub const CONCRETE: [[u8; 3]; 16] = [
    [228, 232, 230],
    [227, 110, 31],
    [183, 62, 171],
    [66, 163, 212],
    [236, 190, 39],
    [101, 171, 45],
    [224, 126, 157],
    [65, 72, 77],
    [150, 151, 146],
    [28, 129, 144],
    [117, 53, 161],
    [53, 66, 155],
    [111, 72, 47],
    [72, 110, 52],
    [169, 46, 37],
    [29, 30, 39],
];

/// Earthier than dyes. The uncolored clay comes last, after all wool colors.
pub const TERRACOTTA: [[u8; 3]; 17] = [
    [213, 184, 163],
    [167, 87, 40],
    [151, 84, 110],
    [115, 111, 143],
    [194, 135, 37],
    [107, 124, 54],
    [166, 81, 84],
    [62, 49, 44],
    [137, 111, 100],
    [87, 97, 99],
    [125, 75, 95],
    [79, 64, 94],
    [88, 60, 46],
    [78, 85, 44],
    [154, 65, 47],
    [45, 32, 27],
    [155, 98, 72],
];

// Keep the original survey bytes stable. New surveys record which
// face lies on top, even when identical logs lie on different axes.
const WOOD_START: u8 = 163;
// The existing bark ink also supplies the stone-colored metal surface.
// Reuse the byte so old map readers display it exactly.
const STONE_INK: u8 = WOOD_START + 12;
const WOOD_INKS: [[u8; 3]; 18] = [
    [143, 119, 72],
    [129, 86, 49],
    [247, 233, 163],
    [151, 109, 77],
    [216, 127, 51],
    [102, 76, 51],
    [153, 51, 51],
    [209, 177, 161],
    [255, 252, 245],
    [153, 153, 153],
    [148, 63, 97],
    [58, 142, 140],
    [112, 112, 112],
    [76, 76, 76],
    [57, 41, 35],
    [160, 77, 78],
    [92, 25, 29],
    [86, 44, 62],
];

fn wood_ink(block: Block) -> u8 {
    let species = block.variant();
    let edge = matches!(block.timber_axis(), Some(0 | 2));
    WOOD_START
        + match (block.launch_id(), species) {
            // The bark shows from above on horizontal logs.
            (17, 0 | 3 | 6 | 9) if edge => 1,
            (17, 1) if edge => 5,
            (17, 2) if edge => 8,
            (17, 4 | 8) if edge => 12,
            (17, 7) if edge => 14,
            (151, 7) if edge => 15,
            // All-bark blocks can differ from both faces of a log.
            (152, 4) => 13,
            (152, 7) => 14,
            (152, 8) => 12,
            (152, 9) => 1,
            (153, 7) => 15,
            (152 | 153, 10) => 16,
            (152 | 153, 11) => 17,
            _ => species,
        }
}

// A saved ink identifies an RGB swatch, independently of the block ID.
// Reuse matching dirt, foliage, bark and wood swatches already on the map.
#[derive(Clone, Copy, Debug)]
#[repr(u8)]
pub(crate) enum GardenColor {
    Dirt = 190,
    Podzol = WOOD_START + 1,
    Plant = 193,
    Brown = WOOD_START + 5,
    LightGray = WOOD_START + 9,
    Green = 200,
}

/// Only these colors, never the underlying block ID, are visible on a held map.
pub fn ink(id: u8) -> Option<[u8; 3]> {
    Some(match id {
        0 => return None,
        BANNER_INK.. => CONCRETE[usize::from(id - BANNER_INK)],
        128..=143 => CONCRETE[usize::from(id - 128)],
        144..=160 => TERRACOTTA[usize::from(id - 144)],
        161 => [73, 73, 82],
        162 => [0, 217, 58],
        WOOD_START..=180 => WOOD_INKS[usize::from(id - WOOD_START)],
        181 => [189, 48, 49],
        182 => [22, 126, 134],
        183 => [20, 180, 133],
        190 => [151, 109, 77],
        191 => [247, 233, 163],
        192 => [112, 2, 0],
        193 => [0, 124, 0],
        194 => [127, 178, 56],
        x if x == GardenColor::Green as u8 => [102, 127, 51],
        208 => [229, 229, 51],
        209 => [0, 124, 0],
        219 => [250, 238, 77],
        220 => [51, 76, 178],
        221 => [242, 127, 165],
        222 => [127, 63, 178],
        223 => [135, 107, 98],
        224 => [100, 100, 100],
        225 => [216, 175, 147],
        226 => [92, 219, 213],
        227 => [178, 76, 216],
        228 => [160, 160, 255],
        229 => [255, 255, 255],
        230 => [127, 167, 150],
        231 => [255, 0, 0],
        8 | 9 => [57, 112, 167],
        10 | 11 => [208, 93, 37],
        12 | 24 | 121 => [217, 199, 140],
        45 => [153, 51, 51],
        112 | 113 => [112, 2, 0],
        117 => [167, 167, 167],
        17 | 18 => [49, 96, 53],
        78..=80 => [220, 232, 233],
        82 => [164, 168, 184],
        1 | 4 | 48 | 98 => [124, 128, 126],
        _ => [115, 148, 78],
    })
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
struct MapBanner {
    at: [i32; 3],
    color: u8,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct MapSheet {
    origin: [i32; 2],
    pixels: Vec<u8>,
    #[serde(default = "original_level")]
    level: u8,
    #[serde(default)]
    locked: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    banners: Vec<MapBanner>,
}
impl MapSheet {
    fn new(p: [i32; 2]) -> Self {
        Self {
            origin: p.map(|v| {
                v.saturating_add(SIZE * SCALE / 2)
                    .div_euclid(SIZE * SCALE)
                    .saturating_mul(SIZE * SCALE)
                    .saturating_sub(SIZE * SCALE / 2)
            }),
            pixels: vec![0; (SIZE * SIZE) as usize],
            level: original_level(),
            locked: false,
            banners: vec![],
        }
    }
    fn valid(&self) -> bool {
        self.level <= 4
            && self.pixels.len() == (SIZE * SIZE) as usize
            && self.banners.len() <= MAX_BANNERS
            && self
                .banners
                .iter()
                .all(|b| b.color < 16 && self.can_mark(b.at))
    }

    fn scale(&self) -> i32 {
        1 << self.level.min(4)
    }

    fn can_zoom(&self) -> bool {
        !self.locked && self.level < 4
    }

    fn zoomed(&self) -> Option<Self> {
        if !self.can_zoom() {
            return None;
        }
        let width = SIZE * self.scale() * 2;
        let origin = self.origin.map(|v| {
            // Snap the source center to the larger grid, even west/north of zero.
            let center = i64::from(v) + i64::from(width / 4);
            let width = i64::from(width);
            ((center + 64).div_euclid(width) * width - 64)
                .clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32
        });
        Some(Self {
            origin,
            pixels: vec![0; (SIZE * SIZE) as usize],
            level: self.level + 1,
            locked: false,
            banners: vec![],
        })
    }

    fn coord(&self, x: i32, z: i32) -> [i32; 2] {
        // An off-sheet holder sees a blank window. Bound the offsets so
        // even a scale-zero sheet at the world edge cannot wrap a view.
        let coord = |v: i32, origin: i32| {
            v.saturating_sub(origin)
                .div_euclid(self.scale())
                .clamp(-WINDOW, SIZE + WINDOW)
        };
        [coord(x, self.origin[0]), coord(z, self.origin[1])]
    }

    fn can_mark(&self, [x, _, z]: [i32; 3]) -> bool {
        // Leave one pixel of margin on each side at every scale.
        self.coord(x, z)
            .into_iter()
            .all(|v| (1..SIZE - 1).contains(&v))
    }

    fn stamp(&self, view: &mut [u8], project: impl Fn([i32; 2]) -> [i32; 2]) {
        for b in &self.banners {
            let [x, z] = project(self.coord(b.at[0], b.at[2]));
            if (0..WINDOW).contains(&x) && (0..WINDOW).contains(&z) {
                view[(z * WINDOW + x) as usize] = BANNER_INK + b.color;
            }
        }
    }

    fn visit(&mut self, w: &World, at: [i32; 2]) {
        if self.locked {
            return;
        }
        let scale = self.scale();
        let [cx, cz] = self.coord(at[0], at[1]);
        // A missing flag only becomes known on a return survey. Neither
        // distant loaded columns nor edits in unloaded ones update the map.
        let mut banners = std::mem::take(&mut self.banners);
        banners.retain(|b| {
            let [x, z] = self.coord(b.at[0], b.at[2]);
            (x - cx).pow(2) + (z - cz).pow(2) > 36
                || w.loaded_block(b.at)
                    .is_none_or(|block| block.banner().is_some_and(|flag| flag.color == b.color))
        });
        self.banners = banners;
        for dz in -6..=6 {
            for dx in -6..=6 {
                if dx * dx + dz * dz > 36 {
                    continue;
                }
                let (px, pz) = (cx + dx, cz + dz);
                if !(0..SIZE).contains(&px) || !(0..SIZE).contains(&pz) {
                    continue;
                }
                let (x, z) = (
                    self.origin[0].saturating_add(px * scale + scale / 2),
                    self.origin[1].saturating_add(pz * scale + scale / 2),
                );
                let Some(col) = w.loaded(ChunkPos::at(x, z)) else {
                    continue;
                };
                let (lx, lz) = (
                    x.rem_euclid(WIDTH as i32) as usize,
                    z.rem_euclid(WIDTH as i32) as usize,
                );
                let b = (col.min_y()..col.min_y() + col.occupied_height() as i32)
                    .rev()
                    .map(|y| col.get_signed(lx, y, lz))
                    // Look through buttons, torches, dry copper bars, rails and chains.
                    // A water source in a rail or chain is still visible.
                    .find_map(|b| match b {
                        _ if b.is_air() => None,
                        _ if b.circuit_id() == 77
                            || matches!(
                                b.launch_id(),
                                75 | 76 | 223 | 247..=249 | 4176 | 4177 | 4284
                            ) =>
                        {
                            None
                        }
                        _ if matches!(b.launch_id(), 211 | 214 | 226 | 254 | 4389..=4391) => {
                            b.is_waterlogged().then_some(Block::Water)
                        }
                        _ => Some(b),
                    })
                    .unwrap_or_default();
                let b = b.wall_source().unwrap_or(b);
                let b = b.stair().map_or(b, |s| s.source());
                let b = b.slab().map_or(b, |slab| slab.source);
                self.pixels[(pz * SIZE + px) as usize] = match b.launch_id() {
                    // The low half preserves historical terrain samples.
                    35 => 128 + b.variant(),
                    4200 => 191, // Undyed wax uses sand.
                    id @ 4201..=4216 => 128 + (id - 4201) as u8,
                    117 | 4174 | 4175 | 4179..=4186 | 4317 => 117,
                    210 | 4286 | 4294 | 4295 | 4318 | 4319 => STONE_INK,
                    // The red and yellow pigments and the gray of dead coral
                    // already have exact swatches on older maps.
                    215..=217 => match b.variant() {
                        0 => 220,
                        1 => 221,
                        2 => 222,
                        3 => 45,
                        4 => 208,
                        _ => WOOD_START + 13,
                    },
                    218..=221 | 227..=229 | 4163..=4170 | 4309..=4316 => {
                        b.copper().unwrap().map_color
                    }
                    222 | 238 => WOOD_START + 4,
                    236 => 208,
                    237 | 4250 | 4257..=4272 | 4285 | 4289..=4293 | 4300 | 4327 => WOOD_START,
                    4328 => 144 + 14, // Red terracotta
                    203 => 209,
                    204 if b.variant() == 0 && matches!(b.timber_axis(), Some(0 | 2)) => 209,
                    5 | 63 | 64 | 68 | 72 | 85 | 96 | 107 | 204 | 205 | 212 | 213 | 4354..=4366 => {
                        b.wood_kind().unwrap().ink
                    }
                    17 | 151..=153 => wood_ink(b),
                    154 | 155 | 4246 | 4247 => WOOD_START + 1,
                    156 => 144 + 9,
                    4301 | 4302 => 128 + 10,   // Purple
                    4303 => 128,               // Wool
                    4304 => 144 + 4,           // Yellow terracotta
                    4275 | 4296..=4299 => 117, // Metal
                    4276 => 231,               // Fire
                    4277 => 145,               // Orange terracotta
                    4256 | 4274 => 128 + 1,    // Orange
                    4273 => 128 + 5,           // Lime
                    4187 => 128 + 6,           // Pink
                    4193 => 128 + 14,          // Red
                    4195 | 4197 => 208,        // Yellow
                    250 | 4188..=4199 | 4253..=4255 | 4367..=4371 => GardenColor::Plant as u8,
                    4329 | 4332 => 128 + 9,
                    4096 | 4100 | 4103 | 4330 | 4331 | 4333 | 4334 => 128 + 15, // Black
                    4336 => STONE_INK,
                    4097 | 4335 => 191, // Sand
                    4098 | 4281 => GardenColor::Green as u8,
                    4279 | 4280 | 4282 | 4283 => Block::Water.launch_id() as u8,
                    4099 | 4173 => 208,               // Yellow
                    4101 | 4248 | 4288 => 219,        // Gold
                    4102 => 225,                      // Raw iron
                    4104..=4109 => 224,               // Deepslate
                    4110 => 192,                      // Nether
                    4111 => 128 + 9,                  // Cyan
                    4112 | 4113 => 226,               // Diamond
                    4114 | 4287 => WOOD_START + 8,    // Quartz
                    4122..=4125 => 45,                // Red
                    4135..=4138 | 4249 => 208,        // Yellow
                    4148 | 4149 => 227,               // Magenta
                    4152 => WOOD_START + 11,          // Warped stem
                    4154 | 4155 | 4171 | 4172 => 228, // Ice
                    4159 | 4178 => 229,               // Snow
                    4217 | 4218 | 4222 => 144 + 1,    // Orange terracotta
                    4223 => 128 + 15,                 // Black
                    4224 => 191,                      // Sand
                    4225 => 221,                      // Pink
                    4226 => 224,                      // Deepslate
                    4227 => WOOD_START + 13,          // Gray
                    4228 | 4278 => 230,               // Glow lichen
                    4229 => 9,
                    4230 => 192,
                    4231 => 128 + 12,
                    4232 => 208,
                    4233 | 4388 => 128 + 3,
                    4385..=4387 => 228,
                    4234..=4239 => 128 + 10, // Purple
                    4305 => 117,             // Metal
                    4306 | 4307 => 128 + 1,
                    4308 => 144 + 1,
                    4251 | 4252 => 144 + 12, // Brown terracotta
                    242 => GardenColor::Dirt as u8,
                    243 => 144 + 8, // Light gray terracotta
                    157 => match b.variant() {
                        0 => 181,
                        1 => 182,
                        3 => 183,
                        _ => 128 + 14,
                    },
                    158 if matches!(b.variant(), 1 | 3 | 4 | 6) => 128 + 9,
                    158 => 112,
                    18 if b.variant() >= 7 => match b.variant() {
                        7 => 128 + 6,
                        8 => 128 + 8,
                        9 => 128 + 4,
                        10 => 128 + 1,
                        _ => 128 + 14,
                    },
                    // Infested masonry surveys as clay except for the darker deepslate.
                    _ if b.infested_host().is_some() => match b {
                        Block::InfestedDeepslate
                        | Block::InfestedDeepslateX
                        | Block::InfestedDeepslateZ => 161,
                        _ => 82,
                    },
                    id @ 0..=127 => id as u8,
                    128 | 129 | 142 | 149 => 1,
                    207 => 219,
                    208 => 117,
                    // The matching launch IDs already mean wood and fungi on saved maps.
                    180 => 193,
                    181 => 194,
                    _ if b.is_garden() => b.garden().unwrap().map_color as u8,
                    _ if b.is_quarry() => match b.quarry_source().unwrap() {
                        Block::Granite | Block::PolishedGranite => 190,
                        Block::Andesite | Block::PolishedAndesite => 1,
                        Block::NetherQuartzOre => 192,
                        Block::Calcite
                        | Block::CalcitePillar
                        | Block::PolishedCalcite
                        | Block::PolishedCalciteBricks => 144,
                        rock => match rock.launch_id() {
                            161 | 162 => 191,
                            163 => 129,
                            167 => 161,
                            168 => 151,
                            _ => 143,
                        },
                    },
                    143 => 161,
                    144 => 162,
                    130..=132 => 24,
                    133 => 121,
                    134..=136 => 112,
                    159 => 144 + b.variant(),
                    172 => 160,
                    160 | 171 | 235 | 251..=253 => 128 + b.variant(),
                    _ => 2,
                };
            }
        }
    }
    fn preview(&self) -> Vec<u8> {
        // Render a whole-sheet thumbnail. Keep small surveyed areas visible
        // and never inspect terrain that the owner has not visited.
        let mut out = vec![0; (WINDOW * WINDOW) as usize];
        for (i, &ink) in self.pixels.iter().enumerate() {
            if ink != 0 {
                let x = (i as i32 % SIZE) * WINDOW / SIZE;
                let z = (i as i32 / SIZE) * WINDOW / SIZE;
                out[(z * WINDOW + x) as usize] = ink;
            }
        }
        self.stamp(&mut out, |p| p.map(|v| v * WINDOW / SIZE));
        out
    }

    fn view(&self, p: [i32; 2]) -> Vec<u8> {
        let [cx, cz] = self.coord(p[0], p[1]);
        let mut out = Vec::with_capacity((WINDOW * WINDOW) as usize);
        for z in cz - WINDOW / 2..=cz + WINDOW / 2 {
            for x in cx - WINDOW / 2..=cx + WINDOW / 2 {
                out.push(if (0..SIZE).contains(&x) && (0..SIZE).contains(&z) {
                    self.pixels[(z * SIZE + x) as usize]
                } else {
                    0
                });
            }
        }
        self.stamp(&mut out, |[x, z]| {
            [x - cx + WINDOW / 2, z - cz + WINDOW / 2]
        });
        out
    }
}
/// A transient north-up survey under an explorer-map route. Read only
/// loaded terrain and keep the permanent atlas reserved for survey maps.
pub fn local_window(world: &World, at: [i32; 2]) -> Vec<u8> {
    let mut sheet = MapSheet::new(at);
    // Recenter at page boundaries as well, so the player stays in the middle.
    sheet.origin = at.map(|v| v.saturating_sub(SIZE * SCALE / 2));
    sheet.visit(world, at);
    sheet.view(at)
}

#[derive(Default, Clone, Debug, Serialize, Deserialize)]
pub struct Atlas {
    sheets: Vec<MapSheet>,
}
impl Atlas {
    pub fn contains(&self, id: u16) -> bool {
        self.sheet(id).is_some()
    }

    fn sheet(&self, id: u16) -> Option<&MapSheet> {
        self.sheets
            .get(usize::from(id.checked_sub(1)?))
            .filter(|s| s.valid())
    }

    pub fn preview(&self, id: u16) -> Option<(u8, bool, Vec<u8>)> {
        let sheet = self.sheet(id)?;
        Some((sheet.level, sheet.locked, sheet.preview()))
    }

    /// The holder used a map on a standing or wall banner. Copies share a
    /// sheet, while a locked fork keeps its own set of decorations.
    pub fn toggle_banner(&mut self, w: &World, id: u16, at: [i32; 3]) -> bool {
        let Some(flag) = w.loaded_block(at).and_then(Block::banner) else {
            return false;
        };
        let Some(sheet) = id
            .checked_sub(1)
            .and_then(|i| self.sheets.get_mut(usize::from(i)))
            .filter(|s| s.valid() && s.can_mark(at))
        else {
            return false;
        };
        if let Some(index) = sheet.banners.iter().position(|b| b.at == at) {
            let old = sheet.banners.remove(index);
            if old.color == flag.color {
                return true;
            }
        }
        if sheet.banners.len() == MAX_BANNERS {
            return false;
        }
        sheet.banners.push(MapBanner {
            at,
            color: flag.color,
        });
        true
    }

    pub fn next_sheet(&self) -> Option<u16> {
        (self.sheets.len() + 1).try_into().ok()
    }

    /// Check a crafting preview without copying pixels or reserving a sheet.
    pub fn can_zoom(&self, id: u16) -> bool {
        self.next_sheet().is_some() && self.sheet(id).is_some_and(MapSheet::can_zoom)
    }

    /// Clones retain their id. Locking and zooming each fork a new sheet,
    /// leaving the original untouched for its other owners.
    pub fn fork(&mut self, id: u16, lock: bool) -> Option<u16> {
        let next = self.next_sheet()?;
        let sheet = self.sheet(id)?;
        if sheet.locked {
            return None;
        }
        let new = if lock {
            MapSheet {
                locked: true,
                ..sheet.clone()
            }
        } else {
            sheet.zoomed()?
        };
        self.sheets.push(new);
        Some(next)
    }

    /// Map zero is a freshly crafted, unbound map. All holders of a bound map share its survey.
    pub fn survey(&mut self, w: &World, id: &mut u16, p: [i32; 2]) -> Vec<u8> {
        if *id == 0 {
            if self.sheets.len() >= u16::MAX as usize {
                return vec![];
            }
            self.sheets.push(MapSheet::new(p));
            *id = self.sheets.len() as u16;
        }
        let Some(sheet) = self.sheets.get_mut(*id as usize - 1).filter(|s| s.valid()) else {
            return vec![];
        };
        sheet.visit(w, p);
        sheet.view(p)
    }
}

#[test]
fn activator_surveys_keep_the_support_or_the_surface_water_and_preserve_old_ink() {
    let mut world = World::new(64);
    let pos = [-12, 4];
    let mut sheet = MapSheet::new(pos);
    let [x, z] = sheet.coord(pos[0], pos[1]);
    let i = (z * SIZE + x) as usize;
    let old = [117, 175, 180, 181, 190, 193, 194];
    sheet.pixels[i + 8..i + 15].copy_from_slice(&old);
    for (support, byte) in [
        (Block::Hopper, 175),
        (Block::BrewingStand, 117),
        (Block::Stone, 1),
    ] {
        world.set(pos[0], 118, pos[1], support);
        for &b in Block::ALL.iter().filter(|b| b.launch_id() == 211) {
            world.set(pos[0], 119, pos[1], b);
            sheet.visit(&world, pos);
            assert_eq!(
                sheet.pixels[i],
                if b.is_waterlogged() {
                    Block::Water.launch_id() as u8
                } else {
                    byte
                }
            );
            assert_eq!(sheet.pixels[i + 8..i + 15], old);
        }
    }
    assert_eq!(STONE_INK, 175);
    assert_eq!(ink(175), Some([112; 3]));
    assert_eq!(ink(117), Some([167; 3]));
}

#[test]
fn hopper_surveys_share_the_exact_stone_ink_in_all_ten_poses() {
    let mut w = World::new(64);
    let mut atlas = Atlas::default();
    let mut id = 0;
    let mut count = 0;
    for &b in Block::ALL.iter().filter(|b| b.launch_id() == 210) {
        count += 1;
        w.set(-12, 118, 4, b);
        let view = atlas.survey(&w, &mut id, [-12, 4]);
        assert_eq!(view[view.len() / 2], STONE_INK);
        assert_eq!(ink(STONE_INK), Some([112; 3]));
        assert_eq!(ink(1), Some([124, 128, 126]));
    }
    assert_eq!(count, 10);
}

#[test]
fn surveying_a_stand_refreshes_only_loaded_cells_in_the_original_low_palette() {
    let mut world = World::new(64);
    let pos = [-12, 4];
    let mut sheet = MapSheet::new(pos);
    let [x, z] = sheet.coord(pos[0], pos[1]);
    let i = (z * SIZE + x) as usize;
    // Existing maps used the generic ground fallback. Leave a distant
    // sample and an unsurveyed edge unchanged when updating this one.
    sheet.pixels[i] = 2;
    sheet.pixels[i + 4] = 2;
    assert_eq!(ink(2), Some([115, 148, 78]));
    for mask in 0..8 {
        world.set(pos[0], 118, pos[1], Block::brewing_stand(mask).unwrap());
        sheet.visit(&world, pos);
        assert_eq!(sheet.pixels[i], 117);
        assert_eq!(ink(sheet.pixels[i]), Some([167; 3]));
        assert_eq!(&sheet.pixels[i + 4..=i + 5], &[2, 0]);
    }
    assert_eq!(ink(0), None);
}

#[test]
fn garden_surveys_keep_the_same_color_across_poses_and_waterlogging() {
    let mut world = World::new(64);
    let mut atlas = Atlas::default();
    let mut id = 0;
    for &block in Block::ALL {
        let rgb = match block.launch_id() {
            182 | 183 | 185 | 195 => [151, 109, 77],
            184 => [129, 86, 49],
            186 | 188 => [102, 127, 51],
            187 | 189 | 190 => [153, 153, 153],
            191..=194 | 196 | 197 | 199..=201 => [0, 124, 0],
            198 => [102, 76, 51],
            _ => continue,
        };
        world.set(4, 117, 4, block);
        let sample = atlas.survey(&world, &mut id, [4, 4]);
        assert_eq!(ink(sample[sample.len() / 2]), Some(rgb), "{block:?}");
    }
}

#[test]
fn wall_samples_match_their_materials_including_moss_and_water() {
    let mut w = World::new(64);
    let mut atlas = Atlas::default();
    let mut id = 0;
    for (i, pigment) in [45, 4, 24, 4, 4, 112, 112, 24, 4].into_iter().enumerate() {
        let dry = Block::from_item(150, i as u64).unwrap();
        let source = dry.wall_source().unwrap();
        let mut sample = |block| {
            w.set(4, 117, 4, block);
            let view = atlas.survey(&w, &mut id, [4, 4]);
            view[view.len() / 2]
        };
        let slot = sample(source);
        assert_eq!(ink(slot), ink(pigment), "{source:?}");
        assert_ne!(ink(slot), ink(2));
        assert_eq!(sample(dry), slot);
        assert_eq!(sample(dry.with_waterlogged(true)), slot);
    }
}

#[test]
fn carpets_wool_and_colored_shapes_record_the_top_color_instead_of_their_support() {
    let mut w = World::new(64);
    let mut atlas = Atlas::default();
    let mut id = 0;
    w.set(4, 116, 4, Block::Stone);
    for meta in 0..16 {
        for item in [35, 145, 146, 147, 148, 171] {
            w.set(4, 117, 4, Block::from_item(item, meta).unwrap());
            let view = atlas.survey(&w, &mut id, [4, 4]);
            let color = view[view.len() / 2];
            assert_eq!(color, 128 + meta as u8);
            assert_eq!(ink(color), Some(CONCRETE[meta as usize]));
        }
    }
}

#[test]
fn a_map_distinguishes_end_grain_bark_and_exposed_cherry_wood() {
    let mut world = World::new(64);
    let mut atlas = Atlas::default();
    let mut id = 0;
    let mut sample = |b| {
        world.set(4, 117, 4, b);
        let view = atlas.survey(&world, &mut id, [4, 4]);
        ink(view[view.len() / 2]).unwrap()
    };
    let wood = [143, 119, 72];
    let brown = [129, 86, 49];
    let pink = [160, 77, 78];
    let ivory = [255, 252, 245];
    for (material, vertical, side, plain, peeled) in [
        (0, wood, brown, wood, wood),
        (1, brown, [102, 76, 51], brown, brown),
        (2, [247, 233, 163], ivory, [247, 233, 163], [247, 233, 163]),
        (3, [151, 109, 77], brown, [151, 109, 77], [151, 109, 77]),
        (
            4,
            [216, 127, 51],
            [112, 112, 112],
            [76, 76, 76],
            [216, 127, 51],
        ),
        (
            5,
            [102, 76, 51],
            [102, 76, 51],
            [102, 76, 51],
            [102, 76, 51],
        ),
        (6, [153, 51, 51], brown, [153, 51, 51], [153, 51, 51]),
        (7, [209, 177, 161], [57, 41, 35], [57, 41, 35], pink),
        (8, ivory, [112, 112, 112], [112, 112, 112], ivory),
        (9, [153, 153, 153], brown, brown, [153, 153, 153]),
        (10, [148, 63, 97], [148, 63, 97], [92, 25, 29], [92, 25, 29]),
        (
            11,
            [58, 142, 140],
            [58, 142, 140],
            [86, 44, 62],
            [86, 44, 62],
        ),
    ] {
        let block = |id| Block::from_item(id, material).unwrap();
        assert_eq!(sample(block(5)), vertical);
        for (entry, top, edge) in [
            (17, vertical, side),
            (151, vertical, if material == 7 { pink } else { vertical }),
            (152, plain, plain),
            (153, peeled, peeled),
        ] {
            let upright = block(entry);
            assert_eq!(sample(upright), top, "{upright:?}");
            for face in [[-1, 0, 0], [0, 0, 1]] {
                let horizontal = upright.attached(face).unwrap();
                assert_eq!(sample(horizontal), edge, "{horizontal:?}");
            }
        }
    }
    assert_eq!(ink(230), Some([127, 167, 150]));
    assert_eq!(ink(231), Some([255, 0, 0]));
    // Old survey pixels remain readable even after adding distinct wood colors.
    assert_eq!(ink(17), Some([49, 96, 53]));
    assert_eq!(ink(162), Some([0, 217, 58]));
}

#[test]
fn chain_surveys_reveal_the_water_or_the_support_and_signs_share_their_wood_ink() {
    let mut world = World::new(64);
    let pos = [4, -12];
    let mut sheet = MapSheet::new(pos);
    let [x, z] = sheet.coord(pos[0], pos[1]);
    let i = (z * SIZE + x) as usize;
    sheet.pixels[i + 8] = 117;
    world.set(pos[0], 118, pos[1], Block::Stone);
    let mut survey = |block, expected| {
        world.set(pos[0], 119, pos[1], block);
        sheet.visit(&world, pos);
        assert_eq!(sheet.pixels[i], expected, "{block:?}");
        assert_eq!(sheet.pixels[i + 8], 117);
    };
    survey(Block::VerdantFroglight, 230);
    survey(Block::RedstoneBlock, 231);
    survey(Block::Comparator, 1);
    survey(Block::Observer, STONE_INK);
    survey(Block::Bell, 219);
    survey(Block::Composter, WOOD_START);
    survey(Block::Lectern, WOOD_START);
    survey(Block::DaylightDetector, WOOD_START);
    survey(Block::Target, WOOD_START + 8);
    survey(Block::BlastFurnace, STONE_INK);
    survey(Block::Smoker, STONE_INK);
    survey(Block::Anvil, 117);
    survey(Block::DamagedAnvil, 117);
    survey(Block::Grindstone, 117);
    survey(Block::SmithingTable, WOOD_START);
    survey(Block::GlowLichen, 230);
    survey(Block::Kelp, Block::Water.launch_id() as u8);
    survey(Block::Seagrass, Block::Water.launch_id() as u8);
    survey(Block::SeaPickle, GardenColor::Green as u8);
    for axis in 0..3 {
        survey(Block::chain(axis, false), 1);
        survey(Block::chain(axis, true), Block::Water.launch_id() as u8);
    }
    for meta in 0..13 {
        let planks = Block::from_item(5, meta).unwrap();
        let ink = planks.wood_kind().unwrap().ink;
        survey(planks, ink);
        for id in [63, 68, 212, 213] {
            let b = Block::from_item(id, meta).unwrap();
            let color = b.wood_kind().unwrap().ink;
            assert_eq!(color, ink);
            survey(b, color);
            survey(b.with_waterlogged(true), color);
        }
    }
}

#[test]
fn infested_surveys_use_clay_except_for_deepslate_in_every_orientation() {
    let mut world = World::new(64);
    let mut atlas = Atlas::default();
    let mut id = 0;
    for &block in Block::ALL.iter().filter(|b| b.infested_host().is_some()) {
        world.set(-12, 118, 4, block);
        let view = atlas.survey(&world, &mut id, [-12, 4]);
        let expected = if block.launch_id() == 4243 { 161 } else { 82 };
        assert_eq!(view[view.len() / 2], expected, "{block:?}");
    }
}

#[test]
fn cartography_aligns_wider_sheets_to_the_source_center_on_both_axes() {
    for (pos, origin) in [([-1024, 0], [-2112, -64]), ([1024, 2048], [-64, 1984])] {
        let source = MapSheet::new(pos);
        let zoom = source.zoomed().unwrap();
        assert_eq!(zoom.origin, origin);
        assert_eq!(zoom.scale(), 16);
        assert!(zoom.zoomed().is_none());
    }
}

#[test]
fn cartography_treats_bad_sheets_as_missing() {
    let mut atlas = Atlas::default();
    let mut sheet = MapSheet::new([0, 0]);
    sheet.pixels.pop();
    atlas.sheets.push(sheet);
    assert!(!atlas.contains(1));
    assert!(atlas.preview(1).is_none());
    assert_eq!(atlas.fork(1, true), None);
    assert!(atlas.survey(&World::new(1), &mut 1, [0, 0]).is_empty());
}

#[test]
fn banner_markers_only_expire_on_a_local_loaded_survey_and_keep_locked_copies() {
    let mut world = World::new(64);
    let at = [4, 116, 4];
    world.set(4, 116, 4, Block::WhiteBanner);
    let mut atlas = Atlas::default();
    let mut id = 0;
    let center = (WINDOW * WINDOW / 2) as usize;
    let paper = atlas.survey(&world, &mut id, [4, 4])[center];
    assert_eq!(banner_color(paper), None);
    assert!(!atlas.toggle_banner(&world, 0, at));
    assert!(atlas.toggle_banner(&world, id, at));
    let mut locked = atlas.fork(id, true).unwrap();
    let zoomed = atlas.fork(id, false).unwrap();
    let marked = |id| banner_color(id) == Some(0);
    assert!(atlas.preview(locked).unwrap().2.into_iter().any(marked));
    assert!(!atlas.preview(zoomed).unwrap().2.into_iter().any(marked));
    world.set(4, 116, 4, Block::Air);
    assert!(marked(atlas.survey(&world, &mut id, [84, 4])[center - 10]));
    let mut bytes = Vec::new();
    world.snapshot().write_to(&mut bytes).unwrap();
    let mut world = World::from_bytes(&bytes).unwrap();
    assert!(marked(atlas.survey(&world, &mut id, [4, 4])[center]));
    assert_eq!(world.loaded_count(), 0);
    assert_eq!(world.get(4, 116, 4), Block::Air);
    assert!(!marked(atlas.survey(&world, &mut id, [4, 4])[center]));
    assert!(marked(atlas.survey(&world, &mut locked, [4, 4])[center]));
}

#[test]
fn banner_limit_allows_removal_and_every_scale_keeps_the_one_cell_margin() {
    let mut world = World::new(64);
    let mut atlas = Atlas::default();
    let mut id = 0;
    atlas.survey(&world, &mut id, [0, 0]);
    for x in 0..16 {
        for z in 0..16 {
            world.set(x, 116, z, Block::WhiteBanner);
            assert!(atlas.toggle_banner(&world, id, [x, 116, z]));
        }
    }
    world.set(-1, 116, 0, Block::WhiteBanner);
    assert!(!atlas.toggle_banner(&world, id, [-1, 116, 0]));
    assert!(atlas.toggle_banner(&world, id, [0, 116, 0]));
    assert!(atlas.toggle_banner(&world, id, [-1, 116, 0]));
    for level in 0..=4 {
        let mut sheet = MapSheet::new([0, 0]);
        sheet.level = level;
        let scale = sheet.scale();
        let left = sheet.origin[0] + scale;
        let right = sheet.origin[0] + (SIZE - 1) * scale;
        assert!(sheet.can_mark([left, 116, right - 1]));
        assert!(!sheet.can_mark([left - 1, 116, right - 1]));
        assert!(!sheet.can_mark([left, 116, right]));
    }
}
