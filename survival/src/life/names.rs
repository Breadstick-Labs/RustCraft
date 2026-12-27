//! Names are authenticated by the host. A tag in flight carries a unique
//! library ticket while a used tag leaves text attached to the mob's ID.
use super::*;
use crate::{progress::Mode, stonecutting::Target, workshop::Kind};

/// A bounded, copyable editor value. Only the actual text is sent.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TagName([u16; 50]);

impl TagName {
    pub fn new(text: &str) -> Option<Self> {
        let forbidden = |c: char| {
            c.is_control()
                || matches!(
                    c, '§' | '\u{061c}' | '\u{200e}' | '\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2066}'..='\u{2069}'
                )
        };
        if text.len() > 150 || text.trim().is_empty() || text.chars().any(forbidden) {
            return None;
        }
        let mut units = [0; 50];
        for (i, u) in text.encode_utf16().enumerate() {
            *units.get_mut(i)? = u;
        }
        Some(Self(units))
    }
}

impl std::fmt::Display for TagName {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        use std::fmt::Write;
        for c in char::decode_utf16(self.0.into_iter().take_while(|u| *u != 0)) {
            f.write_char(c.map_err(|_| std::fmt::Error)?)?;
        }
        Ok(())
    }
}

impl Serialize for TagName {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.collect_str(self)
    }
}

impl<'de> Deserialize<'de> for TagName {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct Name;
        impl serde::de::Visitor<'_> for Name {
            type Value = TagName;
            fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str("a printable name of at most 50 UTF-16 units")
            }
            fn visit_str<E: serde::de::Error>(self, s: &str) -> Result<TagName, E> {
                TagName::new(s).ok_or_else(|| E::custom("invalid mob name"))
            }
        }
        d.deserialize_str(Name)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct TagOffer {
    pub input: Stack,
    pub text: TagName,
    pub levels: u8,
    pub affordable: bool,
    station: Cell,
    nonce: u64,
    owner: u64,
}
impl TagOffer {
    pub fn command(self, target: Target) -> Command {
        Command::NameTag(self, target)
    }
}

impl Explorer {
    pub fn tag_input(&self) -> Option<Stack> {
        if !matches!(self.station, Station::Workshop(_, Kind::Anvil))
            || self.pack.grid.slots[1..].iter().any(Option::is_some)
        {
            return None;
        }
        self.pack.grid.slots[0].filter(|s| s.id == 421 && s.valid())
    }

    pub fn tag_offer(&self, text: &str) -> Option<TagOffer> {
        let input = self.tag_input()?;
        if (input.meta == 0 && text == "Name Tag") || self.books.tag_name(input) == Some(text) {
            return None;
        }
        self.tag_quote(TagName::new(text)?)
    }

    pub(super) fn tag_quote(&self, text: TagName) -> Option<TagOffer> {
        let Station::Workshop(station, Kind::Anvil) = self.station else {
            return None;
        };
        Some(TagOffer {
            input: self.tag_input()?,
            text,
            levels: 1,
            affordable: self.mode == Mode::Creative || self.gear.levels > 0,
            station,
            nonce: self.gear.nonce,
            owner: self.owner,
        })
    }
}

impl crate::life::Actor {
    /// Only living mobs can carry a name in a save or a shared view.
    pub fn can_be_named(&self) -> bool {
        self.health > 0
            && matches!(
                self.body,
                Body::Creature(_) | Body::Young(_) | Body::SaddledPig | Body::ChargedCreeper
            )
    }
}

impl Life {
    pub fn has_names(&self) -> bool {
        !self.names.is_empty()
    }

    pub fn name_for(&self, id: u64) -> Option<&str> {
        self.names.get(&id).map(String::as_str)
    }

    pub(super) fn use_tag(&mut self, a: &mut Explorer, slot: usize, index: usize) -> bool {
        let Some(s) = a.pack.items.belt[slot] else {
            return false;
        };
        let e = &self.entities[index];
        if !e.can_be_named() {
            return false;
        }
        let Some(text) = self.library.tag_name(s) else {
            return false;
        };
        self.names.insert(e.id, text.to_owned());
        if text == "Johnny" {
            wildlife::Brain::mark_johnny(&mut self.brains, e, self.time);
        }
        self.wild_since.remove(&e.id);
        if a.mode != Mode::Creative {
            consume(&mut a.pack.items.belt[slot]);
            self.library.discard(s);
        }
        a.journal.use_item(s.id);
        true
    }

    pub(super) fn prune_names(&mut self) {
        if self.names.is_empty() {
            return;
        }
        let mut live: std::collections::BTreeSet<_> = self
            .entities
            .iter()
            .filter(|e| e.health > 0)
            .map(|e| e.id)
            .collect();
        live.extend(self.shoulder_ids());
        self.names.retain(|id, _| live.contains(id));
    }
}
