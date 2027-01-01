//! Check the incoming representation, before any defaults or conversions.
//! An upgrade must not normalize a record that it only partly understands.
use crate::{
    life::{Explorer, Life},
    progress::Mode,
    travel::Dimension,
};
use serde::{Deserialize, de::IgnoredAny};
use std::{collections::BTreeMap, io};

/// One set of simulation invariants for every reader and writer. A desktop
/// save can put any layer first. A dedicated server always starts at home.
pub fn validate_world<'a>(
    active: Dimension,
    life: &'a Life,
    parked: &'a BTreeMap<Dimension, Life>,
    players: impl Iterator<Item = &'a Explorer> + Clone,
) -> io::Result<()> {
    if parked.contains_key(&active) {
        return Err(super::invalid("Duplicate active dimension in checkpoint"));
    }
    if players
        .clone()
        .any(|p| p.journey.dimension != active && !parked.contains_key(&p.journey.dimension))
    {
        return Err(super::invalid("Missing explorer dimension in checkpoint"));
    }
    let layers =
        std::iter::once((active, life)).chain(parked.iter().map(|(&dim, layer)| (dim, layer)));
    Life::check_custody(layers.clone(), players)?;
    for (dim, layer) in layers {
        if !layer.valid_horses() || !layer.valid_fish() {
            return Err(io::Error::other(format!(
                "Invalid {dim:?} creature, rider or equipment. Keep the last complete checkpoint."
            )));
        }
    }
    Ok(())
}

/// Applies to complete JSON checkpoints only. Wire messages, old positional
/// records and partial headers have separate readers. Keep integers as u64.
pub fn read_json<'a, T: Deserialize<'a>>(bytes: &'a [u8]) -> io::Result<T> {
    super::fields::check(bytes)?;
    let mut decoder = serde_json::Deserializer::from_slice(bytes);
    let mut unknown = false;
    let record = serde_ignored::deserialize(&mut decoder, |_| unknown = true)?;
    decoder.end()?;
    if unknown {
        return Err(super::invalid(
            "Unrecognized saved data. Keep the original and use a matching game build.",
        ));
    }
    Ok(record)
}

/// The first named explorer predates ownership, then travel, then modes.
/// A missing mode is only legitimate before the journal and flight existed.
/// These fields are inspected separately because the live defaults erase
/// the distinction between absent data and an explicit Survival owner.
#[derive(Deserialize)]
pub struct ProfileFields {
    pub mode: Option<Mode>,
    owner: Option<u64>,
    // A missing respawn field and a present null (no bed) are different.
    #[serde(rename = "bed", deserialize_with = "IgnoredAny::deserialize")]
    _bed: IgnoredAny,
    gear: Option<TravelGear>,
    ender: Option<IgnoredAny>,
    journey: Option<IgnoredAny>,
    journal: Option<IgnoredAny>,
    flying: Option<bool>,
}

// These fields shipped with travel. Later additions (offhand, absorption
// and damage remainders) have their own defaults in historical readers.
#[derive(Deserialize)]
struct TravelGear {
    #[serde(rename = "levels")]
    _levels: IgnoredAny,
    #[serde(rename = "progress")]
    _progress: IgnoredAny,
    #[serde(rename = "nonce")]
    _nonce: IgnoredAny,
    #[serde(rename = "offers")]
    _offers: IgnoredAny,
    #[serde(rename = "armor")]
    _armor: IgnoredAny,
    #[serde(rename = "effects")]
    _effects: IgnoredAny,
    #[serde(rename = "stand", deserialize_with = "IgnoredAny::deserialize")]
    _stand: IgnoredAny,
}

impl ProfileFields {
    /// LAN owners and guests always have private storage. Older private
    /// and server containers can predate it even when travel is present.
    pub fn require_ender(&self) -> io::Result<()> {
        self.ender
            .as_ref()
            .map(|_| ())
            .ok_or_else(|| super::invalid("Missing personal chest. Restore a complete backup."))
    }

    pub fn check(&self, dimensions: bool, modes: bool) -> io::Result<()> {
        let complete = self.mode.is_some() && self.journal.is_some() && self.flying.is_some();
        let earlier = self.mode.is_none() && self.journal.is_none() && self.flying.is_none();
        if !complete && (modes || !earlier) {
            return Err(super::invalid(
                "Incomplete saved game mode. Restore a complete backup.",
            ));
        }
        if dimensions != self.journey.is_some()
            || dimensions != self.gear.is_some()
            || (dimensions && self.owner.is_none())
            || (!dimensions && (complete || self.ender.is_some()))
        {
            return Err(super::invalid(
                "Incomplete explorer identity or dimension. Restore a complete backup.",
            ));
        }
        Ok(())
    }
}
