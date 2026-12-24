use super::record;
use crate::progress::{GOALS, Goal, Progress};
use serde_json::json;

#[test]
fn each_goal_requires_its_own_parent_and_survives_reconnection() {
    for &goal in GOALS {
        let mut path = vec![goal];
        while let Some(parent) = path.last().unwrap().parent() {
            assert!(!path.contains(&parent), "{goal:?} has a cycle");
            path.push(parent);
        }
        path.reverse();
        let mut play = Progress::default();
        for &next in &path {
            if next != goal {
                assert!(!play.award(goal), "early award for {goal:?}");
                assert!(!play.has(goal));
            }
            let previous = play.bits();
            assert!(play.award(next));
            assert_eq!(play.bits() ^ previous, 1 << next as u8);
            play = serde_json::from_slice(&serde_json::to_vec(&play).unwrap()).unwrap();
            assert!(play.has(next));
            assert!(!play.award(next), "duplicate award for {next:?}");
        }
        for &other in GOALS {
            assert_eq!(play.has(other), path.contains(&other), "path to {goal:?}");
        }
        record(
            "goal",
            goal.key(),
            json!({
                "name":goal.title(), "parent":goal.parent().map(Goal::key),
                "path":path.into_iter().map(Goal::key).collect::<Vec<_>>(),
                "cell":goal.cell(), "saved":play.has(goal)
            }),
        );
    }
}
