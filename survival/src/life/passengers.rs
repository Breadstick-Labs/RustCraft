//! Mob riders hold the same unique fleet tickets as players. A tick
//! renews only live attachments, before any autonomous movement.
use super::*;

impl Entity {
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
        kind.boat() && self.fleece & 0x38 != 0 && view.seat(0) == Some(feet)
    }
}

impl Body {
    pub fn can_ride_vehicle(self) -> bool {
        use Creature::*;
        matches!(
            self,
            Self::Creature(
                Chicken | Pig | Wolf | Cow | Sheep | Mooshroom | Zombie | Skeleton | Villager
            ) | Self::Young(
                Chicken | Pig | Wolf | Cow | Sheep | Mooshroom | Zombie | Skeleton | Villager
            ) | Self::SaddledPig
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
    ) -> bool {
        let mut seen = std::collections::BTreeSet::new();
        self.passengers
            .values()
            .copied()
            .chain(
                players
                    .filter(|p| p.journey.dimension == dimension)
                    .filter_map(Explorer::craft_ticket),
            )
            .all(|ticket| seen.insert(ticket) || self.fleet.rider_position(ticket).is_none())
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
            if e.health > 0
                && e.body.can_ride_vehicle()
                && !self.horses.values().any(|h| h.jockey == Some(e.id))
                && !self.saddles.get(&e.id).is_some_and(Option::is_some)
                && let Some(ticket) = previous.remove(&e.id)
            {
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

    pub(super) fn ride_passengers(&mut self, w: &mut World, players: &[Point]) {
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
                }
            }
            self.sync_passengers();
        }
        let available: Vec<_> = self
            .fleet
            .pickup_candidates()
            .filter(|v| players.iter().any(|&p| dist(p, v.at) < 128. * 128.))
            .collect();
        for v in available {
            if let Some(e) = self.entities.iter_mut().find(|e| {
                e.health > 0
                    && e.body.can_ride_vehicle()
                    && !self.passengers.contains_key(&e.id)
                    && !self.saddles.get(&e.id).is_some_and(Option::is_some)
                    && (e.at[1] - v.at[1]).abs() < 0.75
                    && (e.at[0] - v.at[0]).hypot(e.at[2] - v.at[2]) < 0.82
                    && !self.horses.values().any(|h| h.jockey == Some(e.id))
            }) && let Some((ticket, at)) = self.fleet.board_mob(w, v.id, self.time)
            {
                self.passengers.insert(e.id, ticket);
                e.at = at;
            }
        }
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
