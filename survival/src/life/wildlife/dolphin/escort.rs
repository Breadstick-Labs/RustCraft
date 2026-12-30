//! Follow a moving boat or shell. A nearby dolphin approaches from
//! behind, then swims out in front until it gets too far ahead.
use super::*;

#[derive(Clone, Copy, Debug)]
pub(super) struct Escort {
    owner: u64,
    updated: u64,
    leading: bool,
}

pub(super) fn follow(
    w: &World,
    s: &Senses,
    old: Plan,
    prior: Option<Escort>,
) -> Option<(Escort, Plan)> {
    let me = s.me;
    let prior = prior.filter(|last| last.updated.checked_add(1) == Some(s.now));
    let same = |p: &Observer| prior.is_some_and(|last| last.owner == p.owner);
    let p = s
        .players
        .iter()
        .filter(|p| {
            let limit = if same(p) { 16. * 16. } else { 5. * 5. };
            p.active && p.piloting && dist(p.feet, me.at) <= limit && visible(w, me, p.feet)
        })
        .min_by(|a, b| {
            same(b)
                .cmp(&same(a))
                .then_with(|| dist(a.feet, me.at).total_cmp(&dist(b.feet, me.at)))
                .then(a.owner.cmp(&b.owner))
        })?;
    let leading = same(p) && prior.is_some_and(|last| last.leading);
    let distance = dist(p.feet, me.at);
    let next = Escort {
        owner: p.owner,
        updated: s.now,
        leading: if leading {
            distance <= 144.
        } else {
            distance < 16.
        },
    };
    // A turn or a change of rider requests a fresh destination. Between
    // turns the normal collision checks still run on each simulated step.
    if same(p) && leading == next.leading && old.goal == Goal::Follow && old.until > s.now {
        return Some((next, old));
    }
    let mut destination = above(p.feet, -1.);
    let axis = if p.gaze[0].abs() > p.gaze[2].abs() {
        0
    } else {
        2
    };
    if p.gaze[axis].abs() > 1e-5 {
        let along = if leading { 10. } else { -1. };
        destination[axis] += along * p.gaze[axis].signum();
    }
    // A driver can turn beside a shore or the edge of loaded terrain.
    // Follow the rider instead of sending the dolphin onto the bank.
    let reachable =
        |at| clear(w, me, at) && wet(w, at, me.radius(), me.height()) && visible(w, me, at);
    if !reachable(destination) {
        destination = above(p.feet, -0.6);
        if !reachable(destination) {
            return None;
        }
    }
    let plan = Plan::go(Goal::Follow, destination, 0.32)
        .within(0.8)
        .target(Focus::Player(p.owner))
        .until(if next.leading == leading {
            s.now.saturating_add(5)
        } else {
            s.now
        });
    Some((next, plan))
}
