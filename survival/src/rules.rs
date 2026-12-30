use crate::Difficulty;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ServerRules {
    pub difficulty: Difficulty,
    pub spawn_animals: bool,
    pub spawn_monsters: bool,
    pub mob_griefing: bool,
    pub water_source_conversion: bool,
    pub lava_source_conversion: bool,
    pub pvp: bool,
    pub natural_regeneration: bool,
    pub show_advancement_messages: bool,
    pub advance_time: bool,
    pub sleep_percentage: u8,
}
impl Default for ServerRules {
    fn default() -> Self {
        Self {
            difficulty: Difficulty::Normal,
            spawn_animals: true,
            spawn_monsters: true,
            mob_griefing: true,
            water_source_conversion: true,
            lava_source_conversion: false,
            pvp: true,
            natural_regeneration: true,
            show_advancement_messages: true,
            advance_time: true,
            sleep_percentage: 100,
        }
    }
}
#[cfg(test)]
#[test]
fn older_worlds_keep_defaults_for_missing_rules() {
    let rules: ServerRules = serde_json::from_str(r#"{"pvp":false}"#).unwrap();
    assert!(!rules.pvp);
    assert!(rules.water_source_conversion);
    assert!(!rules.lava_source_conversion);
    assert!(rules.natural_regeneration);
    assert!(rules.show_advancement_messages);
}

impl Difficulty {
    /// Hardcore always runs on Hard, including saves made before the
    /// difficulty was recorded consistently across dimensions.
    pub fn for_mode(self, mode: crate::progress::Mode) -> Self {
        if mode == crate::progress::Mode::Hardcore {
            Self::Hard
        } else {
            self
        }
    }
}

impl ServerRules {
    pub fn allows_monsters(self) -> bool {
        self.spawn_monsters && self.difficulty != Difficulty::Peaceful
    }
}
