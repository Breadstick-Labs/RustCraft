//! One owner samples input. Only the world tick may drive a horse.
use super::{Horse, RideStep, SEAT, exit};
use crate::life::{
    Aim, Body, Command, Explorer, Life, Outcome, Point, Ride, Station, wildlife::terrain::above,
};
use rustcraft_voxel::{World, player::Player};

impl Horse {
    pub(in crate::life) fn follow(&mut self, owner: u64, time: u64) -> bool {
        if let Some(seat) = self
            .seat
            .as_mut()
            .filter(|s| s.owner == owner && time >= s.last)
        {
            seat.last = time;
            true
        } else {
            false
        }
    }
}

impl Life {
    /// Supply None to interrupt the jump instead of firing it on menu
    /// entry, focus loss, or a missing input packet.
    pub fn control_horse(
        &mut self,
        a: &Explorer,
        player: &Player,
        input: Option<([f32; 2], bool)>,
    ) {
        if let Some(Ride::Horse(id)) = a.mount
            && let Some(h) = self.horses.get_mut(&id)
        {
            let live = a.vitals.health > 0
                && a.station == Station::Closed
                && !a.interaction.resting()
                && a.journey.ending != crate::encounter::Ending::Reading;
            h.control(a.owner, self.time, player.yaw, input.filter(|_| live));
        }
    }

    pub(in crate::life) fn mounted_at(&self, id: u64, owner: u64) -> Option<Point> {
        if self.horses.get(&id)?.rider() != Some(owner) {
            return None;
        }
        self.entities
            .iter()
            .find(|e| {
                e.id == id && e.health > 0 && matches!(e.body, Body::Creature(k) if k.horse_mount())
            })
            .map(|e| e.at)
    }

    pub(in crate::life) fn follow_horse(&mut self, id: u64, owner: u64) -> Option<Point> {
        let at = self.mounted_at(id, owner)?;
        self.horses
            .get_mut(&id)?
            .follow(owner, self.time)
            .then_some(above(at, SEAT))
    }

    /// Use the authority's current seat for exits, never a client position.
    /// A rejected exit keeps a rider in the current seat.
    pub(in crate::life) fn horse_action(
        &mut self,
        w: &mut World,
        a: &mut Explorer,
        aim: Aim,
        player: Option<&Player>,
        command: Option<Command>,
    ) -> Option<Outcome> {
        if let Some(Command::HorseSlot { id, slot, expected }) = command {
            self.exchange_tack(a, id, slot, expected);
            return Some(Outcome::default());
        }
        let Some(Ride::Horse(id)) = a.mount else {
            return None;
        };
        let at = self.mounted_at(id, a.owner)?;
        if matches!(command, Some(Command::Dismount)) && a.station == Station::Closed {
            let yaw = player.map_or_else(|| aim.direction[0].atan2(-aim.direction[2]), |p| p.yaw);
            if let Some(exit) = exit(w, at, yaw) {
                self.release_ride(Ride::Horse(id), a.owner);
                a.mount = None;
                a.last_height = None;
                return Some(Outcome {
                    teleport: Some(exit),
                    ..Default::default()
                });
            }
        } else if matches!(command, Some(Command::Inventory))
            && a.station == Station::Closed
            && self.can_access_tack(w, a, aim.feet, id)
        {
            self.close(a, aim.feet);
            a.station = Station::Horse(id);
            if let Some(h) = self.horses.get_mut(&id) {
                h.control(a.owner, self.time, 0., None);
            }
        } else {
            return None;
        }
        Some(Outcome {
            teleport: self.follow_horse(id, a.owner),
            ..Default::default()
        })
    }

    pub(in crate::life) fn rider_landing(&mut self, a: &mut Explorer) {
        let Some(Ride::Horse(id)) = a.mount else {
            return;
        };
        if self
            .horse_steps
            .get(&id)
            .is_some_and(|(owner, _)| *owner == a.owner)
            && let Some((_, RideStep::Moving { fall, jumped })) = self.horse_steps.remove(&id)
        {
            if jumped {
                a.journal.jumps = a.journal.jumps.saturating_add(1);
            }
            if fall > 0 {
                a.pending_fall = a.pending_fall.max(fall.saturating_add(4));
            }
        }
    }
}
