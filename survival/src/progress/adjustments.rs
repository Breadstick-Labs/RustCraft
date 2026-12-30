//! An explicit revocation starts a new notification history. Ordinary saves,
//! stale snapshots and checklist progress never reset that history.
use super::{Completed, Goal, LEGACY, Progress, required_mask};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Clone, Default, Debug, Serialize, Deserialize)]
pub(super) struct Adjustments {
    pub(super) baseline: Completed,
    revoked: BTreeSet<Goal>,
}

impl Progress {
    pub(crate) fn can_recover(&self, goal: Goal) -> bool {
        self.adjustments
            .as_ref()
            .is_none_or(|a| !a.revoked.contains(&goal))
    }

    /// A partial revocation of an old completed goal must preserve every
    /// other step even if the save only contained the completion bit.
    pub(crate) fn revoke(&mut self, goal: Goal, step: Option<u8>) -> bool {
        let current = required_mask(goal) & !self.remaining_mask(goal);
        let next = match step {
            Some(bit) if bit < goal.required() => current & !(1 << bit),
            Some(_) => return false,
            None => 0,
        };
        if next == current {
            return false;
        }
        self.adjustments
            .get_or_insert_with(Default::default)
            .revoked
            .insert(goal);
        let bit = goal as usize;
        if bit < LEGACY {
            self.earned &= !(1 << bit);
        } else {
            self.additional[(bit - LEGACY) / 64] &= !(1 << ((bit - LEGACY) % 64));
        }
        if goal == Goal::Diet {
            self.diet = next;
        } else if next != 0 {
            self.checklists.insert(goal, next);
        } else {
            self.checklists.remove(&goal);
        }
        true
    }

    pub(crate) fn restart_notices(&mut self) {
        let mut baseline = self.completed();
        baseline.revision = baseline.revision.saturating_add(1);
        self.adjustments
            .get_or_insert_with(Default::default)
            .baseline = baseline;
    }

    /// The client may receive the next real award in the very same frame
    /// as an edit. Only the state at the edit belongs in the new baseline.
    pub fn notice_baseline(&self, seen: Completed) -> Option<Completed> {
        let baseline = self
            .adjustments
            .as_ref()
            .map_or_else(Completed::default, |a| a.baseline);
        match baseline.revision.cmp(&seen.revision) {
            std::cmp::Ordering::Less => None,
            std::cmp::Ordering::Equal => Some(seen),
            std::cmp::Ordering::Greater => Some(baseline),
        }
    }
}
