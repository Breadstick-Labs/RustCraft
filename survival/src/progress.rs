use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Default, Debug, Eq, PartialEq, Serialize, Deserialize)]
pub enum Mode {
    #[default]
    Survival,
    Creative,
    Hardcore,
}

macro_rules! goals{
    ($( $variant:ident, $key:literal, $name:literal, $parent:expr, ($x:literal,$y:literal); )+) => {
        #[derive(Clone,Copy,Debug,Eq,PartialEq)]
        #[repr(u8)]
        pub enum Goal { $($variant,)+ }
        pub const GOALS:&[Goal]=&[$(Goal::$variant,)+];
        impl Goal {
            pub fn key(self)->&'static str { match self {$(Self::$variant=>$key,)+} }
            pub fn title(self)->&'static str { match self {$(Self::$variant=>$name,)+} }
            pub fn parent(self)->Option<Self>{ match self {$(Self::$variant=>$parent,)+} }
            pub fn cell(self)->(i8,i8){match self {$(Self::$variant=>($x,$y),)+} }
        }
    };
}
goals! {
    Pack,"openInventory","Open your pack",None,(0,0);
    Wood,"mineWood","Collect a log",Some(Self::Pack),(2,1);
    Bench,"buildWorkBench","Craft a workbench",Some(Self::Wood),(4,-1);
    Pick,"buildPickaxe","Make a wooden pick",Some(Self::Bench),(4,2);
    Furnace,"buildFurnace","Build a furnace",Some(Self::Pick),(3,4);
    Iron,"acquireIron","Smelt iron",Some(Self::Furnace),(1,4);
    Hoe,"buildHoe","Make a wooden hoe",Some(Self::Bench),(2,-3);
    Bread,"makeBread","Bake bread",Some(Self::Hoe),(-1,-3);
    Cake,"bakeCake","Make a cake",Some(Self::Hoe),(0,-5);
    BetterPick,"buildBetterPickaxe","Upgrade to stone",Some(Self::Pick),(6,2);
    Fish,"cookFish","Cook a fish",Some(Self::Furnace),(2,6);
    Rail,"onARail","Ride one kilometre",Some(Self::Iron),(2,3);
    Sword,"buildSword","Make a wooden sword",Some(Self::Bench),(6,-1);
    Enemy,"killEnemy","Defeat a monster",Some(Self::Sword),(8,-1);
    Leather,"killCow","Collect leather",Some(Self::Sword),(7,-3);
    Pig,"flyPig","Ride a falling pig",Some(Self::Leather),(8,-4);
    Snipe,"snipeSkeleton","Shoot a skeleton from 50 metres",Some(Self::Enemy),(7,0);
    Diamonds,"diamonds","Recover a diamond",Some(Self::Iron),(-1,5);
    Nether,"portal","Enter the Nether",Some(Self::Diamonds),(-1,7);
    ReturnFire,"ghast","Deflect a ghast fireball for a kill",Some(Self::Nether),(-4,8);
    Rod,"blazeRod","Collect a blaze rod",Some(Self::Nether),(0,9);
    Potion,"potion","Brew a potion",Some(Self::Rod),(2,8);
    End,"theEnd","Enter the End",Some(Self::Rod),(3,10);
    Dragon,"theEnd2","Complete the End",Some(Self::End),(4,13);
    Table,"enchantments","Craft an enchanting table",Some(Self::Diamonds),(-4,4);
    HeavyHit,"overkill","Deal nine hearts in one hit",Some(Self::Table),(-4,1);
    Library,"bookcase","Craft a bookshelf",Some(Self::Table),(-3,6);
    LocalBrewery,"localBrewery","Local Brewery",None,(4,8);
    Eat,"consumeItem","Finish a meal or drink",None,(-3,-3);
    Sow,"plantSeed","Plant a crop from seed",None,(-3,-5);
    Diet,"balancedDiet","A Balanced Diet",Some(Self::Eat),(-5,-3);
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Progress {
    earned: u32,
    #[serde(default)]
    learned: std::collections::BTreeSet<u32>,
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
}

// Each food has a permanent bit. Different servings of the same stew count
// once. Append new entries only, as reordering would change saved progress.
const DIET: [u16; 40] = [
    199, 260, 282, 297, 319, 320, 322, 349, 350, 357, 360, 363, 364, 365, 366, 367, 375, 411, 412,
    413, 423, 424, 515, 516, 517, 518, 584, 585, 620, 650, 656, 657, 659, 660, 661, 682, 685, 686,
    701, 720,
];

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

    /// Return true only on the first completion, for the experience award.
    pub(crate) fn consumed(&mut self, id: u16) -> bool {
        self.award(Goal::Eat);
        let Some(index) = DIET.iter().position(|&food| food == id) else {
            return false;
        };
        self.diet |= 1 << index;
        let complete = self.missing_foods().next().is_none();
        complete && self.award(Goal::Diet)
    }

    pub fn bits(&self) -> u32 {
        self.earned
    }
    pub fn has(&self, g: Goal) -> bool {
        self.earned & (1 << g as u8) != 0
    }
    pub fn award(&mut self, g: Goal) -> bool {
        if self.has(g) || g.parent().is_some_and(|parent| !self.has(parent)) {
            return false;
        }
        self.earned |= 1 << g as u8;
        true
    }
    /// Record a committed use, including when the player keeps the item.
    /// A terrain edit alone is insufficient evidence of an item use.
    pub(crate) fn use_item(&mut self, id: u16) -> u32 {
        let count = self.used.entry(id).or_default();
        *count = count.saturating_add(1);
        *count
    }
    pub fn picked_up(&mut self, id: u16) {
        let g = match id {
            17 => Goal::Wood,
            264 => Goal::Diamonds,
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
            && stack.count > after.filter(|s| s.matches(stack)).map_or(0, |s| s.count)
        {
            self.picked_up(stack.id);
        }
    }
    pub fn crafted(&mut self, id: u16, count: u8) {
        // Unpacking a diamond block recovers its contents on commit.
        if id == 264 && count > 0 {
            self.picked_up(id);
        }
        *self.made.entry(id).or_default() += u32::from(count);
        let g = match id {
            58 => Goal::Bench,
            270 => Goal::Pick,
            61 => Goal::Furnace,
            290 => Goal::Hoe,
            297 => Goal::Bread,
            354 => Goal::Cake,
            274 => Goal::BetterPick,
            268 => Goal::Sword,
            116 => Goal::Table,
            47 => Goal::Library,
            _ => return,
        };
        self.award(g);
    }
    pub fn smelted(&mut self, id: u16) {
        match id {
            265 => {
                self.award(Goal::Iron);
            }
            350 => {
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
            &GOALS[n..],
            &[Goal::LocalBrewery, Goal::Eat, Goal::Sow, Goal::Diet]
        );
        assert_eq!(Goal::LocalBrewery as usize, n);
        for (row, goal) in rows.zip(GOALS) {
            let c = row.split(',').collect::<Vec<_>>();
            assert_eq!(goal.key(), c[0]);
            assert_eq!(goal.parent().map_or("", Goal::key), c[1]);
            assert_eq!(goal.cell(), (c[2].parse().unwrap(), c[3].parse().unwrap()));
        }
    }
    #[test]
    fn early_events_need_to_be_repeated_after_the_prerequisite() {
        let mut p = Progress::default();
        p.picked_up(17);
        assert!(!p.has(Goal::Wood));
        assert!(p.award(Goal::Pack));
        p.picked_up(17);
        p.crafted(58, 1);
        assert!(p.has(Goal::Bench));
        assert!(!p.award(Goal::Bench));
    }
}
