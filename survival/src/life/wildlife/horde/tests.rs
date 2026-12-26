use super::*;
use rustcraft_voxel::{ChunkPos, Column};

const Y: i32 = 116;
pub(super) const HERE: Point = [0.5, 116., -1.5];

pub(super) fn arena() -> World {
    let mut w = World::new(710);
    for x in -4..=3 {
        for z in -4..=3 {
            w.install(ChunkPos { x, z }, Column::empty_for(w.generator()));
        }
    }
    for x in -50..=50 {
        for z in -50..=50 {
            w.set(x, Y - 1, z, Block::Stone);
            w.set(x, Y + 7, z, Block::Stone);
        }
    }
    w
}

pub(super) fn start(w: &World, draw: u64) -> Life {
    let mut l = Life::default();
    l.rules.difficulty = Difficulty::Hard;
    l.rules.spawn_animals = false;
    l.time = 1234;
    l.set_world_time(15_000);
    l.admit_natural(w, HERE, Creature::Zombie, draw);
    l
}

fn punch(l: &mut Life, w: &mut World, a: &mut Explorer, p: &Player) {
    l.act(
        w,
        a,
        Aim {
            feet: p.feet,
            direction: [0., 0., -1.],
            slot: 0,
            hit: None,
            can_place: false,
        },
        false,
        Some(Command::Attack),
    );
}

pub(super) fn player() -> (Explorer, Player) {
    let mut p = Player::new(7);
    p.feet = [0.5, 116., 0.5];
    (
        Explorer {
            owner: 17,
            ..Default::default()
        },
        p,
    )
}

#[test]
fn hard_natural_hits_bring_reinforcements_and_leave_quiet_packs_alone() {
    let mut w = arena();
    let mut added = 0;
    let mut hits = 0;
    let mut leaders = 0;
    for seed in 0..512 {
        let mut l = start(&w, seed);
        let (mut a, p) = player();
        let hp = l.entities[0].health;
        leaders += usize::from(hp > 20);
        if seed % 2 == 0 {
            punch(&mut l, &mut w, &mut a, &p);
            hits += usize::from(l.alchemy.potion_wounded(&l.entities[0], hp));
        }
        l.tick_players(&mut w, [(&a, &p)]);
        let n = l.entities.iter().filter(|e| e.zombie_family()).count();
        assert!((1..=2).contains(&n));
        if seed % 2 == 0 {
            added += n - 1;
        } else {
            assert_eq!(n, 1);
        }
    }
    eprintln!(
        "512 natural Hard arrivals, {leaders} leaders, {hits} hits, {added} additions, 256 quiet controls"
    );
    assert!(hits > 200);
    assert!((4..=32).contains(&added));
}

fn forced(w: &World) -> Life {
    let mut l = start(w, 19);
    l.entities[0].body = Body::Creature(Creature::Zombie);
    l.horde.members.get_mut(&1).unwrap().chance = MILLION as u32;
    l
}

pub(super) fn reload(l: &Life) -> Life {
    serde_json::from_slice(&serde_json::to_vec(l).unwrap()).unwrap()
}

#[test]
fn one_call_survives_lethal_hits_serialization_and_observer_reordering() {
    let mut w = arena();
    for lethal in [false, true] {
        let mut l = forced(&w);
        let (mut a, p) = player();
        let (mut b, mut q) = player();
        b.owner += 1;
        q.feet[0] = 8.;
        if lethal {
            // A fist now leaves a fraction of that last point intact.
            a.pack.items.belt[0] = Some(crate::Stack::one(272));
            l.entities[0].health = 1;
        }
        punch(&mut l, &mut w, &mut a, &p);
        assert_eq!(a.journal.kills, u32::from(lethal));
        assert_eq!(l.horde.pending.len(), 1);
        let mut copy = reload(&l);
        let original = l.horde.pending[0].clone();
        let (_, draw) = l
            .find_reinforcement(
                &mut w,
                &original,
                Creature::Zombie,
                &[Observer::new(&a, &p), Observer::new(&b, &q)],
            )
            .unwrap();
        l.tick_players(&mut w, [(&a, &p), (&b, &q)]);
        copy.tick_players(&mut w, [(&b, &q), (&a, &p)]);
        let child = |l: &Life| {
            l.entities
                .iter()
                .find(|e| e.id != 1 && e.zombie_family())
                .unwrap()
                .clone()
        };
        let e = child(&l);
        assert_eq!(e.at, child(&copy).at);
        assert_eq!(
            l.brains[&e.id].quarry_report(),
            Some((Focus::Player(a.owner), p.feet))
        );
        assert_eq!(
            copy.brains[&e.id].quarry_report(),
            l.brains[&e.id].quarry_report()
        );
        assert_eq!(l.horde.members[&1].chance, 950_000);
        let mut before = Horde::default();
        before.arrival(&mut e.clone(), draw, l.local_difficulty(cell(e.at)), false);
        assert_eq!(
            l.horde.members[&e.id].chance,
            before.members[&e.id].chance.saturating_sub(CHARGE)
        );
        assert!(l.horde.pending.is_empty());
        assert_eq!(
            l.entities.iter().filter(|e| e.zombie_family()).count(),
            if lethal { 1 } else { 2 }
        );
        let mut resumed = reload(&l);
        resumed.tick_players(&mut w, [(&a, &p)]);
        assert_eq!(resumed.horde.members[&1].chance, 950_000);
        resumed.prune_memories();
        assert_eq!(resumed.horde.members.contains_key(&1), !lethal);
    }
}

#[test]
fn calls_require_damage_hard_mode_and_spawn_permission_at_both_ends() {
    let mut w = arena();
    for mode in [
        "easy",
        "normal",
        "peaceful",
        "disabled",
        "protected",
        "recovery",
        "zero",
        "changed",
    ] {
        let mut l = forced(&w);
        let (mut a, p) = player();
        match mode {
            "easy" => l.rules.difficulty = Difficulty::Easy,
            "normal" => l.rules.difficulty = Difficulty::Normal,
            "peaceful" => l.rules.difficulty = Difficulty::Peaceful,
            "disabled" => l.rules.spawn_monsters = false,
            "protected" => l.alchemy.apply_coating(
                1,
                Creature::Zombie,
                crate::alchemy::Dose {
                    effect: crate::alchemy::Effect::Resistance,
                    amplifier: 4,
                    ticks: 100,
                    splash: false,
                },
            ),
            "recovery" => {
                combat::creature_impact(&mut l.creature_recovery, 1, l.time, 5);
            }
            "zero" => l.horde.members.get_mut(&1).unwrap().chance = 0,
            _ => {}
        }
        punch(&mut l, &mut w, &mut a, &p);
        assert_eq!(
            l.horde.pending.len(),
            usize::from(mode == "changed"),
            "{mode}"
        );
        l.rules.difficulty = Difficulty::Hard;
        l.rules.spawn_monsters = mode != "changed";
        l.tick_players(&mut w, [(&a, &p)]);
        assert_eq!(
            l.entities.iter().filter(|e| e.zombie_family()).count(),
            1,
            "{mode}"
        );
        assert!(l.horde.pending.is_empty());
    }
}

#[test]
fn adult_space_all_observers_and_only_loaded_columns_govern_the_integer_corner() {
    use Creature::*;
    let mut w = arena();
    let mut l = forced(&w);
    let site = [12, Y, 12];
    let at = site.map(|x| x as f32);
    let fits = |l: &Life, w: &mut World, k, players: &[Observer]| {
        l.reinforcement_site(w, site, k, players, 7) == Some(at)
    };
    let observer = |d: f32| Observer::at([at[0] + d, at[1], at[2]]);
    assert!(fits(&l, &mut w, Zombie, &[observer(7.)]));
    let mut near = observer(6.999);
    near.vulnerable = false;
    assert!(!fits(&l, &mut w, Zombie, &[observer(12.), near]));
    near.active = false;
    assert!(fits(&l, &mut w, Zombie, &[near]));
    assert!(!fits(&l, &mut w, Husk, &[]));
    assert!(!fits(&l, &mut w, Drowned, &[]));
    assert!(fits(&l, &mut w, Pigman, &[]));
    // A lone thin bar misses the corner. A full cube or liquid does not.
    w.set(11, Y + 1, 11, Block::IronBars);
    assert!(fits(&l, &mut w, Zombie, &[]));
    for b in [Block::Water, Block::Stone, Block::Torch] {
        w.set(11, Y + 1, 11, b);
        assert!(!fits(&l, &mut w, Zombie, &[]), "{b:?}");
        w.set(11, Y + 1, 11, Block::Air);
    }
    w.set(12, Y - 1, 12, Block::Water);
    assert!(!fits(&l, &mut w, Zombie, &[]));
    assert!(!fits(&l, &mut w, Drowned, &[]));
    w.set(12, Y, 12, Block::Water);
    assert!(fits(&l, &mut w, Drowned, &[]));
    l.entity(at, Body::Creature(Sheep), 8);
    assert!(!fits(&l, &mut w, Drowned, &[]));
    let mut edge = World::new(80);
    edge.install(ChunkPos { x: 0, z: 0 }, Column::empty_for(edge.generator()));
    edge.set(5, Y - 1, 5, Block::Stone);
    assert_eq!(
        l.reinforcement_site(&mut edge, [5, Y, 5], Zombie, &[], 7),
        None
    );
    assert_eq!(edge.loaded_count(), 1);
}

#[test]
fn no_generation_or_charge_for_failed_attempts_and_no_natural_quota_for_success() {
    use Creature::*;
    let mut w = arena();
    let mut empty = World::new(9);
    for n in [1, 69, 70, 81, 255, 256] {
        let mut l = forced(&w);
        let (mut a, p) = player();
        punch(&mut l, &mut w, &mut a, &p);
        for _ in 1..n {
            l.entity([0., 145., 0.], Body::Creature(Zombie), 20);
        }
        let nearest = [p.feet];
        let area = spawn::Area::new(&w, &nearest);
        assert_eq!(
            area.room(&l, &w, [26, Y, 0], spawn::Category::Monster),
            n < 70
        );
        let mut blocked = reload(&l);
        blocked.reinforcements(&mut empty, &[]);
        assert_eq!(blocked.entities.len(), n);
        assert_eq!(blocked.horde.members[&1].chance, 1_000_000);
        assert_eq!(empty.loaded_count(), 0);
        l.reinforcements(&mut w, &[Observer::new(&a, &p)]);
        assert_eq!(
            l.entities.iter().filter(|e| e.zombie_family()).count(),
            n + usize::from(n < 256)
        );
        assert_eq!(
            l.horde.members[&1].chance,
            if n < 256 { 950_000 } else { 1_000_000 }
        );
    }
}

#[test]
fn attack_sources_yield_to_a_current_target_but_ambient_damage_alone_is_not_a_call() {
    let mut w = arena();
    for mode in ["ambient", "active", "source", "both"] {
        let mut l = forced(&w);
        let (mut a, p) = player();
        l.entity([6., 116., 0.], Body::Creature(Creature::IronGolem), 100);
        let golem = Mob::snapshot(&l.entities[1], &l.environment, true, l.time).unwrap();
        let me = Mob::snapshot(&l.entities[0], &l.environment, true, l.time).unwrap();
        if mode == "active" || mode == "both" {
            let mut brain = Brain::new(me, l.time);
            brain.answer_call(Focus::Creature(golem.id), golem.at, l.time, Weapon::Bare);
            l.brains.insert(me.id, brain);
        }
        match mode {
            "source" => l.creature_strike(&w, me.id, golem),
            "both" => punch(&mut l, &mut w, &mut a, &p),
            _ => l.entities[0].health -= 1,
        }
        l.horde.observe(&l.entities[0], &l.brains, l.rules);
        if mode == "ambient" {
            assert!(l.horde.pending.is_empty());
            continue;
        }
        assert_eq!(l.horde.pending.len(), 1, "{mode}");
        assert_eq!(l.horde.pending[0].focus, Focus::Creature(golem.id));
        l.reinforcements(&mut w, &[Observer::new(&a, &p)]);
        assert_eq!(
            l.brains[&3].quarry_report(),
            Some((Focus::Creature(golem.id), golem.at))
        );
    }
}

#[test]
fn unsupported_callers_are_allowed_but_offsets_still_limit_arrivals() {
    use Creature::*;
    let mut w = arena();
    let loaded = w.loaded_count();
    w.set(0, Y - 1, -2, Block::Air);
    for dy in [0, 1] {
        let mut l = forced(&w);
        let (a, p) = player();
        l.entities[0].at[1] += dy as f32;
        l.horde
            .struck(&l.entities[0], None, a.owner, p.feet, l.rules);
        l.reinforcements(&mut w, &[Observer::new(&a, &p)]);
        assert_eq!(l.entities.len(), if dy == 0 { 2 } else { 1 });
    }
    let mut l = forced(&w);
    l.set_world_time(6000);
    let mut total = 0;
    let mut nearest = f32::MAX;
    let mut farthest = 0f32;
    let start = std::time::Instant::now();
    for draw in 0..1024 {
        let call = Call {
            caller: 1,
            at: [0, Y, 0],
            infected: false,
            focus: Focus::Player(1),
            last: HERE,
            draw,
        };
        if let Some((at, _)) =
            l.find_reinforcement(&mut w, &call, Zombie, &[Observer::at([0., Y as f32, 0.])])
        {
            total += 1;
            assert_eq!(at[1], Y as f32);
            for d in [at[0].abs(), at[2].abs()] {
                assert_eq!(d.fract(), 0.);
                assert!(d == 0. || (7. ..=40.).contains(&d));
                if d > 0. {
                    nearest = nearest.min(d);
                }
                farthest = farthest.max(d);
            }
        }
    }
    eprintln!(
        "flat arena, 1024 successful rolls, {total} sites, offsets {nearest} to {farthest}, {:?}",
        start.elapsed()
    );
    assert!(total > 1000);
    assert_eq!((nearest, farthest), (7., 40.));
    assert_eq!(loaded, w.loaded_count());
    l.entities.clear();
    l.prune_memories();
    assert!(l.horde.empty());
    assert!(serde_json::to_value(&l).unwrap().get("horde").is_none());
    assert!(reload(&l).horde.empty());
}

#[test]
fn thrown_healing_calls_help_against_the_thrower() {
    use crate::alchemy::{Delivery, Formula, Kind};
    let mut w = arena();
    let (mut a, p) = player();
    let mut l = forced(&w);
    let shot = Aim {
        feet: p.feet,
        direction: [0., -0.5, -0.8660254],
        slot: 0,
        hit: None,
        can_place: false,
    };
    a.pack.items.belt[0] = Some(
        Formula::all()
            .into_iter()
            .find(|f| f.kind() == Kind::Healing)
            .unwrap()
            .stack(Delivery::Splash),
    );
    l.act(&mut w, &mut a, shot, false, Some(Command::Use));
    l = reload(&l);
    for _ in 0..5 {
        l.tick_players(&mut w, [(&a, &p)]);
        if l.horde.members[&1].chance < 1_000_000 {
            break;
        }
    }
    assert_eq!(l.horde.members[&1].chance, 950_000);
    let child = l
        .entities
        .iter()
        .find(|e| e.id != 1 && e.zombie_family())
        .unwrap();
    assert_eq!(
        l.brains[&child.id].quarry_report().unwrap().0,
        Focus::Player(a.owner)
    );
}

#[test]
fn actual_arrow_and_infected_caller_preserve_their_sources_and_variants() {
    let mut w = arena();
    let (mut a, p) = player();
    let mut l = Life::default();
    l.rules.difficulty = Difficulty::Hard;
    l.rules.spawn_monsters = false;
    l.rules.spawn_animals = false;
    l.set_world_time(15_000);
    let shot = Aim {
        feet: p.feet,
        direction: [0., -0.2, -0.9797959],
        slot: 0,
        hit: None,
        can_place: false,
    };
    a.pack.items.belt[0] = Some(Stack::one(261));
    a.pack.items.bag[0] = Some(Stack::one(262));
    l.act(&mut w, &mut a, shot, false, Some(Command::Use));
    for _ in 0..20 {
        l.tick_players(&mut w, [(&a, &p)]);
    }
    l.rules.spawn_monsters = true;
    l.spawn_hatchling(&w, recovery::infected(HERE, 19), 19);
    let id = l.next_id;
    l.horde.members.get_mut(&id).unwrap().chance = 1_000_000;
    l.act(&mut w, &mut a, shot, false, Some(Command::ReleaseWeapon));
    l = reload(&l);
    l.tick_players(&mut w, [(&a, &p)]);
    let child = l
        .entities
        .iter()
        .find(|e| e.id != id && e.zombie_villager().is_some())
        .unwrap();
    assert_eq!(l.horde.members[&id].chance, 950_000);
    assert_eq!(
        l.brains[&child.id].quarry_report().unwrap().0,
        Focus::Player(a.owner)
    );
}
