use crate::Difficulty;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ServerRules {
    pub difficulty: Difficulty,
    pub spawn_animals: bool,
    pub spawn_monsters: bool,
    pub pvp: bool,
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
            advance_time: true,
            sleep_percentage: 100,
        }
    }
}
impl ServerRules {
    pub fn allows_monsters(self) -> bool {
        self.spawn_monsters && self.difficulty != Difficulty::Peaceful
    }
}
