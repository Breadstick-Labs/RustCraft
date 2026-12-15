//! Public cues for nearby observers. Keep health, inventory and notices private.
use super::{Activity, Feedback, Interaction, MEAL_TICKS};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum ActionSound {
    Bite,
    Finish,
    Sip,
    Gulp,
    Feed,
    Bond,
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
pub struct Gesture {
    /// Occupied pillow and foot in the viewer's dimension.
    pub bed: Option<(super::Cell, super::Cell)>,
    pub meal_tick: Option<u8>,
    pub sound: Option<(u64, ActionSound)>,
}

impl Interaction {
    pub fn gesture(&self, now: u64) -> Gesture {
        let mut gesture = Gesture::default();
        if let Activity::Resting { head, foot, .. } = self.activity {
            gesture.bed = Some((head, foot));
        }
        if let Activity::Eating { started, item, .. } = self.activity {
            let elapsed = now.saturating_sub(started).min(MEAL_TICKS);
            gesture.meal_tick = Some(elapsed as u8);
            // Align with the three peaks of the hand lift. Leave the first
            // eight ticks quiet so a cancelled tap never sounds like a bite.
            if (8..MEAL_TICKS).contains(&elapsed) {
                let sound = if item == 335 {
                    ActionSound::Sip
                } else {
                    ActionSound::Bite
                };
                gesture.sound = Some((started + (elapsed / 8) * 8, sound));
            }
        }
        if let Some((feedback, tick)) = self.notice
            && now.wrapping_sub(tick) < 5
        {
            use Feedback::*;
            let sound = match feedback {
                Ate(_, _) => Some(ActionSound::Finish),
                Drank => Some(ActionSound::Gulp),
                Fed | Healed | Grew | Taming => Some(ActionSound::Feed),
                Tamed | Born => Some(ActionSound::Bond),
                _ => None,
            };
            if let Some(sound) = sound {
                gesture.sound = Some((tick, sound));
            }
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
