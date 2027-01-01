//! A bundle carries one stack's worth of mixed items. Only its fill level
//! and a world-issued ticket travel on the stack. Keep the contents with
//! their physical owner, including inside another bundle or a packed box.
use super::*;
use crate::{Components, PayloadId, travel::Dimension};
use std::collections::{BTreeMap, BTreeSet};

#[cfg(test)]
mod tests;
mod view;
pub use view::BundleView;

const CAPACITY: u8 = 64;
const WRAPPING: u8 = 4;

impl Life {
    pub(super) fn toss_bundle(
        &mut self,
        world: &World,
        actor: &mut Explorer,
        aim: Aim,
        mut bundle: Stack,
        repeat: bool,
    ) {
        // The first stack leaves on press. While held, drop every second
        // tick after tick ten. A late input never drops a backlog at once.
        if repeat {
            if self.time >= actor.bundle_toss.end {
                actor.placing = None;
                return;
            }
            if self.time < actor.bundle_toss.start {
                return;
            }
            actor.bundle_toss.start = self.time.saturating_add(2);
        } else {
            actor.bundle_toss = self.time.saturating_add(12)..self.time.saturating_add(200);
        }
        let Some(item) = self.bundles.pop(Dimension::of(world), &mut bundle) else {
            actor.placing = None;
            return;
        };
        *actor.held_mut(aim.slot) = Some(bundle);
        // Each withdrawal rotates the ticket. Only this exact hand, slot
        // and new ticket may continue the gesture, even in Creative.
        actor.placing =
            (bundle.meta != 0).then_some((actor.acting, aim.slot, bundle.id, bundle.meta));
        let [x, y, z] = aim.feet;
        self.drop_stack([x, y + 1.25, z], item);
        self.pickups.toss(self.next_id, aim.direction, actor.owner);
        actor.journal.use_item(bundle.id);
    }
}

/// All registered stack sizes divide 64. Nesting adds four units, so a
/// bundle always weighs more than any of the bundles inside it.
fn weight(stack: Stack) -> Option<u8> {
    if stack.is_shulker_box() || !stack.valid() {
        return None;
    }
    if let Some(units) = stack.bundle_weight() {
        return Some(WRAPPING + units);
    }
    let limit = stack.stack_limit()?;
    CAPACITY.is_multiple_of(limit).then_some(CAPACITY / limit)
}

fn total(items: &[Stack]) -> Option<u8> {
    if items.len() > usize::from(CAPACITY) {
        return None;
    }
    let used = items.iter().try_fold(0u8, |used, &s| {
        used.checked_add(weight(s)?.checked_mul(s.count)?)
    })?;
    (used <= CAPACITY).then_some(used)
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub(super) struct Bundles {
    issued: u64,
    #[serde(
        serialize_with = "crate::environment::entries::serialize",
        deserialize_with = "super::apiary::distinct"
    )]
    packed: BTreeMap<u64, Vec<Stack>>,
}

fn ticket(stack: Stack) -> Option<u64> {
    let Components::Bundle { ticket, .. } = stack.components()? else {
        return None;
    };
    ticket.map(PayloadId::raw)
}

impl Bundles {
    pub fn unused(&self) -> bool {
        self.issued == 0 && self.packed.is_empty()
    }

    pub fn stacks(&self) -> impl Iterator<Item = Stack> + '_ {
        self.packed.values().flatten().copied()
    }

    pub fn accepts(&self, stack: Stack) -> bool {
        !stack.is_bundle() || self.contents(stack).is_some()
    }

    fn contents(&self, stack: Stack) -> Option<&[Stack]> {
        let used = stack.bundle_weight()?;
        if used == 0 {
            return Some(&[]);
        }
        let items = self.packed.get(&ticket(stack)?)?;
        (total(items)? == used).then_some(items)
    }

    /// Publish a new ticket only after both ends of a gesture have been
    /// validated. Even if the next edit restores the same fill level, a
    /// delayed guarded click cannot withdraw a different item.
    fn replace(&mut self, bundle: &mut Stack, contents: Vec<Stack>, dim: Dimension) -> Option<()> {
        let new = if contents.is_empty() {
            Stack::one(bundle.id)
        } else {
            let used = total(&contents)?;
            if self.issued >= PayloadId::MAX_BUNDLE_SERIAL {
                return None;
            }
            let id = PayloadId::issue(&mut self.issued, dim)?;
            self.packed.insert(id.raw(), contents);
            Stack::packed_bundle(bundle.id, id, used)
        };
        self.take(*bundle);
        *bundle = new;
        Some(())
    }

    fn insert(
        &mut self,
        dim: Dimension,
        bundle: &mut Stack,
        other: &mut Option<Stack>,
    ) -> Option<()> {
        let input = (*other)?;
        let room = CAPACITY - bundle.bundle_weight()?;
        let count = input.count.min(room / weight(input)?);
        let (mut taken, rest) = input.split(count)?;
        if !self.accepts(input) {
            return None;
        }
        let mut items = self.contents(*bundle)?.to_vec();
        if let Some(i) = items.iter().position(|s| s.can_merge(taken)) {
            taken.count += items.remove(i).count;
        }
        items.push(taken);
        self.replace(bundle, items, dim)?;
        *other = rest;
        Some(())
    }

    pub fn pop(&mut self, dim: Dimension, bundle: &mut Stack) -> Option<Stack> {
        let mut items = self.contents(*bundle)?.to_vec();
        let top = items.pop()?;
        self.replace(bundle, items, dim)?;
        Some(top)
    }

    /// Primary clicks pack as much as fits. Secondary clicks with an
    /// empty destination take one complete stack. Either end can be held.
    pub fn click(
        &mut self,
        dim: Dimension,
        cursor: &mut Option<Stack>,
        slot: &mut Option<Stack>,
        right: bool,
    ) -> bool {
        if !Pack::bundle_gesture(*cursor, *slot, right) {
            return false;
        }
        if Pack::valid_pair(*cursor, *slot) {
            let (bundle, other) = if cursor.is_some_and(Stack::is_bundle) {
                (cursor, slot)
            } else {
                (slot, cursor)
            };
            let bundle = bundle.as_mut().unwrap();
            if right {
                *other = self.pop(dim, bundle);
            } else {
                self.insert(dim, bundle, other);
            }
        }
        // A full bundle or prohibited item consumes the gesture as well.
        true
    }

    pub fn take(&mut self, stack: Stack) -> Option<Vec<Stack>> {
        if !stack.is_bundle() {
            return None;
        }
        self.packed.remove(&ticket(stack)?)
    }

    /// Binding an old sheet changes neither its weight nor its owner's ticket.
    /// Validate each parent so even a damaged tree descends in weight.
    pub(super) fn bind_maps(&mut self, root: Stack, bind: impl Fn(&mut Stack)) {
        let mut pending = vec![root];
        while let Some(bundle) = pending.pop() {
            if let Some(id) = ticket(bundle)
                && self.contents(bundle).is_some()
                && let Some(items) = self.packed.get_mut(&id)
            {
                for item in items {
                    if item.is_bundle() {
                        pending.push(*item);
                    } else {
                        bind(item);
                    }
                }
            }
        }
    }

    pub fn take_nested(&mut self, roots: impl Iterator<Item = Stack>) -> BTreeMap<u64, Vec<Stack>> {
        let mut moving = BTreeMap::new();
        if !self.packed.is_empty() {
            let mut pending: Vec<_> = roots.filter_map(ticket).collect();
            while let Some(id) = pending.pop() {
                if let Some(items) = self.packed.remove(&id) {
                    pending.extend(items.iter().copied().filter_map(ticket));
                    moving.insert(id, items);
                }
            }
        }
        moving
    }

    pub fn bring(&mut self, contents: BTreeMap<u64, Vec<Stack>>) {
        for (id, items) in contents {
            self.packed.entry(id).or_insert(items);
        }
    }
}

#[derive(Default)]
pub(super) struct Audit {
    issued: BTreeMap<Dimension, u64>,
    records: BTreeMap<u64, (Dimension, u8)>,
    seen: BTreeSet<u64>,
}

impl Audit {
    pub fn layer(&mut self, dim: Dimension, bags: &Bundles) -> bool {
        self.issued.insert(dim, bags.issued);
        bags.issued <= PayloadId::MAX_BUNDLE_SERIAL
            && bags.packed.iter().all(|(&id, items)| {
                PayloadId::read(id).is_some()
                    && !items.is_empty()
                    && total(items)
                        .is_some_and(|used| self.records.insert(id, (dim, used)).is_none())
            })
    }

    pub fn holder(&mut self, dim: Dimension, stack: Stack) -> bool {
        !stack.is_bundle()
            || stack.bundle_weight().is_some_and(|used| {
                used == 0
                    || ticket(stack).is_some_and(|id| {
                        self.records.get(&id) == Some(&(dim, used)) && self.seen.insert(id)
                    })
            })
    }

    pub fn complete(&self) -> bool {
        self.seen.len() == self.records.len()
            && self.records.keys().all(|&raw| {
                PayloadId::read(raw).is_some_and(|id| {
                    self.issued
                        .get(&id.origin())
                        .is_some_and(|&n| id.serial() <= n)
                })
            })
    }
}
