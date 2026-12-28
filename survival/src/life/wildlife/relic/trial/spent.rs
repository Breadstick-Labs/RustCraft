//! A saved trial remembers who is still enrolled, but only a count of
//! earlier births. A defeated member awaiting cleanup can account for
//! one such birth. It must have a possible origin in that trial.
use super::*;

#[derive(Default)]
pub(super) struct Births<'a> {
    remaining: Vec<(SpawnSpec, u64)>,
    pending: Vec<&'a Entity>,
}

impl<'a> Births<'a> {
    pub(super) fn record(&mut self, occupant: SpawnSpec, count: usize) {
        if count == 0 {
            return;
        }
        // Group only equivalent births. Both zombie presets share a
        // portable egg number, but one can never stand in for the other.
        if let Some((_, n)) = self
            .remaining
            .iter_mut()
            .find(|(spec, _)| *spec == occupant)
        {
            *n += count as u64;
        } else {
            self.remaining.push((occupant, count as u64));
        }
    }

    pub(super) fn may_have_left(&mut self, entity: &'a Entity) -> bool {
        // A living parrot can leave the active list for a shoulder and
        // return after its wave advances. Travelers were born elsewhere.
        if entity.birth.is_some()
            || (entity.health > 0 && !matches!(entity.body, Body::Creature(Creature::Parrot)))
        {
            return false;
        }
        self.pending.push(entity);
        true
    }

    pub(super) fn fits(self, spare: u64) -> bool {
        // Most worlds have enough other issued handles for every body.
        // Only reconstruct possible membership when the counts overlap.
        if self.pending.len() as u64 <= spare {
            return true;
        }
        // Group identical choices. Both the search depth and the number
        // of alternatives depend on species, never on a saved wave count.
        let mut groups = BTreeMap::new();
        for body in self.pending {
            let options: Vec<_> = self
                .remaining
                .iter()
                .enumerate()
                .filter_map(|(i, (spec, _))| spec.can_be_member(body).then_some(i))
                .collect();
            *groups.entry(options).or_insert(0u64) += 1;
        }
        let (choices, counts): (Vec<_>, Vec<_>) = groups.into_iter().unzip();
        let mut slots: Vec<_> = self
            .remaining
            .into_iter()
            .map(|(_, free)| Slot {
                free,
                held: vec![0; choices.len()],
                visited: false,
            })
            .collect();
        let mut spare = spare;
        for (group, mut count) in counts.into_iter().enumerate() {
            while count > 0 {
                for slot in &mut slots {
                    slot.visited = false;
                }
                let placed = place(group, count, &choices, &mut slots);
                if placed == 0 {
                    if count > spare {
                        return false;
                    }
                    spare -= count;
                    break;
                }
                count -= placed;
            }
        }
        true
    }
}

struct Slot {
    free: u64,
    held: Vec<u64>,
    visited: bool,
}

// A Stray may be a converted Skeleton. If a Skeleton also needs the
// only Skeleton birth, try moving the Stray to a free Stray birth.
// Shift a whole group at once and visit each occupant at most once
// per search. No loop or allocation takes its size from a wave count.
fn place(group: usize, want: u64, choices: &[Vec<usize>], slots: &mut [Slot]) -> u64 {
    for &i in &choices[group] {
        if slots[i].visited {
            continue;
        }
        slots[i].visited = true;
        let mut n = want.min(slots[i].free);
        slots[i].free -= n;
        if n == 0 {
            for other in 0..choices.len() {
                let held = slots[i].held[other];
                if other != group && held > 0 {
                    n = place(other, want.min(held), choices, slots);
                    if n > 0 {
                        slots[i].held[other] -= n;
                        break;
                    }
                }
            }
        }
        if n > 0 {
            slots[i].held[group] += n;
            return n;
        }
    }
    0
}

#[test]
fn converted_members_can_move_as_a_group_but_never_spend_one_birth_twice() {
    let choices = [vec![0, 1], vec![0]];
    let mut slots = [4, 3].map(|free| Slot {
        free,
        held: vec![0; 2],
        visited: false,
    });
    assert_eq!(place(0, 4, &choices, &mut slots), 4);
    let mut reserve = |count| {
        for slot in &mut slots {
            slot.visited = false;
        }
        place(1, count, &choices, &mut slots)
    };
    assert_eq!(reserve(4), 3);
    assert_eq!(reserve(1), 0);
    assert_eq!(slots[0].held, [1, 3]);
    assert_eq!(slots[1].held, [3, 0]);
}
