//! Public cues for nearby observers. Keep health, inventory and notices private.
use super::{Activity, Feedback, Interaction, MEAL_TICKS, meal_ticks};
use serde::{Deserialize, Serialize};

/// Portable horn data, in instrument order. The final four come from
/// screaming goats. An observer receives the sound, never the held item.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[repr(u8)]
pub enum GoatHorn {
    Ponder,
    Sing,
    Seek,
    Feel,
    Admire,
    Call,
    Yearn,
    Dream,
}

impl GoatHorn {
    pub const ALL: [Self; 8] = [
        Self::Ponder,
        Self::Sing,
        Self::Seek,
        Self::Feel,
        Self::Admire,
        Self::Call,
        Self::Yearn,
        Self::Dream,
    ];

    pub fn from_stack(stack: super::Stack) -> Option<Self> {
        if stack.id != 704 || !stack.valid() {
            return None;
        }
        Self::ALL.get(stack.meta as usize).copied()
    }

    pub fn stack(self) -> super::Stack {
        super::Stack {
            meta: self as u64,
            ..super::Stack::one(704)
        }
    }
}

pub(super) type HornCooldown = UseCooldown<140>;
pub(super) type FruitCooldown = UseCooldown<20>;
pub(super) type WindCooldown = UseCooldown<10>;

/// A use delay belongs to the player and survives changing hotbar slots.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
#[serde(try_from = "u8")]
pub(super) struct UseCooldown<const TICKS: u8>(u8);

impl<const TICKS: u8> UseCooldown<TICKS> {
    pub(super) fn ready(&self) -> bool {
        self.0 == 0
    }

    pub(super) fn tick(&mut self) {
        self.0 = self.0.saturating_sub(1);
    }

    pub(super) fn start(&mut self) -> bool {
        if !self.ready() {
            return false;
        }
        self.0 = TICKS;
        true
    }
}

impl<const TICKS: u8> TryFrom<u8> for UseCooldown<TICKS> {
    type Error = &'static str;

    fn try_from(ticks: u8) -> Result<Self, Self::Error> {
        (ticks <= TICKS)
            .then_some(Self(ticks))
            .ok_or("Invalid item cooldown")
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ActionSound {
    Bite,
    Finish,
    Sip,
    Gulp,
    Feed,
    Bond,
    FillMilk,
    FillBowl,
    Brush,
    Shear,
    DrawWater,
    PourWater,
    ShieldBlock,
    ShieldBreak,
    GoatHorn(GoatHorn),
    FlintAndSteel,
    FireCharge,
    Rescue,
    Lunge,
    DrawLava,
    PourLava,
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
pub struct Gesture {
    /// Occupied pillow and foot in the viewer's dimension.
    pub bed: Option<(super::Cell, super::Cell)>,
    pub meal_tick: Option<u8>,
    pub sound: Option<(u64, ActionSound)>,
    /// A public burst carries no information about the surviving inventory.
    pub rescue: Option<u64>,
    #[serde(default)]
    pub swimming: bool,
}

impl Gesture {
    pub fn with_swim(mut self, swimming: bool) -> Self {
        self.swimming = swimming && self.bed.is_none();
        self
    }

    pub fn rescue_progress(self, now: u64) -> Option<f32> {
        let age = now.wrapping_sub(self.rescue?);
        (age < 40).then_some(age as f32 / 40.)
    }

    /// New action heard by this observer and its linear gain before volume settings.
    /// Each reply can span several ticks or repeat the previous snapshot.
    pub fn audible(self, previous: u64, now: u64, distance: f32) -> Option<(ActionSound, f32)> {
        let (tick, sound) = self
            .rescue
            .filter(|&at| previous < at && now.wrapping_sub(at) < rustcraft_voxel::SOUND_WINDOW)
            .map(|at| (at, ActionSound::Rescue))
            .or(self.sound)?;
        let range = if matches!(sound, ActionSound::GoatHorn(_)) {
            256.
        } else {
            16.
        };
        if previous < tick
            && tick <= now
            && now - tick < rustcraft_voxel::SOUND_WINDOW
            && distance.is_finite()
            && distance < range
        {
            Some((sound, 1. - distance.max(0.) / range))
        } else {
            None
        }
    }
}

impl Feedback {
    pub(super) fn sound(self) -> Option<ActionSound> {
        use Feedback::*;
        match self {
            Ate(354, _) => None,
            Ate(_, _) => Some(ActionSound::Finish),
            Drank | FinishedBottle => Some(ActionSound::Gulp),
            Fed | Healed | Grew | Taming => Some(ActionSound::Feed),
            Tamed | Born => Some(ActionSound::Bond),
            Milked => Some(ActionSound::FillMilk),
            StewReady => Some(ActionSound::FillBowl),
            Dyed => Some(ActionSound::Brush),
            Sheared => Some(ActionSound::Shear),
            DrewWater => Some(ActionSound::DrawWater),
            PouredWater => Some(ActionSound::PourWater),
            DrewLava => Some(ActionSound::DrawLava),
            PouredLava => Some(ActionSound::PourLava),
            _ => None,
        }
    }
}

impl Interaction {
    /// Suppress the default edit sound for actions with their own cue
    /// and for silent cake servings, only on the transaction tick.
    pub fn sounded_use(&self, now: u64) -> bool {
        use ActionSound::*;
        matches!(self.last_sound, Some((at, DrawWater | PourWater | DrawLava | PourLava | Brush | FireCharge | FlintAndSteel)) if at == now)
            || matches!(self.notice, Some((Feedback::Evaporated | Feedback::Ate(354, _), at)) if at == now)
    }

    pub fn gesture(&self, now: u64) -> Gesture {
        let mut gesture = Gesture {
            rescue: self.rescue.filter(|&at| now.wrapping_sub(at) < 40),
            ..Gesture::default()
        };
        if let Activity::Resting { head, foot, .. } = self.activity {
            gesture.bed = Some((head, foot));
        }
        if let Activity::Eating { started, item, .. } = self.activity {
            let duration = meal_ticks(item);
            let elapsed = now.saturating_sub(started).min(duration);
            gesture.meal_tick = Some((elapsed * MEAL_TICKS / duration) as u8);
            // Short servings have only one audible bite.
            let interval = super::activity::bite_interval(duration);
            if (interval..duration).contains(&elapsed) {
                let sound = if matches!(item, 335 | 373 | 620 | 677) {
                    ActionSound::Sip
                } else {
                    ActionSound::Bite
                };
                gesture.sound = Some((started + (elapsed / interval) * interval, sound));
            }
        }
        if let Some((tick, sound)) = self.last_sound
            && now.wrapping_sub(tick) < rustcraft_voxel::SOUND_WINDOW
            && gesture
                .sound
                .is_none_or(|(at, _)| now.wrapping_sub(tick) <= now.wrapping_sub(at))
        {
            gesture.sound = Some((tick, sound));
        }
        gesture
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        Stack,
        life::{Aim, Command, Explorer, Life},
    };
    use rustcraft_voxel::World;

    #[test]
    fn rescued_player_is_heard_once_and_seen_for_two_seconds() {
        let state = Interaction {
            rescue: Some(100),
            last_sound: Some((101, ActionSound::ShieldBreak)),
            ..Default::default()
        };
        let g = state.gesture(102);
        assert_eq!(g.audible(99, 102, 4.), Some((ActionSound::Rescue, 0.75)));
        assert_eq!(
            g.audible(100, 102, 4.),
            Some((ActionSound::ShieldBreak, 0.75))
        );
        assert_eq!(g.audible(102, 102, 4.), None);
        assert_eq!(g.audible(99, 102, 16.), None);
        assert_eq!(g.audible(99, 110, 0.), None);
        assert_eq!(g.rescue_progress(99), None);
        assert_eq!(g.rescue_progress(120), Some(0.5));
        assert_eq!(g.rescue_progress(140), None);
        assert_eq!(state.gesture(140).rescue, None);
    }

    #[test]
    fn successful_liquid_transfers_and_cake_replace_the_edit_sound_once() {
        use ActionSound::*;
        use rustcraft_voxel::Block::*;
        let mut world = World::new(47);
        let hit = [0, 116, -2];
        let next = [0, 116, -1];
        let aim = Aim {
            feet: [0.5, 116., 0.5],
            direction: [0., 0., -1.],
            slot: 0,
            hit: Some((hit, next)),
            can_place: true,
        };
        for (block, item, expected) in [
            (Water, 325, Some(DrawWater)),
            (Lava, 325, Some(DrawLava)),
            (FallingWater, 325, None),
            (FallingLava, 325, None),
            (Water, 374, Some(DrawWater)),
            (Stone, 326, Some(PourWater)),
            (Stone, 327, Some(PourLava)),
            (CauldronFull, 325, Some(DrawWater)),
            (CauldronOne, 325, None),
            (CauldronOne, 374, Some(DrawWater)),
            (Cauldron, 374, None),
            (Cauldron, 326, Some(PourWater)),
            (Cauldron, 327, Some(PourLava)),
            (LavaCauldron, 325, Some(DrawLava)),
            (CauldronOne, 373, Some(PourWater)),
            (CauldronFull, 373, None),
            (Cake, 4, None),
            (CakeOne, 4, None),
            (Stone, 4, None),
        ] {
            let mut life = Life {
                time: 71,
                ..Default::default()
            };
            let mut a = Explorer::default();
            a.vitals.food = 4;
            a.pack.items.belt[0] = Some(Stack::one(item));
            world.set(0, 116, -2, block);
            world.set(0, 116, -1, Air);
            life.act(&mut world, &mut a, aim, false, Some(Command::Use));
            assert_eq!(
                a.interaction.gesture(71).sound,
                expected.map(|sound| (71, sound)),
                "{block:?} held {item}"
            );
            assert_eq!(
                a.interaction.sounded_use(71),
                expected.is_some() || block.cake_slices().is_some()
            );
            assert!(!a.interaction.sounded_use(72));
            assert_eq!(
                a.interaction.gesture(78).sound,
                expected.map(|sound| (71, sound))
            );
            assert!(a.interaction.gesture(79).sound.is_none());
        }
    }

    #[test]
    fn creative_glass_records_each_fill_but_keeps_at_most_one_sample() {
        let mut world = World::new(47);
        world.set(0, 116, -2, rustcraft_voxel::Block::Water);
        for full in [false, true] {
            let mut actor = Explorer {
                mode: crate::progress::Mode::Creative,
                ..Default::default()
            };
            if full {
                actor.pack.items.belt.fill(Some(Stack::one(4)));
                actor.pack.items.bag.fill(Some(Stack::one(4)));
            }
            actor.pack.items.belt[0] = Some(Stack::one(374));
            let mut life = Life::default();
            for tick in 1..=2 {
                life.time = tick;
                life.act(
                    &mut world,
                    &mut actor,
                    Aim {
                        feet: [0.5, 116., 0.5],
                        direction: [0., 0., -1.],
                        slot: 0,
                        hit: Some(([0, 116, -2], [0, 116, -1])),
                        can_place: true,
                    },
                    false,
                    Some(Command::Use),
                );
                // The water interaction succeeds even if the Creative
                // inventory already holds a sample or has no free slot.
                assert!(actor.interaction.sounded_use(tick));
                assert_eq!(
                    actor.journal.used.get(&374).copied().map(u64::from),
                    Some(tick)
                );
                assert_eq!(actor.pack.items.belt[0], Some(Stack::one(374)));
                assert_eq!(
                    actor
                        .pack
                        .items
                        .belt
                        .iter()
                        .chain(&actor.pack.items.bag)
                        .flatten()
                        .filter(|s| s.id == 373)
                        .map(|s| usize::from(s.count))
                        .sum::<usize>(),
                    usize::from(!full)
                );
                assert!(life.entities.is_empty());
            }
        }
    }

    #[test]
    fn picking_up_another_chicken_preserves_the_current_bite() {
        let mut explorer = Explorer::default();
        let mut life = Life::default();
        let mut w = World::new(977);
        let aim = Aim {
            feet: [0.5, 115., 0.5],
            direction: [0., 0., 1.],
            slot: 0,
            hit: None,
            can_place: false,
        };
        explorer.vitals.food = 3;
        explorer.pack.items.belt[0] = Some(Stack::one(366));
        let mut finishes = Vec::new();
        for tick in 0..=40 {
            life.time = tick;
            if tick == 10 {
                assert_eq!(explorer.pack.items.insert(Stack::one(366)), None);
                assert_eq!(explorer.pack.items.belt[0].unwrap().count, 2);
            }
            let command = match tick {
                0 => Some(Command::Use),
                32 => Some(Command::EndMeal),
                _ => None,
            };
            life.act(&mut w, &mut explorer, aim, false, command);
            if explorer.interaction.gesture(tick).sound == Some((tick, ActionSound::Finish)) {
                finishes.push(tick);
            }
        }
        assert_eq!(finishes, [32]);
        assert_eq!(explorer.vitals.food, 9);
        assert_eq!(explorer.pack.items.belt[0], Some(Stack::one(366)));
    }

    #[test]
    fn stop_before_the_last_tick_has_no_finish_and_two_meals_have_distinct_cues() {
        for (id, release, expected) in [
            (366, 7, 0),
            (366, 31, 3),
            (366, 32, 4),
            (335, 32, 4),
            (366, 64, 8),
        ] {
            let mut explorer = Explorer::default();
            let mut life = Life::default();
            let mut w = World::new(43);
            let aim = Aim {
                feet: [0.5, 114., 0.5],
                direction: [0., 0., 1.],
                slot: 0,
                hit: None,
                can_place: false,
            };
            explorer.vitals.food = 0;
            explorer.pack.items.belt[0] = Some(Stack {
                count: if id == 335 { 1 } else { 2 },
                ..Stack::one(id)
            });
            let mut sounds = Vec::new();
            for tick in 0..=72 {
                life.time = tick;
                let command = if tick == 0 {
                    Some(Command::Use)
                } else {
                    (tick == release).then_some(Command::EndMeal)
                };
                life.act(&mut w, &mut explorer, aim, false, command);
                if let Some((at, sound)) = explorer.interaction.gesture(tick).sound
                    && at == tick
                {
                    let milk = id == 335;
                    let end = tick % MEAL_TICKS == 0;
                    assert_eq!(
                        sound,
                        match (milk, end) {
                            (true, true) => ActionSound::Gulp,
                            (true, false) => ActionSound::Sip,
                            (false, true) => ActionSound::Finish,
                            (false, false) => ActionSound::Bite,
                        }
                    );
                    sounds.push(tick);
                }
            }
            assert_eq!(sounds, (1..=expected).map(|i| 8 * i).collect::<Vec<_>>());
        }
    }
}
