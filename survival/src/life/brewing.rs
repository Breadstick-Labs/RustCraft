//! The inventory and clock live at the cell. Window snapshots are read-only
//! copies. Bottle state is public terrain, powder belongs to the open window.
use super::*;
use crate::alchemy::{BrewFuel, BrewingStand};
use rustcraft_voxel::SOUND_WINDOW;
use std::collections::BTreeSet;

const MAX_EVENTS: usize = 64;
type Cells = Vec<(Cell, BrewingStand)>;

pub(super) fn restore<'de, D: serde::Deserializer<'de>>(de: D) -> Result<Cells, D::Error> {
    let stands = Cells::deserialize(de)?;
    let mut cells = BTreeSet::new();
    if stands
        .iter()
        .any(|(p, _)| !(0..HEIGHT as i32).contains(&p[1]) || !cells.insert(*p))
    {
        return Err(serde::de::Error::custom(
            "invalid or duplicate brewing stand position",
        ));
    }
    Ok(stands)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum StandSound {
    Batch,
    Cleric,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct BrewingView {
    selected: Option<(Cell, BrewFuel)>,
    events: Vec<(u64, Cell, StandSound)>,
}

impl BrewingView {
    /// Check both sides of the negotiated snapshot before linking private
    /// fuel to a window. Never attach one stand's charges to another.
    pub fn apply(&self, a: &mut Explorer, feet: Point, now: u64) -> bool {
        if self.events.len() > MAX_EVENTS
            || !self.events.windows(2).all(|pair| pair[0] < pair[1])
            || !self
                .events
                .iter()
                .all(|&(tick, p, _)| audible(tick, p, feet, now))
        {
            return false;
        }
        match (&a.station, a.gear.stand.as_mut(), self.selected) {
            (Station::Brew(p), Some(stand), Some((q, fuel)))
                if *p == q && reachable(q, feet) && fuel.valid() =>
            {
                stand.fuel = fuel;
                true
            }
            (Station::Brew(_), _, _) => false,
            (_, None, None) => true,
            _ => false,
        }
    }

    /// A single cue for simultaneous batches. Repeated frames, old
    /// receipts and receipts from a different dimension cannot replay it.
    pub fn gain(&self, sound: StandSound, previous: u64, now: u64, feet: Point) -> f32 {
        self.events
            .iter()
            .filter(|&&(tick, p, kind)| {
                kind == sound && tick > previous && audible(tick, p, feet, now)
            })
            .map(|&(_, p, _)| 1. - dist(center(p), feet).sqrt() / 16.)
            .fold(0., f32::max)
    }
}

fn reachable(p: Cell, feet: Point) -> bool {
    (0..HEIGHT as i32).contains(&p[1])
        && dist(feet, center(p)) <= super::interactions::STATION_REACH_SQUARED
}

fn audible(tick: u64, p: Cell, feet: Point, now: u64) -> bool {
    tick <= now
        && now - tick < SOUND_WINDOW
        && (0..HEIGHT as i32).contains(&p[1])
        && dist(feet, center(p)) < 16. * 16.
}

impl Life {
    pub fn brewing_view(&self, viewer: &Explorer, feet: Point) -> BrewingView {
        let selected = match (&viewer.station, &viewer.gear.stand) {
            (Station::Brew(p), Some(stand)) if reachable(*p, feet) => Some((*p, stand.fuel)),
            _ => None,
        };
        let mut events: Vec<_> = self
            .bubbles
            .iter()
            .copied()
            .filter(|&(tick, p, _)| audible(tick, p, feet, self.time))
            .collect();
        events.sort_unstable();
        events.dedup();
        BrewingView { selected, events }
    }

    pub(super) fn stand_sound(&mut self, p: Cell, kind: StandSound) {
        if self.bubbles.len() == MAX_EVENTS {
            self.bubbles.pop_front();
        }
        self.bubbles.push_back((self.time, p, kind));
    }

    pub(super) fn refresh_stand(&mut self, w: &mut World, p: Cell, mask: u8, signal_changed: bool) {
        if let Some(old) = w.loaded_block(p)
            && let Some(previous) = old.brewing_wells()
        {
            if previous != mask {
                self.environment.set(
                    w,
                    self.time,
                    p,
                    Block::brewing_stand(mask).expect("three bottle slots"),
                );
            } else if signal_changed {
                self.machines.neighbor_change(p);
            }
        }
    }

    pub(super) fn tick_stands(&mut self, w: &mut World) {
        while self
            .bubbles
            .front()
            .is_some_and(|&(tick, _, _)| self.time.wrapping_sub(tick) >= SOUND_WINDOW)
        {
            self.bubbles.pop_front();
        }
        for i in 0..self.brewing.len() {
            let (p, stand) = &mut self.brewing[i];
            let p = *p;
            let Some(previous) = w.loaded_block(p).and_then(Block::brewing_wells) else {
                continue;
            };
            // Only starting or finishing a batch can change the inventory.
            let old = (stand.remaining == 1
                || (stand.remaining == 0
                    && stand.fuel.charges == 0
                    && stand.fuel.powder.is_some()))
            .then(|| stand.signal());
            let batch = stand.advance();
            let mask = stand.occupancy();
            let changed = old.is_some_and(|s| s != stand.signal());
            if previous != mask || changed {
                self.refresh_stand(w, p, mask, changed);
            }
            if let Some(done) = batch {
                self.stand_sound(p, StandSound::Batch);
                if let Some(empty) = done.remainder {
                    self.drop_stack(center(p), empty);
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const SITE: Cell = [1, 110, 2];
    const EYE: Point = [1.5, 110.3, 2.5];

    #[test]
    fn only_the_matching_window_can_receive_the_fuel() {
        let mut a = Explorer {
            station: Station::Brew(SITE),
            ..Default::default()
        };
        let s = a.gear.stand.get_or_insert_default();
        s.fuel.charges = 12;
        let l = Life::default();
        let view = l.brewing_view(&a, EYE);
        let mut visitor = Explorer::default();
        assert!(!view.apply(&mut visitor, EYE, 0));
        let far = [12., 110., 2.5];
        assert!(l.brewing_view(&a, far).selected.is_none());
        assert!(!view.apply(&mut a, far, 0));
        assert!(!view.apply(&mut a, [f32::NAN; 3], 0));
        let mut wrong = a.clone();
        wrong.station = Station::Brew([1, 110, 3]);
        assert!(!view.apply(&mut wrong, EYE, 0));
        assert!(!BrewingView::default().apply(&mut a, EYE, 0));
        let mut bad = view.clone();
        bad.selected.as_mut().unwrap().1.charges = 21;
        assert!(!bad.apply(&mut a, EYE, 0));
        a.gear.stand.as_mut().unwrap().fuel = Default::default();
        assert!(view.apply(&mut a, EYE, 0));
        assert_eq!(a.gear.stand.as_ref().unwrap().fuel.charges, 12);
        assert!(l.brewing_view(&visitor, EYE).selected.is_none());
    }

    #[test]
    fn invalid_and_distant_sounds_cannot_replay_or_accumulate() {
        let mut l = Life::default();
        let mut a = Explorer::default();
        for time in 1..=100 {
            l.time = time;
            l.stand_sound(SITE, StandSound::Batch);
        }
        assert_eq!(l.bubbles.len(), MAX_EVENTS);
        let far = [20., 110., 2.5];
        assert!(l.brewing_view(&a, far).events.is_empty());
        let view = l.brewing_view(&a, EYE);
        assert!(view.apply(&mut a, EYE, 100));
        assert!(!view.apply(&mut a, far, 100));
        assert!(!view.apply(&mut a, EYE, 99));
        assert!(!view.apply(&mut a, EYE, 100 + SOUND_WINDOW));
        assert_eq!(view.gain(StandSound::Batch, 99, 100, EYE), 1.);
        assert_eq!(view.gain(StandSound::Cleric, 99, 100, EYE), 0.);
        assert_eq!(view.gain(StandSound::Batch, 100, 100, EYE), 0.);
        let mut replay = view.clone();
        replay.events.push(*view.events.last().unwrap());
        assert!(!replay.apply(&mut a, EYE, 100));
        replay
            .events
            .resize(MAX_EVENTS + 1, (100, SITE, StandSound::Batch));
        assert!(!replay.apply(&mut a, EYE, 100));
        let restored: Life = serde_json::from_slice(&serde_json::to_vec(&l).unwrap()).unwrap();
        assert!(restored.bubbles.is_empty());
    }
}
