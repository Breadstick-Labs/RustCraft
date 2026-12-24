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
}

impl Art {
    pub fn builtin(look: Look) -> Self {
        Self {
            look,
            terrain: look.terrain(),
        }
    }
}

impl Default for Art {
    fn default() -> Self {
        Self::builtin(Look::Classic)
    }
}
