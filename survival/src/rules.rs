use crate::Difficulty;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ServerRules {
    pub difficulty: Difficulty,
    pub spawn_animals: bool,
    pub spawn_monsters: bool,
    pub pvp: bool,
    pub natural_regeneration: bool,
    pub advance_time: bool,
    pub sleep_percentage: u8,
}
impl Default for ServerRules {
    fn default() -> Self {
        Self {
            difficulty: Difficulty::Normal,
            spawn_animals: true,
            spawn_monsters: true,
            pvp: true,
            natural_regeneration: true,
            advance_time: true,
            sleep_percentage: 100,
        }
    }
}
#[cfg(test)]
#[test]
fn older_worlds_keep_food_recovery_enabled() {
    let rules: ServerRules = serde_json::from_str(r#"{"pvp":false}"#).unwrap();
    assert!(!rules.pvp);
    assert!(rules.natural_regeneration);
}

impl ServerRules {
    pub fn allows_monsters(self) -> bool {
        self.spawn_monsters && self.difficulty != Difficulty::Peaceful
    }
}
