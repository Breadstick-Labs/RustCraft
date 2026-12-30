use super::record;
use crate::progress::{GOALS, Goal, Progress};
use serde_json::json;

#[test]
fn each_goal_is_independent_and_survives_reconnection() {
    let mut keys = std::collections::BTreeSet::new();
    for &goal in GOALS {
        assert!(keys.insert(goal.key()), "duplicate key {goal:?}");
        let mut path = vec![goal];
        while let Some(parent) = path.last().unwrap().path_parent() {
            assert!(!path.contains(&parent), "{goal:?} has a cycle");
            path.push(parent);
        }
        path.reverse();
        let mut play = Progress::default();
        assert!(play.award(goal));
        play = serde_json::from_slice(&serde_json::to_vec(&play).unwrap()).unwrap();
        assert!(play.has(goal));
        assert!(!play.award(goal), "duplicate award for {goal:?}");
        for &other in GOALS {
            assert_eq!(play.has(other), goal == other, "award for {goal:?}");
        }
        record(
            "goal",
            goal.key(),
            json!({
                "name":goal.title(), "index":goal as u8, "parent":goal.path_parent().map(Goal::key),
                "map_parent":goal.parent().map(Goal::key),
                "path":path.into_iter().map(Goal::key).collect::<Vec<_>>(),
                "cell":goal.cell(), "saved":play.has(goal), "required":goal.required(), "xp":goal.xp()
            }),
        );
    }
}
