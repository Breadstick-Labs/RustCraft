use super::*;
use crate::progress::Mode;
use rustcraft_voxel::Generator;

const P: Cell = [-1, 115, 17];
const FEET: Point = [-0.5, 114., 14.25];

fn aim(p: Cell) -> Aim {
    Aim {
        feet: FEET,
        slot: 0,
        hit: Some((p, [p[0], p[1], p[2] - 1])),
        can_place: true,
        direction: [0., 0., 1.],
    }
}

fn home(id: u16, n: usize) -> Home {
    Home {
        id,
        flower: Some([2, 113, -4]),
        residents: (0..n)
            .map(|i| Resident {
                age: 97 + i as u32,
                young: i == 0,
                growth: None,
                wither_ticks: None,
                fed_ticks: None,
                health: 7 + i as u16,
                nectar: i != 0,
                remaining: 15 + i as u16,
                flower: Some([i as i32, 117, -1]),
                cooldown: i as u16 * 20,
                effects: Default::default(),
            })
            .collect(),
    }
}

fn item(l: &mut Life) -> Stack {
    l.apiary.seal(Dimension::Overworld, home(236, 3), 5)
}

fn valid(l: &Life, a: &Explorer) -> bool {
    Life::valid_apiaries([(Dimension::Overworld, l)], [a])
}

#[test]
fn apiary_resident_flower_state_is_optional_and_bounded() {
    let legacy = serde_json::to_value(&home(236, 1).residents[0]).unwrap();
    for key in ["growth", "wither_ticks", "fed_ticks"] {
        assert!(legacy.get(key).is_none());
    }
    let mut bee: Resident = serde_json::from_value(legacy).unwrap();
    // Older homes used one work interval even for bees without nectar.
    assert!(!bee.nectar);
    for remaining in [600, 602, 2400, 2402, 2403] {
        bee.remaining = remaining;
        assert_eq!(bee.valid(), remaining <= 2402);
    }
    bee.remaining = 0;
    assert!(bee.valid());
    for ticks in [0, 1, 40, 41] {
        bee.wither_ticks = Some(ticks);
        bee.fed_ticks = None;
        assert_eq!(bee.valid(), (1..=40).contains(&ticks));
        bee.wither_ticks = None;
        bee.fed_ticks = Some(ticks);
        assert_eq!(bee.valid(), (1..=40).contains(&ticks));
    }
    bee.fed_ticks = None;
    bee.growth = Some(Default::default());
    assert!(bee.valid());
    bee.young = false;
    assert!(!bee.valid());
}

#[test]
fn apiary_custody_across_assignments_and_dimension_returns() {
    let (mut l, mut n) = (Life::default(), Life::default());
    let mut a = Explorer::default();
    let first = item(&mut l);
    let other = n.apiary.seal(Dimension::Nether, home(236, 3), 5);
    assert_ne!(other.meta, first.meta);
    assert_eq!(first.hive_bees(), Some(3));
    assert_eq!(first.damage(), 0);
    assert_eq!(first.spells().0, 0);
    assert!(first.valid());
    assert!(!valid(&l, &a));
    a.pack.items.bag[26] = Some(first);
    assert!(valid(&l, &a));
    n.drop_stack(FEET, other);
    let ok = |l: &Life, n: &Life, a: &Explorer| {
        Life::valid_apiaries([(Dimension::Overworld, l), (Dimension::Nether, n)], [a])
    };
    assert!(ok(&l, &n, &a));
    n.bring_homes(l.take_homes(&a));
    assert!(!ok(&l, &n, &a));
    a.journey.teleported(Dimension::Nether);
    assert!(ok(&l, &n, &a));
    let text = serde_json::to_string(&(&l, &n, &a)).unwrap();
    let (mut l, mut n, mut a): (Life, Life, Explorer) = serde_json::from_str(&text).unwrap();
    assert!(ok(&l, &n, &a));
    l.bring_homes(n.take_homes(&a));
    a.journey.teleported(Dimension::Overworld);
    assert!(ok(&l, &n, &a));
    assert_eq!(a.pack.items.bag[26], Some(first));
    assert!(l.exact_home(first));
    assert!(!l.exact_home(other));
}

#[test]
fn apiary_rejects_orphans_duplicate_slots_stale_and_untrusted_payloads() {
    let (mut l, mut a) = (Life::default(), Explorer::default());
    let s = item(&mut l);
    for forged in [
        Stack { count: 2, ..s },
        Stack { id: 237, ..s },
        Stack {
            meta: s.meta + 128,
            ..s
        },
        Stack {
            meta: s.meta ^ 1,
            ..s
        },
        Stack {
            meta: s.meta ^ 8,
            ..s
        },
        Stack { meta: 1 << 53, ..s },
    ] {
        a.pack.cursor = Some(forged);
        assert!(!l.exact_home(forged));
        assert!(!valid(&l, &a));
    }
    a.pack.cursor = Some(s);
    assert!(valid(&l, &a));
    a.pack.grid.slots[3] = Some(s);
    assert!(!valid(&l, &a));
    a.pack.cursor = None;
    assert!(valid(&l, &a));
    a.pack.grid.slots[3] = None;
    l.hoppers.register(P);
    *l.hoppers.slot(P, 4).unwrap() = Some(s);
    assert!(valid(&l, &a));
    l.environment.chests.entry(P).or_insert([None; 27])[12] = Some(s);
    assert!(!valid(&l, &a));
    l.hoppers.retire(P);
    assert!(valid(&l, &a));
    let mut data = serde_json::to_value(&l).unwrap();
    let packed = data["apiary"]["packed"].as_array_mut().unwrap();
    packed.push(packed[0].clone());
    assert!(serde_json::from_value::<Life>(data).is_err());
    let parcel = l.apiary.packed.get_mut(&(s.meta >> 5)).unwrap();
    parcel.home.residents[0].health = 11;
    assert!(!valid(&l, &a));
}

#[test]
fn apiary_creative_consumes_an_occupied_home_once_and_keeps_its_timers() {
    let mut w = World::new(198);
    let mut l = Life::default();
    let mut a = Explorer {
        mode: Mode::Creative,
        ..Default::default()
    };
    let s = item(&mut l);
    a.pack.items.belt[0] = Some(s);
    let anchor = [P[0], P[1], P[2] + 1];
    w.set(anchor[0], anchor[1], anchor[2], Block::Stone);
    let blocked = Aim {
        can_place: false,
        ..aim(anchor)
    };
    assert_eq!(
        l.act(&mut w, &mut a, blocked, false, Some(Command::Use))
            .changed,
        None
    );
    assert!(valid(&l, &a));
    assert_eq!(
        l.act(&mut w, &mut a, aim(anchor), false, Some(Command::Use))
            .changed,
        Some(P)
    );
    assert_eq!(a.pack.items.belt[0], None);
    assert_eq!(l.bee_count(P), 3);
    assert_eq!(at(&mut w, P).honey(), Some(5));
    let residents = &l.apiary.homes[&P].residents;
    assert!(residents[0].young);
    assert_eq!(residents[0].health, 7);
    assert_eq!(residents[1].age, 98);
    assert_eq!(residents[2].remaining, 17);
    assert!(residents[2].nectar);
    assert_eq!(residents[2].cooldown, 40);
    assert!(valid(&l, &a));
    assert!(!l.exact_home(s));
    assert_eq!(l.act(&mut w, &mut a, aim(P), true, None).changed, Some(P));
    let Body::Drop(again) = l.entities[0].body else {
        panic!()
    };
    assert_ne!(again, s);
    assert!(l.exact_home(again));
    assert_eq!(l.entities.len(), 1);
    assert!(valid(&l, &a));
    l.entities[0].age = 5999;
    l.tick(&mut w, &[FEET]);
    assert!(!l.exact_home(again));
    assert!(valid(&l, &a));
}

#[test]
fn apiary_full_bag_harvest_spends_one_use_and_open_fire_does_not_smoke_a_hive() {
    for dy in [0, -2, -1] {
        let mut w = World::new(712);
        let mut l = Life::default();
        let mut a = Explorer::default();
        a.pack.items.bag.fill(Some(Stack {
            count: 64,
            ..Stack::one(1)
        }));
        a.pack.items.belt.fill(Some(Stack {
            count: 64,
            ..Stack::one(1)
        }));
        a.pack.items.belt[0] = Some(Stack::one(359));
        l.change(&mut w, P, Block::Beehive5);
        l.apiary.homes.insert(P, home(237, 3));
        if dy < 0 {
            w.set(P[0], P[1] + dy, P[2], Block::Fire);
        }
        let result = l.act(&mut w, &mut a, aim(P), false, Some(Command::Use));
        assert_eq!(result.changed, Some(P));
        assert_eq!(at(&mut w, P).honey(), Some(0));
        assert_eq!(a.pack.items.belt[0].unwrap().damage(), 1);
        assert_eq!(
            l.entities
                .iter()
                .filter(|e| matches!(e.body,Body::Drop(s) if s.id==603&&s.count==3))
                .count(),
            1
        );
        assert_eq!(l.bee_count(P), 0);
        assert_eq!(
            l.entities
                .iter()
                .filter(|e| e.bee() && e.form.bee().angry)
                .count(),
            3
        );
        assert!(!l.shear_home(&mut w, P, Some(a.owner)));
        assert_eq!(a.pack.items.belt[0].unwrap().damage(), 1);
        assert!(valid(&l, &a));
    }
}

#[test]
fn apiary_powered_harvest_keeps_residents_and_pays_once_across_reload() {
    for id in [236, 237] {
        for (level, tool, damage, expected) in [
            (4, 359, 17, Some((359, 17))),
            (5, 359, 0, Some((359, 1))),
            (5, 359, 237, None),
            (5, 374, 0, Some((620, 0))),
        ] {
            let mut w = World::new(915);
            let mut l = Life {
                time: 10,
                ..Default::default()
            };
            l.rules.spawn_animals = false;
            l.rules.spawn_monsters = false;
            let site = [15, 110, 14];
            let outlet = [15, 110, 15];
            let switch = [15, 111, 15];
            let b = Block::from_item(id, level)
                .unwrap()
                .with_honey(level as u8)
                .unwrap();
            assert!(l.change(&mut w, site, b));
            l.apiary.homes.insert(site, home(id, 3));
            for (q, b) in [(outlet, Block::Dispenser), (switch, Block::Lever)] {
                w.set(q[0], q[1], q[2], b);
                l.machines.edit(&mut w, q, [0., 0., -1.], [0, -1, 0]);
            }
            assert_eq!(Stack::one(359).durability().unwrap().total, 238);
            assert!(l.machines.load_dispenser(&mut w, outlet, tool, damage, 1));
            l.machines.interact(&mut w, switch, 0);
            for tick in 0..8 {
                l.tick(&mut w, &[[15.5, 110., 18.5]]);
                if tick == 1 {
                    l = serde_json::from_str(&serde_json::to_string(&l).unwrap()).unwrap();
                }
            }
            assert_eq!(
                at(&mut w, site).honey(),
                Some(if level == 5 { 0 } else { 4 })
            );
            assert_eq!(l.bee_count(site), 3);
            assert!(!l.entities.iter().any(|e| e.bee()));
            assert_eq!(
                l.entities
                    .iter()
                    .filter(|e| matches!(e.body,Body::Drop(s) if s.id==603&&s.count==3))
                    .count(),
                usize::from(level == 5 && tool == 359)
            );
            assert_eq!(l.machines.take_dispenser_if(outlet, |_, _| true), expected);
            assert_eq!(l.machines.take_dispenser_if(outlet, |_, _| true), None);
        }
    }
}

#[test]
fn apiary_signed_tree_colony_wakes_once_and_does_not_refill_edited_or_empty_sites() {
    let mut w = World::with_generator(3905553, Generator::Trials);
    let p = [-1730, 78, 704];
    let pos = rustcraft_voxel::ChunkPos::at(p[0], p[2]);
    let near = [-1731., 77., 704.];
    assert_eq!(at(&mut w, p), Block::BeeNestSouth);
    let mut l = Life {
        time: 1,
        ..Default::default()
    };
    l.set_world_time(14000);
    let count = w.loaded_count();
    l.tick_homes(&mut w, &[FEET]);
    assert_eq!(w.loaded_count(), count);
    assert_eq!(l.bee_count(p), 0);
    l.time = 20;
    l.tick_homes(&mut w, &[near, near]);
    let original = l.bee_count(p);
    assert!((2..=3).contains(&original));
    w.unload(pos);
    let cold = l.apiary.homes[&p].residents[0].remaining;
    l.time = 40;
    l.tick_homes(&mut w, &[near]);
    assert_eq!(l.bee_count(p), original);
    assert!(w.loaded(pos).is_none());
    assert_eq!(l.apiary.homes[&p].residents[0].remaining, cold);
    w.column(pos);
    assert!(l.remove_home(
        &mut w,
        p,
        Block::BeeNestSouth,
        &mut Explorer::default(),
        true
    ));
    let sealed = l
        .entities
        .iter()
        .find_map(|e| match e.body {
            Body::Drop(s) if s.id == 236 => Some(s),
            _ => None,
        })
        .unwrap();
    assert_eq!(sealed.hive_bees(), Some(original as u8));
    assert!(l.change(&mut w, p, Block::BeeNestSouth));
    l.time = 60;
    l.tick_homes(&mut w, &[near]);
    assert_eq!(l.bee_count(p), 0);
    assert!(l.exact_home(sealed));
    assert!(valid(&l, &Explorer::default()));
}

#[test]
fn apiary_pre_activation_blast_preserves_exact_colony_across_burst_save_and_rebuild() {
    for p in [[-1730, 78, 704], [-1805, 94, 1408], [-1515, 70, 1306]] {
        for awake in [false, true] {
            let mut w = World::with_generator(3905553, Generator::Trials);
            let mut l = Life::default();
            assert_eq!(at(&mut w, p), Block::BeeNestSouth);
            assert!(w.edited_block(p).is_none());
            let expected = Home::seeded(p, w.seed()).residents.len();
            if awake {
                l.register_home(&w, p, Block::BeeNestSouth);
            }
            let burst = l.machines.detonate(&mut w, p, 2, l.time);
            assert_eq!(burst.broken.get(&p), Some(&Block::BeeNestSouth));
            l.apply_blast(&mut w, burst);
            assert_eq!(l.bee_count(p), 0);
            let mut bytes = Vec::new();
            w.snapshot().write_to(&mut bytes).unwrap();
            let mut w = World::from_bytes(&bytes).unwrap();
            let mut l: Life = serde_json::from_slice(&serde_json::to_vec(&l).unwrap()).unwrap();
            assert_eq!(at(&mut w, p), Block::Air);
            assert_eq!(
                l.entities.iter().filter(|e| e.bee()).count(),
                expected,
                "cold blast at {p:?}, awake {awake}"
            );
            assert!(valid(&l, &Explorer::default()));
            for e in l.entities.iter_mut().filter(|e| e.bee()) {
                e.at = FEET;
            }
            assert!(l.change(&mut w, p, Block::BeeNestSouth));
            assert_eq!(l.bee_count(p), 0);
            let burst = l.machines.detonate(&mut w, p, 2, l.time + 1);
            l.apply_blast(&mut w, burst);
            assert_eq!(
                l.entities.iter().filter(|e| e.bee()).count(),
                expected,
                "replacement"
            );
            assert!(valid(&l, &Explorer::default()));
        }
    }
}

#[test]
fn apiary_loss_before_discovery_via_regular_replacement_never_creates_two_colonies() {
    let p = [-1730, 78, 704];
    let mut w = World::with_generator(3905553, Generator::Trials);
    let mut l = Life::default();
    let expected = Home::seeded(p, w.seed()).residents.len();
    assert!(l.change(&mut w, p, Block::Air));
    assert_eq!(l.entities.iter().filter(|e| e.bee()).count(), expected);
    assert!(l.change(&mut w, p, Block::BeeNestSouth));
    assert_eq!(l.bee_count(p), 0);
    assert!(l.change(&mut w, p, Block::Air));
    assert_eq!(l.entities.iter().filter(|e| e.bee()).count(), expected);

    // Mining owns its own release, including when it reaches the site first.
    let mut w = World::with_generator(3905553, Generator::Trials);
    let mut l = Life::default();
    assert!(l.remove_home(
        &mut w,
        p,
        Block::BeeNestSouth,
        &mut Explorer::default(),
        false
    ));
    assert_eq!(l.entities.iter().filter(|e| e.bee()).count(), expected);
    assert!(l.entities.iter().all(|e| e.bee()
        && e.form.bee()
            == crate::life::form::Bee {
                angry: true,
                ..Default::default()
            }));
}

#[test]
fn apiary_chain_after_mid_fuse_save_releases_the_original_bees_only_once() {
    fn reload(w: &World, l: &Life) -> (World, Life) {
        let mut bytes = Vec::new();
        w.snapshot().write_to(&mut bytes).unwrap();
        (
            World::from_bytes(&bytes).unwrap(),
            serde_json::from_slice(&serde_json::to_vec(l).unwrap()).unwrap(),
        )
    }
    let p @ [x, y, z] = [-1730, 78, 704];
    let tnt = [x + 2, y, z];
    let mut w = World::with_generator(3905553, Generator::Trials);
    let mut l = Life::default();
    let expected = Home::seeded(p, w.seed()).residents.len();
    assert_eq!(at(&mut w, p), Block::BeeNestSouth);
    l.change(&mut w, [x + 1, y, z], Block::Air);
    assert!(l.change(&mut w, tnt, Block::Tnt));
    let initial = l.machines.detonate(&mut w, tnt, 1, l.time);
    assert_eq!(initial.broken.get(&tnt), Some(&Block::Tnt));
    assert!(!initial.broken.contains_key(&p));
    l.apply_blast(&mut w, initial);
    let (mut w, mut l) = reload(&w, &l);
    let (where_, delay) = l.machines.primed(l.time).next().unwrap();
    assert_eq!(where_, tnt);
    assert!((10..=29).contains(&delay));
    assert!(w.edited_block(p).is_none());
    assert_eq!(l.bee_count(p), 0);
    for _ in 1..delay {
        l.time += 1;
        l.step_machines(&mut w, &[]);
        assert_eq!(at(&mut w, p), Block::BeeNestSouth);
        assert!(!l.entities.iter().any(|e| e.bee()));
    }
    l.time += 1;
    l.step_machines(&mut w, &[]);
    let (mut w, mut l) = reload(&w, &l);
    assert_eq!(at(&mut w, p), Block::Air);
    assert_eq!(l.machines.primed(l.time).count(), 0);
    assert_eq!(l.entities.iter().filter(|e| e.bee()).count(), expected);
    l.time += 1;
    l.step_machines(&mut w, &[]);
    assert_eq!(l.entities.iter().filter(|e| e.bee()).count(), expected);
    assert!(valid(&l, &Explorer::default()));
}

#[test]
fn apiary_honey_edit_keeps_the_same_cold_colony_through_first_activation() {
    let p = [-1730, 78, 704];
    let mut w = World::with_generator(3905553, Generator::Trials);
    let mut l = Life::default();
    let expected = Home::seeded(p, w.seed()).residents.len();
    let n = Block::BeeNestSouth;
    assert!(l.change(&mut w, p, n.with_honey(1).unwrap()));
    assert_eq!(l.bee_count(p), expected);
    assert!(l.change(&mut w, p, n));
    assert_eq!(l.bee_count(p), expected);
    assert!(l.entities.is_empty());
    assert!(valid(&l, &Explorer::default()));
}

#[test]
fn apiary_sealed_home_moves_from_a_live_cart_to_hopper_and_dispenser_once() {
    use rustcraft_voxel::vehicles::VehicleKind;
    let [x, y, z] = P;
    let up = [x, y + 1, z];
    let down = [x, y - 1, z];
    for kind in [VehicleKind::ChestCart, VehicleKind::from_item(408).unwrap()] {
        let mut l = Life::default();
        let mut w = World::new(79);
        for (p, block) in [
            (down, Block::Dispenser),
            (P, Block::Hopper),
            (up, Block::Rail),
        ] {
            assert!(l.change(&mut w, p, block));
            l.machines.edit(&mut w, p, [1., 0., 0.], [0, -1, 0]);
        }
        let cart = l.fleet.launch(&mut w, kind, up, [0., 0., 1.]).unwrap();
        let s = item(&mut l);
        assert!(l.fleet.store(cart, s.id, s.meta, 1));
        let mut a = Explorer::default();
        assert!(valid(&l, &a));
        // Recover through the same serialized fleet as an unloaded save.
        let mut l: Life = serde_json::from_slice(&serde_json::to_vec(&l).unwrap()).unwrap();
        assert!(valid(&l, &a));
        let tick = |l: &mut Life, w: &mut World| {
            l.time += 1;
            l.machines.tick(w, l.time);
            l.tick_hoppers(w, &[center(P)]);
        };
        tick(&mut l, &mut w);
        assert_eq!(l.fleet.stored_stacks().next(), None);
        assert_eq!(l.hopper(P).unwrap()[0], Some(s));
        assert!(valid(&l, &a));
        let mut l: Life = serde_json::from_slice(&serde_json::to_vec(&l).unwrap()).unwrap();
        for _ in 0..8 {
            tick(&mut l, &mut w);
            assert!(valid(&l, &a));
        }
        assert_eq!(l.hopper(P).unwrap()[0], None);
        assert_eq!(
            l.machines.stored_stacks().collect::<Vec<_>>(),
            [(s.id, s.meta, 1)]
        );
        let l: Life = serde_json::from_slice(&serde_json::to_vec(&l).unwrap()).unwrap();
        assert!(valid(&l, &a));
        a.pack.items.bag[6] = Some(s);
        assert!(!valid(&l, &a));
    }
}

#[test]
fn apiary_honey_sounds_are_shared_by_listeners_and_expire_at_the_window() {
    use rustcraft_voxel::machines::{ApiarySound, DeviceEvent, DeviceSound};
    let mut w = World::with_generator(52, Generator::End);
    let mut l = Life::default();
    w.set(-1, 111, 16, Block::Stone);
    w.set(-1, 114, 16, Block::BeeNestSouth5);
    let feet = [-0.5, 112.5, 16.5];
    let other = [-1.5, 112.5, 16.5];
    let outside = [7.5, 112.5, 16.5];
    let tick = (1..=150)
        .find(|&t| w.honey_drops(feet, t).any(|d| d.impact.is_some()))
        .unwrap();
    let event = DeviceEvent {
        at: [-1, 112, 16],
        tick,
        sound: DeviceSound::Apiary(ApiarySound::Drip),
    };
    l.time = tick;
    l.tick_homes(&mut w, &[]);
    l.tick_homes(&mut w, &[outside]);
    assert_eq!(l.machines.audible_devices(tick, feet).count(), 0);
    l.tick_homes(&mut w, &[feet, feet, other]);
    for at in [feet, other] {
        assert_eq!(
            l.machines.audible_devices(tick, at).collect::<Vec<_>>(),
            [event]
        );
        assert_eq!(
            l.machines
                .audible_devices(tick + DeviceEvent::WINDOW - 1, at)
                .count(),
            1
        );
        assert_eq!(
            l.machines
                .audible_devices(tick + DeviceEvent::WINDOW, at)
                .count(),
            0
        );
    }
    assert_eq!(l.machines.audible_devices(tick, outside).count(), 0);
    assert_eq!(w.loaded_count(), 1);
}

#[test]
fn blast_releases_the_wild_colony_and_clears_the_adjacent_coral_deadline() {
    let nest @ [x, y, z] = [-1730, 78, 704];
    let plant = [x + 1, y, z];
    let mut w = World::with_generator(3905553, Generator::Trials);
    let mut l = Life::default();
    let expected = Home::seeded(nest, w.seed()).residents.len();
    assert!(expected > 0);
    assert_eq!(at(&mut w, nest), Block::BeeNestSouth);
    assert!(w.edited_block(nest).is_none());
    assert!(l.change(&mut w, [x + 1, y - 1, z], Block::Obsidian));
    assert!(l.change(&mut w, plant, Block::TubeCoral));
    l.time = 50;
    let burst = l.machines.detonate(&mut w, plant, 4, l.time);
    assert_eq!(burst.broken.get(&nest), Some(&Block::BeeNestSouth));
    assert!(burst.wild_nests.contains(&nest));
    assert_eq!(burst.broken.get(&plant), Some(&Block::TubeCoral));
    l.apply_blast(&mut w, burst);
    let mut bytes = Vec::new();
    w.snapshot().write_to(&mut bytes).unwrap();
    let mut w = World::from_bytes(&bytes).unwrap();
    let mut l: Life = serde_json::from_slice(&serde_json::to_vec(&l).unwrap()).unwrap();
    assert_eq!(l.entities.iter().filter(|e| e.bee()).count(), expected);
    assert_eq!(l.bee_count(nest), 0);
    assert!(valid(&l, &Explorer::default()));

    // All old deadlines elapse before 100. The new plant is due at 110–149.
    assert_eq!(at(&mut w, plant), Block::Air);
    assert!(l.change(&mut w, plant, Block::FireCoral));
    let player = [x as f32, y as f32 + 1., z as f32 + 3.];
    for tick in 51..=150 {
        l.environment.tick(&mut w, tick, &[player]);
        if tick <= 109 {
            assert_eq!(at(&mut w, plant), Block::FireCoral, "tick {tick}");
        }
    }
    let coral = Block::FireCoral.coral().unwrap();
    assert_eq!(at(&mut w, plant), coral.dead());
    assert_eq!(l.entities.iter().filter(|e| e.bee()).count(), expected);
}

#[test]
fn wood_shelf_keeps_one_owner_of_a_packed_hive_through_creative_and_reload() {
    let mut w = World::new(198);
    let mut l = Life::default();
    let mut a = Explorer {
        mode: Mode::Creative,
        ..Default::default()
    };
    let s = item(&mut l);
    assert!(l.change(&mut w, P, Block::SpruceShelf));
    a.pack.items.belt[0] = Some(s);
    l.act(&mut w, &mut a, aim(P), false, Some(Command::Use));
    assert!(valid(&l, &a));
    assert_eq!(a.pack.items.belt[0], None);
    assert_eq!(l.furnishings.shelves[&P].slots[1], Some(s));
    let mut l: Life = serde_json::from_slice(&serde_json::to_vec(&l).unwrap()).unwrap();
    assert!(valid(&l, &a));
    a.pack.cursor = Some(s);
    assert!(!valid(&l, &a));
    a.pack.cursor = None;
    l.act(&mut w, &mut a, aim(P), false, Some(Command::Use));
    assert!(valid(&l, &a));
    assert_eq!(a.pack.items.belt[0], Some(s));
    assert!(l.furnishings.shelves.is_empty());
}

#[test]
fn exposed_residents_take_the_facing_exit_even_in_bad_weather() {
    for b in [
        Block::Beehive5,
        Block::BeehiveEast5,
        Block::BeeNestWest5,
        Block::BeeNestSouth5,
    ] {
        for blocked in [false, true] {
            let mut w = World::new(912);
            let mut l = Life::default();
            l.set_world_time(18000);
            let p = [-5, 116, -5];
            assert!(l.change(&mut w, p, b));
            l.apiary.homes.insert(p, home(b.launch_id(), 3));
            let face = b.hive_face().unwrap();
            let front = [p[0] + face[0], p[1], p[2] + face[2]];
            w.set(
                front[0],
                front[1],
                front[2],
                if blocked { Block::Stone } else { Block::Air },
            );
            assert_eq!(l.take_honey(&mut w, p, Some(1)), Some(b));
            assert_eq!(l.entities.len(), 3);
            for bee in &l.entities {
                assert!(bee.bee());
                assert_eq!(cell(bee.at), if blocked { p } else { front });
                assert!(bee.form.bee().angry);
            }
        }
    }
}

#[test]
fn saving_checks_physical_stacks_outside_the_visible_pack() {
    let mut life = Life::default();
    let mut offline = Explorer::default();
    let audit = |l: &Life, a: &Explorer| {
        Life::check_custody([(Dimension::Overworld, l)].into_iter(), [a].into_iter())
    };
    for (id, meta) in [(35, 16), (383, 0)] {
        let bad = Some(Stack { id, meta, count: 1 });
        offline.pack.grid.slots[8] = bad;
        assert!(
            audit(&life, &offline)
                .unwrap_err()
                .to_string()
                .contains(&id.to_string())
        );
        offline.pack.grid.slots[8] = None;
        offline.pack.cursor = bad;
        assert!(audit(&life, &offline).is_err());
        offline.pack.cursor = None;
        life.furnaces.push((
            [7, 42, -3],
            crate::Furnace {
                input: bad,
                ..Default::default()
            },
        ));
        assert!(audit(&life, &offline).is_err());
        life.furnaces.clear();
        audit(&life, &offline).unwrap();
    }
}

#[test]
fn creative_can_bottle_a_smoked_hive_even_with_honey_or_no_room() {
    use crate::progress::Goal;
    for (glass, full) in [(1, false), (2, false), (2, true)] {
        let mut l = Life::default();
        let mut w = World::new(712);
        l.change(&mut w, P, Block::Beehive5);
        w.set(P[0], P[1] - 1, P[2], Block::Campfire);
        let mut a = Explorer {
            mode: Mode::Creative,
            ..Default::default()
        };
        if full {
            a.pack.items.belt.fill(Some(Stack::one(257)));
            a.pack.items.bag.fill(Some(Stack::one(257)));
        } else {
            a.pack.items.bag[0] = Some(Stack::one(620));
        }
        a.pack.items.belt[0] = Stack::checked(374, 0, glass);
        let result = l.act(&mut w, &mut a, aim(P), false, Some(Command::Use));
        assert_eq!(result.changed, Some(P));
        assert_eq!(at(&mut w, P).honey(), Some(0));
        assert!(a.journal.has(Goal::HoneyHarvest));
        assert_eq!(
            a.pack.items.belt[0],
            Some(Stack::one(if glass == 1 { 620 } else { 374 }))
        );
        if full {
            assert_eq!(l.physical_stacks().collect::<Vec<_>>(), [Stack::one(620)]);
        } else {
            assert_eq!(a.pack.items.bag[0].unwrap().count, glass);
        }
    }
}

#[test]
fn full_nest_and_smoked_bottle_check_the_exact_action() {
    use crate::progress::Goal;
    for (base, count, silk, earns) in [
        (Block::BeeNest, 3, true, true),
        (Block::BeeNest, 2, true, false),
        (Block::BeeNest, 3, false, false),
        (Block::Beehive, 3, true, false),
    ] {
        let mut w = World::new(712);
        let mut l = Life::default();
        let mut a = Explorer::default();
        l.change(&mut w, P, base);
        l.apiary.homes.insert(P, home(base.launch_id(), count));
        assert!(l.remove_home(&mut w, P, base, &mut a, silk));
        assert_eq!(a.journal.has(Goal::SilkNest), earns);
    }
    for (heat, tool, full, earns) in [
        (Block::Campfire, 374, true, true),
        (Block::SoulCampfire, 374, true, true),
        (Block::Fire, 374, true, false),
        (Block::Campfire, 359, true, false),
        (Block::Campfire, 374, false, false),
    ] {
        let mut w = World::new(712);
        let mut l = Life::default();
        let mut a = Explorer::default();
        a.pack.items.belt[0] = Some(Stack::one(tool));
        l.change(
            &mut w,
            P,
            if full {
                Block::Beehive5
            } else {
                Block::Beehive
            },
        );
        w.set(P[0], P[1] - 1, P[2], heat);
        l.act(&mut w, &mut a, aim(P), false, Some(Command::Use));
        assert_eq!(
            a.journal.has(Goal::HoneyHarvest),
            earns,
            "{heat:?} {tool} {full}"
        );
    }
}
