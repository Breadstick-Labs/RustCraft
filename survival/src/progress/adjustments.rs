//! Corrections can arrive between successive snapshots. Keep only the last
//! edit to each affected goal so unrelated pickups still get a notice.
use super::{Completed, Goal, Progress, required_mask};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
struct Edit {
    revision: u64,
    bulk_grant: bool,
}

#[derive(Clone, Default, Debug, Serialize, Deserialize)]
pub(super) struct Adjustments {
    pub(super) revision: u64,
    goals: BTreeMap<Goal, Edit>,
}

impl Progress {
    /// A correction can leave a qualifying item equipped with its
    /// achievement unearned. Its next change can be ordinary wear.
    pub(crate) fn has_unfinished_edits(&self) -> bool {
        self.adjustments
            .as_ref()
            .is_some_and(|a| a.goals.keys().any(|&goal| !self.has(goal)))
    }

    pub(crate) fn can_recover(&self, goal: Goal) -> bool {
        self.adjustments
            .as_ref()
            .is_none_or(|a| !a.goals.contains_key(&goal))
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
        self.reset_notice(goal, false);
        self.set_completion(goal, false);
        if goal == Goal::Diet {
            self.diet = next;
        } else if next != 0 {
            self.checklists.insert(goal, next);
        } else {
            self.checklists.remove(&goal);
        }
        true
    }

    pub(crate) fn reset_notice(&mut self, goal: Goal, bulk_grant: bool) {
        let changes = self.adjustments.get_or_insert_with(Default::default);
        changes.revision = changes.revision.saturating_add(1);
        changes.goals.insert(
            goal,
            Edit {
                revision: changes.revision,
                bulk_grant,
            },
        );
    }

    pub fn notice_reset_since(&self, goal: Goal, seen: Completed) -> bool {
        self.adjustments
            .as_ref()
            .and_then(|a| a.goals.get(&goal))
            .is_some_and(|edit| edit.revision > seen.revision)
    }

    /// Return None for a frame older than an edit already displayed.
    pub fn notice_baseline(&self, seen: Completed) -> Option<Completed> {
        let revision = self.completed().revision;
        if revision < seen.revision {
            return None;
        }
        let mut baseline = seen;
        if let Some(changes) = &self.adjustments
            && revision > seen.revision
        {
            for (&goal, edit) in &changes.goals {
                if edit.revision > seen.revision {
                    baseline.set(goal, edit.bulk_grant);
                }
            }
            baseline.revision = revision;
        }
        Some(baseline)
    }
}
