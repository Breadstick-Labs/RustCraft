//! Mob riders hold the same unique fleet tickets as players. A tick
//! renews only live attachments, before any autonomous movement.
use super::*;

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
    pub(super) fn ride_passengers(&mut self, w: &mut World, players: &[Point]) {
        if self.passengers.is_empty() && self.fleet.views().next().is_none() {
            return;
        }
        let mut previous = std::mem::take(&mut self.passengers);
        for e in &mut self.entities {
            if let Some(ticket) = previous.remove(&e.id) {
                if e.health == 0 || !e.body.can_ride_vehicle() {
                    self.fleet.dismount(ticket);
                } else if let Some(exit) = self.fleet.eject_cart(w, ticket) {
                    e.at = exit;
                } else if let Some(at) = self.fleet.follow_mob(ticket, self.time) {
                    e.at = at;
                    self.passengers.insert(e.id, ticket);
                }
            }
        }
        for ticket in previous.into_values() {
            self.fleet.dismount(ticket);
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
            }) && let Some(ticket) = self.fleet.board(v.id, self.time)
                && let Some(at) = self.fleet.follow_mob(ticket, self.time)
            {
                self.passengers.insert(e.id, ticket);
                e.at = at;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rustcraft_voxel::vehicles::VehicleKind;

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
        life.ride_passengers(&mut w, &[at]);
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
        life.ride_passengers(&mut w, &[at]);
        assert_eq!(life.entities[1].at, view.seat(0).unwrap());
        life.fleet.break_vehicle(id);
        life.ride_passengers(&mut w, &[at]);
        assert!(life.passengers.is_empty());
    }
}
