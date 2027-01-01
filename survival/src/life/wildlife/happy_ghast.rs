//! Free flight, social following and recovery. A rider or someone standing
//! on the deck already takes precedence in the mounted flight controller.
use super::*;
use crate::environment::{CLOUD_BASE, CLOUD_HEIGHT, Weather};

pub(super) fn recover(w: &mut World, weather: Weather, me: Mob, e: &mut Entity, now: u64) {
    // Age-locked youngsters still have a heartbeat.
    let elapsed = if e.age == 0 { now } else { u64::from(e.age) };
    if e.health >= me.kind.max_hp() || !elapsed.is_multiple_of(20) {
        return;
    }
    let [x, y, z] = me.at;
    let top = y + me.height();
    let clouds =
        w.generator().is_overworld() && top >= CLOUD_BASE && y <= CLOUD_BASE + CLOUD_HEIGHT;
    if elapsed.is_multiple_of(600)
        || clouds
        || weather
            .precipitation_from(w, cell([x, top.ceil(), z]))
            .is_some()
    {
        e.health += 1;
    }
}

impl Brain {
    pub(super) fn happy_ghast(&mut self, w: &mut World, s: &Senses) -> Plan {
        let me = s.me;
        let reach: f32 = if me.young || me.harnessed { 48. } else { 80. };
        if s.lead.is_none() && !s.ridden && dist(me.at, self.home) >= reach * reach {
            self.home = me.at;
        }
        let lure = if me.young {
            s.closest_player(16., |p| p.holds(332))
        } else {
            attention::nearest(s, 16., |p| {
                p.holds(332)
                    || !me.harnessed
                        && p.offers(|item| horses::TackSlot::accepts_for(me.kind, item).is_some())
            })
        };
        if let Some(player) = lure {
            let gap = if me.young { 3. } else { 7. };
            let speed = if dist(me.at, player.feet) < gap * gap {
                0.
            } else {
                0.085
            };
            return Plan::go(Goal::Follow, player.eye, speed).within(gap);
        }
        if me.young {
            // A player can lead a youngster even without a snowball.
            // Otherwise the nearest visible adult keeps the group together.
            if let Some(p) = s.visible_player(w, 17., |p| !p.position_only)
                && dist(me.at, p.feet) >= 9.
            {
                return Plan::go(Goal::Follow, p.eye, 0.06).within(2.);
            }
            if let Some(adult) = s.visible_mob(w, 17., |m| m.kind == me.kind && !m.young)
                && dist(me.at, adult.at) >= 9.
            {
                return Plan::go(Goal::Follow, above(adult.at, adult.eye_height()), 0.06)
                    .within(2.);
            }
        }
        if self.plan.goal == Goal::Roam && self.plan.until > s.now {
            return self.plan;
        }
        let draw = s.draw(w);
        let [x, y, z] = self.home;
        let offset = |bits: u64| (bits % 13) as f32 - 6.;
        let point = [
            x + offset(draw),
            y + 1. + ((draw >> 8) % 4) as f32,
            z + offset(draw >> 16),
        ];
        Plan::go(Goal::Roam, point, 0.045).until(s.now + 120)
    }
}
