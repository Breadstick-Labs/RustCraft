//! One owner samples input. Only the world tick may drive a horse.
use super::{Horse, RideStep, collision, seat};
use crate::life::{
    Aim, Body, Command, Creature, Explorer, Life, Outcome, Point, Ride, Station,
    wildlife::terrain::above,
};
use rustcraft_voxel::{World, player::Player};

impl Horse {
    pub(in crate::life) fn follow(&mut self, owner: u64, time: u64) -> bool {
        if let Some(seat) = self
            .seat
            .iter_mut()
            .chain(self.rear.iter_mut())
            .chain(self.extra.iter_mut().flatten())
            .find(|s| s.owner == owner && time >= s.last)
        {
            seat.last = time;
            true
        } else {
            false
        }
    }
}

impl Life {
    pub(in crate::life) fn release_ride_in(&mut self, w: &mut World, ride: Ride, owner: u64) {
        self.release_ride(ride, owner);
        if let Ride::Horse(id) = ride {
            self.promote_riders(w, id, None);
        }
    }

    /// A departure can promote another passenger while the world is paused.
    pub fn depart_in(&mut self, w: &mut World, a: &mut Explorer, feet: Point) {
        let ride = a.mount;
        self.depart(a, feet);
        if let Some(Ride::Horse(id)) = ride {
            self.promote_riders(w, id, None);
        }
    }

    fn promote_riders(&mut self, w: &mut World, id: u64, exit: Option<Point>) {
        if let Some(h) = self.horses.get_mut(&id)
            && h.traits == Horse::HAPPY_GHAST
            && let Some(e) = self.entities.iter().find(|e| e.id == id)
        {
            h.settle_flight_seats(w, e.at);
        }
        self.clear_camel_riders(w, exit);
    }

    // A player or piston can close the reserved front seat between steering
    // and release. Keep the camel still, sweeping from the previous rear seat
    // to a free landing with the passenger's own dimensions.
    pub(in crate::life) fn clear_camel_riders(&mut self, w: &mut World, exit: Option<Point>) {
        use crate::life::wildlife::terrain::{self, TerrainRead::Loaded};
        for i in (0..self.jockeys.len()).rev() {
            let j = self.jockeys[i];
            let Some(h) = self.horses.get(&j.mount) else {
                continue;
            };
            if h.traits != Horse::CAMEL
                || h.rider().is_some()
                // Occupants of the same vehicle are stored together.
                || (i > 0 && self.jockeys[i-1].mount == j.mount)
                || self.jockeys.get(i+1).is_some_and(|other| other.mount == j.mount)
            {
                continue;
            }
            let body = |id| {
                self.entities
                    .iter()
                    .find(|e| e.id == id && e.health > 0)
                    .and_then(|e| e.collision_body())
            };
            let (Some(m), Some(mut r)) = (body(j.mount), body(j.rider)) else {
                continue;
            };
            if m.kind != Creature::CamelHusk
                || !r.loaded_footprint(w, r.at)
                || terrain::fits_read(w, r, r.at, Loaded)
            {
                continue;
            }
            let rear = h.camel_rear(m.at, r);
            if !terrain::fits_read(w, r, rear, Loaded) {
                continue;
            }
            let size = [r.radius(), r.height()];
            let landing = (0..8).find_map(|n| {
                let yaw = n as f32 * std::f32::consts::FRAC_PI_4;
                let at = collision::exit_near(w, rear, m.at, yaw, false, 1.2, size)?;
                r.at = at;
                (self.room_for(r)
                    && self.clear_of_travelers(w, r, &self.growth_players)
                    && self.clear_of_travelers(w, r, exit.as_slice())
                    && terrain::fits_read(w, r, at, Loaded))
                .then_some(at)
            });
            // In an enclosed space the previous volume is the only safe
            // alternative. Unlink there rather than tunnelling through a wall.
            self.entities
                .iter_mut()
                .find(|e| e.id == j.rider)
                .unwrap()
                .at = landing.unwrap_or(rear);
            self.jockeys.remove(i);
            self.brains.remove(&j.rider);
        }
    }

    /// Supply None to interrupt the jump instead of firing it on menu
    /// entry, focus loss, or a missing input packet.
    pub fn control_horse(
        &mut self,
        a: &Explorer,
        player: &Player,
        input: Option<([f32; 2], bool)>,
    ) {
        self.control_mount(a, player, input, false);
    }

    pub fn control_mount(
        &mut self,
        a: &Explorer,
        player: &Player,
        input: Option<([f32; 2], bool)>,
        sprint: bool,
    ) {
        if let Some(Ride::Horse(id)) = a.mount
            && let Some(h) = self.horses.get_mut(&id)
        {
            let live = a.vitals.health > 0
                && a.station == Station::Closed
                && !a.interaction.resting()
                && a.journey.ending != crate::encounter::Ending::Reading;
            h.control(
                a.owner,
                self.time,
                player.yaw,
                input.filter(|_| live && player.pitch.is_finite()),
            );
            h.aim_swim(a.owner, player.pitch);
            if h.rider() == Some(a.owner) {
                h.controls.sprint = live && sprint && input.is_some();
            }
        }
    }

    pub(in crate::life) fn mounted_at(&self, id: u64, owner: u64) -> Option<(Creature, Point)> {
        if !self.horses.get(&id)?.riders().contains(&Some(owner)) {
            return None;
        }
        self.entities.iter().find_map(|e| match e.body {
            Body::Creature(k) if e.id == id && e.health > 0 && k.tack_mount() => Some((k, e.at)),
            _ => None,
        })
    }

    pub fn camel_seat(&self, a: &Explorer) -> Option<Point> {
        let Ride::Horse(id) = a.mount? else {
            return None;
        };
        let (kind, at) = self.mounted_at(id, a.owner)?;
        kind.camel()
            .then(|| self.horses[&id].anchor(kind, at, a.owner))
    }

    /// Re-align the promoted passenger even if a frame precedes the next tick.
    pub fn passenger_seat(&self, a: &Explorer) -> Option<Point> {
        let Ride::Horse(id) = a.mount? else {
            return None;
        };
        let (kind, at) = self.mounted_at(id, a.owner)?;
        (kind.camel() || kind == Creature::HappyGhast)
            .then(|| self.horses[&id].anchor(kind, at, a.owner))
    }

    pub(in crate::life) fn follow_horse(&mut self, id: u64, owner: u64) -> Option<Point> {
        let (kind, at) = self.mounted_at(id, owner)?;
        let horse = self.horses.get_mut(&id)?;
        horse
            .follow(owner, self.time)
            .then(|| horse.anchor(kind, at, owner))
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
        let (kind, at) = self.mounted_at(id, a.owner)?;
        if matches!(command, Some(Command::Dismount)) && a.station == Station::Closed {
            let yaw = player.map_or_else(|| aim.direction[0].atan2(-aim.direction[2]), |p| p.yaw);
            let site = if kind == Creature::HappyGhast {
                self.horses[&id].flight_exit(w, at)
            } else if kind.nautilus() {
                collision::exit_from(w, above(at, seat(kind)), yaw, true)
            } else if kind.camel() || kind == Creature::Strider {
                let seat = self.horses.get(&id)?.anchor(kind, at, a.owner);
                // A player on the upper Strider exits beside the parent.
                let base = self
                    .jockeys
                    .iter()
                    .find(|j| j.rider == id)
                    .and_then(|j| self.entities.iter().find(|e| e.id == j.mount))
                    .map_or(at, |e| e.at);
                collision::land_exit(w, seat, base, yaw)
            } else {
                super::exit(w, at, yaw)
            };
            if let Some(exit) = site {
                self.release_ride(Ride::Horse(id), a.owner);
                self.promote_riders(w, id, Some(exit));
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
        if let Some(RideStep::Moving { fall, jumped }) = self.horse_steps.remove(&(id, a.owner)) {
            if jumped {
                a.journal.jumps = a.journal.jumps.saturating_add(1);
            }
            if fall > 0 {
                a.pending_fall = a.pending_fall.max(fall.saturating_add(4));
            }
        }
    }
}
