//! Explicit corrections are separate from normal event eligibility. Parents
//! and descendants matter here only when the operator requests a branch.
use super::{Explorer, Goal};
use crate::progress::GOALS;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Selection {
    Only(Goal, Option<u8>),
    Until(Goal),
    From(Goal),
    Through(Goal),
    Everything,
}

fn below(goal: Goal, root: Goal) -> bool {
    std::iter::successors(Some(goal), |g| g.path_parent()).any(|g| g == root)
}

impl Selection {
    fn includes(self, goal: Goal) -> bool {
        match self {
            Self::Only(root, _) => goal == root,
            Self::Until(root) => below(root, goal),
            Self::From(root) => below(goal, root),
            Self::Through(root) => below(root, goal) || below(goal, root),
            Self::Everything => true,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct AchievementEdit {
    pub grant: bool,
    pub selection: Selection,
}

impl AchievementEdit {
    /// Validate every target before starting a group edit. Respawn clears XP
    /// from the preceding life, even on a death screen restored from disk.
    pub fn validate(self, actor: &Explorer) -> Result<(), &'static str> {
        if self.grant && actor.vitals.health == 0 {
            return Err("Wait for every selected player to respawn before granting achievements");
        }
        Ok(())
    }

    /// Return the number of goals with a real change, including partial
    /// checklists. Revocation never removes XP, items, recipes or statistics.
    pub fn apply(self, actor: &mut Explorer) -> Result<usize, &'static str> {
        self.validate(actor)?;
        let step = match self.selection {
            Selection::Only(goal, Some(i)) if i >= goal.required() => return Ok(0),
            Selection::Only(_, bit) => bit,
            _ => None,
        };
        let before = actor.journal.completed();
        let mut changed = 0;
        for &goal in GOALS {
            if !self.selection.includes(goal) {
                continue;
            }
            if self.grant {
                let count = actor.journal.count(goal);
                if let Some(bit) = step {
                    actor.criterion(goal, bit);
                } else {
                    for bit in 0..goal.required() {
                        actor.criterion(goal, bit);
                    }
                }
                if actor.journal.count(goal) != count {
                    changed += 1;
                    if self.selection == Selection::Everything {
                        actor.journal.reset_notice(goal, true);
                    }
                }
            } else {
                changed += usize::from(actor.journal.revoke(goal, step));
            }
        }
        if changed != 0 && (!self.grant || self.selection == Selection::Everything) {
            // Re-earning a revoked award can notify again. A bulk grant
            // must not enqueue an entire journal or flood a shared world.
            let after = actor.journal.completed();
            if self.grant {
                let private = actor.marks.recovered.get_or_insert_default();
                *private = private.union(after.without(before));
            } else if let Some(private) = &mut actor.marks.recovered {
                *private = private.without(before.without(after));
            }
        }
        if changed != 0 {
            actor.start_slot_watch();
        }
        Ok(changed)
    }
}

#[cfg(test)]
mod tests;
