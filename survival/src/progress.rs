use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Default, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub enum Mode {
    #[default]
    Survival,
    Creative,
    Hardcore,
}

mod adjustments;
pub(crate) mod checklists;
mod goals;
pub use goals::{AchievementKind, GOALS, Goal};

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Progress {
    // The first 31 bits are part of the original player save. The additional
    // words use the append-only journal order, including on 32-bit clients.
    earned: u32,
    #[serde(default)]
    learned: std::collections::BTreeSet<u32>,
    #[serde(default)]
    additional: [u64; 2],
    // Partial checklists retain their named goal across a save. A single
    // criterion can never advance a list twice, even across reconnects.
    #[serde(default)]
    checklists: BTreeMap<Goal, u64>,
    // Missing only in journals from before event-based inventory tracking.
    // Never infer a player slot from a new recipe output on the cursor.
    #[serde(
        default = "legacy_craft_log",
        with = "rustcraft_voxel::player::checkpoint"
    )]
    legacy_crafts: bool,
    // Uses also count feeding animals, planting and filling composters.
    // Old saves without consumption receipts start with an empty checklist.
    #[serde(default)]
    diet: u64,
    pub ticks: u64,
    pub jumps: u64,
    pub deaths: u32,
    pub kills: u32,
    pub travel_cm: u64,
    pub mined: BTreeMap<u16, u32>,
    pub made: BTreeMap<u16, u32>,
    pub used: BTreeMap<u16, u32>,
    #[serde(default)]
    adjustments: Option<Box<adjustments::Adjustments>>,
}

// Each food has a permanent bit. Different servings of the same stew count
// once. Append new entries only, as reordering would change saved progress.
const DIET: [u16; 40] = [
    199, 260, 282, 297, 319, 320, 322, 349, 350, 357, 360, 363, 364, 365, 366, 367, 375, 411, 412,
    413, 423, 424, 515, 516, 517, 518, 584, 585, 620, 650, 656, 657, 659, 660, 661, 682, 685, 686,
    701, 720,
];

const LEGACY: usize = 31;
const _: () = assert!(GOALS.len() <= LEGACY + 128);

fn legacy_craft_log() -> bool {
    true
}

// Goals for taking a recipe result, even onto the cursor. The workbench,
// stone pick and diamond are inventory goals. A slot change handles those,
// or item_receipt when recovering the output counters of an older save.
const CRAFTED: &[(u16, Goal)] = &[
    (270, Goal::Pick),
    (61, Goal::Furnace),
    (290, Goal::Hoe),
    (297, Goal::Bread),
    (354, Goal::Cake),
    (268, Goal::Sword),
    (116, Goal::Table),
    (47, Goal::Library),
];

fn required_mask(goal: Goal) -> u64 {
    u64::MAX >> (64 - goal.required())
}

/// Cheap snapshot for client notifications, independent of statistics.
#[derive(Clone, Copy, Default, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub struct Completed {
    earned: u32,
    additional: [u64; 2],
    revision: u64,
}

impl Completed {
    fn set(&mut self, goal: Goal, completed: bool) {
        if self.has(goal) != completed {
            let bit = goal as usize;
            if bit < LEGACY {
                self.earned ^= 1 << bit;
            } else {
                self.additional[(bit - LEGACY) / 64] ^= 1 << ((bit - LEGACY) % 64);
            }
        }
    }

    /// Follow journal order for a batch of completions in one snapshot.
    pub fn since(self, previous: Self) -> impl Iterator<Item = Goal> {
        GOALS
            .iter()
            .copied()
            .filter(move |&g| self.has(g) && !previous.has(g))
    }

    /// A delayed snapshot in the same session cannot undo a notification.
    pub fn union(self, other: Self) -> Self {
        Self {
            earned: self.earned | other.earned,
            additional: std::array::from_fn(|i| self.additional[i] | other.additional[i]),
            revision: self.revision.max(other.revision),
        }
    }

    pub(crate) fn without(self, other: Self) -> Self {
        Self {
            earned: self.earned & !other.earned,
            additional: std::array::from_fn(|i| self.additional[i] & !other.additional[i]),
            revision: self.revision,
        }
    }

    pub fn has(&self, goal: Goal) -> bool {
        let bit = goal as usize;
        if bit < LEGACY {
            self.earned & (1 << bit) != 0
        } else {
            self.additional[(bit - LEGACY) / 64] & (1 << ((bit - LEGACY) % 64)) != 0
        }
    }
}

impl Progress {
    pub fn knows(&self, key: crate::RecipeKey) -> bool {
        self.learned.contains(&key.lesson())
    }

    pub fn learned_recipes(&self) -> usize {
        self.learned.len()
    }

    pub(crate) fn study(&mut self, lessons: [Option<crate::RecipeKey>; 2]) {
        if lessons[0].is_some() {
            self.learned
                .extend(lessons.into_iter().flatten().map(crate::RecipeKey::lesson));
            self.use_item(846);
        }
    }

    pub fn diet_count(&self) -> (u32, usize) {
        (
            (self.diet & ((1 << DIET.len()) - 1)).count_ones(),
            DIET.len(),
        )
    }

    pub fn missing_foods(&self) -> impl Iterator<Item = u16> + '_ {
        DIET.iter()
            .enumerate()
            .filter_map(|(bit, &id)| (self.diet & (1 << bit) == 0).then_some(id))
    }

    pub(crate) fn consumed(&mut self, id: u16) -> bool {
        self.award(Goal::Eat);
        DIET.iter()
            .position(|&food| food == id)
            .is_some_and(|index| self.criterion(Goal::Diet, index as u8))
    }

    /// Original achievements word, retained for older callers. Use has()
    /// to query an individual achievement anywhere in the journal.
    pub fn bits(&self) -> u32 {
        self.earned
    }

    pub fn completed(&self) -> Completed {
        Completed {
            earned: self.earned,
            additional: self.additional,
            revision: self.adjustments.as_ref().map_or(0, |a| a.revision),
        }
    }

    pub fn has(&self, goal: Goal) -> bool {
        self.completed().has(goal)
    }

    pub fn award(&mut self, goal: Goal) -> bool {
        if self.has(goal) {
            return false;
        }
        self.set_completion(goal, true);
        true
    }

    fn set_completion(&mut self, goal: Goal, completed: bool) {
        let mut bits = self.completed();
        bits.set(goal, completed);
        self.earned = bits.earned;
        self.additional = bits.additional;
    }

    fn remaining_mask(&self, goal: Goal) -> u64 {
        if self.has(goal) {
            return 0;
        }
        let seen = if goal == Goal::Diet {
            self.diet
        } else {
            self.checklists.get(&goal).copied().unwrap_or_default()
        };
        required_mask(goal) & !seen
    }

    pub fn count(&self, goal: Goal) -> u32 {
        u32::from(goal.required()) - self.remaining_mask(goal).count_ones()
    }

    pub(crate) fn criterion(&mut self, goal: Goal, index: u8) -> bool {
        if self.has(goal) || index >= goal.required() {
            return false;
        }
        if goal.required() == 1 {
            return self.award(goal);
        }
        let mask = if goal == Goal::Diet {
            &mut self.diet
        } else {
            self.checklists.entry(goal).or_default()
        };
        *mask |= 1 << index;
        let required = required_mask(goal);
        *mask & required == required && self.award(goal)
    }

    /// Record a committed use, including when the player keeps the item.
    /// A terrain edit alone is insufficient evidence of an item use.
    pub(crate) fn use_item(&mut self, id: u16) -> u32 {
        let count = self.used.entry(id).or_default();
        *count = count.saturating_add(1);
        *count
    }
    /// A confirmed pickup into the player's inventory.
    pub fn picked_up(&mut self, id: u16) {
        let g = match id {
            17 | 151..=153 => Goal::Wood,
            58 => Goal::Bench,
            264 => Goal::Diamonds,
            274 => Goal::BetterPick,
            334 => Goal::Leather,
            369 => Goal::Rod,
            _ => return,
        };
        self.award(g);
    }
    /// Only compare a shared source across a transfer to private storage.
    /// A swap can replace the source entirely, even with a different log.
    pub(crate) fn withdrawn(&mut self, before: Option<crate::Stack>, after: Option<crate::Stack>) {
        if let Some(stack) = before
            // Logs and leather can be collected directly onto a cursor.
            // Inventory goals wait for an actual player slot.
            && matches!(stack.id, 17 | 151..=153 | 334)
            && stack.count > after.filter(|s| s.matches(stack)).map_or(0, |s| s.count)
        {
            self.picked_up(stack.id);
        }
    }
    /// Taking a recipe proves its ingredients, even with the result still
    /// on the cursor. The inventory listener handles the eventual receipt.
    pub(crate) fn crafted_stack(&mut self, output: crate::Stack) {
        self.recipe_output(output.id, output.count);
        if output.count > 0
            && output
                .pot_sides()
                .is_some_and(|sides| !sides.contains(&336))
        {
            self.award(Goal::SherdPot);
        }
    }

    /// A completed recipe delivered directly into the player's inventory.
    pub fn crafted(&mut self, id: u16, count: u8) {
        if count > 0 {
            self.picked_up(id);
        }
        self.recipe_output(id, count);
    }

    fn recipe_output(&mut self, id: u16, count: u8) {
        if count == 0 {
            return;
        }
        self.record_output(id, count);
        if let Some(&(_, goal)) = CRAFTED.iter().find(|&&(item, _)| item == id) {
            self.award(goal);
        }
    }

    /// Workshop operations such as repairing a pick still contribute to
    /// the output statistic without proving that the player crafted a pick.
    pub(crate) fn record_output(&mut self, id: u16, count: u8) {
        let made = self.made.entry(id).or_default();
        *made = made.saturating_add(u32::from(count));
    }

    pub(crate) fn recover_crafts(&mut self) -> Option<&BTreeMap<u16, u32>> {
        if !std::mem::take(&mut self.legacy_crafts) {
            return None;
        }
        for &(id, goal) in CRAFTED {
            if self.can_recover(goal) && self.made.get(&id).is_some_and(|&count| count > 0) {
                self.award(goal);
            }
        }
        Some(&self.made)
    }
    pub fn smelted(&mut self, id: u16) {
        match id {
            265 => {
                self.award(Goal::Iron);
            }
            350 | crate::fish::COOKED_SALMON => {
                self.award(Goal::Fish);
            }
            _ => {}
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn tree_matches_all_registered_goal_keys_positions_and_prerequisites() {
        let rows = include_str!("../../docs/v1/reference/achievements.csv")
            .lines()
            .skip(1);
        let n = rows.clone().count();
        assert_eq!(n, 27);
        assert_eq!(
            &GOALS[n..LEGACY],
            &[Goal::LocalBrewery, Goal::Eat, Goal::Sow, Goal::Diet]
        );
        assert_eq!(Goal::LocalBrewery as usize, n);
        for (goal, original, path) in [
            (Goal::LocalBrewery, None, Some(Goal::Rod)),
            (Goal::Eat, None, None),
            (Goal::Sow, None, Some(Goal::Eat)),
            (Goal::Diet, Some(Goal::Eat), Some(Goal::Sow)),
        ] {
            assert_eq!(goal.parent(), original);
            assert_eq!(goal.path_parent(), path);
        }
        for (row, goal) in rows.zip(GOALS) {
            let c = row.split(',').collect::<Vec<_>>();
            assert_eq!(goal.key(), c[0]);
            assert_eq!(goal.parent().map_or("", Goal::key), c[1]);
            assert_eq!(goal.cell(), (c[2].parse().unwrap(), c[3].parse().unwrap()));
        }
    }
    #[test]
    fn early_events_count_once_without_granting_their_parents() {
        let mut p = Progress::default();
        p.picked_up(264);
        p.picked_up(369);
        assert!(p.has(Goal::Diamonds));
        assert!(p.has(Goal::Rod));
        assert!(!p.has(Goal::Iron));
        assert!(!p.has(Goal::Nether));
        p.smelted(265);
        assert!(p.has(Goal::Iron));
        assert!(!p.has(Goal::Furnace));
        p.picked_up(17);
        assert!(p.has(Goal::Wood));
        assert!(!p.has(Goal::Pack));
        assert!(p.award(Goal::Pack));
        assert!(!p.award(Goal::Wood));
        p.crafted(58, 1);
        assert!(p.has(Goal::Bench));
        assert!(!p.award(Goal::Bench));
    }

    #[test]
    fn old_journal_keeps_its_original_bits_and_foods() {
        let old = r#"{"earned":1073741829,"diet":5,"ticks":42,"jumps":0,"deaths":1,
                        "kills":0,"travel_cm":0,"mined":{},"made":{"58":4},"used":{}}"#;
        let mut p: Progress = serde_json::from_str(old).unwrap();
        assert_eq!(p.diet_count(), (2, 40));
        assert_eq!(p.made[&58], 4);
        for &g in GOALS {
            assert_eq!(p.has(g), matches!(g, Goal::Pack | Goal::Bench | Goal::Diet));
        }
        for &g in &GOALS[LEGACY..] {
            assert!(p.award(g));
        }
        assert_eq!(p.bits(), 1_073_741_829);
        let p: Progress = serde_json::from_slice(&serde_json::to_vec(&p).unwrap()).unwrap();
        assert!(GOALS[LEGACY..].iter().all(|&g| p.has(g)));
        assert!(!p.has(Goal::Wood));
    }

    #[test]
    fn checklists_are_distinct_persistent_and_only_complete_once() {
        for &g in GOALS {
            let mut p = Progress::default();
            assert!((1..=64).contains(&g.required()));
            assert!(!p.criterion(g, g.required()));
            for i in (0..g.required()).rev() {
                assert_eq!(p.criterion(g, i), i == 0, "{g:?} {i}");
                assert!(!p.criterion(g, i));
                p = serde_json::from_slice(&serde_json::to_vec(&p).unwrap()).unwrap();
                assert_eq!(p.has(g), i == 0, "{g:?} {i}");
                assert_eq!(p.count(g), u32::from(g.required() - i));
                assert!(GOALS.iter().all(|&other| other == g || !p.has(other)));
            }
        }
    }

    #[test]
    fn zero_output_and_full_counters_are_safe() {
        let mut p = Progress::default();
        p.crafted(58, 0);
        assert!(p.made.is_empty());
        assert!(!p.has(Goal::Bench));
        p.made.insert(58, u32::MAX);
        p.crafted(58, 1);
        assert_eq!(p.made[&58], u32::MAX);
        assert!(p.has(Goal::Bench));
    }
}
