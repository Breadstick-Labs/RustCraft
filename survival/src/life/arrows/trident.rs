//! A player's trident uses the arrow sweep, but the actual stack belongs to
//! its thrower throughout flight, rebound and grounding. A Drowned projectile
//! has no such record and can never become a second equipment drop.
use super::*;

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub(in crate::life) struct Trident {
    pub(in crate::life) owner: u64,
    #[serde(deserialize_with = "read_weapon")]
    pub(in crate::life) stack: Option<Stack>,
    pub(in crate::life) spent: bool,
}

fn read_weapon<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<Stack>, D::Error> {
    let weapon = Option::<Stack>::deserialize(d)?;
    if weapon.is_some_and(|s| s.id != 531 || !s.valid()) {
        return Err(serde::de::Error::custom("invalid trident weapon"));
    }
    Ok(weapon)
}

impl Trident {
    pub(in crate::life) fn ready(s: Stack) -> bool {
        s.id == 531 && s.valid() && s.durability().is_some_and(|d| d.remaining > 1)
    }

    pub(in crate::life) fn rebound(&mut self, e: &mut Entity) {
        self.spent = true;
        if let Body::Thrown { velocity, .. } = &mut e.body {
            velocity[0] *= -0.01;
            velocity[1] *= -0.1;
            velocity[2] *= -0.01;
            *velocity = ShotKind::Trident.step(*velocity, false).1;
        }
        e.health = 1;
    }

    // After contacting a body the shaft can only strike terrain.
    pub(in crate::life) fn fall(&self, w: &mut World, e: &mut Entity) -> Option<Lodged> {
        let Body::Thrown { velocity, .. } = e.body else {
            return None;
        };
        if let Some(hit) = contact(w, e.at, velocity) {
            let lodged = hit.lodge(e, self.stack.is_some());
            e.health = 0;
            return Some(lodged);
        }
        e.at = std::array::from_fn(|i| e.at[i] + velocity[i]);
        e.body = Body::Thrown {
            item: 262,
            velocity: ShotKind::Trident.step(velocity, false).1,
        };
        if e.age >= 120 || e.at[1] < -128. {
            e.health = 0;
        }
        None
    }
}

impl Life {
    /// Check the complete save as one unit. An owner may be offline or in
    /// another dimension. The matching shaft must be in this dimension.
    pub(in crate::life) fn valid_tridents(&self) -> bool {
        if self.tridents.is_empty() {
            return true;
        }
        let mut seen = std::collections::BTreeSet::new();
        let active = self.entities.iter().map(|e| (e, None));
        let grounded = self
            .lodged_arrows
            .iter()
            .map(|s| (&s.arrow, Some(s.recoverable)));
        for (e, ground) in active.chain(grounded) {
            let Some(cast) = self.tridents.get(&e.id) else {
                continue;
            };
            if !seen.insert(e.id)
                || e.id == 0
                || e.id > self.next_id
                || e.health != 1
                || !matches!(e.body,Body::Thrown{item:262,velocity} if velocity.iter().all(|x|x.is_finite()))
                || !e.at.iter().all(|x| x.is_finite())
                || cast.stack.is_some_and(|s| s.id != 531 || !s.valid())
                || self.alchemy.payloads.contains_key(&e.id)
                || self.arrow_starts.contains_key(&e.id)
            {
                return false;
            }
            let paid = cast.stack.is_some();
            if let Some(physical) = ground {
                if paid != physical || self.throwers.contains_key(&e.id) {
                    return false;
                }
            } else if cast.spent {
                if self.throwers.contains_key(&e.id) {
                    return false;
                }
            } else if self.throwers.get(&e.id) != Some(&cast.owner)
                || self.drawn_arrows.get(&e.id) != Some(&(false, paid))
            {
                return false;
            }
        }
        seen.len() == self.tridents.len()
    }

    // Expiry and void removal must end ownership in the same save step.
    pub(in crate::life) fn retire_tridents(&mut self) {
        if self.tridents.is_empty() {
            return;
        }
        let live: std::collections::BTreeSet<_> = self
            .entities
            .iter()
            .chain(self.lodged_arrows.iter().map(|shot| &shot.arrow))
            .filter(|e| e.health > 0 && self.tridents.contains_key(&e.id))
            .map(|e| e.id)
            .collect();
        self.tridents.retain(|id, _| live.contains(id));
    }

    pub(in crate::life) fn throw_trident(&mut self, a: &mut Explorer, aim: Aim, motion: Point) {
        if a.held(aim.slot).is_none_or(|s| !Trident::ready(s)) {
            return;
        }
        let origin = [
            aim.feet[0],
            aim.feet[1] + a.eye_height(false) - 0.1,
            aim.feet[2],
        ];
        let stack = if a.mode == crate::progress::Mode::Creative {
            None
        } else {
            let slot = a.held_mut(aim.slot);
            crate::use_tool(slot, self.time);
            slot.take()
        };
        let velocity = self.projectile_velocity(aim.direction, 2.5, 1., motion);
        a.journal.use_item(531);
        let id = self.launch_projectile(origin, velocity, 262, Some(a.owner));
        self.arrow_starts.remove(&id);
        self.drawn_arrows.insert(id, (false, stack.is_some()));
        if stack.is_none() {
            self.arrow_flights.entry(id).or_default().creative_shot = true;
        }
        self.tridents.insert(
            id,
            Trident {
                owner: a.owner,
                stack,
                spent: false,
            },
        );
    }
}
