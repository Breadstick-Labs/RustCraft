//! A courtship is complete only when it produces offspring or a clutch.
//! Record the result, including a mule born to a donkey and a horse.
use super::{Explorer, Goal, Pending};
use crate::life::Creature;

use crate::progress::checklists::ANIMALS;

impl Pending {
    pub(in crate::life) fn bred(&mut self, owner: u64, kind: Creature) {
        if kind == Creature::Villager {
            return;
        }
        self.award(owner, Goal::Breed);
        if let Some(i) = ANIMALS.iter().position(|&animal| animal == kind) {
            self.criterion(owner, Goal::BreedAll, i as u8);
        }
    }
}

impl Explorer {
    pub(in crate::life) fn tamed(&mut self, kind: Creature, coat: u8) {
        self.achieve(Goal::Tame);
        match kind {
            Creature::Cat => self.criterion(Goal::CatCatalogue, coat),
            Creature::Wolf => self.criterion(Goal::WolfPack, coat),
            _ => return,
        };
    }

    pub(in crate::life) fn traded(&mut self, height: f32) {
        self.achieve(Goal::Trade);
        if height >= 319. {
            self.achieve(Goal::HighTrade);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saved_pair_results_accumulate_once_for_each_feeder() {
        let mut progress = Pending::default();
        let mut player = Explorer {
            owner: 1,
            ..Default::default()
        };
        let mut visitor = Explorer {
            owner: 2,
            ..Default::default()
        };
        progress.bred(1, Creature::Villager);
        progress.deliver(&mut player);
        assert!(!player.journal.has(Goal::Breed));
        for (i, &kind) in ANIMALS.iter().enumerate() {
            progress.bred(1, kind);
            progress.bred(1, kind);
            progress.bred(2, Creature::Pig);
            progress = serde_json::from_slice(&serde_json::to_vec(&progress).unwrap()).unwrap();
            progress.deliver(&mut visitor);
            progress.deliver(&mut player);
            assert!(player.journal.has(Goal::Breed));
            assert_eq!(player.journal.count(Goal::BreedAll), i as u32 + 1);
            assert_eq!(visitor.journal.count(Goal::BreedAll), 1);
            player
                .gear
                .assert_xp(if i + 1 == ANIMALS.len() { 100 } else { 0 });
            visitor.gear.assert_xp(0);
        }
        assert!(player.journal.has(Goal::BreedAll));
        assert!(!visitor.journal.has(Goal::BreedAll));
    }
}
