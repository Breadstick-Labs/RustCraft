//! Ice balls extend snowball flight through a typed payload. A historic
//! thrown snowball or an unrecognized numeric body cannot acquire damage.
use super::flight::{Bounds, Target};
use super::*;
use crate::alchemy::ICE_BALL;

#[derive(Clone, Copy, Debug)]
pub(in crate::life) struct Hit {
    pub at: Point,
    pub support: Option<Cell>,
    pub reflector: Option<u64>,
    pub damage: u8,
    pub push: Point,
    feet: Point,
    target: Option<Target>,
    owner: Option<u64>,
}

impl Hit {
    pub(in crate::life) fn creature(&self) -> Option<u64> {
        match self.target {
            Some(Target::Creature(id)) => Some(id),
            _ => None,
        }
    }
}

pub(in crate::life) struct Shot {
    pub owner: Option<u64>,
    pub age: u32,
    pub start: Point,
    pub velocity: Point,
}

impl Shot {
    pub(in crate::life) fn strike(
        &self,
        world: &mut World,
        targets: impl Iterator<Item = Bounds>,
        players: &[Point],
        observers: &[wildlife::Observer],
        pvp: bool,
    ) -> Option<Hit> {
        let people = players.iter().copied().enumerate().filter_map(|(i, feet)| {
            let observer = observers.get(i);
            if observer.is_some_and(|o| !o.vulnerable) {
                return None;
            }
            // Position-only observers have no gaze. A real single-player
            // observer can use identity zero, so test both fields.
            let id = observer
                .filter(|o| o.owner != 0 || o.gaze != [0.; 3])
                .map(|o| o.owner);
            let body = Bounds::player(feet, id);
            if let Some(owner) = self.owner {
                if id.is_some_and(|other| other != owner) {
                    if !pvp {
                        return None;
                    }
                } else if self.age <= 1 && body.contact(self.start, [0.; 3]).is_some() {
                    // Leave the release body before allowing a self-hit.
                    return None;
                }
            }
            Some(body)
        });
        let (at, target) = flight::sweep(
            world,
            self.start,
            self.velocity,
            targets,
            people,
            self.owner,
        )?;
        let (body, support) = match target {
            flight::Strike::Body(b) => (Some(b), None),
            flight::Strike::Block(p) => (None, Some(p)),
        };
        let [x, y, z] = self.velocity;
        let horizontal = x.hypot(z);
        let strength = 0.4 / horizontal.max(0.0001);
        Some(Hit {
            at,
            support,
            damage: (1.3 * horizontal.hypot(y)).ceil() as u8,
            push: [x * strength, 0., z * strength],
            owner: self.owner,
            target: body.map(|b| b.target),
            reflector: body.and_then(|b| b.reflector),
            feet: body.map_or(at, |b| b.feet),
        })
    }
}

impl Life {
    pub(in crate::life) fn cast_ice(
        &mut self,
        at: Point,
        direction: Point,
        motion: Point,
        owner: Option<u64>,
    ) -> u64 {
        let (power, spread) = if owner.is_some() {
            (1.5, 1.)
        } else {
            (1.1, 6.)
        };
        let velocity = self.projectile_velocity(direction, power, spread, motion);
        let shot = self.launch_projectile(at, velocity, 332, owner);
        self.alchemy.payloads.insert(shot, Stack::one(ICE_BALL));
        shot
    }
}

impl Alchemy {
    pub(in crate::life) fn clear_ice_hits(&mut self) {
        self.ice_hits.clear();
    }

    pub(in crate::life) fn ice_impact(&mut self, hit: Hit) {
        if matches!(hit.target, Some(Target::Player(_))) {
            self.ice_hits.push(hit);
        }
    }
}

impl Life {
    pub(in crate::life) fn ice_damage(
        &mut self,
        world: &mut World,
        actor: &mut Explorer,
        feet: Point,
        mut player: Option<&mut Player>,
    ) {
        let mut i = 0;
        while i < self.alchemy.ice_hits.len() {
            let hit = self.alchemy.ice_hits[i];
            let Some(Target::Player(id)) = hit.target else {
                unreachable!("only a player hit reaches the actor queue")
            };
            if !id.map_or(hit.feet == feet, |who| who == actor.owner) {
                i += 1;
                continue;
            }
            self.alchemy.ice_hits.remove(i);
            if !self.rules.pvp && hit.owner.is_some_and(|owner| owner != actor.owner) {
                continue;
            }
            // An ice hit can finish the player before the usual contact pass.
            // Capture the last attacker before hit_player clears death state.
            let credit = self.flowers.rose_players.get(&actor.owner).copied();
            if !self.hit_player(actor, feet, hit.damage, true) {
                continue;
            }
            if hit.owner.is_some() {
                self.flowers.rose_players.remove(&actor.owner);
            } else if actor.vitals.health == 0 {
                self.rose_for(world, feet, credit);
            }
            if let Some(p) = player.as_deref_mut() {
                p.knockback(world, hit.push.into());
            }
        }
    }
}
