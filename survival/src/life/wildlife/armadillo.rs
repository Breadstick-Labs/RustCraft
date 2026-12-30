//! Shell defense and scute collection. Perception runs before matching pairs
//! so a threat cancels courtship even on its last tick.
use super::*;
use Creature::Armadillo;
use brain::Focus;
use rustcraft_voxel::player::body_contact;
use std::collections::BTreeMap;

#[cfg(test)]
mod tests;

const SCUTE: u16 = 702;
use crate::life::form::Roll;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub(in crate::life) struct Shell {
    shed_in: Option<u16>,
    danger: u8,
    attacker: Option<(Focus, u8)>,
    closing: u8,
    peek_in: u16,
    peeking: u8,
    brushed: u8,
    shed: u8,
    reduced: u8,
    half: bool,
    // The shared recovery table rounds the strongest hit up to a whole point.
    // Match both parts of its entry so a later hit cannot inherit this half.
    #[serde(skip_serializing_if = "Option::is_none")]
    half_peak: Option<(u64, u8)>,
}

impl Shell {
    pub(in crate::life) fn check_records(
        &self,
        ids: crate::life::identity::Issued,
    ) -> std::io::Result<()> {
        if let Some((focus, _)) = self.attacker {
            focus.check_record(ids)?;
        }
        Ok(())
    }

    // Keep half points across hits, even if the animal opens between them.
    pub(in crate::life) fn absorb(&mut self, amount: u8) -> u8 {
        self.reduced = 8;
        self.whole_points(u16::from(amount.saturating_sub(1)))
    }

    fn whole_points(&mut self, incoming: u16) -> u8 {
        let halves = incoming + u16::from(self.half);
        self.half = !halves.is_multiple_of(2);
        (halves / 2) as u8
    }

    fn open(&mut self) {
        self.danger = 0;
        self.closing = 0;
        self.peek_in = 0;
        self.peeking = 0;
    }

    fn roll(&mut self, prior: Roll) {
        if prior == Roll::Open {
            self.closing = 11;
        }
        self.danger = 80;
    }

    pub(in crate::life) fn brace(
        &mut self,
        e: &mut Entity,
        w: Option<&World>,
        passengers: &BTreeMap<u64, u64>,
        leads: &[leads::Link],
        burning: &BTreeMap<u64, u64>,
    ) -> bool {
        if passengers.contains_key(&e.id)
            || leads.iter().any(|l| l.holds(e.id))
            || burning.contains_key(&e.id)
        {
            return false;
        }
        if let Some(w) = w {
            let [width, height, _] = Armadillo
                .species()
                .dimensions(matches!(e.body, Body::Young(_)));
            let contact = body_contact(e.at, width * 0.5, height, |p| {
                w.loaded_block(p).unwrap_or(Block::Stone)
            });
            if contact.water || contact.lava {
                return false;
            }
        }
        self.roll(e.form.armor().roll);
        e.form = self.posture_view(e.form.armor().fed);
        true
    }

    fn posture(&self) -> Roll {
        match self.danger {
            0 => Roll::Open,
            1..=30 => Roll::Opening,
            _ if self.closing > 0 => Roll::Closing,
            _ => Roll::Closed,
        }
    }

    fn tick(&mut self, seed: u64, young: bool, grounded: bool) -> bool {
        self.danger = self.danger.saturating_sub(1);
        self.attacker = self
            .attacker
            .and_then(|(who, t)| t.checked_sub(1).map(|t| (who, t)));
        self.closing = self.closing.saturating_sub(1);
        self.peeking = self.peeking.saturating_sub(1);
        self.brushed = self.brushed.saturating_sub(1);
        self.shed = self.shed.saturating_sub(1);
        self.reduced = self.reduced.saturating_sub(1);
        if self.posture() == Roll::Closed {
            if self.peek_in == 0 {
                self.peek_in = 150 + (mix(seed ^ 17) % 301) as u16;
            }
            self.peek_in -= 1;
            if self.peek_in == 0 && grounded && self.danger >= 75 {
                self.peeking = 8;
            }
        } else {
            self.peek_in = 0;
            self.peeking = 0;
        }
        let timer = self.shed_in.get_or_insert_with(|| interval(seed));
        *timer = timer.saturating_sub(1);
        if young || *timer > 0 {
            return false;
        }
        *timer = interval(seed);
        self.shed = 8;
        true
    }

    fn posture_view(&self, fed: bool) -> Form {
        Form::Armadillo(form::Armadillo {
            roll: self.posture(),
            peeking: self.peeking != 0,
            brushed: self.brushed != 0,
            shed: self.shed != 0,
            deflected: self.reduced != 0,
            fed,
        })
    }
}

fn interval(seed: u64) -> u16 {
    6000 + (mix(seed) % 6000) as u16
}

impl splash::Alchemy {
    /// A shell reduces an incoming hit before the hurt window compares it
    /// to the first one. A creature can curl up between a shaft and its
    /// coating, then reopen while that same window is still active.
    /// None means the hit was refused. An accepted hit can cost zero HP.
    pub(in crate::life) fn accepted_impact(
        &mut self,
        recovery: &mut BTreeMap<u64, (u64, u8)>,
        e: &Entity,
        now: u64,
        raw: u8,
    ) -> Option<(u8, bool)> {
        if raw == 0 {
            return None;
        }
        if !e.armadillo() {
            let hit = combat::creature_impact(recovery, e.id, now, raw);
            return (hit.0 > 0).then_some(hit);
        }
        let shell = self.shells.entry(e.id).or_default();
        let closed = e.rolled_up();
        let incoming = if closed {
            u16::from(raw - 1)
        } else {
            2 * u16::from(raw)
        };
        let (start, extra, fresh) = match recovery.get(&e.id) {
            Some(&prior) if combat::recovering(now, prior.0, prior.1) => {
                let previous = (u16::from(prior.1) * 2)
                    .saturating_sub(u16::from(shell.half_peak == Some(prior)));
                if incoming <= previous {
                    return None;
                }
                (prior.0, incoming - previous, false)
            }
            _ => (now, incoming, true),
        };
        let peak = (start, incoming.div_ceil(2) as u8);
        recovery.insert(e.id, peak);
        shell.half_peak = (!incoming.is_multiple_of(2)).then_some(peak);
        let damage = if closed {
            // Shell::absorb will subtract one and carry the half-point wound.
            (extra + 1) as u8
        } else {
            // Reopening loses the protection but keeps earlier half wounds.
            shell.whole_points(extra)
        };
        Some((damage, fresh))
    }

    pub(in crate::life) fn creature_hit(
        &mut self,
        recovery: &mut BTreeMap<u64, (u64, u8)>,
        e: &Entity,
        now: u64,
        raw: u8,
    ) -> u8 {
        self.accepted_impact(recovery, e, now, raw)
            .map_or(0, |(amount, _)| amount)
    }
}

impl crate::life::Actor {
    pub(in crate::life) fn armadillo(&self) -> bool {
        matches!(
            self.body,
            Body::Creature(Armadillo) | Body::Young(Armadillo)
        )
    }
    pub(in crate::life) fn rolled_up(&self) -> bool {
        self.armadillo() && self.form.armor().roll != Roll::Open
    }
}

// A threat in the expanded box is sensed even behind a wall.
fn frightened(
    me: Mob,
    mobs: &[(usize, Mob)],
    players: &[Observer],
    attacker: Option<Focus>,
) -> bool {
    let near = |p: Point, radius: f32, height: f32| {
        [0, 2]
            .iter()
            .all(|&axis| (p[axis] - me.at[axis]).abs() < 7. + me.radius() + radius)
            && p[1] + height > me.at[1] - 2.
            && p[1] < me.at[1] + me.height() + 2.
    };
    players.iter().any(|p| {
        p.active
            && !p.position_only
            && (p.startling || attacker == Some(Focus::Player(p.owner)))
            && near(p.feet, 0.3, p.height)
    }) || mobs.iter().any(|(_, m)| {
        (m.infected
            || splash::conditions::undead(m.kind)
            || attacker == Some(Focus::Creature(m.id)))
            && near(m.at, m.radius(), m.height())
    })
}

impl Life {
    pub(in crate::life) fn open_shell(&mut self, index: usize) {
        let e = &mut self.entities[index];
        if e.armadillo() {
            e.form = Form::Armadillo(form::Armadillo {
                roll: Roll::Open,
                peeking: false,
                ..e.form.armor()
            });
            if let Some(s) = self.alchemy.shells.get_mut(&e.id) {
                s.open();
            }
        }
    }

    pub(super) fn startle_shell(&mut self, w: Option<&World>, id: u64, attacker: Focus) {
        let Some(e) = self
            .entities
            .iter_mut()
            .find(|e| e.id == id && e.armadillo() && e.health > 0)
        else {
            return;
        };
        let s = self.alchemy.shells.entry(id).or_default();
        s.attacker = Some((attacker, 100));
        if s.brace(e, w, &self.passengers, &self.leads, &self.burning) {
            self.environment.love.remove(&id);
        }
    }

    pub(super) fn armadillo_steps(
        &mut self,
        w: &mut World,
        players: &[Observer],
        mobs: &mut [(usize, Mob)],
    ) {
        for j in 0..mobs.len() {
            let (index, me) = mobs[j];
            if me.kind != Armadillo || !me.loaded_footprint(w, me.at) {
                continue;
            }
            let pressed = body_contact(me.at, me.radius(), me.height(), |p| {
                w.loaded_block(p).unwrap_or(Block::Stone)
            });
            let floor = terrain::floor_contact(w, me);
            let panic = pressed.lava
                || self.burning.contains_key(&me.id)
                || floor
                    .is_some_and(|(y, b)| b == Block::MagmaBlock && (me.at[1] - y).abs() < 0.025)
                || self
                    .alchemy
                    .active(me.id, crate::alchemy::Effect::Poison)
                    .is_some()
                || self
                    .alchemy
                    .active(me.id, crate::alchemy::Effect::Freezing)
                    .is_some();
            let inhibited = panic
                || pressed.water
                || self.passengers.contains_key(&me.id)
                || self.leads.iter().any(|l| l.holds(me.id));
            let meal = self.meal_pulse(me.id);
            let s = self.alchemy.shells.entry(me.id).or_default();
            let seed = me.id.rotate_left(31) ^ self.time ^ w.seed();
            let grounded = floor.is_some_and(|(y, _)| (me.at[1] - y).abs() < 0.025);
            let shed = s.tick(seed, me.young, grounded);
            if inhibited {
                s.open();
                if panic {
                    let brain = self
                        .brains
                        .entry(me.id)
                        .or_insert_with(|| Brain::new(me, self.time));
                    let angle = ((mix(me.id ^ (self.time / 20)) % 360) as f32).to_radians();
                    brain.alarm = Some(brain::Alarm {
                        owner: 0,
                        origin: [me.at[0] + angle.sin(), me.at[1], me.at[2] + angle.cos()],
                        until: self.time + 20,
                    });
                    brain.next_thought = self.time;
                }
            } else if grounded
                && (self.time.wrapping_add(me.id)).is_multiple_of(5)
                && !self
                    .brains
                    .get(&me.id)
                    .is_some_and(|b| b.alarm.is_some_and(|a| a.until > self.time))
                && frightened(me, mobs, players, s.attacker.map(|(who, _)| who))
            {
                s.roll(me.form.armor().roll);
            }
            if s.danger != 0 {
                self.environment.love.remove(&me.id);
            }
            let posture = s.posture_view(meal);
            self.entities[index].form = posture;
            mobs[j].1.form = posture;
            if shed {
                self.drop_stack(me.at, Stack::one(SCUTE));
            }
        }
    }

    pub(in crate::life) fn brush_shell(&mut self, i: usize) -> bool {
        let e = &mut self.entities[i];
        if !matches!(e.body, Body::Creature(Armadillo)) || e.health == 0 {
            return false;
        }
        self.alchemy.shells.entry(e.id).or_default().brushed = 8;
        e.form = Form::Armadillo(form::Armadillo {
            brushed: true,
            ..e.form.armor()
        });
        let feet = e.at;
        self.drop_stack(feet, Stack::one(SCUTE));
        true
    }

    pub(in crate::life) fn brush_outlet(&mut self, at: Cell) -> bool {
        self.outlet_residents(at, |kind, young| kind == Armadillo && !young)
            .into_iter()
            .any(|(i, _)| self.brush_shell(i))
    }
}

impl Brain {
    pub(super) fn armadillo_plan(&mut self, w: &mut World, s: &Senses) -> Plan {
        let me = s.me;
        if let Some(alarm) = self.alarm {
            return Plan::escape(me, alarm.origin, 0.13);
        }
        if let Some(mate) = s.mate {
            return herd::court(me, mate);
        }
        let drawn = s.draw(w);
        let following = matches!(self.plan.focus, Some(Focus::Player(_)));
        if self.next_growth_bonus <= s.now
            && let Some(player) = s.visible_player(w, 10., |p| {
                !p.position_only && p.offers(|s| s.id == 375 && s.meta == 0)
            })
        {
            return Plan::go(Goal::Follow, player.feet, 0.085)
                .within(if me.young { 1. } else { 2. })
                .target(Focus::Player(player.owner));
        }
        if following {
            self.next_growth_bonus = s.now + 100;
        }
        if me.young
            && let Some(parent) = s.visible_mob(w, 16., |m| m.kind == Armadillo && !m.young)
        {
            let limit = if self.plan.focus == Some(Focus::Creature(parent.id)) {
                4.
            } else {
                5. + (drawn % 12) as f32
            };
            if dist(me.at, parent.at) > limit * limit {
                return Plan::go(Goal::Follow, parent.at, 0.095)
                    .within(4.)
                    .target(Focus::Creature(parent.id));
            }
        }
        self.roam(w, s, 0.055, 6.)
    }
}
