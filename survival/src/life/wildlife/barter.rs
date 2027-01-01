//! A Piglin reserves one ingot while inspecting it. The timer runs only
//! during simulated turns, so unloading a chunk cannot complete a payment.
use super::*;

mod guard;

const INSPECTION: u8 = 120;
const REFUSAL: u16 = 400;
const AFTER_MEAL: u8 = 200;
const NUGGET_STACK: u16 = 64;
const NUGGET_CAPACITY: u16 = 8 * NUGGET_STACK;

fn no_nuggets(count: &u16) -> bool {
    *count == 0
}

#[derive(Clone, Copy, Debug, Default, Serialize, Deserialize)]
pub(super) struct Exchange {
    looking: u8,
    refusing: u16,
    // A juvenile keeps its last ingot in its main hand. Earlier payments
    // are spent, and cannot become a second drop or barter reward.
    kept: bool,
    // A meal consumes one chop immediately. A full piglin can still
    // accept payment. The shared record already follows portal guests.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    fed: Option<u8>,
    // Only plain nuggets enter these eight slots. All stacks except the
    // last are full, so the count reconstructs the entire inventory.
    #[serde(default, skip_serializing_if = "no_nuggets")]
    nuggets: u16,
}

impl Exchange {
    fn idle(self) -> bool {
        self.looking == 0
            && self.refusing == 0
            && !self.kept
            && self.fed.is_none()
            && self.nuggets == 0
    }

    // A juvenile keeps the ingot in its main hand through conversion.
    // Death releases that ingot too, independently of the one under inspection.
    pub(super) fn loose_gold(self, release_hand: bool) -> impl Iterator<Item = Stack> {
        let ingots = usize::from(self.looking > 0) + usize::from(release_hand && self.kept);
        let nuggets = (0..self.nuggets)
            .step_by(NUGGET_STACK.into())
            .map(move |start| Stack {
                count: (self.nuggets - start).min(NUGGET_STACK) as u8,
                ..Stack::one(371)
            });
        std::iter::repeat_n(Stack::one(266), ingots).chain(nuggets)
    }
}

pub(super) fn restore<'de, D: serde::Deserializer<'de>>(
    d: D,
) -> Result<Option<Exchange>, D::Error> {
    let state = Option::<Exchange>::deserialize(d)?;
    if state.is_some_and(|s| {
        s.looking > INSPECTION
            || s.refusing > REFUSAL
            || s.looking > 0 && s.refusing > 0
            || s.fed.is_some_and(|n| !(1..=AFTER_MEAL).contains(&n))
            || s.nuggets > NUGGET_CAPACITY
    }) {
        return Err(serde::de::Error::custom("invalid Piglin barter state"));
    }
    Ok(state)
}

impl Brain {
    pub(super) fn inspecting_gold(&self) -> bool {
        self.kind == Creature::Piglin && self.barter.is_some_and(|s| s.looking > 0)
    }

    // Only a juvenile's main hand survives conversion. A pending offhand
    // payment is shed independently, and the new body cannot barter.
    pub(super) fn converted_gold(&self, young: bool) -> Option<Exchange> {
        (young && self.kind == Creature::Piglin && self.barter.is_some_and(|s| s.kept)).then_some(
            Exchange {
                kept: true,
                ..Exchange::default()
            },
        )
    }

    pub(in crate::life) fn show_barter(&self, e: &mut ActorView) {
        let Some(state) = self.barter else { return };
        if e.kit.has_shell() || state.looking == 0 && !state.kept {
            return;
        }
        if self.kind == Creature::Pigman && matches!(e.body, Body::Young(Creature::Pigman)) {
            e.kit.project_gold(false, state.kept);
            return;
        }
        if self.kind != Creature::Piglin {
            return;
        }
        // An uninitialized juvenile kit would otherwise inherit a crossbow.
        let young = matches!(e.body, Body::Young(Creature::Piglin));
        if young {
            e.kit = e.kit.with_weapon(Weapon::Bare);
        }
        e.kit.project_gold(state.looking > 0, young && state.kept);
    }

    fn accept_gold(&mut self, at: Point) -> bool {
        if self.kind != Creature::Piglin
            || self.barter.is_some_and(|s| s.looking > 0 || s.refusing > 0)
        {
            return false;
        }
        self.barter.get_or_insert_default().looking = INSPECTION;
        self.barrage = None;
        self.pursuit = None;
        self.navigation.clear_route();
        self.plan = Plan::wait(Goal::Rest, at);
        true
    }

    pub(super) fn interrupt_barter(&mut self, young: bool, player: bool) {
        if let Some(s) = self.barter.as_mut() {
            s.kept |= young && s.looking > 0;
            s.looking = 0;
        }
        if player {
            self.barter.get_or_insert_default().refusing = REFUSAL;
        } else if self.barter.is_some_and(Exchange::idle) {
            self.barter = None;
        }
        self.next_thought = 0;
    }
}

impl Life {
    pub(in crate::life) fn valid_barters(&self) -> bool {
        // Defeated, removed or retired mobs can leave stale brain entries
        // until the next prune. An unissued ID cannot be such a retiree.
        if self
            .brains
            .iter()
            .any(|(&id, brain)| brain.barter.is_some() && (id == 0 || id > self.next_id))
        {
            return false;
        }
        let mut seen = BTreeSet::new();
        self.entities.iter().all(|e| {
            let Some(brain) = self.brains.get(&e.id) else {
                return true;
            };
            let Some(state) = brain.barter else {
                return true;
            };
            seen.insert(e.id)
                && match (brain.kind, e.body) {
                    (Creature::Piglin, Body::Young(Creature::Piglin)) => true,
                    (Creature::Piglin, Body::Creature(Creature::Piglin)) => !state.kept,
                    (Creature::Pigman, Body::Young(Creature::Pigman)) => {
                        state.kept
                            && state.looking == 0
                            && state.refusing == 0
                            && state.fed.is_none()
                            && state.nuggets == 0
                            && e.weapon() == Weapon::Bare
                            && !e.kit.has_shell()
                    }
                    _ => false,
                }
        })
    }

    pub(in crate::life) fn offer_gold(&mut self, a: &mut Explorer, slot: usize, i: usize) -> bool {
        let payment = a.held_mut(slot);
        let e = &self.entities[i];
        if !payment.is_some_and(|s| s.matches(Stack::one(266)) && s.valid())
            || !matches!(e.body, Body::Creature(Creature::Piglin))
            || e.health == 0
        {
            return false;
        }
        let Some(me) = Mob::snapshot(e, &self.environment, self.night(), self.time) else {
            return false;
        };
        if !self
            .brains
            .entry(e.id)
            .or_insert_with(|| Brain::new(me, self.time))
            .accept_gold(me.at)
        {
            return false;
        }
        consume(payment);
        if !a
            .gear
            .armor
            .iter()
            .flatten()
            .any(|s| (314..=317).contains(&s.id))
        {
            a.achieve(crate::progress::Goal::DistractPiglin);
        }
        true
    }

    pub(in crate::life) fn return_unspent_gold(&mut self, e: &Entity) {
        let Some(brain) = self.brains.get_mut(&e.id) else {
            return;
        };
        let young = match e.body {
            Body::Creature(Creature::Piglin) if brain.kind == Creature::Piglin => false,
            Body::Young(kind @ (Creature::Piglin | Creature::Pigman)) if brain.kind == kind => true,
            _ => return,
        };
        let Some(state) = brain.barter.take() else {
            return;
        };
        for stack in state.loose_gold(young) {
            self.drop_stack(e.at, stack);
        }
    }

    pub(super) fn barter_turn(
        &mut self,
        w: &mut World,
        me: Mob,
        players: &[Observer],
        collected: &mut BTreeSet<u64>,
    ) -> Option<Plan> {
        let brain = self
            .brains
            .entry(me.id)
            .or_insert_with(|| Brain::new(me, self.time));
        if brain.kind != Creature::Piglin || !me.young && brain.barter.is_some_and(|s| s.kept) {
            return None;
        }
        // A previous player alarm must not keep a now-peaceful piglin
        // from eating or watching gold. A payment in progress still runs.
        if self.rules.difficulty == Difficulty::Peaceful {
            brain.alarm = None;
        }
        let inspecting = brain.inspecting_gold();
        if let Some(s) = brain.barter.as_mut() {
            s.fed = s.fed.and_then(|n| n.checked_sub(1)).filter(|&n| n > 0);
            if s.refusing > 0 {
                s.refusing -= 1;
                if s.idle() {
                    brain.barter = None;
                }
                return None;
            }
            if s.looking > 0 {
                s.looking -= 1;
                if s.looking == 0 {
                    if me.young {
                        s.kept = true;
                    } else {
                        if s.idle() {
                            brain.barter = None;
                        }
                        self.pay_barter(w, me, players);
                    }
                }
            } else if s.idle() {
                brain.barter = None;
            }
        }
        // A payment still runs with ground pickup disabled. While inspecting,
        // the piglin can pocket nearby nuggets without walking away.
        let wait = Plan::wait(Goal::Rest, me.at);
        if !self.rules.mob_griefing {
            return inspecting.then_some(wait);
        }
        let Some((index, item, reachable)) = self.piglin_target(w, me, inspecting) else {
            return inspecting.then_some(wait);
        };
        let pile = &mut self.entities[index];
        if !reachable {
            return Some(Plan::go(Goal::Gather, pile.at, 0.2));
        }
        let brain = self.brains.get_mut(&me.id)?;
        if item.id == 371 {
            let stash = &mut brain.barter.get_or_insert_default().nuggets;
            let stored = (NUGGET_CAPACITY - *stash).min(item.count.into());
            *stash += stored;
            brain.navigation.clear_route();
            self.remove_barter_pile(index, collected);
            if stored < u16::from(item.count) {
                // Throw the excess as a fresh drop with the usual pickup delay.
                let roll = mix(w.seed() ^ me.id.rotate_left(21) ^ mix(self.time));
                let spill = Stack {
                    count: item.count - stored as u8,
                    ..item
                };
                self.drop_stack(above(me.at, me.eye_height() - 0.3), spill);
                self.pickups.deliver(self.next_id, toss_velocity(roll));
            }
            return Some(wait);
        }
        let gold = item.id == 266;
        if gold {
            if !brain.accept_gold(me.at) {
                return None;
            }
        } else {
            brain.barter.get_or_insert_default().fed = Some(AFTER_MEAL);
            brain.navigation.clear_route();
        }
        if gold
            && !me.young
            && let Some(owner) = self.pickups.thrower(pile.id)
            && players
                .iter()
                .any(|p| p.active && !p.position_only && p.owner == owner && !p.gold)
        {
            self.achievements
                .award(owner, crate::progress::Goal::DistractPiglin);
        }
        if item.count == 1 {
            self.remove_barter_pile(index, collected);
        } else {
            pile.body = Body::Drop(Stack {
                count: item.count - 1,
                ..item
            });
        }
        Some(wait)
    }

    fn remove_barter_pile(&mut self, index: usize, collected: &mut BTreeSet<u64>) {
        let pile = &mut self.entities[index];
        self.pickups.remove(pile.id);
        pile.health = 0;
        collected.insert(pile.id);
    }

    fn piglin_target(
        &self,
        w: &mut World,
        me: Mob,
        inspecting: bool,
    ) -> Option<(usize, Stack, bool)> {
        let brain = self.brains.get(&me.id)?;
        let state = brain.barter.unwrap_or_default();
        let room = NUGGET_CAPACITY - state.nuggets;
        if inspecting && room == 0 {
            return None;
        }
        let hungry = !inspecting
            && room >= NUGGET_STACK
            && state.fed.is_none()
            && brain.free_to_hunt(self.time);
        let eye = above(me.at, me.eye_height());
        self.entities
            .iter()
            .enumerate()
            .filter_map(|(index, e)| {
                let Body::Drop(item) = e.body else {
                    return None;
                };
                let wanted = match item.id {
                    266 => !inspecting && item.matches(Stack::one(266)),
                    371 => room > 0 && item.matches(Stack::one(371)),
                    319 | 320 => hungry,
                    _ => false,
                };
                if !wanted
                    || e.health == 0
                    || !item.valid()
                    || !self.pickups.available(e)
                    || dist(me.at, e.at) > 9. * 9.
                    || w.loaded_block(cell(e.at)).is_none()
                {
                    return None;
                }
                let in_height = if item.id == 266 {
                    (me.at[1] - 1.25..me.at[1] + me.height() + 1.).contains(&e.at[1])
                } else {
                    e.at[1] + 0.25 > me.at[1] && e.at[1] < me.at[1] + me.height()
                };
                let reachable = in_height
                    && [0, 2]
                        .into_iter()
                        .all(|i| (me.at[i] - e.at[i]).abs() < me.radius() + 1.125);
                if inspecting && !reachable {
                    return None;
                }
                (item.id == 371 && reachable || terrain::loaded_line(w, eye, above(e.at, 0.125)))
                    .then_some((index, item, reachable))
            })
            .min_by_key(|&(i, stack, reachable)| {
                // Collect within reach before pursuing a distant pile. An
                // ingot takes priority over food at the same range.
                (
                    !reachable,
                    stack.id != 266,
                    dist(me.at, self.entities[i].at).to_bits(),
                    self.entities[i].id,
                )
            })
    }

    fn pay_barter(&mut self, w: &mut World, me: Mob, players: &[Observer]) {
        let roll = mix(w.seed() ^ me.id.rotate_left(21) ^ mix(self.time) ^ 0x7069_676c_696e);
        let eye = above(me.at, me.eye_height());
        let target = players
            .iter()
            .filter(|p| {
                p.active && dist(me.at, p.feet) <= 16. * 16. && terrain::loaded_line(w, eye, p.eye)
            })
            .min_by_key(|p| (dist(me.at, p.feet).to_bits(), p.owner))
            .map(|p| above(p.feet, 1.));
        let velocity = if let Some(at) = target {
            let len = dist(me.at, at).sqrt().max(0.001);
            std::array::from_fn(|i| (at[i] - me.at[i]) / len * [0.2, 0.3, 0.2][i])
        } else {
            toss_velocity(roll)
        };
        self.drop_stack(above(eye, -0.3), reward(roll % 469, mix(roll)));
        self.pickups.deliver(self.next_id, velocity);
    }
}

fn toss_velocity(roll: u64) -> Point {
    let (x, z) = ((roll % 6283) as f32 * 0.001).sin_cos();
    [x * 0.2, 0.15, z * 0.2]
}

// A single weighted draw decides the item. Quantity or rank is independent.
pub(super) fn reward(draw: u64, amount: u64) -> Stack {
    let (id, meta, min, max) = match draw {
        0..=4 => (403, 0, 1, 1),
        5..=12 => (309, 0, 1, 1),
        13..=20 => (373, 8195, 1, 1),
        21..=28 => (373, 16387, 1, 1),
        29..=38 => (373, 0, 1, 1),
        39..=48 => (452, 0, 10, 36),
        49..=58 => (368, 0, 2, 4),
        59..=68 => (4373, 0, 1, 1),
        69..=88 => (287, 0, 3, 9),
        89..=108 => (560, 0, 5, 12),
        109..=148 => (49, 0, 1, 1),
        149..=188 => (4223, 0, 1, 3),
        189..=228 => (385, 0, 1, 1),
        229..=268 => (334, 0, 2, 4),
        269..=308 => (88, 0, 2, 8),
        309..=348 => (405, 0, 2, 8),
        349..=388 => (582, 0, 6, 12),
        389..=428 => (13, 0, 8, 16),
        _ => (174, 3, 8, 16),
    };
    let mut item = Stack {
        id,
        meta,
        count: min + (amount % u64::from(max - min + 1)) as u8,
    };
    if matches!(id, 403 | 309) {
        let mut spells = crate::enchant::Enchantments::default();
        spells.add(crate::enchant::SOUL_SPEED, 1 + (amount % 3) as u8);
        item.enchant(spells);
    }
    item
}
