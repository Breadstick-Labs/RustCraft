//! A client-side choice. A PNG overrides terrain only, so the two built-in
//! casts can also be used with existing player-created texture packs.
use super::{RgbaImage, original};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, Default, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Look {
    #[default]
    Classic,
    Storybook,
}

impl Look {
    pub const ALL: [Self; 2] = [Self::Classic, Self::Storybook];

    pub fn name(self) -> &'static str {
        match self {
            Self::Classic => "Classic",
            Self::Storybook => "Storybook",
        }
    }

    pub fn terrain(self) -> RgbaImage {
        let mut sheet = original();
        if self == Self::Storybook {
            super::storybook::paint(&mut sheet);
        }
        sheet
    }
}

/// A snapshot travels with the render job. A different window or a later
/// pack switch cannot change the art halfway through an exported take.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Art {
    pub look: Look,
    pub terrain: RgbaImage,
    pub mobs: std::sync::Arc<RgbaImage>,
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
            mobs: super::mob::builtin(look),
            mob_cutouts: super::mob::catalog(look == Look::Storybook).cutouts,
            #[cfg(not(target_arch = "wasm32"))]
            skins: None,
        }
    }

    #[cfg(not(target_arch = "wasm32"))]
    pub fn with_skins(mut self, path: Option<std::path::PathBuf>) -> Result<Self, String> {
        if let Some(dir) = &path {
            (self.mobs, self.mob_cutouts) = super::mob::custom(self.look, dir)
                .map_err(|e| format!("{}: {e}", dir.display()))?;
        } else {
            self.mobs = super::mob::builtin(self.look);
            self.mob_cutouts = super::mob::catalog(self.look == Look::Storybook).cutouts;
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
