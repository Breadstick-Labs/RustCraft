//! Zombie alarms carry the reported location. Only a visible target
//! can replace that location or authorize a strike.
use super::*;

impl Creature {
    pub(in crate::life::wildlife) fn zombie_family(self) -> bool {
        matches!(
            self,
            Self::Zombie | Self::Husk | Self::Frostbite | Self::Drowned
        )
    }
}

impl crate::life::Actor {
    // A fatal blow cannot rally these groups. Pigmen share this rule
    // without joining the ordinary zombies' hunting or targeting logic.
    pub(in crate::life) fn needs_live_alarm(&self) -> bool {
        self.zombie_family() || self.pigman()
    }

    fn pigman(&self) -> bool {
        matches!(
            self.body,
            Body::Creature(Creature::Pigman) | Body::Young(Creature::Pigman)
        )
    }

    pub(in crate::life) fn zombie_family(&self) -> bool {
        matches!(self.body, Body::Creature(kind) | Body::Young(kind) if kind.zombie_family())
    }
}

impl Mob {
    pub(super) fn zombie_reach(self) -> f32 {
        // The measured gap between body edges is independent of age.
        const STRIKE_GAP: f32 = 0.828_285_7;
        self.radius() + 0.3 + STRIKE_GAP
    }

    fn in_striking_distance(self, target: Point) -> bool {
        [0, 2]
            .into_iter()
            .all(|i| (target[i] - self.at[i]).abs() <= self.zombie_reach())
    }

    fn hears_zombie(self, caller: Mob) -> bool {
        // Ordinary zombies call the whole family. The specialized
        // variants, including infected villagers, call only their own.
        if caller.infected && !self.infected
            || caller.kind != Creature::Zombie && caller.kind != self.kind
        {
            return false;
        }
        // Compare the stored positions and body dimensions without rounding
        // a second time when adding a small radius to a large range.
        let radius = f64::from(self.radius());
        let range = f64::from(caller.kind.species().follow_range);
        let dy = f64::from(self.at[1]) - f64::from(caller.at[1]);
        // The search box extends one extra block on the positive sides.
        // Test intersection with the helper's body, including juveniles.
        [0, 2].into_iter().all(|axis| {
            let delta = f64::from(self.at[axis]) - f64::from(caller.at[axis]);
            delta > -range - radius && delta < range + 1. + radius
        }) && dy > -10. - f64::from(self.height())
            && dy < 11.
    }

    pub(super) fn zombie_prey(self, w: &World) -> bool {
        use Creature::*;
        matches!(self.kind, Villager | WanderingTrader | IronGolem)
            || self.kind == Turtle
                && self.young
                && w.loaded_block(cell(self.at)).is_some_and(|b| !water(b))
    }
}

impl Pursuit {
    pub(super) fn walking_to_player(&self, s: &Senses) -> bool {
        !s.me.infected
            && !s.seats.contains_key(&s.me.id)
            && self.style == Style::Melee
            && matches!(self.focus, Focus::Player(_))
    }

    // The faster juvenile can reach the final node before entering melee
    // range. Carry its stride through the approach so that it brakes at the
    // node. Adults only need to coast when already in striking distance.
    pub(super) fn close_on_player(
        &self,
        w: &World,
        me: Mob,
        previous_target: Point,
        previous: Plan,
        plan: &mut Plan,
    ) {
        let close = me.in_striking_distance(self.last);
        if (!close && !me.young) || w.loaded_block(cell(me.at)) != Some(Block::Air) {
            return;
        }

        if close && !me.loaded_footprint(w, self.last) {
            plan.speed = 0.;
            return;
        }

        // The previous plan stores the unscaled stride across checkpoints.
        // Never carry a step into a new pursuit or inherit an idle walk.
        const DRAG: f32 = 0.546;
        let speed = Self::WALK_SPEED * if me.young { Self::YOUNG_SCALE } else { 1. };
        let carry = if self.locked > 1
            && previous.goal == Goal::Pursue
            && previous.focus == Some(self.focus)
        {
            previous.speed.clamp(0., speed) * DRAG
        } else {
            0.
        };
        let coast = if carry < 0.003 { 0. } else { carry };
        let drive = if self.zombie_arrived {
            0.
        } else {
            speed * (1. - DRAG)
        };
        plan.speed = coast + drive;
        if close {
            plan.stop = 0.;
        }
        // Crossing behind a running juvenile takes a turn. On a straight
        // reversal its previous stride carries it forward for one more step.
        // The new drive then has to overcome the remaining forward motion.
        if close
            && me.young
            && coast > 0.
            && previous.destination[1] == me.at[1]
            && [0, 2].into_iter().any(|i| {
                previous.destination[2 - i] == me.at[2 - i]
                    && self.last[2 - i] == me.at[2 - i]
                    && (previous.destination[i] - me.at[i]) * (self.last[i] - me.at[i]) < 0.
            })
        {
            if previous.destination == previous_target {
                plan.destination = previous.destination;
                plan.speed = coast;
            } else {
                plan.speed = (drive - coast).max(0.);
            }
        }
    }

    // A straight route includes the starting cell. At the very edge of
    // follow range the last reachable node is one cell short of the goal.
    // Keep that node only while pursuing the same visible destination.
    fn short_endpoint(me: Mob, target: Cell) -> Option<Cell> {
        let start = cell(me.at);
        let range = u32::from(me.kind.species().follow_range);
        let axis = [0, 2]
            .into_iter()
            .find(|&i| start[i].abs_diff(target[i]) == range && start[2 - i] == target[2 - i])?;
        let mut last = target;
        last[axis] += (start[axis] - target[axis]).signum();
        (start[1] == target[1]).then_some(last)
    }

    // A long approach can end inside the first swing's recovery. Completing
    // the route lets the next melee goal open with its own swing. Test the
    // previous tick's arrival before moving, without granting a hit through
    // cover or transferring the restart to a different player.
    pub(super) fn restart_zombie_melee(
        &mut self,
        s: &Senses,
        target: Point,
        on_foot_in_sight: bool,
        next_attack: &mut u64,
    ) {
        let me = s.me;
        // Check a juvenile's completed short route before a moving player
        // invalidates the endpoint. Only this same visible pursuit may
        // restart, and only on its normal decision tick.
        let finished_short =
            me.young && on_foot_in_sight && self.zombie_arrived && self.zombie_endpoint.is_some();
        if !on_foot_in_sight || cell(self.last) != cell(target) {
            if self.zombie_endpoint.take().is_some() {
                self.zombie_arrived = false;
            }
        } else if self.age == 0 {
            self.zombie_endpoint = Self::short_endpoint(me, cell(target));
        }
        let endpoint = self.zombie_endpoint.map_or(target, center);
        let arrived = on_foot_in_sight
            && (target[1] - me.at[1]).abs() < 1.
            && [0, 2]
                .into_iter()
                .all(|i| (endpoint[i] - me.at[i]).abs() < 0.75 - me.radius());
        let completed = std::mem::replace(&mut self.zombie_arrived, arrived);
        // Check for a new goal on the zombie's normal staggered phase,
        // at least one second after the previous goal began.
        if self.age >= 20 && (finished_short || arrived && completed) {
            if (s.now ^ me.id).is_multiple_of(2) {
                self.age = 0;
                if self.zombie_endpoint.take().is_some() {
                    self.zombie_arrived = false;
                }
                *next_attack = s.now;
            } else {
                *next_attack = (*next_attack).max(s.now + 1);
            }
        }
        // The juvenile tests its swing before taking that step. Entering
        // range as the path ends must not spend the old goal's attack.
        // The normal post-step checks still require reach and line of sight.
        if me.young && on_foot_in_sight && !me.in_striking_distance(target) {
            *next_attack = (*next_attack).max(s.now + 1);
        }
    }

    pub(super) fn fresh_report(&self, kind: Creature, alarm: Option<Alarm>, now: u64) -> bool {
        self.updated == now
            && self.seen == now
            && self.age == 0
            && self.locked == 0
            && self.throw.is_none()
            && alarm.is_some_and(|a| {
                (kind.zombie_family() && a.until.checked_sub(now) == Some(60)
                    || kind == Creature::Pigman && a.until > now)
                    && self.focus == Focus::Player(a.owner)
                    && self.last == a.origin
            })
    }
}

impl Life {
    pub(in crate::life) fn pigman_angry_at(&self, id: u64, owner: u64) -> bool {
        if let Some(alarm) = self.brains.get(&id).and_then(|b| b.alarm) {
            return alarm.owner == owner && alarm.until > self.time;
        }
        // Older saves have a shared or per-resident timer without an owner.
        self.pigman_anger > self.time
            || self
                .environment
                .angry
                .get(&id)
                .is_some_and(|&until| until > self.time)
    }

    pub(in crate::life::wildlife) fn warn_zombies(
        &mut self,
        caller: Mob,
        owner: u64,
        origin: Point,
        struck: bool,
    ) {
        let now = self.time;
        let night = self.night();
        // Pigmen use the same call box but never join a zombie horde.
        let pigmen = caller.kind == Creature::Pigman;
        for e in &self.entities {
            let ally = if pigmen {
                e.pigman()
            } else {
                e.zombie_family()
            };
            if e.health == 0 || !ally || (!struck && e.id == caller.id) {
                continue;
            }
            let Some(me) = Mob::snapshot(e, &self.environment, night, now) else {
                continue;
            };
            if me.owner.is_some()
                || me.id != caller.id
                    && (!me.hears_zombie(caller)
                        || self.brains.get(&me.id).is_some_and(|b| {
                            b.pursuit.is_some()
                                || b.plan.focus.is_some()
                                || b.defend.is_some_and(|(_, until)| until > now)
                                // A Pigman can remember an attacker after losing
                                // the trail. A new sighting can restart that search.
                                || b.alarm.is_some_and(|a| {
                                    a.until > now && (!pigmen || a.owner != owner)
                                })
                        }))
            {
                continue;
            }
            let brain = self
                .brains
                .entry(me.id)
                .or_insert_with(|| Brain::new(me, now));
            let until = if pigmen || me.id == caller.id {
                let until = if pigmen {
                    let draw = pigman_roll(now, me.id, owner);
                    brain.pigman_call = Some(brain::PigmanCall {
                        direct: me.id == caller.id,
                        wait: call_delay(draw),
                    });
                    forgiveness(now, draw)
                } else {
                    now + 300
                };
                self.environment.angry.insert(me.id, until);
                until
            } else {
                now + 60
            };
            if me.id != caller.id {
                // Helpers may investigate the reported spot even behind
                // cover. Neither contact nor a further call gains sight.
                let report = Mark {
                    focus: Focus::Player(owner),
                    feet: origin,
                    eye: above(origin, 1.62),
                    height: 1.8,
                };
                brain.pursuit = Some(Box::new(Pursuit::new(report, now, e.weapon())));
            }
            brain.alarm = Some(Alarm {
                owner,
                origin,
                until,
            });
            brain.next_thought = now;
        }
    }
}

fn pigman_roll(now: u64, id: u64, owner: u64) -> u64 {
    mix(now ^ id.rotate_left(31) ^ owner.rotate_left(17))
}

fn call_delay(draw: u64) -> u8 {
    80 + ((draw >> 32) % 41) as u8
}

fn forgiveness(now: u64, draw: u64) -> u64 {
    now.saturating_add(400 + draw % 381)
}

impl Brain {
    // Keeping the target renews anger, even during a short search behind
    // cover. Calling for help requires seeing the attacker on this tick.
    pub(in crate::life::wildlife) fn update_pigman_alarm(
        &mut self,
        s: &Senses,
        angry: &mut BTreeMap<u64, u64>,
        actions: &mut Vec<Action>,
    ) {
        let Some(alarm) = &mut self.alarm else {
            self.pigman_call = None;
            return;
        };
        let Some(h) = self
            .pursuit
            .as_ref()
            .filter(|h| h.updated == s.now && h.focus == Focus::Player(alarm.owner))
        else {
            self.pigman_call = None;
            return;
        };
        let draw = pigman_roll(s.now, s.me.id, alarm.owner);
        alarm.until = forgiveness(s.now, draw);
        angry.insert(s.me.id, alarm.until);
        // Reacquisition and legacy saves start a fresh call interval but
        // never grant the longer memory reserved for the original victim.
        let call = self.pigman_call.get_or_insert(brain::PigmanCall {
            direct: false,
            wait: call_delay(draw),
        });
        call.wait = call.wait.clamp(1, 120) - 1;
        if call.wait == 0 {
            call.wait = call_delay(draw);
            if h.seen == s.now && h.locked > 0 {
                actions.push(Action::CallPigmen(s.me, alarm.owner, h.last));
            }
        }
    }

    pub(in crate::life::wildlife) fn quarry_report(&self) -> Option<(Focus, Point)> {
        self.pursuit.as_ref().map(|h| (h.focus, h.last))
    }

    pub(in crate::life::wildlife) fn answer_call(
        &mut self,
        focus: Focus,
        feet: Point,
        now: u64,
        weapon: Weapon,
    ) {
        let report = Mark {
            focus,
            feet,
            eye: above(feet, 1.62),
            height: 1.8,
        };
        self.pursuit = Some(Box::new(Pursuit::new(report, now, weapon)));
        let until = now.saturating_add(60);
        match focus {
            Focus::Player(owner) => {
                self.alarm = Some(Alarm {
                    owner,
                    origin: feet,
                    until,
                })
            }
            Focus::Creature(id) => self.defend = Some((id, until)),
        }
        self.next_thought = now;
    }

    // Melee has its own start check on the first tick and then every
    // twenty ticks, staggered with the regular target searches. A direct
    // alarm or an attack already in progress never waits for a new check.
    pub(super) fn zombie_melee_ready(&self, s: &Senses, age: u32) -> bool {
        self.alarm.is_some()
            || self.defend.is_some()
            || age == 1
            || age > 20 && matches!(age % 20, 1 | 2) && (s.now ^ s.me.id).is_multiple_of(2)
    }

    pub(super) fn zombie_memory(
        &self,
        w: &World,
        s: &Senses,
        h: &Pursuit,
        range: f32,
    ) -> Option<Mark> {
        use Creature::*;
        let me = s.me;
        match h.focus {
            Focus::Player(_) if s.now.saturating_sub(h.seen) <= 60 => {
                Mark::within(s, h.focus, range)
            }
            Focus::Player(_) => None,
            Focus::Creature(id) => s
                .neighbors()
                .find(|m| {
                    m.id == id
                        && !m.feigning()
                        && dist(me.at, m.at) <= range * range
                        // A conversion can preserve the victim's id.
                        && (m.zombie_prey(w)
                            || self.defend.is_some_and(|(who, until)| who == id && until > s.now))
                        && (me.kind == Zombie && matches!(m.kind, Villager | WanderingTrader)
                            || s.now.saturating_sub(h.seen) <= 60)
                })
                .map(Mark::creature),
        }
    }

    pub(super) fn zombie_quarry(
        w: &mut World,
        s: &Senses,
        retained: Option<Mark>,
        range: f32,
        first_tick: bool,
    ) -> Option<Mark> {
        use Creature::*;
        let me = s.me;
        if retained.is_some_and(|m| matches!(m.focus, Focus::Player(_)))
            || !first_tick && !(s.now ^ me.id).is_multiple_of(2)
        {
            return retained;
        }
        // Independent one-in-five checks for each class, sharing one
        // per-mob draw so observer order and save boundaries do not matter.
        let roll = s.draw(w);
        let scans = |shift: u32| ((roll >> shift) as u16).is_multiple_of(5);
        // A successful player search outranks an ordinary creature target.
        // Keep equal-priority targets until lost, even if a closer one arrives.
        if scans(16)
            && let Some(p) =
                attention::nearest(s, range, |p| p.vulnerable && Mark::player(p).visible(w, me))
        {
            return Some(Mark::player(p));
        }
        if retained.is_some() {
            return retained;
        }
        for (kind, shift) in [(Villager, 32), (IronGolem, 48), (Turtle, 0)] {
            if scans(shift)
                && let Some(target) = s.closest(range.next_up(), |m| {
                    (m.kind == kind || kind == Villager && m.kind == WanderingTrader)
                        && dist(me.at, m.at) <= range * range
                        && m.zombie_prey(w)
                        && Mark::creature(*m).visible(w, me)
                })
            {
                return Some(Mark::creature(target));
            }
        }
        None
    }
}
