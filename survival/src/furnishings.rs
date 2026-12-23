use crate::{
    environment::{Precipitation, Weather},
    life::{Cell, Point},
};
use rustcraft_voxel::{
    Block, World,
    lighting::opacity,
    signs::{Board, side},
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

mod shelves;
pub use shelves::{Shelf, ShelfView};
mod signs;
pub use signs::{InscriptionView, Signs};

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Furnishings {
    pub signs: Signs,
    /// Plain banners need only their voxel pose. Patterned ones carry a
    /// single portable stack, independent of their standing or wall mount.
    #[serde(default, with = "banners", skip_serializing_if = "BTreeMap::is_empty")]
    pub banners: BTreeMap<Cell, crate::Stack>,
    /// Nearby shells in the negotiated view. Only Life owns pot storage.
    #[serde(skip)]
    pub pots: BTreeMap<Cell, crate::Stack>,
    #[serde(default, with = "shelves", skip_serializing_if = "BTreeMap::is_empty")]
    pub shelves: BTreeMap<Cell, Shelf>,
    #[serde(with = "crate::environment::entries")]
    pub paintings: BTreeMap<Cell, Picture>,
    #[serde(with = "crate::environment::entries")]
    pub records: BTreeMap<Cell, Record>,
    /// Supporting block for each player-placed sign.
    #[serde(default, with = "crate::environment::entries")]
    pub attachments: BTreeMap<Cell, Cell>,
    pub lines: BTreeMap<u64, FishingLine>,
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Picture {
    pub normal: [i8; 2],
    pub motif: u8,
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Record {
    pub disc: u16,
    pub started: u64,
}

impl Record {
    /// Use the existing arrangement length for both notes and the tray lock.
    pub(crate) fn playing(self, now: u64) -> bool {
        now.saturating_sub(self.started) < 2400 + u64::from(self.disc.saturating_sub(2256)) * 140
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct FishingLine {
    pub hand: Point,
    pub float: Point,
    pub cast: u64,
    pub nibble: u64,
}
impl FishingLine {
    pub fn in_water(self, w: &mut World) -> bool {
        let [x, y, z] = self.float.map(|n| n.floor() as i32);
        w.get(x, y, z).is_water()
    }
    pub fn biting(self, t: u64) -> bool {
        (self.nibble..self.nibble + 18).contains(&t)
    }
    pub fn position(self, t: u64) -> Point {
        let bob = if self.biting(t) {
            -0.24
        } else {
            ((t % 64) as f32 * 0.098).sin() * 0.055
        };
        [self.float[0], self.float[1] + bob, self.float[2]]
    }
}
// Keep the existing open-water draw for a given owner and tick. Sample
// the float's column when a wait starts, never reroll a saved deadline.
fn delay(w: &mut World, float: Point, t: u64, owner: u64, weather: Weather) -> u64 {
    let mixed = crate::environment::mix(w.seed() ^ t.rotate_left(23) ^ owner.rotate_left(13));
    let wait = 40 + mixed % 480;
    let [x, y, z] = float.map(|n| n.floor() as i32);
    let first = y.saturating_add(1);
    let rain = weather.precipitation_from(w, [x, first, z]) == Some(Precipitation::Rain);
    // Glass keeps rain off but passes daylight. A covering that attenuates
    // sky light slows fishing even if local weather is clear.
    let shade = crate::environment::upper_blocks(w, [x, first, z]).any(|(_, b)| opacity(b) > 0);
    let rate = 4 + u64::from(rain) - 2 * u64::from(shade);
    (wait * 4).div_ceil(rate)
}
pub(crate) fn near<T>(map: &BTreeMap<Cell, T>, feet: Point) -> impl Iterator<Item = (&Cell, &T)> {
    within(map, feet, 32)
}
pub(crate) fn within<T>(
    map: &BTreeMap<Cell, T>,
    feet: Point,
    radius: u32,
) -> impl Iterator<Item = (&Cell, &T)> {
    let [x, y, z] = feet.map(|v| v.floor() as i32);
    let lo = [x - radius as i32, i32::MIN, i32::MIN];
    let hi = [x + radius as i32, i32::MAX, i32::MAX];
    map.range(lo..=hi)
        .filter(move |(p, _)| p[1].abs_diff(y) <= radius && p[2].abs_diff(z) <= radius)
}
const NEARBY_LIMIT: usize = 256;
fn nearby<T: Clone>(
    map: &BTreeMap<Cell, T>,
    feet: Point,
    editing: Option<Cell>,
) -> BTreeMap<Cell, T> {
    closest(near(map, feet).collect(), feet, editing)
}

pub(crate) fn closest<T: Clone>(
    mut entries: Vec<(&Cell, &T)>,
    feet: Point,
    editing: Option<Cell>,
) -> BTreeMap<Cell, T> {
    if entries.len() > NEARBY_LIMIT {
        entries.select_nth_unstable_by_key(NEARBY_LIMIT, |(p, _)| {
            if editing.as_ref() == Some(*p) {
                return -1;
            }
            p.iter()
                .zip(feet)
                .map(|(v, f)| i64::from(*v - f.floor() as i32).pow(2))
                .sum::<i64>()
        });
        entries.truncate(NEARBY_LIMIT);
    }
    entries.into_iter().map(|(p, v)| (*p, v.clone())).collect()
}
pub type PotView = Vec<(Cell, crate::Stack)>;
pub type BannerView = Vec<(Cell, crate::Stack)>;

mod banners {
    use super::*;
    use serde::{Deserializer, Serializer, de::Error};
    type Storage = BTreeMap<Cell, crate::Stack>;

    pub fn serialize<S: Serializer>(value: &Storage, s: S) -> Result<S::Ok, S::Error> {
        if s.is_human_readable() {
            s.collect_seq(value.iter())
        } else {
            s.serialize_unit()
        }
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(d: D) -> Result<Storage, D::Error> {
        if !d.is_human_readable() {
            return <()>::deserialize(d).map(|_| Storage::new());
        }
        checked(BannerView::deserialize(d)?)
            .ok_or_else(|| D::Error::custom("invalid banner collection"))
    }

    pub(super) fn checked(values: BannerView) -> Option<Storage> {
        let mut entries = Storage::new();
        for (p, s) in values {
            if !s.is_banner()
                || s.meta == 0
                || !s.valid()
                || s.count != 1
                || entries.insert(p, s).is_some()
            {
                return None;
            }
        }
        Some(entries)
    }
}

impl Furnishings {
    pub fn receive_pots(&mut self, values: PotView) -> Option<()> {
        if values.len() > NEARBY_LIMIT {
            return None;
        }
        let mut pots = BTreeMap::new();
        for (cell, stack) in values {
            if stack.id != 4328
                || stack.count != 1
                || stack.meta == 0
                || stack.pot_sides().is_none()
                || pots.insert(cell, stack).is_some()
            {
                return None;
            }
        }
        self.pots = pots;
        Some(())
    }

    pub fn receive_banners(&mut self, values: BannerView) -> Option<()> {
        if values.len() > NEARBY_LIMIT {
            return None;
        }
        self.banners = banners::checked(values)?;
        Some(())
    }

    pub(crate) fn mounted(&self, w: &World, p: Cell, plain: crate::Stack) -> crate::Stack {
        if plain.is_banner()
            && let Some(design) = w.site_banner(p)
        {
            crate::Stack::site_banner(design)
        } else {
            self.patterned(p, plain)
        }
    }

    fn patterned(&self, p: Cell, plain: crate::Stack) -> crate::Stack {
        if plain.is_banner()
            && let Some(&stack) = self.banners.get(&p)
            && stack.id == plain.id
        {
            stack
        } else {
            plain
        }
    }

    pub(crate) fn unmount(&mut self, p: Cell, plain: crate::Stack) -> crate::Stack {
        let result = self.patterned(p, plain);
        if plain.is_banner() {
            self.banners.remove(&p);
        }
        result
    }

    /// The original wall sign stored only a support, so recover its
    /// orientation before drawing or waterlogging it. New poses stand alone.
    pub fn board(&self, p: Cell, block: Block) -> Option<Board> {
        let mut board = block.sign()?;
        if block == Block::WallSign
            && let Some(h) = self.attachments.get(&p)
            && let Some(rotation) = side(std::array::from_fn(|i| p[i].saturating_sub(h[i])))
        {
            board.rotation = rotation;
        }
        Some(board)
    }

    pub fn view(&self, feet: Point) -> Self {
        self.visible(feet, None)
    }
    /// A dense room can have more signs than fit in a scene. Keep the
    /// edited board and its attachment inside the same bounded selection.
    pub fn view_for(&self, feet: Point, actor: &crate::life::Explorer) -> Self {
        let editing = match actor.station {
            crate::life::Station::Sign(p) => Some(p),
            _ => None,
        };
        self.visible(feet, editing)
    }
    /// Merge nearby natural designs into the view, never into saved furniture.
    /// Inspect only loaded columns intersecting the same radius as player mounts.
    pub fn view_in(&self, w: &World, feet: Point, actor: &crate::life::Explorer) -> Self {
        let mut view = self.view_for(feet, actor);
        if actor.item_set != crate::ItemSet::Current {
            return view;
        }
        for (p, design) in w.site_banners_near(feet.map(|v| v.floor() as i32), 32) {
            view.banners.insert(p, crate::Stack::site_banner(design));
        }
        if view.banners.len() > NEARBY_LIMIT {
            view.banners = nearby(&view.banners, feet, None);
        }
        view
    }

    fn visible(&self, feet: Point, editing: Option<Cell>) -> Self {
        let signs = self.signs.view(feet, editing);
        let attachments = signs
            .keys()
            .filter_map(|p| self.attachments.get(p).map(|h| (*p, *h)))
            .collect();
        Self {
            signs,
            banners: nearby(&self.banners, feet, None),
            pots: nearby(&self.pots, feet, None),
            shelves: shelves::visible(&self.shelves, feet),
            paintings: nearby(&self.paintings, feet, None),
            attachments,
            records: nearby(&self.records, feet, None),
            lines: self
                .lines
                .iter()
                .filter(|(_, l)| l.float.iter().zip(feet).all(|(a, b)| (*a - b).abs() <= 32.))
                .take(32)
                .map(|(id, line)| (*id, *line))
                .collect(),
        }
    }
    pub fn cast(
        &mut self,
        w: &mut World,
        owner: u64,
        eye: Point,
        aim: Point,
        t: u64,
        weather: Weather,
    ) -> bool {
        let mut p = eye;
        let mut velocity = aim.map(|d| d * 0.85);
        for _ in 0..40 {
            let [x, y, z] = p.map(|n| n.floor() as i32);
            let block = w.get(x, y, z);
            if block.is_water() {
                let surface = w.water_surface(p);
                let float = [p[0], surface.min(y as f32 + 0.99), p[2]];
                self.lines.insert(
                    owner,
                    FishingLine {
                        hand: eye,
                        float,
                        cast: t,
                        nibble: t + delay(w, float, t, owner, weather),
                    },
                );
                return true;
            }
            if block.is_solid() {
                return false;
            }
            p = std::array::from_fn(|i| p[i] + velocity[i]);
            velocity[1] -= 0.055;
        }
        false
    }
    pub fn tick(&mut self, w: &mut World, t: u64, weather: Weather) {
        self.lines.retain(|owner, line| {
            if t.saturating_sub(line.cast) > 3000 || !line.in_water(w) {
                return false;
            }
            if t >= line.nibble + 18 {
                line.nibble = t + delay(w, line.float, t, *owner, weather);
            }
            true
        });
    }
    pub fn set_sign(&mut self, w: &mut World, pos: Cell, row: u8, bytes: &[u8]) -> bool {
        self.write_sign(w, pos, false, row, bytes)
    }
    pub(crate) fn write_sign(
        &mut self,
        w: &mut World,
        pos: Cell,
        back: bool,
        row: u8,
        bytes: &[u8],
    ) -> bool {
        let Some(board) = w.get(pos[0], pos[1], pos[2]).sign() else {
            return false;
        };
        if self.signs.waxed(&pos)
            || row >= 4
            || back && board.mount == rustcraft_voxel::signs::Mount::Wall
        {
            return false;
        }
        let end = bytes.iter().position(|b| *b == 0).unwrap_or(bytes.len());
        let Ok(text) = std::str::from_utf8(&bytes[..end]) else {
            return false;
        };
        if !Signs::fits(text, board.mount.hanging()) {
            return false;
        }
        self.signs.write(pos, back, usize::from(row), text);
        true
    }
    pub fn picture(&mut self, p: Cell, normal: [i8; 2], seed: u64) -> bool {
        if normal[0]
            .unsigned_abs()
            .saturating_add(normal[1].unsigned_abs())
            != 1
            || self.paintings.contains_key(&p)
        {
            return false;
        }
        let motif =
            crate::environment::mix(seed ^ p[0] as u64 ^ (p[2] as u64).rotate_left(17)) % 26;
        self.paintings.insert(
            p,
            Picture {
                normal,
                motif: motif as u8,
            },
        );
        true
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use rustcraft_voxel::Block;
    #[test]
    fn bobber_bites_repeatedly_until_reeled_and_loses_water() {
        let mut w = World::new(17);
        for x in -1..=14 {
            for z in -1..=1 {
                w.set(x, 101, z, Block::Water);
                for y in 102..108 {
                    w.set(x, y, z, Block::Air);
                }
            }
        }
        let mut f = Furnishings::default();
        assert!(f.cast(
            &mut w,
            7,
            [0.5, 105., 0.5],
            [1., -0.4, 0.],
            10,
            Weather::Clear
        ));
        let line = f.lines[&7];
        assert!(!line.biting(10));
        assert!(line.biting(line.nibble + 4));
        f.tick(&mut w, line.nibble + 18, Weather::Clear);
        assert!(f.lines[&7].nibble > line.nibble + 18);
        let [x, y, z] = line.float.map(|v| v.floor() as i32);
        w.set(x, y, z, Block::Air);
        f.tick(&mut w, line.nibble + 20, Weather::Clear);
        assert!(f.lines.is_empty());
    }
}
