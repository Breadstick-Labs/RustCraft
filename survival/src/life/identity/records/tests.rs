use super::*;
use crate::{Stack, alchemy::BREATH, life::Body, life::Creature};
use serde_json::{Value, json};

fn departed() -> Value {
    let mut life = Life::default();
    life.entity([0.; 3], Body::Creature(Creature::Pig), 10);
    life.entities.clear();
    life.encounter.drop_experience(2, [0.; 3], 0);
    life.mill = Some(Default::default());
    json!(life)
}

fn admitted(saved: &Value) -> bool {
    let life: Life = serde_json::from_value(saved.clone()).unwrap();
    Life::check_actors([(Dimension::Overworld, &life)].into_iter()).is_ok()
}

#[test]
fn a_vacant_job_or_unclaimed_reward_cannot_bind_to_a_future_birth() {
    let mut saved = departed();
    saved["mill"]["last_buyer"] = json!(u64::MAX);
    assert!(admitted(&saved));
    for path in [
        "/mill/trader",
        "/mill/herd/0",
        "/mill/herd/1",
        "/encounter/rewards/0/victim",
    ] {
        for id in [0, 1, 2, u64::MAX] {
            let mut probe = saved.clone();
            probe["encounter"]["rewards"][0]["victim"] = Value::Null;
            *probe.pointer_mut(path).unwrap() = json!(id);
            assert_eq!(admitted(&probe), id == 1, "{path} {id}");
        }
    }
}

#[test]
fn deferred_effects_and_attacks_distinguish_accounts_from_local_births() {
    let mut saved = departed();
    saved["horde"] = json!({"members":{}, "pending":[{
        "caller":1, "at":[0,0,0], "infected":false, "last":[0.,0.,0.],
        "draw":15, "focus":{"Player":99999}
    }]});
    let mut bee = Life::default();
    bee.apiary.flight.entry(1).or_default();
    saved["apiary"] = json!(bee.apiary);
    saved["apiary"]["flight"][0][1]["pursuit"] = json!([{"Player":99999}, 100]);
    let mut state = saved["alchemy"].take();
    state["shells"] = json!({"1":{"attacker":[{"Player":99999},100]}});
    state["clouds"] = json!([{
        "at":[0.,0.,0.], "age":0, "radius":3000, "source":Stack::one(BREATH),
        "next":[[{"Avatar":99999}, 20]]
    }]);
    state["reactions"] = json!([{
        "source":{"Avatar":99999}, "feet":[0.,0.,0.], "half":0.5, "event":{"Hatch":1}
    }]);
    saved["alchemy"] = json!(["projectile_contents", state]);
    assert!(admitted(&saved));
    for (path, tag) in [
        ("/horde/pending/0/focus", "Creature"),
        ("/apiary/flight/0/1/pursuit/0", "Mob"),
        ("/alchemy/1/shells/1/attacker/0", "Creature"),
        ("/alchemy/1/clouds/0/next/0/0", "Creature"),
        ("/alchemy/1/reactions/0/source", "Creature"),
    ] {
        for id in [0, 1, 2, u64::MAX] {
            let mut probe = saved.clone();
            *probe.pointer_mut(path).unwrap() = json!({(tag):id});
            assert_eq!(admitted(&probe), id == 1, "{path} {id}");
        }
    }
}
