//! Mob riders hold the same unique fleet tickets as players. A tick
//! renews only live attachments, before any autonomous movement.
use super::*;
use rustcraft_voxel::{
    machines::PressureBody,
    vehicles::{CART_HALF_WIDTH, VehicleKind, VehicleView},
};

impl crate::life::ActorView {
    /// A peer has a snapshot rather than a local Fleet. Only the front
    /// seat owns the oars, including reverse thrust without a stroke.
    pub fn rowing_at(&self, feet: Point) -> bool {
        let Body::Vehicle(kind, yaw) = self.body else {
            return false;
        };
        let view = rustcraft_voxel::vehicles::VehicleView {
            id: self.id,
            kind,
            yaw,
            at: self.at,
        };
        kind.boat()
            && self.ride().paddles() != rustcraft_voxel::vehicles::Paddles::Idle
            && view.seat(0) == Some(feet)
    }
}

impl Body {
    /// Living mobs other than fixed displays can board an ordinary
    /// cart. Occupancy and riders on the animal are checked at contact.
    pub fn can_ride_cart(self) -> bool {
        matches!(self, Self::Creature(k) | Self::Young(k) if !k.is_display())
    }

    pub fn can_ride_in(self, kind: VehicleKind) -> bool {
        if kind.boat() {
            self.can_ride_vehicle()
        } else {
            kind == VehicleKind::Cart && self.can_ride_cart()
        }
    }

    /// Boat eligibility remains restricted to these smaller passengers.
    pub fn can_ride_vehicle(self) -> bool {
        use Creature::*;
        matches!(
            self,
            Self::Creature(
                Chicken
                    | Pig
                    | Wolf
                    | Cat
                    | Cow
                    | Sheep
                    | Mooshroom
                    | Goat
                    | Zombie
                    | Skeleton
                    | Villager
            ) | Self::Young(
                Chicken
                    | Pig
                    | Wolf
                    | Cat
                    | Cow
                    | Sheep
                    | Mooshroom
                    | Goat
                    | Zombie
                    | Skeleton
                    | Villager
            )
        )
    }
}

impl Life {
    // Seat tickets are local to one dimension. Offline travellers can
    // retain expired claims until reconnect, but two actors must never
    // be restored on the same active ticket.
    pub(super) fn distinct_seats<'a>(
        &self,
        dimension: crate::travel::Dimension,
        players: impl Iterator<Item = &'a Explorer>,
        riders: &mut std::collections::BTreeSet<u64>,
    ) -> bool {
        let mut seen = std::collections::BTreeSet::new();
        let active = |ticket| self.fleet.rider_position(ticket).is_some();
        self.passengers
            .values()
            .all(|&ticket| !active(ticket) || seen.insert(ticket))
            && players
                .filter(|p| p.journey.dimension == dimension)
                .all(|p| {
                    p.craft_ticket().is_none_or(|ticket| {
                        !active(ticket) || (seen.insert(ticket) && riders.insert(p.owner))
                    })
                })
    }

    pub(super) fn vehicle_passenger(&self, id: u64) -> bool {
        self.passengers.contains_key(&id)
    }

    /// A player boarding or leaving can swap seats after the wildlife tick.
    /// Release all invalid claims before positioning survivors, independent
    /// of the order in which their entities were created.
    pub fn sync_passengers(&mut self) {
        if self.passengers.is_empty() {
            return;
        }
        let mut previous = std::mem::take(&mut self.passengers);
        for e in &self.entities {
            if let Some(&ticket) = previous.get(&e.id)
                && let Some(kind) = self.fleet.rider_kind(ticket)
                && self.can_board(e, kind)
            {
                previous.remove(&e.id);
                self.passengers.insert(e.id, ticket);
            }
        }
        for ticket in previous.into_values() {
            self.fleet.dismount(ticket);
        }
        for e in &mut self.entities {
            if let Some(&ticket) = self.passengers.get(&e.id) {
                if let Some(at) = self.fleet.follow_mob(ticket, self.time) {
                    e.at = at;
                } else {
                    self.passengers.remove(&e.id);
                }
            }
        }
    }

    fn can_board(&self, e: &Entity, kind: VehicleKind) -> bool {
        e.health > 0 && !self.passengers.contains_key(&e.id) && self.valid_passenger(e, kind)
    }

    pub(super) fn valid_passenger(&self, e: &Entity, kind: VehicleKind) -> bool {
        e.body.can_ride_in(kind)
            && !self.horses.values().any(|h| h.jockey == Some(e.id))
            && !self.in_jockey_pair(e.id)
            && self.pig_rider(e).is_none()
            && self.horses.get(&e.id).is_none_or(|h| h.can_be_passenger())
    }

    /// Transfer a walking player's short step to a mob in front of an
    /// open cart. The same swept body check as knockback rejects walls.
    pub(super) fn nudge_cart_mobs(&mut self, w: &mut World, from: Point, feet: Point) {
        let dx = feet[0] - from[0];
        let dz = feet[2] - from[2];
        if !(0.001..=0.4).contains(&dx.hypot(dz)) || (feet[1] - from[1]).abs() > 1. {
            return;
        }
        let carts: Vec<_> = self
            .fleet
            .pickup_candidates()
            .filter(|v| v.kind == VehicleKind::Cart && dist(v.at, feet) < 16.)
            .collect();
        if carts.is_empty() {
            return;
        }
        for i in 0..self.entities.len() {
            let e = &self.entities[i];
            let [x, y, z] = e.at;
            let to = [x + dx, y, z + dz];
            if (x - feet[0]) * dx + (z - feet[2]) * dz > 0.
                && self.can_board(e, VehicleKind::Cart)
                && PressureBody::Player.overlaps(feet, e.pressure_body(), e.at)
                && carts
                    .iter()
                    .any(|v| (v.at[1] - y).abs() < 1. && dist(v.at, to) < dist(v.at, e.at))
            {
                self.entities[i].displace(w, to, false);
            }
        }
    }

    pub(super) fn ride_passengers(&mut self, w: &mut World, players: &[Point]) {
        // Cooldown follows the mob across vehicles. Expire entries even
        // when the last cart has been removed or the mob has despawned.
        self.cart_ejections
            .retain(|_, tick| self.time.wrapping_sub(*tick) < 60);
        if self.passengers.is_empty() && self.fleet.views().next().is_none() {
            return;
        }
        if !self.passengers.is_empty() {
            for e in &mut self.entities {
                if let Some(&ticket) = self.passengers.get(&e.id)
                    && let Some(exit) = self.fleet.eject_cart(w, ticket)
                {
                    e.at = exit;
                    self.passengers.remove(&e.id);
                    self.cart_ejections.insert(e.id, self.time);
                }
            }
            self.sync_passengers();
        }
        let mut available: Vec<_> = self
            .fleet
            .pickup_contacts()
            .filter(|(v, _)| players.iter().any(|&p| dist(p, v.at) < 128. * 128.))
            .collect();
        // A mob landing directly on a cart takes precedence over the extra
        // side reach of a rolling neighbor, regardless of creation order.
        available.retain(|&(v, reach)| !self.pick_up_mob(w, v, 0.) && reach > 0.);
        for (v, reach) in available {
            self.pick_up_mob(w, v, reach);
        }
    }

    fn pick_up_mob(&mut self, w: &mut World, v: VehicleView, reach: f32) -> bool {
        let [x, y, z] = v.at;
        // The anchor is 0.14 above the rail. Include the wheels so even
        // babies shorter than this offset can board at ground level.
        let cart = PressureBody::Creature {
            radius: CART_HALF_WIDTH + reach,
            height: 0.7 + 0.14,
        };
        let Some(i) = self.entities.iter().position(|e| {
            self.can_board(e, v.kind)
                && !self.cart_ejections.contains_key(&e.id)
                && if v.kind.boat() {
                    (e.at[1] - y).abs() < 0.75 && (e.at[0] - x).hypot(e.at[2] - z) < 0.82
                } else {
                    let body = e.pressure_body();
                    // A wide mob can span parallel tracks. Reserve it for
                    // the closer hull, even when that seat is already full.
                    // Direct contacts precede rolling side reach above.
                    cart.overlaps([x, y - 0.14, z], body, e.at)
                        && !self.fleet.views().any(|other| {
                            other.kind == VehicleKind::Cart
                                && dist(other.at, e.at) < dist(v.at, e.at)
                                && cart.overlaps(
                                    [other.at[0], other.at[1] - 0.14, other.at[2]],
                                    body,
                                    e.at,
                                )
                        })
                }
        }) else {
            return false;
        };
        let Some((ticket, at)) = self.fleet.board_mob(w, v.id, self.time) else {
            return false;
        };
        let e = &mut self.entities[i];
        self.passengers.insert(e.id, ticket);
        e.at = at;
        true
    }
}

#[cfg(test)]
mod pickup_tests;

#[cfg(test)]
mod tests {
    use super::*;
    use rustcraft_voxel::vehicles::VehicleKind;

    #[test]
    fn active_tickets_cannot_be_restored_to_two_different_actors() {
        use crate::travel::Dimension;
        let mut life = Life::default();
        let mut w = World::new(61);
        w.set(0, 115, 0, Block::Water);
        let boat = life
            .fleet
            .launch(&mut w, VehicleKind::Boat, [0, 115, 0], [0., 0., 1.])
            .unwrap();
        let (ticket, _) = life.fleet.board_boat(&mut w, boat, 1).unwrap();
        let rider = Explorer {
            mount: Some(Ride::Craft(ticket)),
            ..Default::default()
        };
        let mut second = rider.clone();
        let overworld = Dimension::Overworld;
        let check = |l: &Life, other: &Explorer| {
            Life::check_custody([(overworld, l)].into_iter(), [&rider, other].into_iter())
        };
        assert!(
            check(&life, &second)
                .unwrap_err()
                .to_string()
                .contains("seat")
        );
        second.journey.dimension = Dimension::Nether;
        check(&life, &second).unwrap();
        life.passengers.insert(1, ticket);
        assert!(
            check(&life, &second)
                .unwrap_err()
                .to_string()
                .contains("unissued")
        );
        life.passengers.clear();
        let at = life.fleet.rider_position(ticket).unwrap();
        life.entity(at, Body::Creature(Creature::Chicken), 4);
        life.passengers.insert(life.entities[0].id, ticket);
        assert!(
            check(&life, &second)
                .unwrap_err()
                .to_string()
                .contains("seat")
        );
        life.fleet.dismount(ticket);
        check(&life, &second).unwrap();
    }

    #[test]
    fn mob_pickup_checks_both_seats_and_promotes_after_a_late_driver_death() {
        let mut life = Life::default();
        let mut w = World::new(61);
        w.set(0, 115, 0, Block::Water);
        let id = life
            .fleet
            .launch(&mut w, VehicleKind::Boat, [0, 115, 0], [0., 0., 1.])
            .unwrap();
        let view = life.fleet.views().next().unwrap();
        let at = view.at;
        // Create the eventual rear passenger first so that its update
        // precedes the driver's during cleanup.
        life.entity(
            [at[0] + 3., at[1], at[2]],
            Body::Creature(Creature::Chicken),
            5,
        );
        life.entity(at, Body::Creature(Creature::Sheep), 5);
        w.set(0, 117, 0, Block::Stone);
        life.ride_passengers(&mut w, &[at]);
        assert!(life.passengers.is_empty());
        w.set(0, 117, 0, Block::Air);
        life.ride_passengers(&mut w, &[at]);
        let driver = life.passengers[&life.entities[1].id];
        life.entities[0].at = at;
        w.set(0, 116, -1, Block::Stone);
        life.ride_passengers(&mut w, &[at]);
        assert_eq!(life.passengers.len(), 1);
        assert!(life.fleet.board_boat(&mut w, id, 1).is_none());
        assert_eq!(life.fleet.rider_position(driver), view.seat(0));
        w.set(0, 116, -1, Block::Air);
        life.ride_passengers(&mut w, &[at]);
        let rear = life.passengers[&life.entities[0].id];
        assert_eq!(life.fleet.rider_position(rear), view.seat(1));
        let mut life: Life = serde_json::from_slice(&serde_json::to_vec(&life).unwrap()).unwrap();
        life.entities[1].health = 0;
        life.sync_passengers();
        assert_eq!(life.passengers.len(), 1);
        assert_eq!(life.fleet.rider_position(driver), None);
        assert_eq!(life.fleet.rider_position(rear), view.seat(0));
        assert_eq!(life.entities[0].at, view.seat(0).unwrap());
        let (human, _) = life.fleet.board_boat(&mut w, id, 2).unwrap();
        life.sync_passengers();
        assert_eq!(life.fleet.rider_position(human), view.seat(0));
        assert_eq!(life.entities[0].at, view.seat(1).unwrap());
    }

    #[test]
    fn an_unattended_boat_picks_up_an_eligible_mob_and_a_player_can_take_over() {
        let mut life = Life::default();
        let mut w = World::new(61);
        let origin = [0, 115, 0];
        w.set(0, 115, 0, Block::Water);
        let id = life
            .fleet
            .launch(&mut w, VehicleKind::Boat, origin, [0., 0., 1.])
            .unwrap();
        let at = life.fleet.views().next().unwrap().at;
        life.entity(at, Body::Creature(Creature::Squid), 5);
        life.entity(at, Body::Young(Creature::Chicken), 5);
        life.ride_passengers(&mut w, &[at]);
        assert_eq!(life.passengers.len(), 1);
        assert_eq!(life.entities[0].at, at);
        let (driver, front) = life.fleet.board_boat(&mut w, id, 1).unwrap();
        life.sync_passengers();
        let view = life.fleet.views().next().unwrap();
        assert_eq!(front, view.seat(0).unwrap());
        assert_eq!(life.entities[1].at, view.seat(1).unwrap());
        let mut life: Life = serde_json::from_slice(&serde_json::to_vec(&life).unwrap()).unwrap();
        life.ride_passengers(&mut w, &[at]);
        assert_eq!(life.passengers.len(), 1);
        for _ in 0..Life::VIEW_LIMIT {
            life.entity(at, Body::PrimedTnt(10), 0);
        }
        let visible = life.visible(at);
        assert_eq!(visible.len(), Life::VIEW_LIMIT);
        assert!(visible.iter().any(|e| matches!(e.body, Body::Vehicle(..))));
        assert!(
            visible
                .iter()
                .any(|e| matches!(e.body, Body::Young(Creature::Chicken)))
        );
        life.fleet.dismount(driver);
        life.sync_passengers();
        assert_eq!(life.entities[1].at, view.seat(0).unwrap());
        life.fleet.break_vehicle(id);
        life.sync_passengers();
        assert!(life.passengers.is_empty());
    }
}
