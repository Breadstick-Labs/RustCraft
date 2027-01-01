//! One file of llamas per lead. Only its first member has a real tether.
//! A saved follow plan remembers a neighbor, never an extra physical lead.
use super::*;
use brain::Focus;
use std::collections::BTreeMap;

const MAX_FOLLOWERS: usize = 8;
const CATCH_UP: u64 = 40;

fn follow(head: Mob, speed: f32, deadline: u64) -> Plan {
    Plan::go(Goal::Follow, head.at, speed)
        .target(Focus::Creature(head.id))
        .within(2.)
        .until(deadline)
}

fn within_reach(me: Mob, head: Mob) -> bool {
    let horizontal = 9. + me.radius() + head.radius();
    (me.at[0] - head.at[0]).abs() < horizontal
        && (me.at[2] - head.at[2]).abs() < horizontal
        && me.at[1] + me.height() > head.at[1] - 4.
        && me.at[1] < head.at[1] + head.height() + 4.
}

impl Life {
    pub(super) fn caravans(
        &self,
        mobs: &[(usize, Mob)],
        leads: &BTreeMap<u64, Point>,
    ) -> BTreeMap<u64, Plan> {
        let mut plans = BTreeMap::new();
        if leads.is_empty() {
            return plans;
        }
        let (heads, mut loose): (Vec<_>, Vec<_>) = mobs
            .iter()
            .filter_map(|&(_, m)| m.kind.llama().then_some(m))
            .partition(|m| leads.contains_key(&m.id));
        if heads.is_empty() || loose.is_empty() {
            return plans;
        }
        loose.retain(|m| !self.horses.get(&m.id).is_some_and(|h| h.rider().is_some()));
        loose.sort_unstable_by_key(|m| m.id);
        let deadline = self.time.saturating_add(CATCH_UP);
        let mut tails = Vec::new();

        // Walk outwards from live anchors. This also drops broken chains,
        // cycles and stale references when an animal dies or unloads.
        for mut head in heads {
            for depth in 0..MAX_FOLLOWERS {
                let next = loose.iter().find_map(|&m| {
                    let old = self.brains.get(&m.id)?.plan;
                    if old.goal != Goal::Follow || old.focus != Some(Focus::Creature(head.id)) {
                        return None;
                    }
                    let plan = if dist(m.at, head.at) <= 26. * 26. {
                        follow(head, 0.14, deadline)
                    } else if old.until > self.time {
                        follow(head, 0.21, old.until.min(deadline))
                    } else {
                        return None;
                    };
                    Some((m, plan))
                });
                let Some((m, plan)) = next else {
                    tails.push((head, depth));
                    break;
                };
                plans.insert(m.id, plan);
                head = m;
            }
        }

        // Prefer an existing line to a bare lead. Reserve each tail just
        // once per snapshot, resolving simultaneous joins by follower ID.
        for m in loose {
            if plans.contains_key(&m.id) {
                continue;
            }
            let Some((i, &(head, _))) = tails
                .iter()
                .enumerate()
                .filter(|(_, (h, _))| within_reach(m, *h))
                .min_by(|(_, (a, da)), (_, (b, db))| {
                    (*da == 0)
                        .cmp(&(*db == 0))
                        .then_with(|| dist(m.at, a.at).total_cmp(&dist(m.at, b.at)))
                })
            else {
                continue;
            };
            if dist(m.at, head.at) >= 4. {
                plans.insert(m.id, follow(head, 0.14, deadline));
                tails.remove(i);
            }
        }
        plans
    }
}
