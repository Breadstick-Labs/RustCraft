//! Each board owns four ordinary lines and, optionally, four on the back.
//! Blank backs and undyed boards need no extra data. Old saves and the base
//! multiplayer snapshot still use one list of (cell, four lines) pairs.
use super::{Cell, Point, nearby};
use crate::environment::entries;
use serde::{Deserialize, Deserializer, Serialize, Serializer};
use std::collections::{BTreeMap, BTreeSet, btree_map};

pub type Lines = [String; 4];
/// Negotiated scene tail. The ordinary furnishing bytes remain unchanged.
pub type InscriptionView = (Vec<(Cell, Lines)>, bool, Vec<(Cell, [u8; 2])>);

// Dye metadata is ordered black to white. Plain black is always implicit.
fn colored(pair: [u8; 2]) -> bool {
    pair != [0; 2] && pair.into_iter().all(|v| v < 16)
}

#[derive(Clone, Debug, Default)]
pub struct Signs {
    fronts: BTreeMap<Cell, Lines>,
    backs: BTreeMap<Cell, Lines>,
    dyes: BTreeMap<Cell, [u8; 2]>,
    // The two sides share a board. Their text, pigment and light remain independent.
    glow: BTreeMap<Cell, [bool; 2]>,
    // One host-owned seal covers both faces. A plain sign needs no entry.
    waxed: BTreeSet<Cell>,
}

impl Signs {
    /// Width in stroke columns, including the gap to the next glyph.
    /// Missing glyphs use a full-width substitute without changing text.
    pub const fn advance(ch: char) -> usize {
        match ch {
            '!' | '.' | ':' => 2,
            ',' | ' ' => 3,
            _ => 4,
        }
    }
    pub fn columns(text: &str) -> usize {
        text.chars().map(Self::advance).sum()
    }
    pub fn fits(text: &str, hanging: bool) -> bool {
        allowed(text) && Self::columns(text) <= if hanging { 40 } else { 60 }
    }

    pub fn insert(&mut self, p: Cell, lines: Lines) {
        self.backs.remove(&p);
        self.glow.remove(&p);
        self.dyes.remove(&p);
        self.waxed.remove(&p);
        self.fronts.insert(p, lines);
    }
    pub(crate) fn remove(&mut self, p: &Cell) {
        self.fronts.remove(p);
        self.backs.remove(p);
        self.glow.remove(p);
        self.dyes.remove(p);
        self.waxed.remove(p);
    }

    pub fn waxed(&self, p: &Cell) -> bool {
        self.waxed.contains(p)
    }
    pub(crate) fn wax(&mut self, p: Cell) -> bool {
        self.fronts.entry(p).or_default();
        self.waxed.insert(p)
    }
    pub fn entry(&mut self, p: Cell) -> btree_map::Entry<'_, Cell, Lines> {
        self.fronts.entry(p)
    }
    pub fn get_mut(&mut self, p: &Cell) -> Option<&mut Lines> {
        if self.waxed(p) {
            return None;
        }
        self.fronts.get_mut(p)
    }
    pub fn face(&self, p: &Cell, back: bool) -> Option<&Lines> {
        if back {
            self.backs.get(p)
        } else {
            self.fronts.get(p)
        }
    }

    pub fn dye(&self, p: &Cell, back: bool) -> u8 {
        self.dyes.get(p).map_or(0, |colors| colors[back as usize])
    }

    // The pigment belongs to the side. Erasing and retyping a line keeps
    // the color, while removing the board clears both sides together.
    pub(crate) fn apply_dye(&mut self, p: Cell, back: bool, meta: u64) -> bool {
        if self.waxed(&p)
            || meta >= 16
            || self.dye(&p, back) == meta as u8
            || self
                .face(&p, back)
                .is_none_or(|lines| lines.iter().all(String::is_empty))
        {
            return false;
        }
        let pair = self.dyes.entry(p).or_default();
        pair[back as usize] = meta as u8;
        if *pair == [0; 2] {
            self.dyes.remove(&p);
        }
        true
    }

    pub fn glowing(&self, p: &Cell, back: bool) -> bool {
        self.glow.get(p).is_some_and(|sides| sides[back as usize])
    }

    pub(crate) fn apply_ink(&mut self, p: Cell, back: bool, glow: bool) -> bool {
        if self.waxed(&p)
            || self.glowing(&p, back) == glow
            || self
                .face(&p, back)
                .is_none_or(|lines| lines.iter().all(String::is_empty))
        {
            return false;
        }
        let pair = self.glow.entry(p).or_default();
        pair[back as usize] = glow;
        if *pair == [false; 2] {
            self.glow.remove(&p);
        }
        true
    }

    /// Borrow only the visible, glowing faces when the peer understands ink.
    pub fn glowing_faces(&self) -> impl Serialize + '_ {
        #[derive(Serialize)]
        struct Lit<'a>(
            #[serde(serialize_with = "entries::serialize")] &'a BTreeMap<Cell, [bool; 2]>,
        );
        Lit(&self.glow)
    }

    pub fn receive_glow(&mut self, rows: Vec<(Cell, [bool; 2])>) -> bool {
        if self.fronts.len() > super::NEARBY_LIMIT
            || rows.len() > self.fronts.len()
            || !rows.windows(2).all(|v| v[0].0 < v[1].0)
            || rows
                .iter()
                .any(|(p, flags)| !self.fronts.contains_key(p) || *flags == [false; 2])
        {
            return false;
        }
        self.glow = rows.into_iter().collect();
        true
    }

    pub(super) fn write(&mut self, p: Cell, back: bool, row: usize, line: &str) {
        let front = self.fronts.entry(p).or_default();
        if back {
            let lines = self.backs.entry(p).or_default();
            line.clone_into(&mut lines[row]);
            if lines.iter().all(String::is_empty) {
                self.backs.remove(&p);
            }
        } else {
            line.clone_into(&mut front[row]);
        }
    }

    /// Serialize the sparse map by reference. One scene can contain 256
    /// boards, and none of their strings need to be copied for the wire.
    pub fn inscriptions(&self, actor: &crate::life::Explorer) -> impl Serialize + '_ {
        #[derive(Serialize)]
        struct Details<'a>(
            #[serde(serialize_with = "entries::serialize")] &'a BTreeMap<Cell, Lines>,
            bool,
            #[serde(serialize_with = "entries::serialize")] &'a BTreeMap<Cell, [u8; 2]>,
        );
        Details(&self.backs, actor.editing_back(), &self.dyes)
    }

    /// Verify all rows before accepting a single write. In particular,
    /// missing fronts must never appear as new editable signs.
    pub(crate) fn receive(&mut self, rows: Vec<(Cell, Lines)>, dyes: Vec<(Cell, [u8; 2])>) -> bool {
        if self.fronts.len() > super::NEARBY_LIMIT
            || dyes.len() > self.fronts.len()
            || !dyes.windows(2).all(|pair| pair[0].0 < pair[1].0)
            || dyes
                .iter()
                .any(|(p, pair)| !self.fronts.contains_key(p) || !colored(*pair))
            || rows.len() > self.fronts.len()
            || !rows.windows(2).all(|pair| pair[0].0 < pair[1].0)
            || rows.iter().any(|(p, lines)| {
                !self.fronts.contains_key(p)
                    || lines.iter().all(String::is_empty)
                    || !lines.iter().all(|v| allowed(v))
            })
        {
            return false;
        }
        self.backs = rows.into_iter().collect();
        self.dyes = dyes.into_iter().collect();
        self.glow.clear();
        true
    }

    pub(super) fn view(&self, feet: Point, editing: Option<Cell>) -> Self {
        let fronts = nearby(&self.fronts, feet, editing);
        // A second nearest-neighbor query can choose different signs at
        // the limit. Keep precisely the backs of the visible boards.
        let mut backs = BTreeMap::new();
        let mut dyes = BTreeMap::new();
        let mut glow = BTreeMap::new();
        if !self.backs.is_empty() || !self.dyes.is_empty() || !self.glow.is_empty() {
            for p in fronts.keys() {
                if let Some(lines) = self.backs.get(p) {
                    backs.insert(*p, lines.clone());
                }
                if let Some(pair) = self.glow.get(p) {
                    glow.insert(*p, *pair);
                }
                if let Some(pair) = self.dyes.get(p) {
                    dyes.insert(*p, *pair);
                }
            }
        }
        let waxed = fronts.keys().filter(|p| self.waxed(p)).copied().collect();
        Self {
            fronts,
            backs,
            dyes,
            glow,
            waxed,
        }
    }
}

impl std::ops::Deref for Signs {
    type Target = BTreeMap<Cell, Lines>;
    fn deref(&self) -> &Self::Target {
        &self.fronts
    }
}
impl<'a> IntoIterator for &'a Signs {
    type Item = (&'a Cell, &'a Lines);
    type IntoIter = btree_map::Iter<'a, Cell, Lines>;
    fn into_iter(self) -> Self::IntoIter {
        self.fronts.iter()
    }
}

#[derive(Deserialize, Serialize)]
#[serde(untagged, deny_unknown_fields)]
enum Panel<T> {
    Plain(T),
    Decorated {
        front: T,
        #[serde(skip_serializing_if = "Option::is_none")]
        back: Option<T>,
        #[serde(skip_serializing_if = "Option::is_none")]
        dyes: Option<[u8; 2]>,
        #[serde(skip_serializing_if = "Option::is_none")]
        glow: Option<[bool; 2]>,
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        waxed: bool,
    },
}

impl Serialize for Signs {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        if !s.is_human_readable()
            || self.backs.is_empty()
                && self.dyes.is_empty()
                && self.glow.is_empty()
                && self.waxed.is_empty()
        {
            return entries::serialize(&self.fronts, s);
        }
        s.collect_seq(self.fronts.iter().map(|(p, front)| {
            let panel = match (
                self.backs.get(p),
                self.dyes.get(p).copied(),
                self.glow.get(p).copied(),
                self.waxed(p),
            ) {
                (None, None, None, false) => Panel::Plain(front),
                (back, dyes, glow, waxed) => Panel::Decorated {
                    front,
                    back,
                    dyes,
                    glow,
                    waxed,
                },
            };
            (p, panel)
        }))
    }
}

pub(super) fn allowed(text: &str) -> bool {
    text.chars().take(16).count() <= 15 && !text.chars().any(char::is_control)
}

impl<'de> Deserialize<'de> for Signs {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        if !d.is_human_readable() {
            return Ok(Self {
                fronts: entries::deserialize(d)?,
                ..Self::default()
            });
        }
        let mut signs = Self::default();
        for (p, panel) in Vec::<(Cell, Panel<Lines>)>::deserialize(d)? {
            let front = match panel {
                Panel::Plain(lines) => lines,
                Panel::Decorated {
                    front,
                    back,
                    dyes,
                    glow,
                    waxed,
                } => {
                    if let Some(pair) = glow {
                        if pair == [false; 2] {
                            return Err(serde::de::Error::custom("Empty sign glow"));
                        }
                        signs.glow.insert(p, pair);
                    }
                    if waxed {
                        signs.waxed.insert(p);
                    }
                    if let Some(pair) = dyes {
                        if !colored(pair) {
                            return Err(serde::de::Error::custom("Invalid sign color"));
                        }
                        signs.dyes.insert(p, pair);
                    } else if back.is_none() && glow.is_none() && !waxed {
                        return Err(serde::de::Error::custom("Missing sign decoration"));
                    }
                    if let Some(lines) = back {
                        if !lines.iter().all(|v| allowed(v)) || lines.iter().all(String::is_empty) {
                            return Err(serde::de::Error::custom("Invalid sign back"));
                        }
                        signs.backs.insert(p, lines);
                    }
                    front
                }
            };
            if !front.iter().all(|v| allowed(v)) || signs.fronts.insert(p, front).is_some() {
                return Err(serde::de::Error::custom("Invalid or duplicate sign"));
            }
        }
        Ok(signs)
    }
}
