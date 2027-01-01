//! Lecterns carry a single physical manuscript. Only the holder sees its
//! private draft. Nearby readers share the lectern's current page.
use super::*;
use crate::{Payload, PayloadId, inventory::POND_TICKET_LIMIT};
use rustcraft_voxel::machines::{Instrument, Note};
use std::collections::{BTreeMap, BTreeSet};

pub(crate) const BONE_MEAL: Stack = Stack {
    id: 351,
    meta: 15,
    count: 1,
};
const MAX_PAGES: usize = 100;
const MAX_READINGS: usize = 16;

pub(super) fn ring(notes: &mut Vec<Note>, tick: u64, at: Cell) {
    notes.push(Note {
        tick,
        at,
        pitch: 12,
        instrument: Instrument::Chime,
    });
}

pub(super) fn projectile(
    notes: &mut Vec<Note>,
    tick: u64,
    w: &mut World,
    p: Cell,
    hit: Point,
    velocity: Point,
) {
    let b = at(w, p);
    if b.launch_id() != 4288 {
        return;
    }
    let [x, y, z] = velocity.map(f32::abs);
    if y > x.max(z) {
        return;
    }
    let face = if x > z { [1, 0, 0] } else { [0, 0, 1] };
    if b.bell_strike(face, hit[1] - p[1] as f32) {
        ring(notes, tick, p);
    }
}

impl Stack {
    /// The action prompt follows the same variant and validity checks as Use.
    pub fn compostable(self) -> bool {
        chance(self).is_some()
    }
}

fn chance(s: Stack) -> Option<u64> {
    if !s.valid() {
        return None;
    }
    Some(match (s.id, s.meta) {
        (6 | 18, _)
            if Block::from_item(s.id, s.meta).is_some_and(|b| u64::from(b.variant()) == s.meta) =>
        {
            30
        }
        (31, 1)
        | (
            154
            | 188..=190
            | 193
            | 195
            | 197..=200
            | 295
            | 361
            | 362
            | crate::orchard::BEETROOT_SEEDS
            | crate::orchard::PITCHER_POD
            | crate::orchard::TORCHFLOWER_SEEDS
            | crate::orchard::SWEET_BERRIES
            | 656
            | 4187
            | 4188
            | 4192
            | 4193
            | 4195
            | 4197
            | 4199
            | 4279
            | 4282,
            0,
        ) => 30,
        (81 | 106 | 194 | 338 | 360 | 4098 | 4198 | 4278, 0) | (158, 4..=6) => 50,
        (31, 2)
        | (
            37..=40
            | 86
            | 103
            | 111
            | 186
            | 187
            | 191
            | 196
            | 201
            | 260
            | 296
            | 372
            | 585
            | crate::orchard::BEETROOT
            | crate::orchard::COCOA_BEANS
            | crate::orchard::POTATO
            | 4173
            | 4189..=4191
            | 4194
            | 4196
            | 4256
            | 4281
            | 4303..=4306,
            0,
        )
        | (157, 4)
        | (158, 0..=3)
        // Golden dandelions (variant 4) cannot be composted.
        | (250, 0..=3 | 5..=12) => 65,
        (99 | 100 | 192 | 297 | 357 | crate::orchard::BAKED_POTATO | 4099 | 4369 | 4370, 0) | (157, 2 | 3) => 85,
        (354 | crate::orchard::PUMPKIN_PIE, 0) => 100,
        _ => return None,
    })
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct BookView {
    pub held: Option<Manuscript>,
    pub visible: Vec<Reading>,
    #[serde(default)]
    pub tags: Vec<(u64, String)>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Manuscript {
    pub ticket: u64,
    pub revision: u32,
    pub editable: bool,
    pub pages: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Reading {
    pub at: Cell,
    pub ticket: u64,
    pub page: u8,
    pub pages: u8,
    pub text: String,
}

fn valid_line(line: &str) -> bool {
    line.chars().count() <= 32 && !line.chars().any(char::is_control)
}

fn book(ticket: u64) -> Stack {
    Stack {
        id: 386,
        meta: ticket,
        count: 1,
    }
}

impl BookView {
    pub fn tag_name(&self, stack: Stack) -> Option<&str> {
        if stack.id != 421 || !stack.valid() {
            return None;
        }
        let index = self.tags.binary_search_by_key(&stack.meta, |p| p.0).ok()?;
        Some(&self.tags[index].1)
    }
    pub fn valid(&self) -> bool {
        self.tags.len() <= 38
            && self.tags.windows(2).all(|p| p[0].0 < p[1].0)
            && self
                .tags
                .iter()
                .all(|(ticket, text)| valid_tag(*ticket, text))
            && self.visible.len() <= MAX_READINGS
            && self.visible.iter().enumerate().all(|(i, r)| {
                apiary::in_bounds(r.at)
                    && r.ticket != 0
                    && book(r.ticket).valid()
                    && r.page < r.pages
                    && usize::from(r.pages) <= MAX_PAGES
                    && valid_line(&r.text)
                    && !self.visible[..i]
                        .iter()
                        .any(|other| other.at == r.at || other.ticket == r.ticket)
            })
            && self.held.as_ref().is_none_or(|h| {
                book(h.ticket).valid()
                    && h.pages.len() <= MAX_PAGES
                    && (h.ticket == 0) == h.pages.is_empty()
                    && (h.revision == 0) == h.pages.is_empty()
                    && h.pages.iter().all(|s| valid_line(s))
            })
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(super) struct Volume {
    author: u64,
    revision: u32,
    pages: Vec<String>,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
struct Stand {
    // A new placement gets a new ticket, even when the same book returns.
    ticket: u64,
    book: u64,
    page: u8,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub(super) struct PackedPond {
    pub(super) bucket: Stack,
    pub(super) name: TagName,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub(super) struct Library {
    issued: u64,
    books: BTreeMap<u64, Volume>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    tags: BTreeMap<u64, String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pond: BTreeMap<u64, PackedPond>,
    #[serde(with = "crate::environment::entries")]
    stands: BTreeMap<Cell, Stand>,
}

fn valid_tag(meta: u64, text: &str) -> bool {
    meta != 0
        && Stack {
            id: 421,
            count: 1,
            meta,
        }
        .valid()
        && TagName::new(text).is_some()
}

impl Library {
    pub(super) fn tag_name(&self, s: Stack) -> Option<&str> {
        if s.id != 421 || !s.valid() {
            return None;
        }
        self.tags.get(&s.meta).map(String::as_str)
    }

    pub(super) fn engrave(&mut self, w: &World, s: Stack, text: TagName) -> Option<Stack> {
        let label = text.to_string();
        if s.id != 421
            || !s.valid()
            || if s.meta == 0 {
                label == "Name Tag"
            } else {
                self.tag_name(s).is_none_or(|old| old == label)
            }
        {
            return None;
        }
        // Never reuse the old ticket. A repeated request with stale input
        // must fail even if the original label is restored later.
        let meta = self.issue(w)?;
        self.tags.remove(&s.meta);
        self.tags.insert(meta, label);
        Some(Stack {
            id: 421,
            meta,
            count: 1,
        })
    }

    pub(super) fn take_tags(&mut self, items: impl Iterator<Item = Stack>) -> Vec<(u64, String)> {
        if self.tags.is_empty() {
            return Vec::new();
        }
        items
            .filter(|s| s.id == 421)
            .filter_map(|s| self.tags.remove(&s.meta).map(|v| (s.meta, v)))
            .collect()
    }

    pub(super) fn bring_tags(&mut self, tags: Vec<(u64, String)>) {
        for (id, text) in tags {
            self.tags.entry(id).or_insert(text);
        }
    }

    pub(super) fn seal_pond(&mut self, w: &World, bucket: Stack, name: TagName) -> Option<Stack> {
        if self.issued >= (POND_TICKET_LIMIT >> 2) - 1 {
            return None;
        }
        let ticket = self.issue(w)?;
        self.pond.insert(ticket, PackedPond { bucket, name });
        Some(bucket.with_pond_ticket(ticket))
    }

    pub(super) fn pond(&self, item: Stack) -> Option<&PackedPond> {
        let ticket = item.pond_ticket()?;
        self.pond
            .get(&ticket)
            .filter(|packed| packed.bucket.with_pond_ticket(ticket) == item)
    }

    pub(super) fn take_pond(&mut self, item: Stack) -> Option<PackedPond> {
        self.pond(item)?;
        self.pond.remove(&item.pond_ticket()?)
    }

    pub(super) fn move_pond(
        &mut self,
        items: impl Iterator<Item = Stack>,
    ) -> Vec<(u64, PackedPond)> {
        if self.pond.is_empty() {
            return Vec::new();
        }
        items
            .filter_map(|item| Some((item.pond_ticket()?, self.take_pond(item)?)))
            .collect()
    }

    pub(super) fn bring_pond(&mut self, specimens: Vec<(u64, PackedPond)>) {
        for (ticket, specimen) in specimens {
            self.pond.entry(ticket).or_insert(specimen);
        }
    }

    pub(super) fn is_empty(&self) -> bool {
        self.issued == 0
            && self.tags.is_empty()
            && self.books.is_empty()
            && self.stands.is_empty()
            && self.pond.is_empty()
    }
    fn issue(&mut self, w: &World) -> Option<u64> {
        PayloadId::issue(&mut self.issued, crate::travel::Dimension::of(w)).map(PayloadId::raw)
    }
    fn pages(&self, s: Stand) -> Option<&[String]> {
        if s.book == 0 {
            Some(&[])
        } else {
            self.books.get(&s.book).map(|v| v.pages.as_slice())
        }
    }
    pub(super) fn available(&self, s: Stack) -> bool {
        s.id == 386
            && s.valid()
            && (s.meta == 0
                || (self.books.contains_key(&s.meta)
                    && !self.stands.values().any(|v| v.book == s.meta)))
    }
    pub(super) fn discard(&mut self, s: Stack) {
        if s.id == 386 {
            self.books.remove(&s.meta);
        } else if s.id == 421 {
            self.tags.remove(&s.meta);
        } else if s.is_named_pond() {
            self.take_pond(s);
        }
    }
    pub(super) fn take(&mut self, items: impl Iterator<Item = Stack>) -> Vec<(u64, Volume)> {
        if self.books.is_empty() {
            return Vec::new();
        }
        items
            .filter(|s| s.id == 386)
            .filter_map(|s| self.books.remove(&s.meta).map(|v| (s.meta, v)))
            .collect()
    }
    pub(super) fn bring(&mut self, books: Vec<(u64, Volume)>) {
        for (id, v) in books {
            self.books.entry(id).or_insert(v);
        }
    }
    pub(super) fn positions(&self) -> impl Iterator<Item = Cell> + '_ {
        self.stands.keys().copied()
    }
    pub(super) fn valid(&self, dim: crate::travel::Dimension) -> bool {
        self.issued <= PayloadId::MAX_SERIAL
            && self.tags.iter().all(|(&meta, text)| valid_tag(meta, text))
            && self.pond.iter().all(|(&ticket, p)| {
                let bucket = p.bucket;
                (bucket.meta >> 48 == 0 && bucket.pond_component().is_some()
                    || bucket.meta != 0 && crate::fish::Fish::release(bucket, 0).is_some())
                    && (4..POND_TICKET_LIMIT).contains(&ticket)
                    && PayloadId::read(ticket).is_some()
            })
            && self.books.iter().all(|(&id, v)| {
                id != 0
                    && book(id).valid()
                    && v.revision > 0
                    && (1..=MAX_PAGES).contains(&v.pages.len())
                    && v.pages.iter().all(|s| valid_line(s))
            })
            && self.stands.iter().all(|(&p, &s)| {
                apiary::in_bounds(p)
                    && PayloadId::read(s.ticket).is_some_and(|ticket| {
                        ticket.serial() <= self.issued && ticket.origin() == dim
                    })
                    && !self.books.contains_key(&s.ticket)
                    && self
                        .pages(s)
                        .is_some_and(|pages| usize::from(s.page) < pages.len().max(1))
            })
    }
    pub(super) fn issued(&self) -> u64 {
        self.issued
    }
    fn parcels(&self) -> impl Iterator<Item = (u64, Stack)> + '_ {
        self.books
            .keys()
            .map(|&id| (id, book(id)))
            .chain(self.tags.keys().map(|&id| {
                (
                    id,
                    Stack {
                        meta: id,
                        ..Stack::one(421)
                    },
                )
            }))
            .chain(
                self.pond
                    .iter()
                    .map(|(&id, p)| (id, p.bucket.with_pond_ticket(id))),
            )
    }
    pub(super) fn stored(&self) -> impl Iterator<Item = Stack> + '_ {
        self.stands.values().map(|s| book(s.book))
    }
}

impl Life {
    /// Only labels on the owner's carried tags and first workshop input.
    pub fn tag_view(&self, a: &Explorer) -> Vec<(u64, String)> {
        let mut tags = Vec::new();
        if !self.library.tags.is_empty() {
            for s in a
                .pack
                .items
                .belt
                .iter()
                .chain(&a.pack.items.bag)
                .flatten()
                .copied()
                .chain(a.pack.cursor)
                .chain(a.pack.grid.slots[0])
            {
                if let Some(text) = self.library.tag_name(s) {
                    tags.push((s.meta, text.to_owned()));
                }
            }
            tags.sort_unstable_by_key(|p| p.0);
        }
        tags
    }

    pub fn book_view(&self, a: &Explorer, player: &Player) -> BookView {
        let mut view = BookView {
            tags: self.tag_view(a),
            ..Default::default()
        };
        if let Some(&Some(s)) = a.pack.items.belt.get(player.slot)
            && s.id == 386
            && s.valid()
        {
            if s.meta == 0 {
                view.held = Some(Manuscript {
                    editable: true,
                    ..Default::default()
                });
            } else if let Some(v) = self.library.books.get(&s.meta) {
                view.held = Some(Manuscript {
                    ticket: s.meta,
                    revision: v.revision,
                    editable: v.author == a.owner,
                    pages: v.pages.clone(),
                });
            }
        }
        if self.library.stands.is_empty() {
            return view;
        }
        // Limit the x range before testing reach; only clone visible pages.
        let x = player.feet[0].floor() as i32;
        let start = [x.saturating_sub(6), i32::MIN, i32::MIN];
        let end = [x.saturating_add(6), i32::MAX, i32::MAX];
        let mut nearby: Vec<_> = self
            .library
            .stands
            .range(start..=end)
            .filter_map(|(&p, &s)| {
                let d = dist(player.feet, center(p));
                (d <= 36.).then_some((d, p, s))
            })
            .collect();
        nearby.sort_unstable_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        for (_, p, s) in nearby.into_iter().take(MAX_READINGS) {
            if let Some(pages) = self.library.pages(s) {
                view.visible.push(Reading {
                    at: p,
                    ticket: s.ticket,
                    page: s.page,
                    pages: pages.len().max(1) as u8,
                    text: pages.get(usize::from(s.page)).cloned().unwrap_or_default(),
                });
            }
        }
        view
    }

    pub fn village_signal(&self, p: Cell, block: Block) -> Option<u8> {
        if let Some(level) = block.compost_level() {
            return Some(level);
        }
        let (_, loaded, _) = block.lectern_state()?;
        let Some(&s) = self.library.stands.get(&p).filter(|_| loaded) else {
            return Some(0);
        };
        let pages = self.library.pages(s)?.len();
        Some(if pages <= 1 {
            15
        } else {
            (1 + 14 * usize::from(s.page) / (pages - 1)) as u8
        })
    }

    pub(super) fn release_book(&mut self, p: Cell, block: Block) {
        if !matches!(block.lectern_state(), Some((_, true, _)))
            && let Some(s) = self.library.stands.remove(&p)
        {
            self.drop_stack(center(p), book(s.book));
        }
    }

    pub(super) fn empty_composter(&mut self, w: &mut World, p: Cell) -> bool {
        if at(w, p).compost_level() != Some(8) || !self.change(w, p, Block::Composter) {
            return false;
        }
        self.drop_stack(
            [p[0] as f32 + 0.5, p[1] as f32 + 1.01, p[2] as f32 + 0.5],
            BONE_MEAL,
        );
        true
    }

    pub(super) fn fill_compost(&mut self, w: &mut World, p: Cell, s: Stack) -> bool {
        let Some(level @ 0..=6) = at(w, p).compost_level() else {
            return false;
        };
        let Some(rate) = chance(s) else { return false };
        self.compost_roll = self.compost_roll.wrapping_add(1);
        let roll = crate::environment::mix(w.seed() ^ self.compost_roll);
        // Even an unsuccessful attempt spends one item.
        level > 0 && roll % 100 >= rate || self.change(w, p, Block::composter(level + 1))
    }

    pub(super) fn use_village(
        &mut self,
        w: &mut World,
        a: &mut Explorer,
        aim: Aim,
        p: Cell,
        player: Option<&Player>,
    ) -> Option<Outcome> {
        let b = at(w, p);
        let mut out = Outcome::default();
        let held = a.pack.items.belt[aim.slot];
        match b.launch_id() {
            4288 => {
                let (_, adjacent) = aim.hit?;
                let height = if let Some(player) = player {
                    let (ray, local) = player.target_local(w)?;
                    if ray.cell.to_array() != p {
                        return None;
                    }
                    local[1]
                } else {
                    0.5
                };
                if !b.bell_strike(std::array::from_fn(|i| adjacent[i] - p[i]), height) {
                    return None;
                }
                ring(&mut self.notes, self.time, p);
            }
            4289 if b.compost_level() == Some(8) => {
                if self.empty_composter(w, p) {
                    out.changed = Some(p);
                }
            }
            4289 => {
                let s = held?;
                chance(s)?;
                if self.fill_compost(w, p, s) {
                    if a.mode != crate::progress::Mode::Creative {
                        consume(&mut a.pack.items.belt[aim.slot]);
                    }
                    a.journal.use_item(s.id);
                    if at(w, p) != b {
                        out.changed = Some(p);
                    }
                }
            }
            4290 => {
                let (turn, loaded, _) = b.lectern_state()?;
                if loaded {
                    return Some(out);
                }
                let s = held.filter(|s| self.library.available(*s))?;
                let ticket = self.library.issue(w)?;
                if self.change(w, p, Block::lectern(turn, true, false)) {
                    self.library.stands.insert(
                        p,
                        Stand {
                            book: s.meta,
                            ticket,
                            page: 0,
                        },
                    );
                    self.machines.edit(w, p, [0.; 3], [0, -1, 0]);
                    // An authored stack is unique even in Creative.
                    if s.meta != 0 || a.mode != crate::progress::Mode::Creative {
                        consume(&mut a.pack.items.belt[aim.slot]);
                    }
                    a.journal.use_item(386);
                    out.changed = Some(p);
                }
            }
            _ => return None,
        }
        Some(out)
    }

    pub(super) fn book_command(
        &mut self,
        w: &mut World,
        a: &mut Explorer,
        aim: Aim,
        cmd: Command,
    ) -> Option<Cell> {
        let (p, expected) = match cmd {
            Command::WriteBook {
                slot,
                expected,
                revision,
                page,
                text,
            } => {
                let held = a.pack.items.belt[aim.slot]?;
                if aim.slot != usize::from(slot)
                    || !self.library.available(held)
                    || held.meta != expected
                    || usize::from(page) >= MAX_PAGES
                {
                    return None;
                }
                let n = text.iter().position(|&c| c == '\0').unwrap_or(text.len());
                if text[n..].iter().any(|&c| c != '\0') {
                    return None;
                }
                let line: String = text[..n].iter().collect();
                if !valid_line(&line) {
                    return None;
                }
                if expected == 0 {
                    if revision != 0 || page != 0 {
                        return None;
                    }
                    let id = self.library.issue(w)?;
                    self.library.books.insert(
                        id,
                        Volume {
                            author: a.owner,
                            revision: 1,
                            pages: vec![line],
                        },
                    );
                    a.pack.items.belt[aim.slot] = Some(book(id));
                } else {
                    let v = self.library.books.get_mut(&expected)?;
                    let i = usize::from(page);
                    if v.author != a.owner || v.revision != revision || i > v.pages.len() {
                        return None;
                    }
                    v.revision = v.revision.checked_add(1)?;
                    if i == v.pages.len() {
                        v.pages.push(line);
                    } else {
                        v.pages[i] = line;
                    }
                }
                return None;
            }
            Command::TurnPage { at, expected, .. } | Command::TakeBook { at, expected } => {
                (at, expected)
            }
            _ => return None,
        };
        let s = *self.library.stands.get(&p)?;
        if s.ticket != expected || aim.hit?.0 != p || dist(aim.feet, center(p)) > 36. {
            return None;
        }
        let (turn, true, _) = at(w, p).lectern_state()? else {
            return None;
        };
        if let Command::TurnPage { from, to, .. } = cmd {
            if from != s.page
                || from.abs_diff(to) != 1
                || usize::from(to) >= self.library.pages(s)?.len()
            {
                return None;
            }
            self.library.stands.get_mut(&p)?.page = to;
            self.machines.turn_page(w, p, self.time);
        } else {
            if !self.change(w, p, Block::lectern(turn, false, false)) {
                return None;
            }
            self.library.stands.remove(&p);
            self.machines.edit(w, p, [0.; 3], [0, -1, 0]);
            if let Some(left) = a.pack.items.insert(book(s.book)) {
                self.drop_stack(aim.feet, left);
            }
        }
        Some(p)
    }
}

fn valid_custody(
    s: Stack,
    dim: crate::travel::Dimension,
    expected: &BTreeMap<u64, (crate::travel::Dimension, Stack)>,
    held: &mut BTreeSet<u64>,
) -> bool {
    if !s.is_named_pond() && !matches!(s.id, 386 | 421) {
        return true;
    }
    match s.components().map(|data| data.payload()) {
        Some(Some(Payload::Library(id))) => {
            expected.get(&id.raw()) == Some(&(dim, s)) && held.insert(id.raw())
        }
        Some(None) => true,
        _ => false,
    }
}

impl Life {
    /// Each portable library record must have one physical item in the
    /// same dimension, including loose items and offline travelers.
    pub(crate) fn valid_books<'a>(
        layers: impl IntoIterator<Item = (crate::travel::Dimension, &'a Self)>,
        players: impl IntoIterator<Item = &'a Explorer>,
    ) -> bool {
        let mut issued = BTreeMap::new();
        let mut held = BTreeSet::new();
        let mut expected = BTreeMap::new();
        let mut placements = BTreeSet::new();
        for (dim, life) in layers {
            let l = &life.library;
            if !life
                .names
                .iter()
                .all(|(&id, name)| id > 0 && id <= life.next_id && TagName::new(name).is_some())
                || !l.valid(dim)
                || issued.insert(dim, l.issued()).is_some()
                || !l.stands.values().all(|s| placements.insert(s.ticket))
                || !l
                    .parcels()
                    .all(|(id, item)| expected.insert(id, (dim, item)).is_none())
                || !life
                    .physical_stacks()
                    .chain(l.stored())
                    .all(|s| valid_custody(s, dim, &expected, &mut held))
            {
                return false;
            }
        }
        for a in players {
            if !apiary::possessions(a)
                .all(|s| valid_custody(s, a.journey.dimension, &expected, &mut held))
            {
                return false;
            }
        }
        held.len() == expected.len()
            && expected.keys().all(|&id| {
                !placements.contains(&id)
                    && PayloadId::read(id).is_some_and(|ticket| {
                        issued
                            .get(&ticket.origin())
                            .is_some_and(|&n| ticket.serial() <= n)
                    })
            })
    }
}

#[cfg(test)]
mod tests;
