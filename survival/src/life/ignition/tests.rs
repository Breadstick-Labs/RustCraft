use super::*;
use crate::{CraftGrid, Inventory, creative, progress::Mode};

const TARGET: Cell = [5, 116, 4];
const ABOVE: Cell = [5, 117, 4];
const USE: Aim = Aim {
    feet: [5.5, 116., 6.5],
    direction: [0., 0., -1.],
    slot: 0,
    hit: None,
    can_place: false,
};
const TOP: Aim = Aim {
    hit: Some((TARGET, ABOVE)),
    can_place: true,
    ..USE
};

fn setup() -> (Life, World, Explorer) {
    let mut life = Life {
        time: 40,
        ..Default::default()
    };
    life.set_world_time(15_000);
    life.rules.spawn_animals = false;
    life.rules.spawn_monsters = false;
    let mut world = World::new(73);
    world.install(
        rustcraft_voxel::ChunkPos { x: 0, z: 0 },
        rustcraft_voxel::Column::empty_for(world.generator()),
    );
    for x in 0..16 {
        for z in 0..16 {
            world.set(x, 115, z, Block::Stone);
        }
    }
    (life, world, Explorer::default())
}

fn charges(count: u8) -> Stack {
    Stack {
        count,
        ..Stack::one(385)
    }
}

#[test]
fn fire_charges_craft_in_either_grid_and_reject_malformed_stacks() {
    let full = charges(64);
    assert_eq!(creative::stack(1679), Some(full));
    assert_eq!(creative::key(1679), Some("fire_charge"));
    assert_eq!(creative::search("fire charge").next().unwrap().1, full);
    assert!(full.valid_for_transfer() && full.requires_block_palette());
    assert_eq!(
        serde_json::from_slice::<Stack>(&serde_json::to_vec(&full).unwrap()).unwrap(),
        full
    );
    for bad in [charges(0), charges(65), Stack { meta: 1, ..full }] {
        assert!(!bad.valid_for_transfer());
        assert!(serde_json::from_slice::<Stack>(&serde_json::to_vec(&bad).unwrap()).is_err());
    }
    for (table, slots) in [(false, [4, 0, 3]), (true, [0, 7, 8])] {
        for meta in [0, 1, 2] {
            let mut grid = CraftGrid::default();
            let [coal, powder, blaze] = slots;
            grid.slots[coal] = Some(Stack {
                meta,
                ..Stack::one(263)
            });
            grid.slots[powder] = Some(Stack::one(289));
            assert_eq!(grid.result(table), None);
            grid.slots[blaze] = Some(Stack::one(377));
            if meta == 2 {
                assert_eq!(grid.result(table), None);
                continue;
            }
            let mut inv = Inventory::default();
            assert_eq!(grid.collect(table, &mut inv), Some(charges(3)));
            assert!(grid.slots.iter().all(Option::is_none));
            assert!(inv.belt.contains(&Some(charges(3))));
        }
    }
}

fn creeper(life: &mut Life) -> u64 {
    life.entity([5.5, 116., 4.5], Body::Creature(Creature::Creeper), 20);
    life.entities[0].id
}

#[test]
fn tnt_waits_for_a_real_kill_and_credits_the_igniter_once_after_reload() {
    use crate::progress::Goal;
    for source in [None, Some((259, 0)), Some((385, 8)), Some((385, 9))] {
        let (mut life, mut world, mut actor) = setup();
        assert!(life.change(&mut world, TARGET, Block::Tnt));
        if let Some((item, owner)) = source {
            actor.owner = owner;
            actor.pack.items.belt[0] = Some(Stack::one(item));
            let used = life.act(&mut world, &mut actor, TOP, false, Some(Command::Use));
            assert_eq!(used.changed, Some(TARGET));
        } else {
            assert!(life.machines.prime(&mut world, TARGET, life.time));
        }
        assert!(!actor.journal.has(Goal::Adventure));
        assert!(life.machines.primed(life.time).eq([(TARGET, 80)]));
        let mut life: Life = serde_json::from_slice(&serde_json::to_vec(&life).unwrap()).unwrap();
        if actor.owner == 0 {
            actor.owner = 71;
            life.assign_solo_owner(actor.owner);
        }
        let mut earlier = Explorer {
            owner: 90,
            ..Explorer::default()
        };
        life.time += 78;
        life.entity([5.5, 116., 4.5], Body::Creature(Creature::Zombie), 1);
        let id = life.next_id;
        life.recent_hits
            .credit(id, life.time, earlier.owner, true, false);
        life.tick(&mut world, &[USE.feet]);
        assert!(life.blasts().is_empty());
        life.deliver_progress(&mut actor);
        assert!(!actor.journal.has(Goal::Enemy));
        // Only 9 has left by the time the fuse runs out. The source for
        // the next blast is resolved independently of the saved primer.
        life.set_combat_roster([71, 8, earlier.owner].into_iter());
        let credited = source.map(|_| actor.owner).filter(|&id| id != 9);
        life.tick(&mut world, &[USE.feet]);
        assert_eq!(life.blasts().len(), 1);
        assert_eq!(life.blasts()[0].player, credited);
        assert!(!life.entities.iter().any(|e| e.id == id && e.health != 0));
        for (a, wins) in [
            (&mut actor, credited.is_some()),
            (&mut earlier, credited.is_none()),
        ] {
            life.deliver_progress(a);
            assert_eq!(a.journal.has(Goal::Adventure), wins, "{source:?}");
            assert_eq!(a.journal.has(Goal::Enemy), wins, "{source:?}");
            assert!(!a.journal.has(Goal::ShootArrow));
        }
        assert!(!life.has_pending_progress());
    }
}

#[test]
fn repeated_creeper_use_spends_each_time_without_restarting_or_claiming_a_kill() {
    for (held, slot) in [(Stack::one(259), 0), (charges(2), 8)] {
        for mode in [Mode::Survival, Mode::Creative] {
            let (mut life, mut w, mut a) = setup();
            let id = creeper(&mut life);
            let aim = Aim { slot, ..USE };
            a.mode = mode;
            a.pack.items.belt[slot] = Some(held);
            a.pack.items.belt[8 - slot] = Some(Stack::one(289));
            for n in 0..30 {
                if n == 0 || n == 10 {
                    assert_eq!(life.animal_target(&mut w, aim, None), Some(0));
                    life.act(&mut w, &mut a, aim, false, Some(Command::Use));
                    let spent = if n == 0 { 1 } else { 2 };
                    let expected = if mode == Mode::Creative {
                        Some(held)
                    } else if held.id == 259 {
                        Some(Stack {
                            meta: spent,
                            ..held
                        })
                    } else {
                        (n == 0).then_some(charges(1))
                    };
                    assert_eq!(a.pack.items.belt[slot], expected, "{held:?} {mode:?} {n}");
                    cue(
                        &a,
                        life.time,
                        if held.id == 259 {
                            ActionSound::FlintAndSteel
                        } else {
                            ActionSound::FireCharge
                        },
                    );
                    assert_eq!(a.journal.used[&held.id], spent as u32);
                    assert_eq!(a.pack.items.belt[8 - slot], Some(Stack::one(289)));
                    assert!(life.charge(id).ignited);
                    assert!(life.recent_hits.is_empty());
                    assert_eq!(life.entities[0].health, 20);
                }
                if n == 14 {
                    life = serde_json::from_slice(&serde_json::to_vec(&life).unwrap()).unwrap();
                }
                life.tick(&mut w, &[[14.5, 116., 14.5]]);
                if n < 29 {
                    let e = life
                        .visible(USE.feet)
                        .into_iter()
                        .find(|e| e.id == id)
                        .unwrap();
                    assert_eq!(e.mob_signal(), MobSignal::Fuse(n + 1));
                }
            }
            assert!(!life.entities.iter().any(|e| e.id == id));
            assert!(life.charge(id).fuse_ticks == 0);
            assert_eq!(a.journal.kills, 0);
        }
    }
}

#[test]
fn peaceful_removes_a_manually_lit_creeper_before_any_blast() {
    let (mut life, mut w, mut a) = setup();
    life.rules.difficulty = Difficulty::Peaceful;
    let id = creeper(&mut life);
    a.pack.items.belt[0] = Some(charges(1));
    life.act(&mut w, &mut a, USE, false, Some(Command::Use));
    assert_eq!(a.pack.items.belt[0], None);
    assert!(life.charge(id).ignited);
    life.tick(&mut w, &[USE.feet]);
    assert!(!life.entities.iter().any(|e| e.id == id));
    assert_eq!(w.get(5, 115, 4), Block::Stone);
    assert!(life.recent_hits.is_empty());
}

#[test]
fn unsupported_side_of_stone_is_not_a_fire_site_but_dry_wood_is() {
    for (block, burns) in [(Block::Stone, false), (Block::Log, true)] {
        for hand in [Stack::one(259), charges(1)] {
            let (mut life, mut w, mut a) = setup();
            let near = [5, 117, 5];
            let side = Aim {
                hit: Some((ABOVE, near)),
                ..TOP
            };
            w.set(5, 117, 4, block);
            a.pack.items.belt[0] = Some(hand);
            let changed = life
                .act(&mut w, &mut a, side, false, Some(Command::Use))
                .changed;
            assert_eq!(changed, burns.then_some(near));
            if hand.id == 259 {
                assert_eq!(a.pack.items.belt[0].unwrap().damage(), u16::from(burns));
            } else {
                assert_eq!(a.pack.items.belt[0], (!burns).then_some(hand));
            }
            assert_eq!(
                at(&mut w, near),
                if burns { Block::Fire } else { Block::Air }
            );
        }
    }
}

fn cue(a: &Explorer, now: u64, sound: ActionSound) {
    assert!(a.interaction.sounded_use(now));
    assert!(!a.interaction.sounded_use(now + 1));
    let gesture = a.interaction.gesture(now);
    assert_eq!(gesture.audible(now - 1, now, 8.), Some((sound, 0.5)));
    assert_eq!(gesture.audible(now - 1, now, 16.), None);
    assert_eq!(gesture.audible(now, now, 0.), None);
}

#[test]
fn charge_lights_supported_blocks_once_and_leaves_a_blocked_hand_untouched() {
    let cluster = Block::Candle.with_candles(4, false, false).unwrap();
    for (start, end) in [
        (Block::Stone, Some(Block::Stone)),
        (Block::Tnt, Some(Block::Air)),
        (cluster, cluster.ignite_candle()),
        (Block::CandleCake, Block::candle_cake(4200, true)),
        (
            Block::Campfire.with_campfire_lit(false),
            Some(Block::Campfire),
        ),
        (
            Block::SoulCampfire.with_campfire_lit(false),
            Some(Block::SoulCampfire),
        ),
        (Block::Campfire.with_waterlogged(true), None),
        (cluster.with_waterlogged(true), None),
        (cluster.ignite_candle().unwrap(), None),
    ] {
        for mode in [Mode::Survival, Mode::Creative] {
            let (mut life, mut w, mut a) = setup();
            w.set(5, 116, 4, start);
            a.mode = mode;
            a.pack.items.belt[0] = Some(charges(2));
            let changed = life
                .act(&mut w, &mut a, TOP, false, Some(Command::Use))
                .changed;
            let fire = start == Block::Stone;
            assert_eq!(
                changed,
                end.map(|_| if fire { ABOVE } else { TARGET }),
                "{start:?}"
            );
            assert_eq!(at(&mut w, TARGET), end.unwrap_or(start));
            assert_eq!(
                at(&mut w, ABOVE),
                if fire { Block::Fire } else { Block::Air }
            );
            let cost = u8::from(end.is_some() && mode == Mode::Survival);
            assert_eq!(a.pack.items.belt[0], Some(charges(2 - cost)));
            if end.is_some() {
                assert_eq!(a.journal.used[&385], 1);
                cue(&a, life.time, ActionSound::FireCharge);
            } else {
                assert!(a.journal.used.is_empty());
                assert_eq!(a.interaction.last_sound, None);
            }
        }
    }
}

#[test]
fn fire_charge_ignites_a_complete_gate_instead_of_placing_fire() {
    let (mut life, mut w, mut a) = setup();
    let origin = rustcraft_voxel::portals::build_gate(&mut w, TARGET);
    for [x, y, z] in rustcraft_voxel::portals::active_field(&mut w, origin).unwrap() {
        w.set(x, y, z, Block::Air);
    }
    let aim = Aim {
        hit: Some(([5, 115, 4], TARGET)),
        ..TOP
    };
    a.pack.items.belt[0] = Some(charges(1));
    assert_eq!(
        life.act(&mut w, &mut a, aim, false, Some(Command::Use))
            .changed,
        Some(origin)
    );
    assert!(rustcraft_voxel::portals::active_field(&mut w, origin).is_some());
    assert!(life.gates.contains(&origin));
    assert_eq!(a.pack.items.belt[0], None);
}

#[test]
fn only_a_sulfur_cube_carrying_unprimed_tnt_takes_a_charge() {
    for carried in [46, 1] {
        let (mut life, _, mut a) = setup();
        life.entity([5.5, 116., 4.5], Body::Creature(Creature::SulfurCube), 8);
        let id = life.entities[0].id;
        assert!(life.give_block(0, Stack::one(carried)));
        a.pack.items.belt[0] = Some(charges(2));
        for _ in 0..2 {
            assert!(life.pet_use(&mut a, 0, 0, 385));
        }
        assert_eq!(
            life.families.primer.get(&id).copied(),
            (carried == 46).then_some(120)
        );
        assert_eq!(
            a.pack.items.belt[0],
            Some(charges(if carried == 46 { 1 } else { 2 }))
        );
    }
}

#[test]
fn invalid_and_obstructed_uses_make_no_sound_and_grant_no_credit() {
    for bad in [
        charges(0),
        charges(65),
        Stack {
            meta: 1,
            ..charges(1)
        },
        Stack::one(263),
    ] {
        let (mut life, mut w, mut a) = setup();
        let id = creeper(&mut life);
        a.pack.items.belt[0] = Some(bad);
        life.act(&mut w, &mut a, USE, false, Some(Command::Use));
        assert!(!life.charge(id).ignited);
        life.entities.clear();
        w.set(5, 116, 4, Block::Tnt);
        assert_eq!(
            life.act(&mut w, &mut a, TOP, false, Some(Command::Use))
                .changed,
            None
        );
        assert_eq!(at(&mut w, TARGET), Block::Tnt);
        assert_eq!(a.pack.items.belt[0], Some(bad));
        assert_eq!(a.interaction.last_sound, None);
    }
    let (mut life, mut w, mut a) = setup();
    let id = creeper(&mut life);
    w.set(5, 117, 5, Block::Stone);
    let obstructed = Aim {
        hit: Some(([5, 117, 5], [5, 117, 6])),
        ..USE
    };
    a.pack.items.belt[0] = Some(charges(1));
    life.act(&mut w, &mut a, obstructed, false, Some(Command::Use));
    assert!(!life.charge(id).ignited);
    assert_eq!(a.pack.items.belt[0], Some(charges(1)));
    assert!(life.recent_hits.is_empty());
    assert_eq!(a.interaction.last_sound, None);
}

mod dispenser;
mod impacts;
