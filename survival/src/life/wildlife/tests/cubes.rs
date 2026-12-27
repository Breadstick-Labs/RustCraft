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
            // A legacy medium cube can now also leave one cream. Check the
            // payout through replay, then count and age only its offspring.
            let cream = |life: &Life| {
                life.entities
                    .iter()
                    .filter(|e| matches!(e.body, Body::Drop(s) if s == Stack::one(378)))
                    .count()
            };
            assert_eq!(cream(&life), cream(&back));
            assert!(cream(&life) <= usize::from(kind == MagmaCube));
            life.entities
                .retain(|e| !matches!(e.body, Body::Drop(s) if s == Stack::one(378)));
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
            for z in [0.22, 0.78].into_iter().take(blocked) {
                life.entity([0.52, Y as f32, z], Body::Young(Chicken), 4);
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
                // Unmarked tiny magma cubes have the same size as new
                // tiny cubes. Neither can drop cream.
                BTreeSet::from([0])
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

#[test]
fn wild_frogs_need_light_and_habitat_and_keep_their_coats() {
    use rustcraft_voxel::climate::Biome::*;
    let mut w = World::with_generator(7, Generator::CopperVeins);
    for (x, z, biome, ground, variant) in [
        (-4096, -480, Swamp, Block::Grass, 0),
        (-4032, 928, MangroveSwamp, Block::Mud, 1),
    ] {
        assert_eq!(w.surface(x, z).biome, biome);
        let y = w.surface(x, z).height;
        let mut life = Life::default();
        life.set_world_time(1000);
        for i in x - 1..=x + 1 {
            for j in z - 1..=z + 1 {
                w.set(i, y, j, ground);
                for h in y + 1..=y + 30 {
                    w.set(i, h, j, Block::Air);
                }
            }
        }
        let p = [x, y + 1, z];
        life.rules.spawn_animals = false;
        life.try_group(&mut w, p, Frog, 5);
        assert!(life.entities.is_empty());
        life.rules.spawn_animals = true;
        for i in x - 6..=x + 6 {
            for j in z - 6..=z + 6 {
                w.set(i, y + 10, j, Block::Stone);
            }
        }
        life.try_group(&mut w, p, Frog, 5);
        assert!(life.entities.is_empty());
        for i in x - 6..=x + 6 {
            for j in z - 6..=z + 6 {
                w.set(i, y + 10, j, Block::Air);
            }
        }
        w.set(x, y, z, Block::Stone);
        life.try_group(&mut w, p, Frog, 5);
        assert!(life.entities.is_empty());
        w.set(x, y, z, ground);
        life.try_group(&mut w, p, Frog, 5);
        assert!((2..=5).contains(&life.entities.len()), "{biome:?}");
        for e in resume(&life).entities {
            assert!(matches!(e.body, Body::Creature(Frog)));
            assert_eq!(e.form.coat(), variant);
            assert_eq!(
                e.at[1],
                y as f32 + if ground == Block::Mud { 0.875 } else { 1. }
            );
        }
    }
}

#[test]
fn frog_maturation_selects_the_froglight_and_only_one_survival_pickup() {
    use rustcraft_voxel::{climate::Biome::*, portals};
    let mut w = World::with_generator(7, Generator::CopperVeins);
    let mut nether = World::with_generator(7, Generator::NetherOres);
    let x = -4096;
    for (z, biome, coat, item) in [
        (-3264, Plains, 0, 4224),
        (-4096, Desert, 1, 4225),
        (-3616, IcePlains, 2, 4228),
    ] {
        assert_eq!(w.surface(x, z).biome, biome);
        let mut life = Life::default();
        life.rules.spawn_animals = false;
        life.rules.spawn_monsters = false;
        let pond = point(x, z);
        for dz in 0..=3 {
            w.set(x, Y - 1, z + dz, Block::Stone);
            w.set(x, Y, z + dz, Block::Air);
            w.set(x, Y + 1, z + dz, Block::Air);
        }
        w.set(x, Y, z, Block::Water);
        let gate = portals::build_gate(&mut w, [x, Y, z + 4]);
        life.gates.push(gate);
        life.entity(pond, Body::Young(Frog), 6);
        life.entities[0].age = Frog.growth_ticks() - 1;
        life.tick(&mut w, &[pond]);
        let mut source = resume(&life);
        let frog = &source.entities[0];
        assert!(matches!(frog.body, Body::Creature(Frog)));
        assert_eq!(frog.form.coat(), coat);
        // Lure the frog through the active field without moving it by hand.
        let (mut traveler, mut p) = player(1, x);
        p.feet = point(x, z + 4);
        p.feet[2] -= 0.45;
        traveler.pack.items.belt[0] = Some(Stack::one(341));
        let trip = (0..80)
            .find_map(|_| {
                source.tick_players(&mut w, [(&traveler, &p)]);
                traveler.journey.contact(&mut w, p.feet)
            })
            .unwrap();
        let mut life = Life::default();
        life.rules.spawn_animals = false;
        life.rules.spawn_monsters = false;
        let destination = portals::scale_nether(gate, true);
        life.gates
            .push(portals::build_gate(&mut nether, destination));
        assert!(life.ensure_gate(&mut nether, trip, std::iter::empty()));
        let moved = source
            .take_gate_frogs(&mut w, &traveler, trip)
            .unwrap_or_else(|| panic!("frog outside {gate:?}: {:?}", source.entities));
        assert!(source.entities.is_empty());
        let feet = life.arrive(&mut nether, &mut traveler, trip);
        assert_eq!(cell(feet), destination);
        life.bring_gate_frogs(moved, feet);
        let mut life = resume(&life);
        assert_eq!(life.entities[0].form.coat(), coat);
        let [x, y, z] = feet;
        life.entity([x, y, z + 1.], Body::Young(MagmaCube), 2);
        ticks(&mut life, &mut nether, feet, 40);
        assert_eq!(life.entities.len(), 2, "{:?}", life.entities);
        assert!(life.defeated.is_empty());
        let mut life = resume(&life);
        let drop = life
            .entities
            .iter()
            .find(|e| matches!(e.body, Body::Drop(_)))
            .unwrap();
        assert!(matches!(drop.body,Body::Drop(s) if s==Stack::one(item)));
        let pos = drop.at;
        assert!(life.encounter.view(pos).rewards.is_empty());
        life.tick_actor(&mut nether, &mut traveler, pos, false);
        life.tick_actor(&mut nether, &mut traveler, pos, false);
        assert_eq!(traveler.pack.items.belt[0], Some(Stack::one(341)));
        assert_eq!(traveler.pack.items.belt[1], Some(Stack::one(item)));
        assert_eq!(life.entities.len(), 1);
    }
}

#[test]
fn frog_meals_require_visible_small_cubes_and_one_live_adult() {
    let (base, mut w) = arena();
    for (frog, prey, wall) in [
        (Body::Young(Frog), Body::Young(MagmaCube), false),
        (Body::Creature(Frog), Body::Creature(MagmaCube), false),
        (Body::Creature(Frog), Body::Creature(Slime), false),
        (Body::Creature(Frog), Body::Young(Chicken), false),
        (Body::Creature(Frog), Body::Young(Slime), true),
    ] {
        let mut life = base.clone();
        life.entity(point(0, 0), frog, 6);
        life.entity(point(2, 0), prey, 2);
        w.set(1, Y, 0, if wall { Block::Stone } else { Block::Air });
        life.tick(&mut w, &[point(5, 0)]);
        assert!(
            life.entities
                .iter()
                .all(|e| !matches!(e.body, Body::Drop(_)))
        );
        assert_eq!(life.entities.len(), 2);
    }
    w.set(1, Y, 0, Block::Air);
    let mut life = base;
    let a = add(&mut life, Frog, 0, 0);
    let b = add(&mut life, Frog, 2, 0);
    life.entity(point(1, 0), Body::Young(Slime), 2);
    let prey = life.entities.last().unwrap().id;
    life.entities[0].health = 0;
    life.resolve_actions(&mut w, vec![Action::Eat(a, prey)]);
    assert_eq!(mob(&life, prey).health, 2);
    life.entities[0].health = 10;
    life.resolve_actions(&mut w, vec![Action::Eat(a, prey), Action::Eat(b, prey)]);
    assert_eq!(life.entities.len(), 3);
    assert!(matches!(life.entities.last().unwrap().body,Body::Drop(s) if s==Stack::one(341)));
    assert!(life.defeated.is_empty());
}

#[test]
fn tadpoles_take_the_local_coat_on_the_day_boundary() {
    use rustcraft_voxel::climate::Habitat::*;
    for (biome, seed, coat) in [
        (Swamp, 1333, 0),
        (MangroveSwamp, 190, 1),
        (FrozenRiver, 15, 2),
        (LukewarmOcean, 169, 0),
        (NetherWastes, 0, 1),
    ] {
        let g = if biome == NetherWastes {
            Generator::NetherOres
        } else {
            Generator::Watersheds
        };
        let mut w = World::with_generator(seed, g);
        let pond = point(520, 520);
        assert_eq!(w.habitat(520, Y, 520), biome);
        w.install(
            rustcraft_voxel::ChunkPos::at(520, 520),
            rustcraft_voxel::Column::empty_for(g),
        );
        w.set(520, Y - 1, 520, Block::Stone);
        // The last two dry ticks also allow a carried tadpole to mature in the Nether.
        if biome != NetherWastes {
            w.set(520, Y, 520, Block::Water);
        }
        let mut l = Life::default();
        l.rules.spawn_animals = false;
        l.rules.spawn_monsters = false;
        l.entity(pond, Body::Young(Frog), 3);
        l.entities[0].age = 23_998;
        let id = l.entities[0].id;
        l.tick(&mut w, &[pond, pond]);
        assert!(matches!(mob(&l, id).body, Body::Young(Frog)));
        assert_eq!(mob(&l, id).age, 23_999);
        let mut l = resume(&l);
        l.tick(&mut w, &[pond, pond]);
        let l = resume(&l);
        let adult = mob(&l, id);
        assert!(matches!(adult.body, Body::Creature(Frog)));
        assert_eq!((adult.form.coat(), adult.health), (coat, 10), "{biome:?}");
    }
}

#[test]
fn frog_tongues_damage_small_cubes_before_a_single_coat_specific_meal() {
    let (base, mut w) = arena();
    for (coat, light) in [(0, 4224), (1, 4225), (2, 4228)] {
        for (kind, item) in [(Slime, 341), (MagmaCube, light)] {
            for (size, wall) in [(1, false), (2, false), (1, true)] {
                let mut l = base.clone();
                let frog = add(&mut l, Frog, 0, 0);
                l.entities[0].paint(coat);
                let cube = add(&mut l, kind, 2, 0);
                assert!(l.entities[1].set_cube_size(size));
                l.entities[1].health = 25;
                let source = Mob::snapshot(&l.entities[0], &l.environment, false, l.time).unwrap();
                let mut brain = Brain::new(source, l.time);
                brain.next_attack = l.time;
                l.brains.insert(frog, brain);
                w.set(1, Y, 0, if wall { Block::Stone } else { Block::Air });
                l.tick(&mut w, &[point(5, 0)]);
                let allowed = size == 1 && !wall;
                assert_eq!(l.entities.len(), 2);
                assert_eq!(
                    mob(&l, cube).health,
                    match kind {
                        MagmaCube if allowed => 16,
                        _ if allowed => 15,
                        _ => 25,
                    },
                    "{kind:?} {size} wall={wall}"
                );
                if !allowed {
                    continue;
                }
                let mut l = resume(&l);
                for health in [if kind == MagmaCube { 6 } else { 5 }, 0] {
                    l.time += 20;
                    l.resolve_actions(&mut w, vec![Action::Eat(frog, cube)]);
                    if health > 0 {
                        assert_eq!(mob(&l, cube).health, health);
                        assert_eq!(l.entities.len(), 2);
                    }
                }
                l.resolve_actions(&mut w, vec![Action::Eat(frog, cube)]);
                assert!(!l.entities.iter().any(|e| e.id == cube));
                assert_eq!(l.entities.len(), 2);
                assert!(
                    matches!(l.entities.last().unwrap().body,Body::Drop(s) if s==Stack::one(item))
                );
                assert!(l.defeated.is_empty());
            }
        }
    }
}
