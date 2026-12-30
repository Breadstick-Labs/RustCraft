use super::*;
use crate::environment::{Chest, mix};
use rustcraft_voxel::ChestSource;
use std::collections::BTreeMap;

mod finds;
mod fortress;
mod playlists;
mod provisions;
mod removal;
pub(super) use removal::has_station_data;

fn adjacent([x, y, z]: Cell) -> [Cell; 4] {
    [[x - 1, y, z], [x + 1, y, z], [x, y, z - 1], [x, y, z + 1]]
}

fn site_seed(seed: u64, [x, y, z]: Cell) -> u64 {
    mix(seed ^ mix(x as u64) ^ mix(y as u64).rotate_left(17) ^ mix(z as u64).rotate_left(33))
}

fn add_city_contents(generator: rustcraft_voxel::Generator, seed: u64, p: Cell, slots: &mut Chest) {
    use rustcraft_voxel::{
        ChunkPos,
        structures::{Kind, sites_in},
    };
    // Only the two side chamber templates use the city loot table. The
    // center chest at +8 has fixed contents and shares the same source tag.
    let sites = sites_in(generator, seed, ChunkPos::at(p[0], p[2]));
    if generator == rustcraft_voxel::Generator::Fields
        && sites.iter().any(|s| {
            let [x, y, z] = s.origin;
            s.kind == Kind::AncientCity && p == [x, y + 8, z]
        })
    {
        // The center's fixed apple belongs in the middle, unless existing
        // stock already occupies it. Never move or replace an older prize.
        if let Some(i) = std::iter::once(13)
            .chain(0..slots.len())
            .find(|&i| slots[i].is_none())
        {
            slots[i] = Some(Stack::one(322));
        }
        return;
    }
    if !sites
        .iter()
        .any(|s| s.kind == Kind::AncientCity && matches!(p[1] - s.origin[1], 1 | 2))
    {
        return;
    }
    // Give the three sculk entries first choice of slots, as in old saves.
    let roll = mix(site_seed(seed, p) ^ 0x73_6375_6c6b);
    let mut r = roll;
    for _ in 0..5 + r % 6 {
        r = mix(r.wrapping_add(1));
        let (id, min, range) = match r % 87 {
            4..=5 => (4331, 1, 2),
            23..=25 => (4330, 4, 7),
            26..=28 => (4332, 1, 3),
            _ => continue,
        };
        if let Some(slot) = slots.iter_mut().find(|s| s.is_none()) {
            *slot = Some(Stack {
                count: min + ((r >> 32) % range) as u8,
                ..Stack::one(id)
            });
        }
    }
    if generator == rustcraft_voxel::Generator::Fields {
        provisions::city(slots, roll);
        provisions::books::city(slots, roll);
    }
}

// Only the supply chest uses this pool. Project its stew tickets onto
// empty slots without rerolling other items in previously generated hulls.
fn add_ship_stew(generator: rustcraft_voxel::Generator, seed: u64, p: Cell, slots: &mut Chest) {
    use rustcraft_voxel::{ChunkPos, structures::sites_in};
    if !sites_in(generator, seed, ChunkPos::at(p[0], p[2]))
        .iter()
        .any(|s| s.shipwreck_supply() == Some(p))
    {
        return;
    }
    let roll = mix(site_seed(seed, p) ^ 682);
    let mut r = roll;
    for _ in 0..3 + r % 8 {
        r = mix(r.wrapping_add(1));
        if r % 84 < 10
            && let Some(slot) = slots.iter_mut().find(|s| s.is_none())
        {
            *slot = Some(Stack::loot_stew(r / 84));
        }
    }
    if generator == rustcraft_voxel::Generator::Fields {
        provisions::ship(slots, roll);
    }
}

// An independent stream keeps every pre-existing prize and slot stable.
fn name_tags(seed: u64, p: Cell, source: ChestSource) -> usize {
    let mut r = mix(site_seed(seed, p) ^ 421);
    let (rolls, weight, total) = match source {
        ChestSource::Dungeon => (1 + r % 3, 20, 144),
        ChestSource::Mine => (1, 30, 71),
        _ => return 0,
    };
    (0..rolls)
        .filter(|_| {
            r = mix(r.wrapping_add(1));
            r % total < weight
        })
        .count()
}

#[cfg(test)]
fn initial_contents(seed: u64, p: Cell, source: ChestSource) -> Chest {
    roll_contents(seed, p, source, rustcraft_voxel::Generator::Watersheds)
}

fn roll_contents(
    seed: u64,
    p: Cell,
    source: ChestSource,
    generator: rustcraft_voxel::Generator,
) -> Chest {
    let mut chest = [None; 27];
    use rustcraft_voxel::structures::Kind::*;
    let loot: &[(u16, u8)] = match source {
        ChestSource::Landmark(kind) => match kind {
            Village | DesertVillage | SavannaVillage | TaigaVillage | SnowyVillage
            | AbandonedVillage => &[(297, 4), (260, 3), (296, 6), (265, 2), (257, 1)],
            RuinedPortal | NetherRuinedPortal | BastionRemnant => {
                &[(266, 5), (49, 3), (259, 1), (265, 4), (264, 1)]
            }
            Shipwreck | ColdOceanRuins | WarmOceanRuins | BuriedTreasure => {
                &[(265, 5), (266, 4), (264, 1), (351, 4), (297, 3)]
            }
            EndCity => &[(264, 4), (266, 6), (368, 4), (267, 1), (257, 1)],
            AncientCity | TrialChambers | WoodlandMansion | DesertPyramid | JunglePyramid => {
                &[(264, 2), (266, 3), (331, 6), (265, 5), (329, 1), (287, 5)]
            }
            _ => &[(297, 3), (260, 2), (263, 4), (287, 3), (265, 2)],
        },
        ChestSource::Dungeon => &[
            (329, 1),
            (265, 4),
            (297, 1),
            (296, 4),
            (289, 4),
            (287, 4),
            (325, 1),
            (331, 4),
            (2256, 1),
            (341, 1),
        ],
        ChestSource::Mine => &[
            (265, 5),
            (266, 3),
            (331, 8),
            (351, 6),
            (264, 2),
            (263, 8),
            (297, 3),
            (257, 1),
            (66, 8),
            (361, 4),
            (362, 4),
        ],
        ChestSource::Stronghold => &[
            (267, 1),
            (265, 5),
            (266, 3),
            (331, 8),
            (297, 3),
            (260, 3),
            (264, 2),
            (368, 1),
        ],
    };
    let mut r = site_seed(seed, p);
    let site = r;
    for _ in 0..(2 + r % 4) {
        r = mix(r.wrapping_add(1));
        let (id, max) = loot[(r % loot.len() as u64) as usize];
        // Strongholds generate library chests. Replace generic provisions
        // on the same roll so both the position and quantity stay paired.
        let (id, min, range) = match (generator, source, id) {
            // Preserve the generator's historical blue-dye loot on older
            // sites. New caches hold the mineral in these same positions.
            (rustcraft_voxel::Generator::Fields, _, 351) => (775, 1, max),
            (rustcraft_voxel::Generator::Fields, ChestSource::Stronghold, 297) => (340, 1, 3),
            (rustcraft_voxel::Generator::Fields, ChestSource::Stronghold, 260) => (339, 2, 6),
            _ => (id, 1, max),
        };
        let mut slot = (r.rotate_left(31) % 27) as usize;
        while chest[slot].is_some() {
            slot = (slot + 1) % 27;
        }
        chest[slot] = Some(Stack {
            id,
            meta: if id == 351 { 4 } else { 0 },
            count: min + ((r >> 32) % u64::from(range)) as u8,
        });
    }
    if matches!(source, ChestSource::Landmark(BastionRemnant))
        && mix(site ^ 662).is_multiple_of(10)
        && let Some(slot) = chest.iter_mut().find(|s| s.is_none())
    {
        *slot = Some(Stack::one(662));
    }
    // Roll armor independently, after the existing loot has claimed its slots.
    // Neither a new prize nor the order of the material list can reroll a site.
    let rates = match source {
        ChestSource::Dungeon => [194, 194, 133, 68],
        ChestSource::Stronghold => [25; 4],
        ChestSource::Mine | ChestSource::Landmark(_) => return chest,
    };
    for (id, per_thousand) in [513, 417, 418, 419].into_iter().zip(rates) {
        let roll = mix(site ^ 0x68_6f72_7365 ^ u64::from(id));
        if roll % 1000 < per_thousand {
            let mut slot = ((roll >> 32) % 27) as usize;
            while chest[slot].is_some() {
                slot = (slot + 1) % 27;
            }
            chest[slot] = Some(Stack::one(id));
        }
    }
    chest
}

// A lid needs clearance from a full, opaque ceiling. Glass, foliage,
// stacked chests and partial shapes may be walked on without sealing it.
fn blocks_lid(b: Block) -> bool {
    b.is_solid()
        && b.launch_id() != 4286
        && !matches!(b, Block::Glowstone | Block::TintedGlass)
        && rustcraft_voxel::lighting::opacity(b) == 15
        && rustcraft_voxel::shape::at(b, [Block::Air; 4], true).full()
}

fn pair(p: Cell, mate: Option<Cell>) -> [Option<Cell>; 2] {
    match mate {
        Some(other) if other < p => [Some(other), Some(p)],
        _ => [Some(p), mate],
    }
}

// The same cell can be mined, replaced and reopened by another player
// between clicks. A window also needs to remember the identity of its
// other half so that e.g. slot 0 cannot silently change owners.
#[derive(Clone, Debug, Default)]
pub(super) struct Windows {
    next: u64,
    ids: BTreeMap<Cell, u64>,
    pairs: BTreeMap<Cell, [Option<Cell>; 2]>,
}

impl Windows {
    fn identify(&mut self, cells: [Option<Cell>; 2]) -> [u64; 2] {
        cells.map(|cell| {
            let Some(cell) = cell else { return 0 };
            *self.ids.entry(cell).or_insert_with(|| {
                self.next += 1;
                self.next
            })
        })
    }
}

impl Life {
    // Using the storage face is one transaction even if all nine slots are
    // full. A refused load must not eat, place or otherwise use the item.
    pub(super) fn load_device(&mut self, w: &mut World, actor: &mut Explorer, aim: Aim) -> bool {
        let Some((p, _)) = aim.hit else { return false };
        if !actor.can_interact() || at(w, p).launch_id() != 23 {
            return false;
        }
        if dist(aim.feet, center(p)) <= super::interactions::STATION_REACH_SQUARED
            && let Some(held) = actor.held(aim.slot)
            && held.valid()
            && self.exact_home(held)
            && let Some(item) = crate::item(held.id)
            && self
                .machines
                .load_dispenser(w, p, held.id, held.meta, item.limit)
            && (actor.mode != crate::progress::Mode::Creative || !held.creative_copyable())
        {
            consume(actor.held_mut(aim.slot));
        }
        true
    }

    pub(super) fn prepare_storage(&mut self, w: &mut World, p: Cell) {
        let block = at(w, p);
        if block.is_shulker_box() {
            self.register_shulker(w, p, block);
        } else {
            if let Some(q) = playlists::jukebox_below(w, p) {
                self.playlists.entry(q).or_default();
            }
            self.prepare_chest(w.seed(), w.generator(), p, w.chest_source(p));
        }
    }

    pub(super) fn prepare_chest(
        &mut self,
        seed: u64,
        generator: rustcraft_voxel::Generator,
        p: Cell,
        source: Option<ChestSource>,
    ) {
        // Previously opened inventories, including emptied ones, are final.
        self.environment.chests.entry(p).or_insert_with(|| {
            use rustcraft_voxel::structures::Kind;
            let mut slots =
                source.map_or([None; 27], |kind| roll_contents(seed, p, kind, generator));
            if generator.has_furnished_overworld()
                && source == Some(ChestSource::Landmark(Kind::BuriedTreasure))
                && let Some(slot) = slots.iter_mut().find(|s| s.is_none())
            {
                *slot = Some(Stack::one(690));
            }
            if generator.has_furnished_overworld()
                && source == Some(ChestSource::Landmark(Kind::AncientCity))
            {
                add_city_contents(generator, seed, p, &mut slots);
            }
            if generator.has_furnished_overworld()
                && source == Some(ChestSource::Landmark(Kind::Shipwreck))
            {
                add_ship_stew(generator, seed, p, &mut slots);
            }
            // Bastions expose one generic chest source. Roll crying obsidian
            // independently so an anchor is craftable without rerolling loot.
            let furnished_nether = generator.is_nether() && generator.has_furnished_landmarks();
            if furnished_nether && source == Some(ChestSource::Landmark(Kind::BastionRemnant)) {
                let roll = mix(site_seed(seed, p) ^ 4223);
                if roll % 100 < 19
                    && let Some(slot) = slots.iter_mut().find(|s| s.is_none())
                {
                    *slot = Some(Stack {
                        count: 1 + (roll / 100 % 5) as u8,
                        ..Stack::one(4223)
                    });
                }
            }
            // An independent roll leaves every existing slot in place.
            if (generator.has_furnished_overworld()
                && source == Some(ChestSource::Landmark(Kind::RuinedPortal)))
                || (furnished_nether
                    && source == Some(ChestSource::Landmark(Kind::NetherRuinedPortal)))
            {
                let roll = mix(site_seed(seed, p) ^ 4383);
                if !roll.is_multiple_of(3)
                    && let Some(slot) = slots.iter_mut().find(|s| s.is_none())
                {
                    *slot = Some(Stack {
                        count: 1 + (roll >> 63) as u8,
                        ..Stack::one(4383)
                    });
                }
            }
            if generator.has_watershed_structures()
                && let Some(kind) = source
            {
                for slot in slots
                    .iter_mut()
                    .filter(|s| s.is_none())
                    .take(name_tags(seed, p, kind))
                {
                    *slot = Some(Stack::one(421));
                }
                // A separate half-chance pool, never a replacement roll.
                // Only the first four instruments can occur at an outpost.
                if kind == ChestSource::Landmark(Kind::PillagerOutpost) {
                    let roll = mix(site_seed(seed, p) ^ 704);
                    if roll & 4 != 0
                        && let Some(slot) = slots.iter_mut().find(|s| s.is_none())
                    {
                        *slot = Some(GoatHorn::ALL[roll as usize & 3].stack());
                    }
                }
            }
            // Fields and Watersheds share this destination generator.
            if generator == rustcraft_voxel::Generator::RegionalEnd
                && source == Some(ChestSource::Landmark(Kind::EndCity))
            {
                provisions::end_city(&mut slots, seed, p);
            }
            if generator == rustcraft_voxel::Generator::Fields
                && let Some(kind) = source
            {
                provisions::add(seed, p, kind, &mut slots);
            }
            if let Some(kind) = source {
                let site = site_seed(seed, p);
                provisions::add_keepsakes(generator, site, kind, &mut slots);
                finds::cache(&mut slots, site, generator, kind);
                if generator == rustcraft_voxel::Generator::Fields {
                    provisions::books::add(&mut slots, site, kind);
                }
            }
            slots
        });
    }

    // Automation reaches covered chests. Check the other half using
    // resident terrain and saved ownership without generating a column.
    fn loaded_chest_halves(&self, w: &World, p: Cell, block: Block) -> Option<[Option<Cell>; 2]> {
        if block != Block::Chest {
            return explicit_pair(p, block, |q| w.loaded_block(q));
        }
        let neighbor = |q| match w.loaded_block(q) {
            Some(b) => Some(b == Block::Chest),
            None if w.edited_block(q) == Some(Block::Chest)
                || self.environment.chests.contains_key(&q) =>
            {
                None
            }
            None => Some(false),
        };
        let mut mate = None;
        for q in adjacent(p) {
            if neighbor(q)? && mate.replace(q).is_some() {
                return None;
            }
        }
        if let Some(q) = mate {
            for n in adjacent(q) {
                if n != p && neighbor(n)? {
                    return None;
                }
            }
        }
        Some(pair(p, mate))
    }

    pub(super) fn hopper_chest(&mut self, w: &mut World, p: Cell) -> Option<[Option<Cell>; 2]> {
        let block = w.loaded_block(p)?;
        if !(block.is_chest() || block.is_barrel() || block.is_shulker_box())
            || block.launch_id() == 240
        {
            return None;
        }
        let halves = self.loaded_chest_halves(w, p, block)?;
        for q in halves.into_iter().flatten() {
            if block == Block::Chest {
                self.windows.pairs.insert(q, halves);
            }
            self.prepare_storage(w, q);
        }
        Some(halves)
    }

    pub(super) fn golem_chest_halves(
        &self,
        w: &World,
        p: Cell,
        carrying: bool,
    ) -> Option<[Option<Cell>; 2]> {
        let block = w.loaded_block(p)?;
        let allowed = if carrying {
            matches!(block.launch_id(), 54 | 239)
        } else {
            block.launch_id() == 241
        };
        if !allowed {
            return None;
        }
        self.loaded_chest_halves(w, p, block)
    }

    pub(super) fn golem_chest_lid_clear(&self, w: &World, halves: [Option<Cell>; 2]) -> bool {
        halves.into_iter().flatten().all(|p @ [x, y, z]| {
            !w.loaded_block([x, y + 1, z]).is_some_and(blocks_lid) && !self.cat_blocks_lid(p)
        })
    }

    pub(super) fn open_golem_window(
        &mut self,
        w: &mut World,
        halves: [Option<Cell>; 2],
    ) -> [u64; 2] {
        for p in halves.into_iter().flatten() {
            self.prepare_storage(w, p);
        }
        self.windows.identify(halves)
    }

    pub(super) fn golem_window_ids(&self, halves: [Option<Cell>; 2]) -> [u64; 2] {
        halves.map(|p| {
            p.and_then(|p| self.windows.ids.get(&p).copied())
                .unwrap_or(0)
        })
    }

    pub(super) fn accessible_halves(
        &mut self,
        w: &mut World,
        p: Cell,
    ) -> Option<[Option<Cell>; 2]> {
        let block = at(w, p);
        if block.is_shulker_box() {
            return self.clear_lid(w, p, block).then_some([Some(p), None]);
        }
        // Barrels always expose a single inventory, even under a solid ceiling.
        if block.is_barrel() {
            return Some([Some(p), None]);
        }
        if block.is_chest() && block != Block::Chest {
            let cells = explicit_pair(p, block, |q| Some(at(w, q)))?;
            return (!cells.into_iter().flatten().any(|[x, y, z]| {
                blocks_lid(w.get(x, y + 1, z)) || self.cat_blocks_lid([x, y, z])
            }))
            .then_some(cells);
        }
        if block != Block::Chest {
            self.reconcile_cell(w, p);
            return None;
        }
        let mut mate = None;
        for n in adjacent(p) {
            if at(w, n) == Block::Chest {
                if mate.is_some() {
                    return None;
                }
                mate = Some(n);
            } else if !at(w, n).is_chest() && self.environment.chests.contains_key(&n) {
                self.reconcile_cell(w, n);
            }
        }
        // Older saves can have three touching chests. Neither endpoint
        // may claim the middle one or expose a different numbered view.
        if let Some(other) = mate {
            for n in adjacent(other) {
                if n == p {
                    continue;
                }
                if at(w, n) == Block::Chest {
                    return None;
                }
                if self.environment.chests.contains_key(&n) {
                    self.reconcile_cell(w, n);
                }
            }
        }
        let cells = pair(p, mate);
        for cell in cells.into_iter().flatten() {
            self.windows.pairs.insert(cell, cells);
        }
        if cells
            .into_iter()
            .flatten()
            .any(|[x, y, z]| blocks_lid(w.get(x, y + 1, z)) || self.cat_blocks_lid([x, y, z]))
        {
            return None;
        }
        Some(cells)
    }

    #[cfg(test)]
    pub(super) fn open_storage(&mut self, w: &mut World, p: Cell) -> bool {
        self.open_storage_for(w, p, None)
    }

    pub(super) fn open_storage_for(
        &mut self,
        w: &mut World,
        p: Cell,
        mut actor: Option<&mut Explorer>,
    ) -> bool {
        let Some(cells) = self.accessible_halves(w, p) else {
            return false;
        };
        for cell in cells.into_iter().flatten() {
            self.windows.pairs.insert(cell, cells);
            if let Some(a) = actor.as_deref_mut()
                && !self.environment.chests.contains_key(&cell)
                && w.chest_source(cell)
                    == Some(ChestSource::Landmark(
                        rustcraft_voxel::structures::Kind::BastionRemnant,
                    ))
            {
                a.achieve(crate::progress::Goal::BastionLoot);
            }
            self.prepare_storage(w, cell);
        }
        true
    }

    pub(super) fn halves(&self, p: Cell) -> [Option<Cell>; 2] {
        self.windows
            .pairs
            .get(&p)
            .copied()
            .unwrap_or([Some(p), None])
    }

    // Bind only on a fresh Use or placement. A checkpoint can restore
    // the sign text and station, but never its private editing session.
    pub(super) fn open_sign(&mut self, actor: &mut Explorer, p: Cell, back: bool) {
        if self.furnishings.signs.waxed(&p) {
            return;
        }
        actor.station = Station::Sign(p);
        actor.sign_back = back;
        actor.window = Some(self.windows.identify([Some(p), None]));
    }

    pub(super) fn open_workshop(
        &mut self,
        actor: &mut Explorer,
        p: Cell,
        kind: crate::workshop::Kind,
    ) {
        actor.station = Station::Workshop(p, kind);
        actor.window = Some(self.windows.identify([Some(p), None]));
    }

    /// A reloaded player can recover the cursor and input but never a
    /// stale cutting request, even if a new saw occupies the same cell.
    pub(super) fn open_cutter(&mut self, actor: &mut Explorer, p: Cell) {
        actor.station = Station::Stonecutter(p);
        actor.window = Some(self.windows.identify([Some(p), None]));
    }

    pub(super) fn open_post(&mut self, actor: &mut Explorer, p: Cell, id: u16) {
        actor.station = if id == 4380 {
            Station::Beacon(p)
        } else if id == 4291 {
            Station::Cartography(p, None)
        } else {
            Station::Loom(p)
        };
        actor.window = Some(self.windows.identify([Some(p), None]));
    }

    pub(super) fn open_automation(&mut self, actor: &mut Explorer, p: Cell, b: Block) {
        self.register_automation(p, b);
        actor.station = if b.launch_id() == 4378 {
            Station::Crafter(p, self.automation[&p].disabled)
        } else {
            Station::Dropper(p)
        };
        actor.window = Some(self.windows.identify([Some(p), None]));
    }

    pub(super) fn open_hopper(&mut self, actor: &mut Explorer, p: Cell) {
        self.hoppers.register(p);
        actor.station = Station::Hopper(p);
        actor.window = Some(self.windows.identify([Some(p), None]));
    }

    /// Check each command and each view against live terrain. Closing also
    /// returns the cursor and crafting grid to their owner exactly once.
    pub fn validate_station(&mut self, w: &mut World, actor: &mut Explorer, feet: Point) -> bool {
        let near = |p| dist(feet, center(p)) <= super::interactions::STATION_REACH_SQUARED;
        let fresh = actor.window.is_none();
        let valid = match actor.station {
            Station::Closed | Station::Pack => true,
            Station::Horse(id) => self.can_access_tack(w, actor, feet, id),
            // The ticket is local to the current layer. A saved or disconnected
            // actor has no live window, even when a cart reuses the same id.
            Station::HopperCart(id) | Station::ChestCart(id) => {
                actor.window == Some([id, 0])
                    && self.fleet.views().any(|v| {
                        v.id == id
                            && actor.station.accepts_vehicle(v.kind)
                            && cart_in_reach(feet, v.at)
                    })
            }
            Station::Cartography(p, _) | Station::Loom(p) => {
                let expected = if matches!(actor.station, Station::Loom(_)) {
                    4293
                } else {
                    4291
                };
                near(p)
                    && at(w, p).launch_id() == expected
                    && actor.window == Some(self.windows.identify([Some(p), None]))
            }
            Station::Beacon(p) => {
                near(p)
                    && at(w, p).launch_id() == 4380
                    && actor.window == Some(self.windows.identify([Some(p), None]))
            }
            Station::Workshop(p, kind) => {
                near(p)
                    && crate::workshop::Kind::from_id(at(w, p).launch_id()) == Some(kind)
                    && actor.window == Some(self.windows.identify([Some(p), None]))
            }
            Station::Stonecutter(p) => {
                near(p)
                    && at(w, p).launch_id() == 149
                    && actor.window == Some(self.windows.identify([Some(p), None]))
            }
            Station::Table(p) => {
                near(p) && at(w, p).launch_id() == 58 && self.valid_window(actor, [Some(p), None])
            }
            Station::Enchant(p) => {
                let valid = near(p)
                    && at(w, p) == Block::EnchantingTable
                    && self.valid_window(actor, [Some(p), None]);
                if valid {
                    actor.gear.refresh_offers(w, p, &actor.journey);
                }
                valid
            }
            Station::Sign(p) => {
                near(p)
                    && !self.furnishings.signs.waxed(&p)
                    && at(w, p).is_sign()
                    && actor.window == Some(self.windows.identify([Some(p), None]))
            }
            Station::Crafter(p, _) | Station::Dropper(p) => {
                let crafter = matches!(actor.station, Station::Crafter(..));
                near(p)
                    && actor.window == Some(self.windows.identify([Some(p), None]))
                    && self.automation.get(&p).is_some_and(|device| {
                        if let Station::Crafter(_, ref mut mask) = actor.station {
                            *mask = device.disabled;
                        }
                        device.crafter == crafter && device.matches(at(w, p))
                    })
            }
            Station::Hopper(p) => {
                near(p)
                    && at(w, p).launch_id() == 210
                    && self.hopper(p).is_some()
                    && actor.window == Some(self.windows.identify([Some(p), None]))
            }
            Station::Chest(p) if actor.personal => {
                near(p)
                    && at(w, p).launch_id() == 240
                    && self.accessible_halves(w, p).is_some()
                    && self.valid_window(actor, [Some(p), None])
            }
            Station::Chest(p) => {
                near(p)
                    && at(w, p).launch_id() != 240
                    && self.accessible_halves(w, p).is_some_and(|cells| {
                        self.chest(p).is_some()
                            && self.halves(p) == cells
                            && self.valid_window(actor, cells)
                    })
            }
            Station::Brew(p) => {
                // A later player may have edited the stand after this
                // viewer ticked. Refresh again before sending their frame.
                if near(p)
                    && at(w, p).launch_id() == 117
                    && let Some((_, stand)) = self.brewing.iter().find(|v| v.0 == p)
                {
                    actor.gear.stand = Some(stand.clone());
                    self.valid_window(actor, [Some(p), None])
                } else {
                    false
                }
            }
            Station::Furnace(p) => {
                near(p)
                    && at(w, p).is_furnace()
                    && self.furnace_at(p).is_some()
                    && self.valid_window(actor, [Some(p), None])
            }
        };
        if !valid {
            self.close(actor, feet);
        } else if fresh
            && let Station::Chest(p) = actor.station
            && self.shulkers.contains(p)
        {
            self.machines.shulker_viewer(p, true);
        }
        valid
    }

    pub(super) fn close_shulker(&mut self, actor: &Explorer) {
        // A stale window cannot close a replacement box at the same position.
        if let Station::Chest(p) = actor.station
            && let Some([id, 0]) = actor.window
            && self.windows.ids.get(&p) == Some(&id)
            && self.shulkers.contains(p)
        {
            self.machines.shulker_viewer(p, false);
        }
    }

    fn valid_window(&mut self, actor: &mut Explorer, cells: [Option<Cell>; 2]) -> bool {
        let ids = self.windows.identify(cells);
        *actor.window.get_or_insert(ids) == ids
    }

    pub fn viewer_storage(&self, actor: &Explorer) -> Option<Vec<Option<Stack>>> {
        if actor.personal && matches!(actor.station, Station::Chest(_)) {
            return Some(actor.ender.to_vec());
        }
        self.storage_view(&actor.station)
    }
    /// Only the active window's inventory goes to the local HUD or peer.
    pub fn storage_view(&self, window: &Station) -> Option<Vec<Option<Stack>>> {
        match *window {
            Station::Chest(p) => self.chest_view(p),
            Station::Horse(id) => self
                .horses
                .get(&id)
                .filter(|h| !h.cargo.is_empty())
                .map(|h| h.cargo.clone()),
            Station::Crafter(p, _) | Station::Dropper(p) => {
                self.automation.get(&p).map(|d| d.slots.to_vec())
            }
            Station::Hopper(p) => self.hopper(p).map(|slots| slots.to_vec()),
            Station::HopperCart(id) | Station::ChestCart(id) => self.freight_view(id),
            _ => None,
        }
    }

    pub fn open_chest(&self, actor: &Explorer) -> Option<OpenChest> {
        match actor.station {
            Station::Chest(p) => Some(OpenChest::Block(self.halves(p)[0].unwrap_or(p))),
            Station::HopperCart(id) | Station::ChestCart(id)
                if self.fleet.vehicle_chest_slots(id).is_some() =>
            {
                Some(OpenChest::Vehicle(id))
            }
            _ => None,
        }
    }

    pub fn chest_view(&self, p: Cell) -> Option<Vec<Option<Stack>>> {
        self.environment.chests.get(&p)?;
        Some(
            self.halves(p)
                .into_iter()
                .flatten()
                .flat_map(|p| self.environment.chests[&p])
                .collect(),
        )
    }

    pub(super) fn storage_slot(&mut self, p: Cell, i: u8) -> Option<&mut Option<Stack>> {
        let at = self.halves(p).get(usize::from(i / 27)).copied().flatten()?;
        self.environment
            .chests
            .get_mut(&at)?
            .get_mut(usize::from(i % 27))
    }

    // Both direct edits and explosions can remove just one half. A survivor
    // must reclaim its inset edge and be available for a future pairing.
    pub(super) fn split_chest(&mut self, w: &mut World, p: Cell, old: Block) {
        if let Some((other, mate)) = old.chest_partner(p)
            && at(w, other) == mate
        {
            self.change(w, other, mate.chest_pose(mate.chest_turn(), 0));
        }
    }

    /// A crouched builder chooses the partner by its side. A chest placed
    /// normally or cast under a golem looks for a single facing the same way.
    pub(super) fn join_chest(&mut self, w: &mut World, p: Cell, b: Block, against: Option<Cell>) {
        let turn = if let Some(hit) = against {
            let selected = at(w, hit);
            if selected.launch_id() != b.launch_id() || selected.chest_side() != 0 {
                return;
            }
            selected.chest_turn()
        } else {
            b.chest_turn()
        };
        for side in [2, 1] {
            let Some((q, _)) = b.chest_pose(turn, side).chest_partner(p) else {
                continue;
            };
            if against.is_some_and(|hit| hit != q) {
                continue;
            }
            let neighbor = at(w, q);
            if neighbor.launch_id() != b.launch_id() || neighbor.chest_side() != 0 {
                continue;
            }
            // Original unposed chests already pair by adjacency in old worlds.
            if neighbor == Block::Chest {
                if adjacent(q).into_iter().any(|r| at(w, r) == Block::Chest) {
                    continue;
                }
            } else if neighbor.chest_turn() != turn {
                continue;
            }
            let joined = if let (Some(mut finish), Some(other)) = (b.patina(), neighbor.patina()) {
                finish.stage = finish.stage.min(other.stage);
                finish.waxed &= other.waxed;
                b.with_patina(finish).unwrap()
            } else {
                b
            };
            // Each half keeps its own slots. A failed second write must leave
            // the first half with its original facing and finish.
            if self.change(w, q, joined.chest_pose(turn, 3 - side))
                && !self.change(w, p, joined.chest_pose(turn, side))
            {
                self.change(w, q, neighbor);
            }
            break;
        }
    }
}

fn explicit_pair(
    p: Cell,
    b: Block,
    mut get: impl FnMut(Cell) -> Option<Block>,
) -> Option<[Option<Cell>; 2]> {
    if let Some((q, expected)) = b.chest_partner(p)
        && get(q)? == expected
    {
        return Some(if b.chest_side() == 1 {
            [Some(p), Some(q)]
        } else {
            [Some(q), Some(p)]
        });
    }
    Some([Some(p), None])
}

#[cfg(test)]
mod tests;

#[test]
fn horse_armor_rolls_preserve_existing_chest_slots_and_never_refill() {
    let pos = [34, 46, -72];
    let trials = 32_768;
    for (site, rates) in [
        (ChestSource::Dungeon, [194, 194, 133, 68]),
        (ChestSource::Stronghold, [25; 4]),
        (ChestSource::Mine, [0; 4]),
    ] {
        let mut seen = [0; 4];
        let mut first = None;
        for seed in 0..trials {
            let loot = initial_contents(seed, pos, site);
            let mut original = 0;
            for item in loot.into_iter().flatten() {
                if let Some(index) = [513, 417, 418, 419].iter().position(|&id| id == item.id) {
                    assert_eq!(item, Stack::one(item.id));
                    seen[index] += 1;
                    first.get_or_insert(seed);
                } else {
                    original += 1;
                }
            }
            assert!((2..=5).contains(&original));
        }
        for (count, rate) in seen.into_iter().zip(rates) {
            let expected = trials * rate / 1000;
            assert!(
                u64::abs_diff(count, expected) <= expected / 12,
                "{site:?} {seen:?}"
            );
        }
        if let Some(seed) = first {
            let mut life = Life::default();
            life.prepare_chest(seed, rustcraft_voxel::Generator::Apiaries, pos, Some(site));
            assert_eq!(life.chest(pos).unwrap(), &initial_contents(seed, pos, site));
            life.environment.chests.insert(pos, [None; 27]);
            let mut restored: Life =
                serde_json::from_slice(&serde_json::to_vec(&life).unwrap()).unwrap();
            restored.prepare_chest(seed, rustcraft_voxel::Generator::Apiaries, pos, Some(site));
            assert_eq!(restored.chest(pos).unwrap(), &[None; 27]);
        }
    }
}

#[test]
fn generated_name_tags_respect_site_weights_history_and_spent_containers() {
    use rustcraft_voxel::Generator;
    let p = [171, 11, -119];
    for (site, expected) in [(ChestSource::Mine, 423), (ChestSource::Dungeon, 253)] {
        let hits = (0..50000)
            .filter(|&seed| name_tags(seed, p, site) > 0)
            .count();
        assert!(hits.abs_diff(50 * expected) < 600, "{site:?} {hits}");
        let seed = (0..1000)
            .find(|&seed| name_tags(seed, p, site) > 0)
            .unwrap();
        let old = initial_contents(seed, p, site);
        for generator in [
            Generator::Trials,
            Generator::WatershedsWilderness,
            Generator::Watersheds,
        ] {
            let mut l = Life::default();
            l.prepare_chest(seed, generator, p, Some(site));
            let slots = l.chest(p).unwrap();
            if generator == Generator::Watersheds {
                assert!(slots.contains(&Some(Stack::one(421))));
                assert!(
                    old.iter()
                        .zip(slots)
                        .all(|(a, b)| a == b || a.is_none() && *b == Some(Stack::one(421)))
                );
            } else {
                assert_eq!(&old, slots);
            }
            l.environment.chests.insert(p, [None; 27]);
            let mut resumed: Life =
                serde_json::from_slice(&serde_json::to_vec(&l).unwrap()).unwrap();
            resumed.prepare_chest(seed, Generator::Watersheds, p, Some(site));
            assert_eq!(resumed.chest(p).unwrap(), &[None; 27]);
        }
    }
}

impl Station {
    /// Chest boats historically use the mobile hopper window. Keep their
    /// station tag stable while checking the selected vehicle on both peers.
    pub fn accepts_vehicle(&self, kind: rustcraft_voxel::vehicles::VehicleKind) -> bool {
        use rustcraft_voxel::vehicles::VehicleKind;
        matches!(
            (self, kind),
            (Self::ChestCart(_), VehicleKind::ChestCart)
                | (
                    Self::HopperCart(_),
                    VehicleKind::HopperCart { .. } | VehicleKind::ChestBoat(_)
                )
        )
    }
}
