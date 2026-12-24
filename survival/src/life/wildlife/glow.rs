//! Passive cave residents. The transmitted appearance byte is the dark
//! timer with a separate ink flag. Air, falling and origin stay on the host.
use super::*;
use Creature::GlowSquid;
use brain::Focus;

mod habitat;
pub(super) use habitat::dark_water;
#[cfg(test)]
mod tests;

const DARK: u8 = 100;
const INK: u8 = 128;
const AIR: u16 = 300;

pub(super) fn size(young: bool) -> f32 {
    if young { 0.5 } else { 0.8 }
}

impl Creature {
    // The typed countdown distinguishes these eggs from the ordinary
    // squid spawner on disk and in the cage view.
    pub(super) fn aquatic_cage(self) -> bool {
        self.fish() || self == GlowSquid
    }
}

impl Entity {
    pub fn glow_squid(&self) -> bool {
        matches!(
            self.body,
            Body::Creature(GlowSquid) | Body::Young(GlowSquid)
        )
    }

    pub(in crate::life) fn glow_size(&self) -> f32 {
        size(matches!(self.body, Body::Young(_)))
    }

    pub fn dark_ticks(&self) -> u8 {
        if self.glow_squid() {
            self.fleece & !INK
        } else {
            0
        }
    }

    /// Only a recent attack emits ink. Losing air or burning can darken
    /// the mantle, but neither creates a bogus player sound.
    pub fn ink_age(&self) -> Option<u8> {
        if matches!(
            self.body,
            Body::Creature(Creature::Squid) | Body::Young(Creature::Squid)
        ) {
            return self.fleece.checked_sub(1).filter(|&t| t < 20);
        }
        (self.glow_squid() && self.fleece & INK != 0)
            .then(|| DARK.saturating_sub(self.dark_ticks()))
    }

    pub(in crate::life) fn squirt(&mut self) {
        self.fleece = INK | DARK;
    }

    pub(super) fn valid_glow(&self) -> bool {
        self.id != 0
            && self.health <= 10
            && self.at.into_iter().all(f32::is_finite)
            && self.dark_ticks() <= DARK
            && self.ink_age().is_none_or(|t| t < 20)
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(in crate::life) struct Swimmer {
    pub(in crate::life) wild: bool,
    dry: u16,
    fall: f32,
    health: u16,
}

pub(in crate::life) fn load<'de, D: serde::Deserializer<'de>>(
    de: D,
) -> Result<std::collections::BTreeMap<u64, Swimmer>, D::Error> {
    schools::load_records(de, Swimmer::valid)
}

impl Swimmer {
    pub(super) fn valid(&self) -> bool {
        self.dry < AIR && self.fall.is_finite() && self.fall >= 0. && self.health <= 10
    }

    pub(super) fn step(&mut self, w: &mut World, e: &mut Entity, seated: bool) {
        let dark = e.dark_ticks();
        if e.health < self.health && dark < DARK {
            e.fleece = DARK;
        } else if dark != 0 {
            e.fleece -= 1;
            if dark <= DARK - 19 {
                e.fleece &= !INK;
            }
        }
        let fluid = at(w, cell(e.at));
        if terrain::breathable_water(fluid) || (seated && fluid.is_waterlogged()) {
            self.dry = 0;
            self.fall = 0.;
        } else {
            self.dry = self.dry.saturating_add(1);
            if self.dry >= AIR {
                e.health = 0;
                return;
            }
            if seated || fluid.is_bubble_column() {
                self.fall = 0.;
                self.health = e.health;
                return;
            }
            // Stranded animals cannot walk. Falling and landing are
            // independent of the air supply, including across a reload.
            let me = Mob::unowned(GlowSquid, e.at, matches!(e.body, Body::Young(_)));
            // Recover the starting height instead of summing rounded steps
            // that can move an integral fall across a damage threshold.
            let peak = e.at[1] + self.fall;
            if let Some((floor, support)) = terrain::floor_contact(w, me) {
                self.fall = (peak - floor).max(0.);
                e.at[1] = floor;
                if self.fall > 3. {
                    let damage = if support.is_hay_bale() {
                        ((self.fall - 3.) / 5.).floor() as u8
                    } else {
                        (self.fall - 3.).ceil() as u8
                    };
                    if damage > 0 {
                        e.health = e.health.saturating_sub(damage.into());
                        e.fleece = DARK;
                    }
                }
                self.fall = 0.;
            } else {
                e.at[1] -= 0.24;
                self.fall = peak - e.at[1];
            }
        }
        self.health = e.health;
    }
}

impl Life {
    pub(in crate::life) fn glow_arrival(&mut self, at: Point, body: Body, health: u16, wild: bool) {
        let health = health.min(10);
        self.append_entity(at, body, health);
        self.glow_squids.insert(
            self.next_id,
            Swimmer {
                wild,
                dry: 0,
                fall: 0.,
                health,
            },
        );
    }

    pub(super) fn glow_baby_site(&self, w: &mut World, child: Mob) -> Option<Point> {
        for axis in [0, 2, 1] {
            for sign in [-1., 1.] {
                let mut at = child.at;
                at[axis] += sign;
                if self.spawn_room(w, Mob { at, ..child }) && child.clear_slide(w, at, true) {
                    return Some(at);
                }
            }
        }
        None
    }
}

impl Brain {
    pub(super) fn glow_plan(&self, w: &mut World, s: &Senses) -> Plan {
        let me = s.me;
        if !terrain::water(at(w, cell(me.at))) {
            return Plan::wait(Goal::Rest, me.at);
        }
        if let Some(alarm) = self.alarm {
            return Plan::escape(me, alarm.origin, 0.15).until(alarm.until);
        }
        if me.young {
            let parent = |m: &Mob| m.kind == GlowSquid && !m.young;
            let follow = if let Some(Focus::Creature(id)) = self.plan.focus {
                s.neighbors()
                    .find(|m| m.id == id && parent(m) && dist(me.at, m.at) <= 16. * 16.)
            } else {
                None
            };
            if let Some(adult) = follow.or_else(|| s.closest(8., parent)) {
                let pace = if dist(me.at, adult.at) <= 1.5 * 1.5 {
                    0.
                } else {
                    0.09
                };
                return Plan::go(Goal::Follow, adult.at, pace).target(Focus::Creature(adult.id));
            }
        }
        self.squid(w, s)
    }
}
