//! The server resolves the actual clicked support. All players share one
//! encounter, including a placement committed earlier in this same tick.
use super::*;
use crate::dragon::Burst;
use rustcraft_voxel::machines::{Blast, PressureBody};

impl Life {
    pub(super) fn end_occupied(
        &self,
        space: PressureBody,
        site: Point,
        mut players: impl Iterator<Item = Point>,
    ) -> bool {
        players.any(|p| space.overlaps(site, PressureBody::Player, p))
            || self
                .entities
                .iter()
                .any(|e| space.overlaps(site, e.pressure_body(), e.at))
            || self.fleet.views().any(|v| {
                space.overlaps(
                    site,
                    if v.kind.boat() {
                        PressureBody::Boat
                    } else {
                        PressureBody::Cart
                    },
                    v.at,
                )
            })
    }

    pub(crate) fn place_end_crystal(&mut self, w: &mut World, a: &mut Explorer, aim: Aim) {
        let Some(([x, y, z], _)) = aim.hit else {
            return;
        };
        let site = [x as f32 + 0.5, y as f32 + 1., z as f32 + 0.5];
        let eye = [aim.feet[0], aim.feet[1] + 1.62, aim.feet[2]];
        let space = PressureBody::Creature {
            radius: 0.5,
            height: 2.,
        };
        if !aim.can_place
            || !a.can_interact()
            || !(0.0..=36.).contains(&(0..3).map(|i| (eye[i] - site[i]).powi(2)).sum::<f32>())
            || self.end_occupied(
                space,
                site,
                self.growth_players.iter().copied().chain([aim.feet]),
            )
        {
            return;
        }
        let Some(changes) = self
            .encounter
            .dragon
            .as_mut()
            .and_then(|d| d.place_crystal(w, [x, y, z]))
        else {
            return;
        };
        for p in changes {
            self.reconcile_cell(w, p);
            self.environment.mark(p);
        }
        a.journal.use_item(724);
        if a.mode != crate::progress::Mode::Creative {
            crate::inventory::take_one(&mut a.pack.items.belt[aim.slot]);
        }
    }

    pub(crate) fn ritual_blast(&mut self, w: &mut World, burst: Burst) {
        let blast = match burst {
            Burst::Broken(p) => return self.crystal_blast(w, p),
            Burst::Pillar(p) => self.machines.detonate_at(w, p, 5, self.time),
            // The final four bursts hit entities but do not excavate the exit.
            Burst::Consume(p) => Blast {
                at: cell(p),
                center: p,
                power: 6.,
                ..Default::default()
            },
        };
        self.apply_blast_from(w, blast, mechanisms::BlastSource::BlockOrMob);
    }
}
