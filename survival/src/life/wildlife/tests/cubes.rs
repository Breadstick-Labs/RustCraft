use super::*;
use Creature::*;

fn resume(life: &Life) -> Life {
    serde_json::from_slice(&serde_json::to_vec(life).unwrap()).unwrap()
}

#[test]
fn a_split_replays_across_a_save_and_never_grows_back_into_parents() {
    let (base, mut world) = arena();
    for kind in [Slime, MagmaCube] {
        let mut counts = [0; 3];
        for t in 0..256 {
            let mut life = base.clone();
            life.time = t;
            life.entity(point(0, 0), Body::Creature(kind), 0);
            let mut back = resume(&life);
            life.tick(&mut world, &[]);
            back.tick(&mut world, &[]);
            let children = |l: &Life| l.entities.iter().map(|e| (e.id, e.at)).collect::<Vec<_>>();
            assert_eq!(children(&life), children(&back));
            assert!((2..=4).contains(&life.entities.len()));
            counts[life.entities.len() - 2] += 1;
            let mut ids = BTreeSet::new();
            for e in &mut life.entities {
                assert!(ids.insert(e.id) && e.id != 1);
                assert_eq!((e.health, e.age), (2, 0));
                assert!(matches!(e.body,Body::Young(k) if k==kind));
                e.age = DAY as u32 - 1;
            }
            let mut life = resume(&life);
            life.tick(&mut world, &[]);
            assert_eq!(life.entities.len(), ids.len());
            assert!(
                life.entities
                    .iter()
                    .all(|e| ids.contains(&e.id) && matches!(e.body,Body::Young(k) if k==kind))
            );
        }
        assert!(counts.iter().all(|&n| n > 0), "{kind:?}: {counts:?}");
    }
}

#[test]
fn a_wall_or_another_resident_can_reduce_a_split_to_one_or_none() {
    let (base, mut w) = arena();
    for kind in [Slime, MagmaCube] {
        for (blocked, count) in [(0, 2), (1, 1), (2, 0)] {
            let mut life = base.clone();
            w.set(1, Y, 0, Block::Stone);
            let at = [0.8, Y as f32, 0.5];
            life.entity(at, Body::Creature(kind), 0);
            for z in [0.28, 0.72].into_iter().take(blocked) {
                life.entity([0.58, Y as f32, z], Body::Young(Chicken), 4);
            }
            life.tick(&mut w, &[]);
            let mut n = 0;
            for e in &life.entities {
                if matches!(e.body,Body::Young(k) if k==kind) {
                    let child = Mob::unowned(kind, e.at, true);
                    assert!(terrain::fits(&mut w, child, e.at));
                    assert!(e.at[0] + child.radius() <= 1.);
                    for other in life.entities.iter().filter(|o| o.id != e.id) {
                        assert!(!child.overlaps(Mob::unowned(kind, other.at, true)));
                    }
                    n += 1;
                }
            }
            assert_eq!(n, count);
        }
        let mut life = base.clone();
        w.set(0, Y, 0, Block::Stone);
        life.entity([0.99, Y as f32, 0.5], Body::Creature(kind), 0);
        w.set(1, Y, 0, Block::Air);
        life.tick(&mut w, &[]);
        assert!(life.entities.is_empty());
        w.set(0, Y, 0, Block::Air);
    }
}

#[test]
fn small_cube_drops_survive_a_full_pack_and_only_pay_once() {
    let (base, mut w) = arena();
    let pos = point(0, 0);
    for (kind, item) in [(Slime, 341), (MagmaCube, 378)] {
        let mut payouts = BTreeSet::new();
        for t in 0..64 {
            let mut life = base.clone();
            life.time = t;
            life.entity(pos, Body::Young(kind), 0);
            life.tick(&mut w, &[]);
            let amount = |life: &Life| {
                life.entities
                    .iter()
                    .map(|e| {
                        let Body::Drop(s) = e.body else {
                            panic!("unexpected child")
                        };
                        assert_eq!(s.id, item);
                        assert!(s.valid());
                        s.count
                    })
                    .sum::<u8>()
            };
            let paid = amount(&life);
            payouts.insert(paid);
            assert!(life.encounter.view(pos).rewards.is_empty());
            let mut a = Explorer::default();
            ticks(&mut life, &mut w, pos, 9);
            life.tick_actor(&mut w, &mut a, pos, false);
            assert_eq!(amount(&life), paid);
            let full = Some(Stack {
                count: 64,
                ..Stack::one(4)
            });
            a.pack.items.belt.fill(full);
            a.pack.items.bag.fill(full);
            life.tick(&mut w, &[pos]);
            life.tick_actor(&mut w, &mut a, pos, false);
            assert_eq!(amount(&life), paid);
            a.pack.items.belt[0] = Some(Stack {
                count: 63,
                ..Stack::one(item)
            });
            life.tick_actor(&mut w, &mut a, pos, false);
            assert_eq!(amount(&life), paid.saturating_sub(1));
            let mut life = resume(&life);
            let mut b = Explorer::default();
            life.tick(&mut w, &[pos]);
            life.tick_actor(&mut w, &mut b, pos, false);
            life.tick_actor(&mut w, &mut b, pos, false);
            assert!(life.entities.is_empty());
            assert_eq!(
                a.pack.items.belt[0].unwrap().count - 63
                    + b.pack.items.belt[0].map_or(0, |s| s.count),
                paid
            );
        }
        assert_eq!(
            payouts,
            if kind == Slime {
                BTreeSet::from([0, 1, 2])
            } else {
                BTreeSet::from([1])
            }
        );
    }
}

#[test]
fn a_split_cannot_cross_a_wall_even_if_the_displaced_endpoint_is_clear() {
    let enchant = (0..4096)
        .filter_map(|n| crate::enchant::roll(276, 40, n))
        .find(|e| e.level(19) == 2)
        .unwrap();
    for kind in [Slime, MagmaCube] {
        for wall in [true, false] {
            let (mut life, mut w) = arena();
            if wall {
                w.set(0, Y, -1, Block::Stone);
            }
            let mut actor = Explorer::default();
            let mut stack = Stack::one(276);
            stack.enchant(enchant);
            actor.pack.items.belt[0] = Some(stack);
            life.entity(point(0, 0), Body::Creature(kind), 1);
            let aim = Aim {
                feet: point(0, 2),
                direction: [0., -0.5, -0.8660254],
                ..aim(0.)
            };
            life.act(&mut w, &mut actor, aim, false, Some(Command::Attack));
            assert_eq!(actor.journal.kills, 1);
            assert_eq!(life.encounter.view(point(0, 0)).rewards.len(), 1);
            assert!((2..=4).contains(&life.entities.len()));
            for child in &life.entities {
                assert!(matches!(child.body,Body::Young(k) if k==kind));
                assert!(
                    if wall {
                        child.at[2] > 0.
                    } else {
                        child.at[2] < -1.
                    },
                    "wall={wall} at {:?}",
                    child.at
                );
            }
        }
    }
}
