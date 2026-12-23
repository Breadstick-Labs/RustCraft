//! Slot use and automation share a single transaction. Only occupancy
//! travels in terrain updates; the host keeps the stacks and last touch.
use super::*;
use std::collections::BTreeMap;
mod shelves;

#[derive(Clone, Debug, Serialize, Deserialize)]
enum Store {
    Shelf { books: [Option<Stack>; 6], last: u8 },
    Pot(Option<Stack>),
    PatternedPot { pot: Stack, slot: Option<Stack> },
}

impl Store {
    fn id(&self) -> u16 {
        match self {
            Self::Shelf { .. } => 4327,
            Self::Pot(_) | Self::PatternedPot { .. } => 4328,
        }
    }

    fn contents(&self) -> &[Option<Stack>] {
        match self {
            Self::Shelf { books, .. } => books,
            Self::Pot(slot) | Self::PatternedPot { slot, .. } => std::slice::from_ref(slot),
        }
    }

    fn pot_slot(&mut self) -> Option<&mut Option<Stack>> {
        match self {
            Self::Pot(slot) | Self::PatternedPot { slot, .. } => Some(slot),
            Self::Shelf { .. } => None,
        }
    }

    fn pattern(&self) -> Option<Stack> {
        match self {
            Self::PatternedPot { pot, .. } => Some(*pot),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub(super) struct Stores {
    #[serde(
        serialize_with = "crate::environment::entries::serialize",
        deserialize_with = "restore"
    )]
    cells: BTreeMap<Cell, Store>,
}

fn is_book(s: Stack) -> bool {
    matches!(s.id, 340 | 386 | 403)
}

fn restore<'de, D: serde::Deserializer<'de>>(d: D) -> Result<BTreeMap<Cell, Store>, D::Error> {
    let mut cells = BTreeMap::new();
    for (p, store) in Vec::<(Cell, Store)>::deserialize(d)? {
        let valid = match &store {
            Store::Shelf { books, last } => {
                *last <= 6
                    && books
                        .iter()
                        .flatten()
                        .all(|&s| is_book(s) && s.count == 1 && s.valid())
            }
            Store::Pot(slot) => slot.is_none_or(|s| s.valid()),
            Store::PatternedPot { pot, slot } => {
                pot.id == 4328
                    && pot.count == 1
                    && pot.meta != 0
                    && pot.valid()
                    && slot.is_none_or(|s| s.valid())
            }
        };
        if !saved_cell(p[1]) || !valid || cells.insert(p, store).is_some() {
            return Err(serde::de::Error::custom(
                "invalid or duplicate shelf or pot",
            ));
        }
    }
    Ok(cells)
}

impl Stores {
    pub(super) fn is_empty(&self) -> bool {
        self.cells.is_empty()
    }

    pub(super) fn stacks(&self) -> impl Iterator<Item = Stack> + '_ {
        self.cells
            .values()
            .flat_map(Store::contents)
            .flatten()
            .copied()
    }

    pub(super) fn check(&self, w: &World, stale: &mut Vec<(Cell, Block)>) {
        for (&p, store) in &self.cells {
            if let Some(b) = w.edited_block(p)
                && b.launch_id() != store.id()
            {
                stale.push((p, b));
            }
        }
    }
}

// Resolve the actual hit plane from the authoritative eye, including
// crouch height. Chiseled bookshelves have 5/6/5 columns. Display
// shelves have three slots across the recessed five-unit-deep mount.
fn slot_at(b: Block, p: Cell, adjacent: Cell, eye: Point, ray: Point) -> Option<usize> {
    let turn = b.storage_turn();
    let axis = if turn & 1 == 0 { 2 } else { 0 };
    let positive = matches!(turn, 1 | 2);
    let mut front = p;
    front[axis] += if positive { 1 } else { -1 };
    if adjacent != front || ray[axis] == 0. || (ray[axis] > 0.) == positive {
        return None;
    }
    let plane = match (b.is_wood_shelf(), positive) {
        (true, true) => 5. / 16.,
        (true, false) => 11. / 16.,
        _ => f32::from(positive),
    };
    let t = (p[axis] as f32 + plane - eye[axis]) / ray[axis];
    let local = |i: usize| eye[i] - p[i] as f32 + t * ray[i];
    let x = match turn {
        0 => 1. - local(0),
        1 => 1. - local(2),
        2 => local(0),
        _ => local(2),
    };
    let y = local(1);
    if t < 0. || !(0. ..=1.).contains(&x) || !(0. ..=1.).contains(&y) {
        return None;
    }
    if b.is_wood_shelf() {
        return Some(((x * 3.) as usize).min(2));
    }
    let col = if x < 5. / 16. {
        0
    } else if x < 11. / 16. {
        1
    } else {
        2
    };
    Some(col + if y >= 0.5 { 0 } else { 3 })
}

impl Life {
    /// Keep the saved cell store authoritative. Only expose the design of
    /// nearby, resident pots on the same layer as the viewer.
    pub fn furnishing_view(
        &self,
        w: &World,
        feet: Point,
        actor: &Explorer,
    ) -> crate::furnishings::Furnishings {
        let mut view = self.furnishings.view_in(w, feet, actor);
        if actor.item_set == crate::ItemSet::Current && !self.earthen.cells.is_empty() {
            let pots = crate::furnishings::near(&self.earthen.cells, feet)
                .filter_map(|(cell, store)| {
                    let Store::PatternedPot { pot, .. } = store else {
                        return None;
                    };
                    (w.loaded_block(*cell)?.launch_id() == 4328).then_some((cell, pot))
                })
                .collect();
            view.pots = crate::furnishings::closest(pots, feet, None);
        }
        view
    }

    /// Only the decorated shells, never their private contents.
    pub fn patterned_pots(&self) -> impl Iterator<Item = (Cell, Stack)> + '_ {
        self.earthen
            .cells
            .iter()
            .filter_map(|(&p, store)| Some((p, store.pattern()?)))
    }

    /// Snapshot the shell before removal retires the cell and spills its contents.
    pub fn pot_item(&self, p: Cell, block: Block) -> Option<Stack> {
        (block.launch_id() == 4328).then(|| {
            self.earthen
                .cells
                .get(&p)
                .and_then(Store::pattern)
                .unwrap_or(Stack::one(4328))
        })
    }

    pub(super) fn place_pattern(&mut self, p: Cell, stack: Stack) {
        let pot = Stack { count: 1, ..stack };
        self.earthen
            .cells
            .insert(p, Store::PatternedPot { pot, slot: None });
    }

    pub(super) fn drop_pot(&mut self, p: Cell, pot: Stack, shatter: bool) {
        if !shatter {
            self.drop_stack(center(p), pot);
            return;
        }
        // Coalesce repeated materials, including the original four-brick drop.
        let sides = pot.pot_sides().expect("validated pot");
        for (i, &id) in sides.iter().enumerate() {
            if !sides[..i].contains(&id) {
                let count = sides.iter().filter(|&&side| side == id).count() as u8;
                self.drop_stack(
                    center(p),
                    Stack {
                        count,
                        ..Stack::one(id)
                    },
                );
            }
        }
    }

    pub fn earthen_signal(&self, p: Cell) -> Option<u8> {
        if let Some(shelf) = self.furnishings.shelves.get(&p) {
            return Some(
                shelf
                    .slots
                    .iter()
                    .enumerate()
                    .fold(0, |mask, (i, s)| mask | (u8::from(s.is_some()) << i)),
            );
        }
        Some(match self.earthen.cells.get(&p)? {
            Store::Shelf { last, .. } => *last,
            Store::Pot(None) | Store::PatternedPot { slot: None, .. } => 0,
            Store::Pot(Some(s)) | Store::PatternedPot { slot: Some(s), .. } => {
                1 + (14 * u16::from(s.count) / u16::from(crate::item(s.id)?.limit)) as u8
            }
        })
    }

    pub(super) fn retire_earthen(&mut self, p: Cell, b: Block) {
        if self
            .earthen
            .cells
            .get(&p)
            .is_some_and(|store| store.id() != b.launch_id())
            && let Some(store) = self.earthen.cells.remove(&p)
        {
            for &s in store.contents().iter().flatten() {
                self.drop_stack(center(p), s);
            }
        }
    }

    // Only generated pots have no edit at their location. Save a spent
    // pot as an explicit empty record so returning to it never rerolls.
    pub(super) fn prepare_pot(&mut self, w: &World, p: Cell) {
        if w.edited_block(p).is_none() {
            self.prepare_trial_pot(w.seed(), p);
        } else {
            self.earthen.cells.entry(p).or_insert(Store::Pot(None));
        }
    }

    pub(super) fn prepare_trial_pot(&mut self, seed: u64, p: Cell) {
        self.earthen.cells.entry(p).or_insert_with(|| {
            use crate::environment::mix;
            let r = p.into_iter().fold(seed, |seed, n| mix(seed ^ n as u64));
            // Keep the full corridor distribution. The unregistered Creator
            // music box disc leaves its pot empty rather than rerolling.
            let (id, low, span) = match r % 351 {
                0..125 => (388, 1, 3),
                125..225 => (262, 2, 7),
                225..325 => (265, 1, 2),
                325..335 => (675, 1, 1),
                335..340 => return Store::Pot(None),
                340..345 => (264, 1, 2),
                345..350 => (144, 1, 1),
                _ => (57, 1, 1),
            };
            Store::Pot(Some(Stack {
                count: low + ((r >> 32) % span) as u8,
                ..Stack::one(id)
            }))
        });
    }

    fn storable(&self, s: Stack) -> bool {
        s.valid() && self.exact_home(s) && (s.id != 386 || self.library.available(s))
    }

    pub(super) fn fill_earthen(
        &mut self,
        w: &mut World,
        p: Cell,
        s: Stack,
        slot: Option<usize>,
    ) -> bool {
        if !self.storable(s) {
            return false;
        }
        let b = at(w, p);
        if b.launch_id() == 4328 {
            self.prepare_pot(w, p);
            let Some(dest) = self.earthen.cells.get_mut(&p).and_then(Store::pot_slot) else {
                return false;
            };
            if dest.is_some_and(|v| !v.matches(s) || v.count >= crate::item(s.id).unwrap().limit) {
                return false;
            }
            dest.get_or_insert(Stack { count: 0, ..s }).count += 1;
            return true;
        }
        if b.is_wood_shelf() {
            return self.shelf_insert(p, b, s);
        }
        let Some(mask) = b.shelf_mask() else {
            return false;
        };
        if !is_book(s) {
            return false;
        }
        let Store::Shelf { books, last } = self.earthen.cells.entry(p).or_insert(Store::Shelf {
            books: [None; 6],
            last: 0,
        }) else {
            return false;
        };
        let Some(i) = slot.or_else(|| books.iter().position(Option::is_none)) else {
            return false;
        };
        if i >= books.len()
            || books[i].is_some()
            || mask & (1 << i) != 0
            || !self.environment.set(
                w,
                self.time,
                p,
                Block::chiseled_bookshelf(b.storage_turn(), mask | (1 << i)),
            )
        {
            return false;
        }
        books[i] = Some(Stack { count: 1, ..s });
        *last = i as u8 + 1;
        true
    }

    pub(super) fn empty_earthen(
        &mut self,
        w: &mut World,
        p: Cell,
        slot: Option<usize>,
        fits: impl Fn(Stack) -> bool,
    ) -> Option<Stack> {
        let b = at(w, p);
        if b.launch_id() == 4328 {
            self.prepare_pot(w, p);
            let dest = self.earthen.cells.get_mut(&p)?.pot_slot()?;
            let s = dest.filter(|&s| fits(s))?;
            consume(dest);
            return Some(Stack { count: 1, ..s });
        }
        if b.is_wood_shelf() {
            return self.shelf_take(p, b, fits);
        }
        let mask = b.shelf_mask()?;
        let Store::Shelf { books, last } = self.earthen.cells.get_mut(&p)? else {
            return None;
        };
        for (i, book) in books.iter_mut().enumerate() {
            if slot.is_some_and(|target| i != target) || book.is_none() {
                continue;
            }
            // A partial hopper that tries a book but cannot merge it
            // still selects that slot for the comparator.
            *last = i as u8 + 1;
            if book.is_some_and(&fits)
                && self.environment.set(
                    w,
                    self.time,
                    p,
                    Block::chiseled_bookshelf(b.storage_turn(), mask & !(1 << i)),
                )
            {
                return book.take();
            }
        }
        None
    }

    pub(super) fn use_earthen(
        &mut self,
        w: &mut World,
        a: &mut Explorer,
        aim: Aim,
        player: Option<&Player>,
    ) -> Option<Outcome> {
        let (p, adjacent) = aim.hit?;
        let b = at(w, p);
        if !matches!(b.launch_id(), 4327 | 4328) && !b.is_wood_shelf() {
            return None;
        }
        let mut out = Outcome::default();
        if dist(aim.feet, center(p)) > interactions::STATION_REACH_SQUARED {
            return Some(out);
        }
        let held = *a.pack.items.belt.get(aim.slot)?;
        let [x, y, z] = aim.feet;
        let eye = player.map_or([x, y + 1.62, z], |p| p.eye().to_array());
        let slot = if b.is_wood_shelf() {
            let col = slot_at(b, p, adjacent, eye, aim.direction)?;
            out.changed = self.swap_shelves(w, a, aim, col, b);
            return Some(out);
        } else if let Some(mask) = b.shelf_mask() {
            let i = slot_at(b, p, adjacent, eye, aim.direction)?;
            if mask & (1 << i) != 0 {
                if let Some(book) =
                    self.empty_earthen(w, p, Some(i), |book| a.item_set.allows(book))
                {
                    if held.is_none() {
                        a.pack.items.belt[aim.slot] = Some(book);
                    } else if let Some(left) = a.pack.items.insert_for(a.item_set, book) {
                        self.drop_stack(aim.feet, left);
                    }
                    out.changed = Some(p);
                }
                return Some(out);
            }
            if held.is_none_or(|s| !is_book(s)) {
                return None;
            }
            Some(i)
        } else {
            // A direct use rattles the pot even with an empty hand or a refused item.
            self.machines.vibrate(w, p, self.time, 11, true);
            None
        };
        if let Some(s) = held
            && a.item_set.allows(s)
            && self.fill_earthen(w, p, s, slot)
        {
            // Pots must transfer finite grants just like dispensers and carts.
            if a.mode != crate::progress::Mode::Creative
                || !s.creative_copyable()
                || s.id == 386 && s.meta != 0
            {
                consume(&mut a.pack.items.belt[aim.slot]);
            }
            a.journal.use_item(s.id);
            out.changed = Some(p);
        }
        Some(out)
    }
}

#[test]
fn earthen_trial_loot_is_lazy_deterministic_and_spent_across_reload() {
    let w = World::new(33);
    let p = [15, 115, 0];
    assert!(w.edited_block(p).is_none());
    let mut life = Life::default();
    let old = serde_json::to_value(&life).unwrap();
    assert!(old.get("earthen").is_none());
    life = serde_json::from_value(old).unwrap();
    life.prepare_pot(&w, p);
    let generated = life.earthen.stacks().next().unwrap();
    assert!(generated.valid());
    let mut copy = Life::default();
    copy.prepare_trial_pot(w.seed(), p);
    assert_eq!(copy.earthen.stacks().next(), Some(generated));
    life.earthen.cells.insert(p, Store::Pot(None));
    life = serde_json::from_slice(&serde_json::to_vec(&life).unwrap()).unwrap();
    life.prepare_pot(&w, p);
    assert_eq!(life.earthen_signal(p), Some(0));
    life.retire_earthen(p, Block::Air);
    assert!(life.entities.is_empty());
}

#[test]
fn earthen_restore_rejects_duplicate_inventory_and_illegal_book_slots() {
    let p = [15, 115, 0];
    for (last, id, count) in [(7, 340, 1), (1, 4, 1), (1, 340, 2)] {
        let mut books = [None; 6];
        books[0] = Some(Stack {
            count,
            ..Stack::one(id)
        });
        let cells = vec![(p, Store::Shelf { books, last })];
        assert!(serde_json::from_value::<Stores>(serde_json::json!({"cells":cells})).is_err());
    }
    let cells = vec![(p, Store::Pot(None)); 2];
    assert!(serde_json::from_value::<Stores>(serde_json::json!({"cells":cells})).is_err());
}

#[test]
fn earthen_blast_spills_books_and_pots_once() {
    for (b, expected) in [
        (Block::DecoratedPot, Some(Stack::one(4328))),
        (
            Block::decorated_pot(2, false, true),
            Some(Stack {
                count: 4,
                ..Stack::one(336)
            }),
        ),
        (Block::ChiseledBookshelf, None),
    ] {
        let mut w = World::new(33);
        let mut life = Life::default();
        let p = [15, 115, 0];
        assert!(life.change(&mut w, p, b));
        assert!(life.fill_earthen(&mut w, p, Stack::one(340), None));
        let blast = life.machines.detonate(&mut w, p, 3, 0);
        assert!(blast.broken.contains_key(&p));
        assert!(blast.site_pots.is_empty());
        life.apply_blast(&mut w, blast);
        life.reconcile_cell(&mut w, p);
        let drops: Vec<_> = life
            .entities
            .iter()
            .filter_map(|e| {
                if let Body::Drop(s) = e.body {
                    Some(s)
                } else {
                    None
                }
            })
            .collect();
        assert_eq!(drops.len(), 1 + usize::from(expected.is_some()));
        assert!(drops.contains(&Stack::one(340)));
        if let Some(container) = expected {
            assert!(drops.contains(&container));
        }
    }
}

#[cfg(test)]
mod tests;
