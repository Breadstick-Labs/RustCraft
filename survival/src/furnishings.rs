use crate::{
    environment::{Precipitation, Weather},
    life::{Cell, Point},
};
use rustcraft_voxel::{
    Block, World,
    signs::{Board, side},
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

mod seats;
pub use seats::{Cushion, ItemFrame};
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
    /// Nearby shells in the player's view. Only Life owns pot storage.
    #[serde(skip)]
    pub pots: BTreeMap<Cell, crate::Stack>,
    #[serde(default, with = "shelves", skip_serializing_if = "BTreeMap::is_empty")]
    pub shelves: BTreeMap<Cell, Shelf>,
    #[serde(with = "crate::environment::entries")]
    pub paintings: BTreeMap<Cell, Picture>,
    #[serde(default, with = "crate::environment::entries")]
    pub cushions: BTreeMap<Cell, Cushion>,
    #[serde(default, with = "crate::environment::entries")]
    pub frames: BTreeMap<Cell, ItemFrame>,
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
    pub const TEARS: u16 = 2268;
    pub const LAVA_CHICKEN: u16 = 2269;
    pub const FIVE: u16 = 2270;
    pub const BOUNCE: u16 = 2271;
    pub const CREATOR: u16 = 2272;
    pub const MUSIC_BOX: u16 = 2273;
    pub const FLURRY: u16 = 2274;
    pub const OTHERSIDE: u16 = 2275;
    pub const PIGSTEP: u16 = 2276;
    pub const PRECIPICE: u16 = 2277;
    pub const RELIC: u16 = 2278;
    pub const DISCS: std::ops::RangeInclusive<u16> = 2256..=Self::RELIC;
    pub(crate) const CREEPER_DISCS: std::ops::RangeInclusive<u16> = 2256..=2267;

    pub(crate) fn signal(self) -> u8 {
        match self.disc {
            Self::TEARS => 10,
            Self::LAVA_CHICKEN => 9,
            Self::FIVE => 15,
            Self::BOUNCE => 8,
            Self::CREATOR => 12,
            Self::MUSIC_BOX => 11,
            Self::FLURRY => 7,
            Self::OTHERSIDE | Self::RELIC => 14,
            Self::PIGSTEP | Self::PRECIPICE => 13,
            id => id.saturating_sub(2255).min(15) as u8,
        }
    }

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
    /// An attached line has no bite deadline. Water casts always schedule
    /// their first bite after the cast, even when cast on tick zero.
    pub fn hooked(self) -> bool {
        self.nibble == 0
    }

    // Aquatic plants keep their source water. A waterlogged collision
    // box, such as a slab, cannot support a free bobber.
    pub(crate) fn can_float(block: Block) -> bool {
        block.is_water()
            || (block.is_waterlogged()
                && rustcraft_voxel::shape::at(block, [Block::Air; 4], true)
                    .parts()
                    .is_empty())
    }

    // Both a new cast and an existing float rise through connected free
    // water. Keep falling water in its own cell and limit the line's reach.
    pub(crate) fn surface(w: &mut World, mut point: Point) -> Option<Point> {
        let [x, mut y, z] = point.map(|n| n.floor() as i32);
        for _ in 0..32 {
            if !Self::can_float(w.get(x, y + 1, z)) {
                point[1] = w.water_surface(point).min(y as f32 + 0.99);
                return Some(point);
            }
            y += 1;
            point[1] = y as f32;
        }
        None
    }

    pub fn in_water(self, w: &mut World) -> bool {
        let [x, y, z] = self.float.map(|n| n.floor() as i32);
        Self::can_float(w.get(x, y, z))
    }
    // Both players and saved casts already know these two timestamps.
    // Derive a stable duration without another network field.
    pub fn reel_window(self) -> u64 {
        20 + crate::environment::mix(self.nibble ^ self.cast.rotate_left(9)) % 21
    }
    pub fn biting(self, t: u64) -> bool {
        !self.hooked() && t >= self.nibble && t - self.nibble < self.reel_window()
    }
    pub fn position(self, t: u64) -> Point {
        if self.hooked() {
            return self.float;
        }
        let bob = if self.biting(t) {
            -0.24
        } else {
            ((t % 64) as f32 * 0.098).sin() * 0.055
        };
        [self.float[0], self.float[1] + bob, self.float[2]]
    }
}
/// Capture the rod's ranks when cast, even if its owner swaps rods.
/// Clients animate from the deadline and don't need this information.
#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
pub(crate) struct RodCast {
    pub time: u64,
    pub lure: u8,
    pub luck: u8,
}

struct Bite {
    approach: u64,
    nibble: u64,
}

// Sample the float's column when a wait starts. Keep saved deadlines.
fn schedule(w: &mut World, float: Point, t: u64, owner: u64, weather: Weather, lure: u8) -> Bite {
    let seed = w.seed() ^ t.rotate_left(23) ^ owner.rotate_left(13);
    let mut mixed = crate::environment::mix(seed);
    let reduction = u64::from(lure.min(3)) * 100;
    // Only positive waits count down. Resolve retries up front
    // so a checkpoint keeps one deadline even for an enchanted cast.
    let mut retries = 0;
    while 100 + mixed % 501 <= reduction && retries < 32 {
        retries += 1;
        mixed = crate::environment::mix(seed.wrapping_add(retries));
    }
    let wait = (100 + mixed % 501).saturating_sub(reduction).max(1);
    let approach = 20 + (mixed >> 32) % 61;
    let [x, y, z] = float.map(|n| n.floor() as i32);
    let first = y.saturating_add(1);
    let rain = weather.precipitation_from(w, [x, first, z]) == Some(Precipitation::Rain);
    // Glass keeps rain off but passes daylight. A covering that attenuates
    // sky light slows fishing even if local weather is clear.
    let shade = !crate::environment::receives_direct_sky(w, [x, first, z], false);
    let rate = 4 + u64::from(rain) - 2 * u64::from(shade);
    // The last idle tick starts the approach. Open water is first
    // checked on the following tick, before advancing that approach.
    Bite {
        approach: t + retries + (wait * 4).div_ceil(rate) + 1,
        nibble: t + retries + ((wait + approach) * 4).div_ceil(rate),
    }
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
    /// orientation for interaction, drawing and waterlogging. New poses stand alone.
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
        self.visible(feet, None, None)
    }
    /// A dense room can have more signs than fit in a scene. Keep the
    /// edited board and its attachment inside the same bounded selection.
    pub fn view_for(&self, feet: Point, actor: &crate::life::Explorer) -> Self {
        let editing = match actor.station {
            crate::life::Station::Sign(p) => Some(p),
            _ => None,
        };
        self.visible(feet, editing, Some(actor.owner))
    }
    /// Merge nearby natural designs into the view, never into saved furniture.
    /// Inspect only loaded columns intersecting the same radius as player mounts.
    pub fn view_in(&self, w: &World, feet: Point, actor: &crate::life::Explorer) -> Self {
        let mut view = self.view_for(feet, actor);
        for (p, design) in w.site_banners_near(feet.map(|v| v.floor() as i32), 32) {
            view.banners.insert(p, crate::Stack::site_banner(design));
        }
        if view.banners.len() > NEARBY_LIMIT {
            view.banners = nearby(&view.banners, feet, None);
        }
        view
    }

    fn visible(&self, feet: Point, editing: Option<Cell>, owner: Option<u64>) -> Self {
        // Prefer the viewer's own bobber within the same distance and scene limits.
        let own_line = owner.and_then(|id| self.lines.get_key_value(&id));
        let peers = self.lines.iter().filter(|(id, _)| Some(**id) != owner);
        let signs = self.signs.view(feet, editing);
        // The peer gesture carries the seated pose. Keep the rider's
        // persistent owner number only on the authoritative cushion.
        let mut cushions = nearby(&self.cushions, feet, None);
        for seat in cushions.values_mut() {
            seat.rider = None;
        }
        // Only the guarded host action moves an item out of a frame or
        // shelf. Observers need its model, never access to stored data.
        let mut frames = nearby(&self.frames, feet, None);
        let mut shelves = shelves::visible(&self.shelves, feet);
        for stack in frames.values_mut().filter_map(|f| f.item.as_mut()).chain(
            shelves
                .values_mut()
                .flat_map(|s| s.slots.iter_mut().flatten()),
        ) {
            *stack = stack.public_cargo();
        }
        let attachments = signs
            .keys()
            .filter_map(|p| self.attachments.get(p).map(|h| (*p, *h)))
            .collect();
        Self {
            signs,
            banners: nearby(&self.banners, feet, None),
            pots: nearby(&self.pots, feet, None),
            shelves,
            paintings: nearby(&self.paintings, feet, None),
            cushions,
            frames,
            attachments,
            records: nearby(&self.records, feet, None),
            lines: own_line
                .into_iter()
                .chain(peers)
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
        let Some(float) = FishingLine::landing(w, eye, aim) else {
            return false;
        };
        self.float_rod(
            w,
            owner,
            (eye, eye),
            float,
            RodCast {
                time: t,
                ..Default::default()
            },
            weather,
        )
        .is_some()
    }
    pub(crate) fn float_rod(
        &mut self,
        w: &mut World,
        owner: u64,
        (feet, eye): (Point, Point),
        float: Point,
        rod: RodCast,
        weather: Weather,
    ) -> Option<u64> {
        if !FishingLine::reachable(feet, float) {
            return None;
        }
        let bite = schedule(w, float, rod.time, owner, weather, rod.lure);
        self.lines.insert(
            owner,
            FishingLine {
                hand: eye,
                float,
                cast: rod.time,
                nibble: bite.nibble,
            },
        );
        Some(bite.approach)
    }
    pub fn tick(&mut self, w: &mut World, t: u64, weather: Weather) {
        self.tick_rods(w, t, weather, &BTreeMap::new(), &mut BTreeMap::new());
    }
    pub(crate) fn tick_rods(
        &mut self,
        w: &mut World,
        t: u64,
        weather: Weather,
        rods: &BTreeMap<u64, RodCast>,
        approaches: &mut BTreeMap<u64, u64>,
    ) {
        self.lines.retain(|owner, line| {
            if t.saturating_sub(line.cast) > 3000 {
                return false;
            }
            if line.hooked() {
                return true;
            }
            if !line.in_water(w) {
                return false;
            }
            let Some(surface) = FishingLine::surface(w, line.float) else {
                return false;
            };
            line.float = surface;
            if t >= line.nibble && !line.biting(t) {
                let lure = rods
                    .get(owner)
                    .filter(|rod| rod.time == line.cast)
                    .map_or(0, |rod| rod.lure);
                let bite = schedule(w, line.float, t, *owner, weather, lure);
                line.nibble = bite.nibble;
                approaches.insert(*owner, bite.approach);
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
        if self.signs.waxed(&pos) || row >= 4 {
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
            || self.occupied(p)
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
    fn fishing_wait_depends_on_direct_sky_above_the_float() {
        let mut w = World::with_generator(79, rustcraft_voxel::Generator::Void);
        w.set(0, 115, 0, Block::Water);
        let cast = 100;
        let wait = |w: &mut World| {
            schedule(w, [0.5, 115.99, 0.5], cast, 0, Weather::Clear, 0).approach - cast
        };
        let open = wait(&mut w);
        for (roof, expected) in [
            (Block::Glass, open),
            (Block::PistonHeadNorth, open),
            (Block::PistonHeadDown, open * 2),
            (Block::BrickSlab, open * 2),
        ] {
            w.set(0, 117, 0, roof);
            assert_eq!(wait(&mut w), expected, "{roof:?}");
        }
        w.set(0, 117, 0, Block::Air);
        w.set(0, 116, 0, Block::BrickSlab);
        assert_eq!(wait(&mut w), open);
    }

    #[test]
    fn fishing_wait_includes_the_approach_and_all_reel_windows_are_reachable() {
        let mut w = World::new(79);
        let point = [0.5, 115.99, 0.5];
        w.set(0, 115, 0, Block::Water);
        let mut windows = std::collections::BTreeSet::new();
        let mut total = 0;
        for cast in 1..=4096 {
            let ticks = schedule(&mut w, point, cast, 0, Weather::Clear, 0).nibble - cast;
            assert!((120..=680).contains(&ticks));
            total += ticks;
            let line = FishingLine {
                hand: [0.5, 117., 0.5],
                float: point,
                cast,
                nibble: cast + ticks,
            };
            assert!(!line.biting(line.nibble - 1));
            let window = (0..=40)
                .take_while(|i| line.biting(line.nibble + i))
                .count();
            assert!((20..=40).contains(&window));
            windows.insert(window);
        }
        assert_eq!(windows, (20..=40).collect());
        assert!((390..=410).contains(&(total / 4096)));
        for (lure, expected) in [(1, 300), (2, 250), (3, 200)] {
            let sum: u64 = (1..=4096)
                .map(|cast| schedule(&mut w, point, cast, 0, Weather::Clear, lure).nibble - cast)
                .sum();
            assert!((sum / 4096).abs_diff(expected) <= 10);
        }
    }

    fn shallow_bank(side: i32, water: Block) -> World {
        let mut w = World::with_generator(79, rustcraft_voxel::Generator::Void);
        w.set(0, 79, 0, Block::Stone);
        for x in 8..=9 {
            w.set(x * side, 78, 0, Block::Stone);
            w.set(x * side, 79, 0, water);
        }
        w
    }

    fn cast_from_bank(f: &mut Furnishings, w: &mut World, side: i32) -> bool {
        f.cast(
            w,
            7,
            [0.5, 81.62, 0.5],
            [side as f32, 0., 0.],
            10,
            Weather::Clear,
        )
    }

    #[test]
    fn fishing_view_keeps_the_owners_bite_in_a_crowded_scene() {
        let feet = [0.5, 80., 0.5];
        let mut f = Furnishings::default();
        for id in 1..=33 {
            f.lines.insert(
                id,
                FishingLine {
                    hand: feet,
                    float: [8.5, 79.9, 0.5],
                    cast: 1,
                    nibble: 100 + id,
                },
            );
        }
        let mut actor = crate::life::Explorer::default();
        actor.owner = 33;
        let scene = f.view_for(feet, &actor);
        assert_eq!(scene.lines.len(), 32);
        assert!(scene.lines[&33].biting(133));
        assert!(scene.lines.contains_key(&1));
        assert!(!scene.lines.contains_key(&32));
        // Keep the full budget for peers when the owner is already in
        // the first 32, has no line or has moved out of sight.
        for id in [1, 34] {
            actor.owner = id;
            let scene = f.view_for(feet, &actor);
            assert!(scene.lines.keys().copied().eq(1..=32));
        }
        actor.owner = 33;
        f.lines.get_mut(&33).unwrap().float[0] = 33.;
        assert!(f.view_for(feet, &actor).lines.keys().copied().eq(1..=32));
        assert_eq!(f.lines.len(), 33);
    }

    #[test]
    fn fishing_float_tracks_flow_changes_without_restarting_the_bite() {
        let mut w = shallow_bank(1, Block::Water);
        let mut f = Furnishings::default();
        assert!(cast_from_bank(&mut f, &mut w, 1));
        let line = f.lines[&7];
        let [x, y, z] = line.float;
        assert_eq!(y, 79. + rustcraft_voxel::water::SOURCE_HEIGHT);
        for (tick, water, level) in [
            (line.nibble - 1, Block::WaterFlow7, 79. + 28. / 256.),
            (line.nibble, Block::FallingWater, 79.99),
            (line.nibble + 1, Block::Water, y),
        ] {
            for i in 7..=9 {
                for k in -1..=1 {
                    w.set(i, 79, k, water);
                }
            }
            f.tick(&mut w, tick, Weather::Clear);
            let now = f.lines[&7];
            assert_eq!(now.float, [x, level, z]);
            assert_eq!((now.cast, now.nibble), (line.cast, line.nibble));
            assert_eq!(now.biting(tick), tick >= line.nibble);
        }
    }

    #[test]
    fn fishing_cast_crosses_a_shallow_pool_before_striking_the_bottom() {
        let mut w = World::with_generator(79, rustcraft_voxel::Generator::Void);
        // Late in a level cast from a high bank, one step descends from
        // y=70.07 to y=68.915, crossing the entire depth of this pool.
        for x in 18..=19 {
            w.set(x, 68, 0, Block::Stone);
            w.set(x, 69, 0, Block::Water);
        }
        let mut f = Furnishings::default();
        assert!(cast_from_bank(&mut f, &mut w, 1));
        assert!(f.lines[&7].in_water(&mut w));
        assert_eq!(f.lines[&7].float[1].floor(), 69.);
    }

    #[test]
    fn fishing_cast_finds_the_first_wet_bank_before_the_next_cell() {
        for side in [-1, 1] {
            for next in [Block::Water, Block::Stone] {
                let mut w = shallow_bank(side, next);
                w.set(7 * side, 78, 0, Block::Stone);
                w.set(7 * side, 79, 0, Block::Seagrass);
                let mut f = Furnishings::default();
                assert!(cast_from_bank(&mut f, &mut w, side));
                let line = f.lines[&7];
                assert_eq!(line.float.map(|v| v.floor() as i32), [7 * side, 79, 0]);
                assert!(line.in_water(&mut w));
            }

            // The same arc clears a thin stream and hits the far bank.
            let mut w = shallow_bank(side, Block::Stone);
            w.set(7 * side, 79, 0, Block::WaterFlow7);
            assert!(!cast_from_bank(&mut Furnishings::default(), &mut w, side));
        }
    }

    #[test]
    fn fishing_cast_stops_just_short_of_the_far_column_at_the_waterline() {
        let mut w = World::with_generator(79, rustcraft_voxel::Generator::Void);
        for x in -2..=2 {
            w.set(x, 115, 0, Block::Water);
        }
        let p = FishingLine::landing(&mut w, [-2.5, 117.62, 0.5], [0.85, -0.52, 0.]).unwrap();
        // The fourth step ends at x=0.39 but already cut the water just west of x=0.
        assert!((-0.05..-0.047).contains(&p[0]), "{p:?}");
        assert_eq!(p[1], 115. + rustcraft_voxel::water::SOURCE_HEIGHT);
    }

    #[test]
    fn fishing_cast_moves_out_from_a_submerged_eye_and_rises_only_in_open_water() {
        let mut w = World::with_generator(79, rustcraft_voxel::Generator::Void);
        for x in 0..=1 {
            for y in 80..=83 {
                w.set(x, y, 0, Block::Water);
            }
        }
        let mut f = Furnishings::default();
        for (roof, y) in [(Block::Water, 83), (Block::Stone, 81)] {
            w.set(1, 82, 0, roof);
            assert!(cast_from_bank(&mut f, &mut w, 1));
            let line = f.lines[&7];
            assert_eq!(line.float.map(|v| v.floor() as i32), [1, y, 0]);
            assert!(line.in_water(&mut w));
        }
    }

    #[test]
    fn fishing_cast_lands_in_shallow_aquatic_plants() {
        for block in [Block::Seagrass, Block::Kelp] {
            let mut w = shallow_bank(1, block);
            let mut f = Furnishings::default();
            assert!(cast_from_bank(&mut f, &mut w, 1), "{block:?}");
            let line = f.lines[&7];
            assert_eq!(line.float.map(|n| n.floor() as i32), [8, 79, 0]);
            f.tick(&mut w, line.nibble, Weather::Clear);
            assert!(f.lines[&7].biting(line.nibble));
        }
    }

    #[test]
    fn fishing_cast_survives_aquatic_growth_but_not_a_solid_replacement() {
        let mut w = shallow_bank(1, Block::Water);
        let mut f = Furnishings::default();
        assert!(cast_from_bank(&mut f, &mut w, 1));
        let line = f.lines[&7];
        w.set(8, 79, 0, Block::Seagrass);
        assert!(line.in_water(&mut w));
        f.tick(&mut w, line.nibble, Weather::Clear);
        assert_eq!(f.lines[&7].nibble, line.nibble);
        w.set(8, 79, 0, Block::Slab.with_waterlogged(true));
        f.tick(&mut w, line.nibble + 1, Weather::Clear);
        assert!(f.lines.is_empty());
    }

    #[test]
    fn fishing_cast_checks_between_steps_on_both_sides_of_the_bank() {
        for side in [-1, 1] {
            let mut w = shallow_bank(side, Block::Water);
            let mut f = Furnishings::default();
            // The step falls from 80.08 to 79.64. It crosses the upper half
            // of the bank on the way into the next column of water.
            w.set(7 * side, 79, 0, Block::Stone);
            assert!(!cast_from_bank(&mut f, &mut w, side), "{side}");
            assert!(f.lines.is_empty());
            w.set(7 * side, 79, 0, Block::Slab);
            assert!(cast_from_bank(&mut f, &mut w, side), "{side}");
        }
    }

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
        let retry = line.nibble + line.reel_window();
        f.tick(&mut w, retry, Weather::Clear);
        assert!(f.lines[&7].nibble > retry);
        let [x, y, z] = line.float.map(|v| v.floor() as i32);
        w.set(x, y, z, Block::Air);
        f.tick(&mut w, retry + 1, Weather::Clear);
        assert!(f.lines.is_empty());
    }
}
