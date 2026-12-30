//! The built-in art is Classic. A player may override terrain and repaint skins independently.
use super::{RgbaImage, original};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Look {
    #[default]
    #[serde(alias = "storybook")]
    Classic,
}

impl Look {
    #[cfg(any(test, feature = "item-studio"))]
    pub const ALL: [Self; 1] = [Self::Classic];

    pub fn name(self) -> &'static str {
        "Classic"
    }

    pub fn terrain(self) -> RgbaImage {
        original()
    }
}

/// A snapshot travels with the render job. A different window or a later
/// pack switch cannot change the art halfway through an exported take.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Art {
    pub look: Look,
    pub terrain: RgbaImage,
    pub mobs: std::sync::Arc<RgbaImage>,
    // Only overrides that introduce cutouts on normally solid skins.
    pub(crate) mob_cutouts: bool,
    #[cfg(not(target_arch = "wasm32"))]
    pub skins: Option<std::path::PathBuf>,
}

impl Art {
    pub fn builtin(look: Look) -> Self {
        Self::with_terrain(look, look.terrain())
    }

    pub fn with_terrain(look: Look, terrain: RgbaImage) -> Self {
        Self {
            look,
            terrain,
            mobs: super::mob::builtin(),
            mob_cutouts: false,
            #[cfg(not(target_arch = "wasm32"))]
            skins: None,
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub fn with_skins(mut self, path: Option<std::path::PathBuf>) -> Result<Self, String> {
        if let Some(dir) = &path {
            (self.mobs, self.mob_cutouts) =
                super::mob::custom(dir).map_err(|e| format!("{}: {e}", dir.display()))?;
        } else {
            self.mobs = super::mob::builtin();
            self.mob_cutouts = false;
        }
        self.skins = path;
        Ok(self)
    }
}

impl Default for Art {
    fn default() -> Self {
        Self::builtin(Look::Classic)
    }
}
