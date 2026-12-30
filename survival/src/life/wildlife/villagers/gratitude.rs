//! A hero receives a loose, interceptable gift. Each villager keeps one
//! visible-player countdown, independent of prices, trade stock and food.
use super::*;
use crate::alchemy::{Delivery, Formula, Grade, Kind};
use brain::Focus;

#[cfg(test)]
mod tests;

const FIRST: u16 = 600;
const LONGEST: u16 = 6600;
const WINDOW: u8 = 100;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub(in crate::life::wildlife) enum Gift {
    Waiting(u16),
    Offering { owner: u64, elapsed: u8 },
}

impl Gift {
    pub(in crate::life::wildlife) fn valid(self) -> bool {
        match self {
            Self::Waiting(left) => left <= LONGEST,
            Self::Offering { elapsed, .. } => elapsed <= WINDOW,
        }
    }

    fn cooldown(draw: u64) -> Self {
        Self::Waiting(FIRST + (draw % u64::from(LONGEST - FIRST + 1)) as u16)
    }
}

impl Life {
    pub(in crate::life::wildlife) fn hero_gift_turn(
        &mut self,
        w: &mut World,
        index: usize,
        s: &Senses,
    ) -> Option<Plan> {
        use Gift::*;
        let me = s.me;
        let brain = self.brains.get_mut(&me.id)?;
        if brain.kind != Creature::Villager {
            return None;
        }
        let offering = matches!(brain.hero_gift, Some(Offering { .. }));
        let available = self.relics.has_heroes()
            && !s.night
            && s.mate.is_none()
            && !s.seats.contains_key(&me.id)
            && brain.sleeping_at.is_none()
            && !brain.alarm.is_some_and(|a| a.until > s.now)
            && !brain.bell_refuge.is_some_and(|(_, until)| until > s.now)
            && brain.plan.goal != Goal::Flee;
        // Check the nearest visible player before inspecting their status.
        // A second hero cannot inherit a departing player's offer.
        let hero = if available {
            let eye = above(me.at, me.eye_height());
            let range = f32::from(me.kind.species().follow_range);
            s.players
                .iter()
                .filter(|p| p.active && !p.position_only)
                .map(|p| (dist(me.at, p.feet), p))
                .filter(|(d, p)| *d < range * range && terrain::loaded_line(w, eye, p.eye))
                .min_by(|(a, p), (b, q)| a.total_cmp(b).then(p.owner.cmp(&q.owner)))
                .map(|(_, p)| p)
                .filter(|p| self.relics.hero_level(p.owner) > 0)
        } else {
            None
        };
        let Some(hero) = hero else {
            if offering {
                brain.hero_gift = Some(Gift::cooldown(s.draw(w)));
            }
            return None;
        };
        let elapsed = match brain.hero_gift.unwrap_or(Waiting(FIRST)) {
            Waiting(0) => 0,
            Waiting(left) => {
                brain.hero_gift = Some(Waiting(left - 1));
                return None;
            }
            Offering { owner, elapsed } if elapsed < WINDOW && owner == hero.owner => elapsed + 1,
            Offering { .. } => {
                brain.hero_gift = Some(Gift::cooldown(s.draw(w)));
                return None;
            }
        };
        // Do not walk towards a gift recipient instead of escaping a new
        // threat. Reuse the ordinary villager's sight and escape radius.
        if s.visible_mob(w, 10., |m| m.threat).is_some() {
            brain.hero_gift = Some(Gift::cooldown(s.draw(w)));
            brain.next_thought = s.now;
            return None;
        }
        let near = raids::distance_sq(cell(me.at), cell(hero.feet)) < 25;
        let plan = if near {
            Plan::wait(Goal::Follow, hero.feet)
        } else {
            Plan::go(Goal::Follow, hero.feet, 0.085).within(3.5)
        };
        if near && elapsed > 20 {
            let draw = s.draw(w);
            brain.hero_gift = Some(Gift::cooldown(mix(draw)));
            let job = self.entities[index].villager()?.profession;
            if let Some(stack) = present(job, me.young, draw) {
                let from = above(me.at, me.eye_height() - 0.3);
                let speed = 0.3 / dist(from, hero.feet).sqrt().max(0.001);
                let velocity = std::array::from_fn(|i| (hero.feet[i] - from[i]) * speed);
                self.drop_stack(from, stack);
                self.pickups.deliver(self.next_id, velocity);
            }
        } else {
            brain.hero_gift = Some(Offering {
                owner: hero.owner,
                elapsed,
            });
        }
        Some(plan.target(Focus::Player(hero.owner)))
    }
}

fn present(job: Profession, young: bool, draw: u64) -> Option<Stack> {
    use Profession::*;
    if young {
        return Some(farming::POPPY);
    }
    let one = |pool: &[u16]| pool[(draw % pool.len() as u64) as usize];
    Some(match job {
        Unemployed | Nitwit => Stack::one(295),
        Armorer => Stack::one(one(&[302, 303, 304, 305])),
        Butcher => Stack::one(one(&[412, 366, 320, 364, 424])),
        Cartographer => Stack::one(one(&[358, 339])),
        Cleric => Stack::one(one(&[331, 775])),
        Farmer => Stack::one(one(&[297, crate::orchard::PUMPKIN_PIE, 357])),
        Fisherman => Stack::one(one(&[349, crate::fish::RAW_SALMON])),
        Fletcher => {
            // Plain arrows have 26 of the 39 shares. Each tipped-arrow
            // share independently gives zero or one, for 78 equal outcomes.
            let tipped = [
                Kind::Swiftness,
                Kind::Slowness,
                Kind::Strength,
                Kind::Healing,
                Kind::Harming,
                Kind::Leaping,
                Kind::Regeneration,
                Kind::FireResistance,
                Kind::WaterBreathing,
                Kind::Invisibility,
                Kind::NightVision,
                Kind::Weakness,
                Kind::Poison,
            ];
            match draw % 78 {
                0..=51 => Stack::one(262),
                52..=64 => return None,
                n => Formula::find(tipped[(n - 65) as usize], Grade::Base)?.stack(Delivery::Tipped),
            }
        }
        Leatherworker => Stack::one(334),
        Librarian => Stack::one(340),
        Mason => Stack::one(82),
        Shepherd => Stack {
            meta: draw % 16,
            ..Stack::one(35)
        },
        Toolsmith => Stack::one(one(&[274, 275, 291, 273])),
        Weaponsmith => Stack::one(one(&[275, 286, 258])),
    })
}
