//! A local recipe click and an accepted cut have different cues. Derive
//! completion from the owner's committed inventory and crafting journal.
//! No input prediction, UI repaint or transient sound flags in the save.
use super::{Audio, Cue};
use rustcraft_survival::{
    Stack,
    life::{Cell, DAY, Entity, Explorer, Station, villagers::Profession},
    stonecutting::choices,
};
use rustcraft_voxel::{SOUND_WINDOW, World};
use std::{collections::HashMap, f32::consts::TAU};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Saw {
    Select,
    Result,
    Work,
}

pub(crate) struct Order {
    site: Cell,
    input: Stack,
    made: u64,
}

impl Order {
    pub(crate) fn active(a: &Explorer) -> Option<Self> {
        let Station::Stonecutter(site) = a.station else {
            return None;
        };
        let input = a.pack.grid.slots[0]?;
        Some(Self {
            site,
            input,
            made: Self::count(a, input),
        })
    }

    fn count(a: &Explorer, input: Stack) -> u64 {
        // This is only an increasing marker. Multiple finishes of the same
        // output may share a journal entry.
        choices(input)
            .filter_map(|s| a.journal.made.get(&s.id))
            .map(|&n| u64::from(n))
            .sum()
    }

    fn completed(self, a: &Explorer) -> bool {
        a.station == Station::Stonecutter(self.site)
            && a.pack.grid.slots[0].is_none_or(|s| {
                s.id == self.input.id && s.meta == self.input.meta && s.count < self.input.count
            })
            && Self::count(a, self.input) > self.made
    }
}

#[derive(Default)]
pub(super) struct Masons {
    last: Option<u64>,
    ready: HashMap<u64, (u64, bool)>,
}

// Assignment and restocking both require a nearby job site. Only
// inspect loaded cells when a resident actually enters working state.
fn at_saw(world: &World, feet: [f32; 3]) -> bool {
    let [x, y, z] = feet.map(|i| i.floor() as i32);
    let eye = glam::Vec3::from(feet) + glam::Vec3::Y;
    for i in x - 2..=x + 2 {
        for j in y - 1..=y + 2 {
            for k in z - 2..=z + 2 {
                let p = [i, j, k];
                if world.loaded_block(p).is_some_and(|b| b.launch_id() == 149)
                    && eye.distance_squared(glam::Vec3::from(p.map(|n| n as f32 + 0.5))) <= 4.
                {
                    return true;
                }
            }
        }
    }
    false
}

impl Audio {
    pub fn cutter_selection(&mut self, gain: f32) {
        self.play(Cue::Saw(Saw::Select), gain);
    }
    pub fn cutter_result(&mut self, order: Order, actor: &Explorer, gain: f32) {
        if order.completed(actor) {
            self.play(Cue::Saw(Saw::Result), gain);
        }
    }
    pub fn reset_masons(&mut self) {
        self.masons = Masons::default();
    }
    pub fn mason_work(
        &mut self,
        entities: &[Entity],
        world: &World,
        tick: u64,
        time: u64,
        feet: [f32; 3],
        volume: f32,
    ) {
        if self.masons.last.is_some_and(|last| tick <= last) {
            return;
        }
        if self
            .masons
            .last
            .replace(tick)
            .is_none_or(|last| tick - last > SOUND_WINDOW)
            || !volume.is_finite()
            || volume <= 0.
        {
            self.masons.ready.clear();
        }
        if !volume.is_finite() || volume <= 0. {
            return;
        }
        let mut gain = 0_f32;
        for e in entities.iter().take(512) {
            let Some(outfit) = e.villager() else {
                continue;
            };
            if e.health == 0 {
                continue;
            }
            let distance = glam::Vec3::from(e.at).distance(feet.into());
            if !distance.is_finite() || distance >= 16. {
                continue;
            }
            let available = outfit.profession == Profession::Mason && !e.sold_out();
            let prior = self.masons.ready.insert(e.id, (tick, available));
            if available
                && matches!(prior, Some((_, false)))
                && (2000..9000).contains(&(time % DAY))
                && at_saw(world, e.at)
            {
                gain = gain.max(1. - distance / 16.);
            }
        }
        self.masons.ready.retain(|_, state| state.0 == tick);
        if gain > 0. {
            self.play(Cue::Saw(Saw::Work), volume * gain);
        }
    }
}

/// A short spring detent, a decelerating toothed wheel and two
/// chisel strikes. All three share the bench's resonant metal plate.
pub(super) fn render(cue: Saw, gain: f32, variant: u32) -> Vec<f32> {
    let (duration, body, chip) = match cue {
        Saw::Select => (0.105, 1280., 0.13),
        Saw::Result => (0.39, 461., 0.20),
        Saw::Work => (0.52, 682., 0.17),
    };
    let mut state = variant.wrapping_mul(2654435761);
    let pitch = if matches!(cue, Saw::Work) {
        0.8 + 0.4 * ((state >> 16) as f32 / 65535.)
    } else if variant & 1 == 1 {
        0.92
    } else {
        1.
    };
    let mut grain = 0.;
    (0..(duration * 24000.) as usize)
        .map(|i| {
            let t = i as f32 / 24000.;
            let pulse = |start: f32, rate: f32| {
                let dt = (t - start).max(0.);
                let env = (1. - (-dt * 1400.).exp()) * (-dt * rate).exp();
                let phase = TAU * dt * body * pitch;
                env * (phase.sin() + 0.28 * (phase * 2.68).sin() + 0.16 * (phase * 4.03).sin())
            };
            state = state.wrapping_mul(1664525).wrapping_add(1013904223);
            let noise = (state >> 8) as f32 / 8388608. - 1.;
            grain += 0.33 * (noise - grain);
            let voice = match cue {
                Saw::Select => pulse(0., 62.) + 0.63 * pulse(0.027, 78.),
                Saw::Result => {
                    let ramp = (1. - t / duration).max(0.);
                    let teeth = (TAU * pitch * (205. - 159. * t) * t).sin();
                    let scrape = (0.43 * teeth + grain * (1. + 0.44 * teeth))
                        * ramp
                        * ramp
                        * (1. - (-t * 185.).exp());
                    pulse(0., 38.) + scrape + 0.77 * pulse(0.21, 39.)
                }
                Saw::Work => {
                    pulse(0., 36.)
                        + 0.83 * pulse(0.182, 24.)
                        + grain * (1. - (-t * 128.).exp()) * (-t * 10.).exp()
                }
            };
            voice * chip * gain
        })
        .collect()
}

#[cfg(test)]
mod tests;
