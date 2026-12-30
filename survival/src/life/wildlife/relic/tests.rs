use super::*;

mod admission;
mod apples;
mod capacity;
mod generated;
mod omen;
mod payout;
mod weights;

#[test]
fn generated_vault_previews_match_across_host_and_browser() {
    let p = [784, -13, -1379];
    let b = Block::vault(2, true, 1);
    let seed = draw(p, 0x5641554c54, 6);
    let items = loot::vault(seed, true);
    assert_eq!(items.len(), 5);
    assert_eq!(items[(mix(seed) as u32 % 5) as usize], Stack::one(4317));
    let arrows = Stack {
        id: 581,
        count: 9,
        meta: 19,
    };
    for t in [120, 139] {
        assert_eq!(Life::vault_preview(p, b, t), Some(arrows));
    }
}

const P: Cell = [8, 116, 8];
const FEET: Point = [8.5, 116., 10.5];

fn aim() -> Aim {
    Aim {
        feet: FEET,
        direction: [0., 0., -1.],
        slot: 0,
        hit: Some((P, [8, 116, 9])),
        can_place: true,
    }
}

fn player(owner: u64) -> Explorer {
    Explorer {
        owner,
        ..Default::default()
    }
}

fn observer(owner: u64) -> Observer {
    Observer {
        owner,
        ..Observer::at(FEET)
    }
}

fn step(l: &mut Life, w: &mut World, watch: &[Observer]) -> Block {
    l.time += 1;
    l.tick_spawners(w, watch);
    at(w, P)
}

fn reload(l: &mut Life, w: &mut World) {
    let b = at(w, P);
    *l = serde_json::from_slice(&serde_json::to_vec(l).unwrap()).unwrap();
    let mut bytes = Vec::new();
    w.snapshot().write_to(&mut bytes).unwrap();
    *w = World::from_bytes(&bytes).unwrap();
    assert_eq!(at(w, P), b);
}

fn reward(id: u16, count: u8, meta: u64) -> Stack {
    Stack { id, count, meta }
}

fn gear(id: u16, marks: &[(u8, u8)]) -> Stack {
    let mut spells = crate::enchant::Enchantments::default();
    for &(spell, rank) in marks {
        spells.add(spell, rank);
    }
    let mut item = Stack::one(id);
    item.enchant(spells);
    assert!(item.valid());
    assert_eq!(item.spells(), spells);
    item
}

fn drops(l: &Life) -> Vec<Stack> {
    l.entities
        .iter()
        .filter_map(|e| match e.body {
            Body::Drop(s) => Some(s),
            _ => None,
        })
        .collect()
}

#[test]
fn relic_vault_serializes_use_and_keeps_claims_across_rejoin() {
    for ominous in [false, true] {
        let (mut l, mut w) = (Life::default(), World::new(64));
        let idle = Block::vault(3, ominous, 0);
        let active = Block::vault(3, ominous, 1);
        let a = observer(10);
        let b = observer(20);
        let key = Stack::one(if ominous { 676 } else { 675 });
        assert!(l.change(&mut w, P, idle));
        // Keep the vault ticking while only the inactive player is in reach.
        let inactive = Observer {
            active: false,
            vulnerable: false,
            ..a
        };
        let distant = Observer::at([8.5, 116., 14.5]);
        assert_eq!(step(&mut l, &mut w, &[inactive, distant]), idle);
        l.take_changes();
        assert_eq!(step(&mut l, &mut w, &[a, b]), active);
        assert_eq!(l.take_changes(), [P]);
        assert!(l.vault_display(P, active).unwrap().valid());
        let mut first = player(a.owner);
        let mut second = player(b.owner);
        let wrong = Stack::one(if ominous { 675 } else { 676 });
        first.pack.items.belt[0] = Some(wrong);
        l.act(&mut w, &mut first, aim(), false, Some(Command::Use));
        assert_eq!(first.pack.items.belt[0], Some(wrong));
        use crate::progress::Goal;
        assert!(!first.journal.has(Goal::TrialVault) && !first.journal.has(Goal::OminousVault));
        first.pack.items.belt[0] = Some(key);
        second.pack.items.belt[0] = Some(key);
        assert_eq!(
            l.act(&mut w, &mut first, aim(), false, Some(Command::Use))
                .changed,
            Some(P)
        );
        l.act(&mut w, &mut second, aim(), false, Some(Command::Use));
        assert_eq!(first.pack.items.belt[0], None);
        assert_eq!(second.pack.items.belt[0], Some(key));
        assert_eq!(first.journal.has(Goal::TrialVault), !ominous);
        assert_eq!(first.journal.has(Goal::OminousVault), ominous);
        assert!(!second.journal.has(Goal::TrialVault) && !second.journal.has(Goal::OminousVault));
        let reward_seed = l.relics.vaults[&P].seed;
        let expected = if ominous {
            assert_eq!(reward_seed % 40, 27);
            vec![
                Stack::one(144),
                reward(581, 6, 19),
                reward(723, 10, 0),
                reward(723, 9, 0),
                Stack::one(2272),
            ]
        } else {
            assert_eq!(reward_seed % 48, 19);
            vec![
                gear(532, &[(34, 1)]),
                reward(265, 3, 0),
                reward(388, 4, 0),
                reward(723, 7, 0),
            ]
        };
        assert_eq!(at(&mut w, P), Block::vault(3, ominous, 2));
        reload(&mut l, &mut w);
        for _ in 0..14 {
            step(&mut l, &mut w, &[]);
        }
        assert_eq!(at(&mut w, P), Block::vault(3, ominous, 3));
        for (i, &s) in expected.iter().enumerate() {
            assert_eq!(l.vault_display(P, at(&mut w, P)), Some(s));
            for _ in 0..19 {
                step(&mut l, &mut w, &[]);
            }
            assert_eq!(drops(&l).len(), i);
            step(&mut l, &mut w, &[]);
            assert_eq!(drops(&l), expected[..=i]);
            reload(&mut l, &mut w);
        }
        for _ in 0..21 {
            step(&mut l, &mut w, &[a]);
        }
        assert_eq!(at(&mut w, P), idle);
        l.take_changes();
        assert_eq!(step(&mut l, &mut w, &[a, b]), active);
        assert_eq!(l.take_changes(), [P]);
        let mut rejoined = player(a.owner);
        rejoined.pack.items.belt[0] = Some(key);
        l.act(&mut w, &mut rejoined, aim(), false, Some(Command::Use));
        assert_eq!(rejoined.pack.items.belt[0], Some(key));
        l.act(&mut w, &mut second, aim(), false, Some(Command::Use));
        assert_eq!(second.pack.items.belt[0], None);
        assert!(l.change(&mut w, P, Block::Air));
        assert!(l.relics.empty());
        assert!(l.change(&mut w, P, idle));
        assert_eq!(step(&mut l, &mut w, &[a]), active);
        assert_eq!(drops(&l), expected);
    }
}

#[test]
fn relic_trial_counts_only_registered_players_and_its_own_mobs() {
    let (mut l, mut w) = (Life::default(), World::new(64));
    let cage = Block::TrialBreezeSpawner;
    let waiting = cage.as_trial_spawner().unwrap();
    assert!(l.change(&mut w, P, waiting));
    let a = observer(1);
    let b = observer(2);
    assert_eq!(
        step(
            &mut l,
            &mut w,
            &[Observer {
                vulnerable: false,
                ..a
            }]
        ),
        waiting
    );
    w.set(8, 116, 9, Block::Stone);
    assert_eq!(step(&mut l, &mut w, &[a]), waiting);
    w.set(8, 116, 9, Block::Air);
    assert_eq!(step(&mut l, &mut w, &[a]), cage.trial_pose(false, 2));
    for _ in 0..20 {
        step(&mut l, &mut w, &[a, b, b]);
    }
    assert_eq!(l.entities.len(), 1);
    assert!(matches!(
        l.entities[0].body,
        Body::Creature(Creature::Breeze)
    ));
    reload(&mut l, &mut w);
    for _ in 0..30 {
        step(&mut l, &mut w, &[]);
    }
    assert_eq!(l.entities.len(), 1);
    for _ in 0..2 {
        l.entities.clear();
        for _ in 0..20 {
            step(&mut l, &mut w, &[]);
        }
        assert_eq!(l.entities.len(), 1);
    }
    l.entities.clear();
    l.entity([3., 116., 3.], Body::Creature(Creature::Breeze), 3);
    assert_eq!(step(&mut l, &mut w, &[]), cage.trial_pose(false, 3));
    let done = l.time;
    for _ in 0..40 {
        step(&mut l, &mut w, &[]);
    }
    assert_eq!(at(&mut w, P), cage.trial_pose(false, 4));
    for n in 1..=2 {
        for _ in 0..30 {
            step(&mut l, &mut w, &[]);
        }
        assert_eq!(drops(&l).len(), n);
    }
    assert_eq!(at(&mut w, P), cage.trial_pose(false, 5));
    reload(&mut l, &mut w);
    l.time = done + 35998;
    assert_eq!(step(&mut l, &mut w, &[a]), cage.trial_pose(false, 5));
    assert_eq!(step(&mut l, &mut w, &[a]), waiting);
    assert!(l.relics.empty());
}

#[test]
fn two_observers_follow_a_custom_trial_without_polling_a_terrain_change() {
    use crate::life::{CageView, SpawnSpec};
    let (mut life, mut world, mut visitor) = (Life::default(), World::new(64), player(33));
    assert!(life.change(&mut world, P, Block::TrialSpawner));
    assert!(life.cage_views(&world, FEET).is_empty());
    let second = [7.5, FEET[1], 10.5];
    for (code, kind) in [
        (51, Creature::Skeleton),
        (168, Creature::Warden),
        (51, Creature::Skeleton),
    ] {
        visitor.pack.items.belt[0] = Stack::checked(383, code, 1);
        life.act(&mut world, &mut visitor, aim(), false, Some(Command::Use));
        assert!(visitor.pack.items.belt[0].is_none());
        assert_eq!(at(&mut world, P), Block::EmptySpawner.trial_pose(false, 1));
        let before = serde_json::to_vec(&life).unwrap();
        for feet in [FEET, second, FEET] {
            assert_eq!(
                life.cage_views(&world, feet),
                [CageView {
                    cell: P,
                    occupant: SpawnSpec::Adult(kind)
                }]
            );
        }
        assert_eq!(serde_json::to_vec(&life).unwrap(), before);
        reload(&mut life, &mut world);
        assert_eq!(
            life.cage_views(&world, second)[0].occupant,
            SpawnSpec::Adult(kind)
        );
    }
    assert!(life.cage_views(&world, [100., 116., 8.]).is_empty());
    assert!(life.change(&mut world, P, Block::Air));
    assert!(life.change(&mut world, P, Block::TrialSpawner));
    assert!(life.cage_views(&world, second).is_empty());
}

#[test]
fn relic_egg_and_bottle_choose_occupant_and_ominous_state() {
    let (mut l, mut w, mut a) = (Life::default(), World::new(64), player(33));
    assert!(l.change(&mut w, P, Block::TrialSpawner));
    assert_eq!(step(&mut l, &mut w, &[observer(33)]), Block::TrialSpawner);
    a.pack.items.belt[0] = Some(Stack {
        meta: 51,
        ..Stack::one(383)
    });
    l.act(&mut w, &mut a, aim(), false, Some(Command::Use));
    assert!(a.pack.items.belt[0].is_none());
    reload(&mut l, &mut w);
    assert_eq!(
        l.configured_egg(P, at(&mut w, P)).unwrap().kind,
        Creature::Skeleton
    );
    a.pack.items.belt[0] = Some(Stack::one(677));
    l.act(&mut w, &mut a, aim(), false, Some(Command::Use));
    l.time += 32;
    l.act(&mut w, &mut a, aim(), false, None);
    assert!(a.pack.items.belt[0].is_none());
    assert_eq!(
        step(&mut l, &mut w, &[observer(33)]),
        Block::EmptySpawner.trial_pose(true, 2)
    );
    assert_eq!(
        l.cage_views(&w, FEET),
        [CageView {
            cell: P,
            occupant: SpawnSpec::Adult(Creature::Skeleton)
        }]
    );
    reload(&mut l, &mut w);
    l.prepare_cages(&w, false).unwrap();
    for _ in 0..40 {
        step(&mut l, &mut w, &[]);
    }
    assert!(matches!(
        l.entities[0].body,
        Body::Creature(Creature::Skeleton)
    ));
    assert!(l.change(&mut w, P, Block::Air));
    assert!(l.cages.is_empty() && l.relics.waves.is_empty());
}

#[test]
fn relic_reward_provenance_and_equipment() {
    for ominous in [false, true] {
        let mut cores = 0;
        let mut keys = 0;
        for seed in 0..4000 {
            let items = loot::vault(seed, ominous);
            assert!((2..=5).contains(&items.len()));
            assert!(items.iter().all(|s| s.valid()));
            cores += items.iter().filter(|s| s.id == 4317).count();
            let a = loot::trial(seed, ominous, 1, true);
            let b = loot::trial(seed, ominous, 2, true);
            assert!(a.valid() && b.valid());
            let key = if ominous { 676 } else { 675 };
            assert_eq!(a.id == key, b.id == key);
            keys += usize::from(a.id == key);
        }
        assert_eq!(cores, if ominous { 300 } else { 0 });
        assert_eq!(keys, if ominous { 1200 } else { 2000 });
    }
    for &b in Block::ALL
        .iter()
        .filter(|b| matches!(b.launch_id(), 4317..=4319))
    {
        let s = Stack::one(b.launch_id());
        assert_eq!(crate::placement::pick(b), Some(s));
        let h = crate::mining::harvest_state(b, 0, false, true).unwrap();
        assert_eq!(h.drop, (b.launch_id() == 4317).then_some(s));
        assert_eq!(h.ticks, if b.launch_id() == 4317 { 300 } else { 1501 });
    }
    let mut grid = crate::Pack::default().grid;
    grid.slots[0] = Some(Stack::one(4317));
    grid.slots[3] = Some(Stack::one(591));
    assert_eq!(grid.result(false), Some(Stack::one(678)));
    grid.slots.swap(0, 3);
    assert_eq!(grid.result(false), None);
    for id in [4317, 4318, 4319, 675, 676, 677, 678] {
        assert!(crate::creative::search("").any(|(_, s, _)| s.id == id && s.valid()));
        if id != 678 {
            let invalid = Stack {
                meta: if id == 677 { 5 } else { 1 },
                ..Stack::one(id)
            };
            assert!(!invalid.valid());
            assert!(
                serde_json::from_slice::<Stack>(&serde_json::to_vec(&invalid).unwrap()).is_err()
            );
        }
    }
}

#[test]
fn relic_all_chamber_profiles_keep_the_original_egg_and_interval() {
    let mut w = World::new(64);
    let mut n = 0;
    for &selector in Block::ALL.iter().filter(|b| b.trial_spawner()) {
        n += 1;
        let mut l = Life::default();
        let waiting = selector.as_trial_spawner().unwrap();
        w.set(P[0], P[1], P[2], waiting);
        let expected = eggs::configured(selector).unwrap();
        let slow = matches!(
            selector,
            Block::TrialSlowSkeletonSpawner
                | Block::TrialSlowBoggedSpawner
                | Block::TrialSlowStraySpawner
        );
        assert_eq!(
            step(&mut l, &mut w, &[observer(1)]),
            selector.trial_pose(false, 2)
        );
        assert_eq!(l.take_changes(), [P]);
        let active = at(&mut w, P);
        assert_eq!(eggs::configured(active).unwrap().preset, Some(selector));
        l.time += if slow { 158 } else { 18 };
        step(&mut l, &mut w, &[]);
        assert!(l.entities.is_empty());
        step(&mut l, &mut w, &[]);
        assert_eq!(l.entities.len(), 1, "{selector:?}");
        match l.entities[0].body {
            Body::Young(kind) => assert_eq!(kind, expected.kind),
            Body::Creature(kind) => {
                assert_ne!(selector, Block::TrialBabyZombieSpawner);
                assert_eq!(kind, expected.kind);
            }
            _ => panic!("unexpected occupant for {selector:?}"),
        }
    }
    assert_eq!(n, 14);
}

#[test]
fn a_first_tame_during_a_vault_payout_keeps_the_claim_after_reload() {
    let (mut l, mut w) = (Life::default(), World::new(64));
    let mut local = player(0);
    let key = Stack::one(675);
    assert!(l.change(&mut w, P, Block::Vault));
    let active = Block::vault(0, false, 1);
    assert_eq!(step(&mut l, &mut w, &[observer(0)]), active);
    local.pack.items.belt[0] = Some(key);
    l.act(&mut w, &mut local, aim(), false, Some(Command::Use));
    assert!(local.pack.items.belt[0].is_none());
    let seed = l.relics.vaults[&P].seed;

    // The first tick and the first wolf's ID give a successful tame.
    l.entity([10.5, 116., 10.5], Body::Creature(Creature::Wolf), 8);
    local.pack.items.belt[0] = Some(Stack::one(352));
    assert!(l.companion_use(&mut w, FEET, &mut local, 0, 0));
    assert_ne!(local.owner, 0);
    reload(&mut l, &mut w);
    assert_eq!(l.relics.vaults[&P].seed, seed);
    assert_eq!(l.relics.claims[&P], VecDeque::from([local.owner]));
    for _ in 0..200 {
        step(&mut l, &mut w, &[]);
    }
    assert!(!drops(&l).is_empty());
    assert_eq!(step(&mut l, &mut w, &[observer(local.owner)]), Block::Vault);
    let mut guest = player(7);
    assert_eq!(step(&mut l, &mut w, &[observer(guest.owner)]), active);
    local.pack.items.belt[0] = Some(key);
    guest.pack.items.belt[0] = Some(key);
    l.act(&mut w, &mut local, aim(), false, Some(Command::Use));
    assert_eq!(local.pack.items.belt[0], Some(key));
    l.act(&mut w, &mut guest, aim(), false, Some(Command::Use));
    assert!(guest.pack.items.belt[0].is_none());
    assert_eq!(
        l.relics.claims[&P],
        VecDeque::from([local.owner, guest.owner])
    );
}

#[test]
fn older_vault_claims_keep_their_order_when_the_local_slot_already_has_a_number() {
    let mut l = Life::default();
    let other = [10, 116, 8];
    l.relics.claims.insert(P, VecDeque::from([7, 0, 9]));
    l.relics
        .claims
        .insert(other, VecDeque::from([7, 0, 9, 717]));
    let mut l: Life = serde_json::from_slice(&serde_json::to_vec(&l).unwrap()).unwrap();
    l.restore_local_records(0);
    assert_eq!(l.relics.claims[&P], VecDeque::from([7, 0, 9]));
    for _ in 0..2 {
        l.restore_local_records(717);
        assert_eq!(l.relics.claims[&P], VecDeque::from([7, 717, 9]));
        assert_eq!(l.relics.claims[&other], VecDeque::from([7, 9, 717]));
    }
}

#[test]
fn relic_vault_forgets_only_the_oldest_claim_and_cannot_pay_twice() {
    let (mut l, mut w) = (Life::default(), World::new(64));
    l.change(&mut w, P, Block::Vault);
    for owner in 1..=129 {
        let mut a = player(owner);
        assert_eq!(
            step(&mut l, &mut w, &[observer(owner)]),
            Block::vault(0, false, 1)
        );
        a.pack.items.belt[0] = Some(Stack::one(675));
        l.act(&mut w, &mut a, aim(), false, Some(Command::Use));
        assert!(a.pack.items.belt[0].is_none());
        for _ in 0..145 {
            step(&mut l, &mut w, &[]);
        }
        assert_eq!(at(&mut w, P), Block::Vault);
        l.entities.clear();
    }
    assert_eq!(l.relics.claims[&P].len(), 128);
    assert_eq!(step(&mut l, &mut w, &[observer(2)]), Block::Vault);
    assert_eq!(
        step(&mut l, &mut w, &[observer(1)]),
        Block::vault(0, false, 1)
    );
}

#[test]
fn relic_actual_mining_retires_only_the_destroyed_device() {
    let (mut l, mut w, mut a) = (Life::default(), World::new(64), player(12));
    for block in [
        Block::TrialZombieSpawner.trial_pose(false, 1),
        Block::Vault,
        Block::WetHeavyCore,
    ] {
        l.change(&mut w, P, block);
        step(&mut l, &mut w, &[observer(a.owner)]);
        for _ in 0..if block.launch_id() == 4317 { 300 } else { 1501 } {
            l.act(&mut w, &mut a, aim(), true, None);
        }
        // Release the held button between independent breaks. Otherwise
        // the next stroke includes the standard repeat delay.
        l.act(&mut w, &mut a, aim(), false, None);
        assert!(l.relics.empty(), "{block:?} at {:?}", at(&mut w, P));
        if block.launch_id() == 4317 {
            assert_eq!(at(&mut w, P), Block::Water);
            assert_eq!(drops(&l), [Stack::one(4317)]);
        } else {
            assert_eq!(at(&mut w, P), Block::Air);
            assert!(drops(&l).is_empty());
        }
    }
}

#[test]
fn relic_trial_retries_after_its_interval_and_honors_peaceful() {
    let (mut l, mut w) = (Life::default(), World::new(64));
    let waiting = Block::TrialZombieSpawner.as_trial_spawner().unwrap();
    l.change(&mut w, P, waiting);
    l.rules.difficulty = Difficulty::Peaceful;
    assert_eq!(step(&mut l, &mut w, &[observer(1)]), waiting);
    l.rules.difficulty = Difficulty::Normal;
    step(&mut l, &mut w, &[observer(1)]);
    for b in [Block::Stone, Block::Air] {
        for x in 4..=12 {
            for z in 4..=12 {
                for y in 115..=117 {
                    if [x, y, z] != P {
                        w.set(x, y, z, b);
                    }
                }
            }
        }
        for _ in 0..19 {
            step(&mut l, &mut w, &[]);
        }
        assert!(l.entities.is_empty());
        step(&mut l, &mut w, &[]);
        assert_eq!(l.entities.len(), usize::from(b == Block::Air));
    }
}
