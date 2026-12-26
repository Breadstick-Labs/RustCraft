//! Send each observer the closest active event. No roster or position
//! leaves the server as part of the meter.
use super::*;
use crate::encounter::{Ending, RaidView, View};
use rustcraft_voxel::ChunkPos;

impl Life {
    pub fn encounter_view(&self, w: &World, feet: Point, actor: &Explorer) -> View {
        let mut view = self.encounter.view(feet);
        if self.raids.empty()
            || !self.rules.allows_monsters()
            || w.generator().is_nether()
            || actor.vitals.health == 0
            || actor.journey.ending == Ending::Reading
        {
            return view;
        }
        let event = self.raids.nearest(cell(feet), |raid| {
            let [x, _, z] = raid.center;
            raid.outcome != Outcome::Ongoing || w.loaded(ChunkPos::at(x, z)).is_some()
        });
        view.raid = event.map(|i| self.raids.0[i].meter(self));
        view
    }
}

impl Raid {
    pub(super) fn gauge(&self, life: &Life) -> (u16, usize) {
        let ratio = |value: u32, total: u32| {
            (u64::from(value.min(total)) * u64::from(u16::MAX) / u64::from(total.max(1))) as u16
        };
        if self.members.is_empty() {
            let fill = if self.cooldown > 0 {
                ratio(u32::from(PREPARE - self.cooldown), u32::from(PREPARE))
            } else {
                0
            };
            return (fill, 0);
        }
        let mut health = 0u32;
        let mut count = 0;
        for e in &life.entities {
            if wave::eligible(e) && self.members.contains(&e.id) && !life.relics.trial_member(e.id)
            {
                health += u32::from(e.health);
                count += 1;
            }
        }
        (ratio(health, self.total_health), count)
    }

    fn meter(&self, life: &Life) -> RaidView {
        match self.outcome {
            Outcome::Victory => RaidView::Victory,
            Outcome::Defeat => {
                RaidView::Defeat(self.final_progress.unwrap_or_else(|| self.gauge(life).0))
            }
            Outcome::Ongoing => match self.gauge(life) {
                (fill, 1) => RaidView::OneLeft(fill),
                (fill, 2) => RaidView::TwoLeft(fill),
                (fill, _) => RaidView::Ongoing(fill),
            },
        }
    }
}
