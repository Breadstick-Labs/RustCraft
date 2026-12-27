//! Validate the fields written by each generation before accepting the
//! more permissive defaults used for the first private desktop saves.
use rustcraft_survival::migration::ProfileFields;
use serde::{Deserialize, Deserializer, de::IgnoredAny};
use std::{collections::BTreeMap, io};

// An explicit null is meaningful for settings inherited from an older save,
// an unsuffixed checkpoint or the absence of a guest roster.
pub(super) fn present<'de, D: Deserializer<'de>>(d: D) -> Result<bool, D::Error> {
    IgnoredAny::deserialize(d).map(|_| true)
}

#[derive(Deserialize)]
pub(super) struct Fields {
    #[serde(default, deserialize_with = "present")]
    cheats: bool,
    #[serde(default, deserialize_with = "present")]
    checkpoint: bool,
    life: Option<Layer>,
    explorer: Option<ProfileFields>,
    other_life: Option<BTreeMap<super::Dimension, Layer>>,
}

#[derive(Deserialize)]
struct Layer {
    rules: Option<IgnoredAny>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Container {
    Private,
    Shared,
    Portable,
}

impl Fields {
    pub(super) fn check(&self, container: Container, current: bool) -> io::Result<()> {
        let private_root = container == Container::Private;
        let dimensions = self.other_life.is_some();
        let missing = || {
            io::Error::other("Incomplete world, settings or explorer. Restore a complete backup.")
        };
        if self.checkpoint != dimensions || (current && !self.cheats) {
            return Err(missing());
        }
        // The first private format contained exactly a name and a player.
        if private_root
            && !dimensions
            && !self.cheats
            && self.life.is_none()
            && self.explorer.is_none()
        {
            return Ok(());
        }
        let life = self.life.as_ref().ok_or_else(missing)?;
        let explorer = self.explorer.as_ref().ok_or_else(missing)?;
        // The first LAN format already stored personal chests. A portable
        // recovery archive may instead wrap an older browser checkpoint.
        if container == Container::Shared || self.cheats || current {
            explorer.require_ender()?;
        }
        let rules = life.rules.is_some();
        if ((!private_root || self.cheats) && (!dimensions || !rules))
            || self
                .other_life
                .iter()
                .flat_map(|v| v.values())
                .any(|layer| layer.rules.is_some() != rules)
        {
            return Err(missing());
        }
        explorer.check(dimensions, !private_root || rules || self.cheats)
    }
}
