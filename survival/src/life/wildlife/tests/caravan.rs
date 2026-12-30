use super::*;
use Creature::{Llama, TraderLlama, WanderingTrader};
use brain::Focus;
use std::collections::BTreeMap;

#[test]
fn one_real_lead_can_guide_a_mixed_line_across_reload() {
    let (mut l, mut w) = arena();
    let trader = add(&mut l, WanderingTrader, -3, 0);
    let head = add(&mut l, TraderLlama, 0, 0);
    let middle = add(&mut l, Llama, 4, 0);
    let tail = add(&mut l, TraderLlama, 8, 0);
    l.leads.push(leads::Link::escort(head, trader, point(0, 0)));
    ticks(&mut l, &mut w, point(-8, 0), 4);
    assert_eq!(l.brains[&middle].plan.focus, Some(Focus::Creature(head)));
    assert_eq!(l.brains[&tail].plan.focus, Some(Focus::Creature(middle)));
    let old = mob(&l, tail).at;
    l = serde_json::from_slice(&serde_json::to_vec(&l).unwrap()).unwrap();
    ticks(&mut l, &mut w, point(-8, 0), 8);
    assert_eq!(l.leads.len(), 1);
    assert_eq!(l.brains[&tail].plan.focus, Some(Focus::Creature(middle)));
    assert!(mob(&l, tail).at[0] < old[0]);
    l.unclip_resident(head);
    ticks(&mut l, &mut w, point(-8, 0), 1);
    assert!(l.leads.is_empty());
    for id in [middle, tail] {
        assert_eq!(l.brains[&id].plan.focus, None);
    }
}

fn llama(id: u64, x: i32) -> (usize, Mob) {
    let mut m = Mob::unowned(Llama, point(x, 0), false);
    m.id = id;
    (id as usize, m)
}

fn choose(l: &mut Life, mobs: &[(usize, Mob)], anchors: &[u64]) -> BTreeMap<u64, Plan> {
    let leads = anchors.iter().map(|&id| (id, point(0, 0))).collect();
    let plans = l.caravans(mobs, &leads);
    for &(_, m) in mobs {
        let mut b = Brain::new(m, l.time);
        if let Some(&plan) = plans.get(&m.id) {
            b.plan = plan;
        }
        l.brains.insert(m.id, b);
    }
    l.time += 1;
    plans
}

#[test]
fn join_a_line_before_a_nearer_bare_anchor_and_keep_a_two_block_gap() {
    let mut l = Life::default();
    let mut mobs = vec![llama(1, 0), llama(3, 4), llama(2, -4)];
    let plans = choose(&mut l, &mobs, &[1]);
    assert_eq!(plans.len(), 1);
    assert_eq!(plans[&2].stop, 2.);
    mobs.push(llama(4, 6));
    let plans = choose(&mut l, &mobs, &[1, 4]);
    assert_eq!(plans[&3].focus, Some(Focus::Creature(2)));

    let close = [llama(1, 0), llama(2, 1), llama(3, 10)];
    assert!(choose(&mut Life::default(), &close, &[1]).is_empty());
}

#[test]
fn do_not_grow_past_eight_followers_or_chase_a_distant_head_forever() {
    let mut l = Life::default();
    let mut mobs: Vec<_> = (1..=10).map(|i| llama(i, 3 * i as i32)).collect();
    for count in 1..=10 {
        let plans = choose(&mut l, &mobs, &[1]);
        assert_eq!(plans.len(), count.min(8));
    }
    mobs.truncate(2);
    mobs[1] = llama(2, 40);
    let plans = choose(&mut l, &mobs, &[1]);
    assert!(plans[&2].speed > 0.14);
    l.time = plans[&2].until;
    assert!(choose(&mut l, &mobs, &[1]).is_empty());
}
