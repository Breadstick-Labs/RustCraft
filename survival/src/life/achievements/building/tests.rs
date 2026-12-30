use super::*;
use crate::{
    Stack,
    life::{Aim, Command, Station},
    stonecutting::Target,
    workshop::Kind,
};
use rustcraft_voxel::{Block::*, Generator, player::Player};

const SITE: Cell = [8, 116, 8];
const AIM: Aim = Aim {
    feet: [8.5, 115., 11.5],
    direction: [0., 0., -1.],
    slot: 0,
    hit: Some((SITE, [8, 116, 9])),
    can_place: true,
};

fn use_item(l: &mut Life, world: &mut World, a: &mut Explorer, off: bool, id: u16) {
    let stack = Some(Stack::one(id));
    if off {
        a.gear.offhand = stack;
    } else {
        a.pack.items.belt[0] = stack;
    }
    l.act(world, a, AIM, false, Some(Command::Use));
}

#[test]
fn using_either_hand_on_copper_checks_the_original_finish_and_light() {
    for off in [false, true] {
        for (block, tool, wax, remove, brighten) in [
            (LitCopperBulb, 603, true, false, false),
            (LitWaxedCopperBulb, 603, false, false, false),
            (LitWaxedExposedCopperBulb, 258, false, true, true),
            (WaxedExposedCopperBulb, 258, false, true, false),
            (LitWaxedCopperBulb, 258, false, true, false),
            (LitExposedCopperBulb, 258, false, false, true),
            (ExposedCopperBulb, 258, false, false, false),
            (LitCopperBulb, 258, false, false, false),
        ] {
            let mut w = World::new(5);
            let mut a = Explorer::default();
            w.set(8, 116, 8, block);
            use_item(&mut Life::default(), &mut w, &mut a, off, tool);
            assert_eq!(
                (
                    a.journal.has(Goal::WaxOn),
                    a.journal.has(Goal::WaxOff),
                    a.journal.has(Goal::ScrapeBulb)
                ),
                (wax, remove, brighten),
                "{off} {block:?} {tool}"
            );
        }
    }
}

#[test]
fn sign_ink_requires_a_glow_change_on_the_selected_face() {
    for off in [false, true] {
        let mut l = Life::default();
        let mut w = World::new(21);
        w.set(8, 115, 8, Stone);
        l.change(&mut w, SITE, StandingSign);
        let mut blank = Explorer::default();
        use_item(&mut l, &mut w, &mut blank, off, 602);
        assert!(!blank.journal.has(Goal::GlowSign));
        assert!(!l.furnishings.signs.glowing(&SITE, false));
        l.furnishings.signs.insert(
            SITE,
            [
                "Welcome".into(),
                String::new(),
                String::new(),
                String::new(),
            ],
        );
        for (owner, ink, earns) in [
            (1, 602, true),
            (2, 602, false),
            (3, 601, false),
            (4, 602, true),
        ] {
            let mut a = Explorer {
                owner,
                ..Default::default()
            };
            let previous = l.furnishings.signs.glowing(&SITE, false);
            use_item(&mut l, &mut w, &mut a, off, ink);
            if off {
                // The editor claims an empty main-hand press before the
                // offhand is tried. Only applying the ink counts.
                assert_eq!(a.station, Station::Sign(SITE));
                assert_eq!(a.gear.offhand, Some(Stack::one(ink)));
                assert_eq!(l.furnishings.signs.glowing(&SITE, false), previous);
                assert!(!a.journal.has(Goal::GlowSign));
                for cmd in [Command::Close, Command::SwapHands, Command::Use] {
                    l.act(&mut w, &mut a, AIM, false, Some(cmd));
                }
            }
            assert_eq!(a.journal.has(Goal::GlowSign), earns, "{off} {owner}");
            assert_eq!(l.furnishings.signs.glowing(&SITE, false), ink == 602);
            assert!(!l.furnishings.signs.glowing(&SITE, true));
        }
    }
}

#[test]
fn both_placement_orders_require_the_input_side_of_the_comparator() {
    for [dx, dz] in [[1, 0], [-1, 0], [0, 1], [0, -1]] {
        for dir in [-1, 1] {
            let shelf = Block::chiseled_bookshelf(0, 0);
            let comparator = Block::comparator([dx * dir, 0, dz * dir], false, false);
            let items = [(SITE, shelf), ([8 + dx, 116, 8 + dz], comparator)];
            for order in [[0, 1], [1, 0]] {
                let mut w = World::new(23);
                let mut a = Explorer::default();
                for (i, index) in order.into_iter().enumerate() {
                    let (p, b) = items[index];
                    w.set(p[0], p[1], p[2], b);
                    a.placed_block(&w, p);
                    assert_eq!(a.journal.has(Goal::BookshelfSignal), i == 1 && dir == 1);
                }
            }
        }
    }
}

#[test]
fn the_last_matching_log_or_the_heart_can_complete_an_aligned_pair() {
    for log in [PaleOakLog, PaleOakLogX, Stone] {
        for order in [[0, 1, 2], [0, 2, 1], [2, 1, 0]] {
            let mut w = World::new(17);
            let mut a = Explorer::default();
            for (i, index) in order.into_iter().enumerate() {
                let y = 115 + index;
                w.set(
                    8,
                    y,
                    8,
                    if index == 1 {
                        Block::creaking_heart(1, 0, false)
                    } else {
                        log
                    },
                );
                a.placed_block(&w, [8, y, 8]);
                assert_eq!(a.journal.has(Goal::Heart), i == 2 && log == PaleOakLog);
            }
        }
    }
}

#[test]
fn an_excavation_and_a_sherd_can_arrive_in_either_order() {
    for item_first in [true, false] {
        let mut l = Life::default();
        let mut a = Explorer::default();
        let mut w = World::new(8);
        w.set(8, 115, 8, Stone);
        w.set(8, 116, 8, DesertWellSand);
        if item_first {
            a.received_item(Stack::one(680));
        }
        for t in 1..=96 {
            l.time = t;
            assert!(!a.journal.has(Goal::SalvageSherd));
            use_item(&mut l, &mut w, &mut a, false, 679);
        }
        assert_eq!(a.journal.has(Goal::SalvageSherd), item_first);
        a.received_item(Stack::one(699));
        assert!(a.journal.has(Goal::SalvageSherd));
    }
}

#[test]
fn only_a_paid_smithing_trim_counts() {
    let mut l = Life::default();
    let mut w = World::new(7);
    let mut a = Explorer {
        station: Station::Workshop(SITE, Kind::Smithing),
        ..Default::default()
    };
    for (i, id) in [crate::trim::TIDE, 311, 388].into_iter().enumerate() {
        a.pack.grid.slots[i] = Some(Stack::one(id));
    }
    let offer = a.workshop().unwrap();
    a.pack.cursor = Some(Stack::one(1));
    l.take_workshop(&mut w, &mut a, AIM.feet, offer, Target::Cursor);
    assert!(!a.journal.has(Goal::Trim));
    assert_eq!(a.journal.count(Goal::TrimSet), 0);
    a.pack.cursor = None;
    l.take_workshop(&mut w, &mut a, AIM.feet, offer, Target::Cursor);
    assert!(a.journal.has(Goal::Trim));
    assert_eq!(a.journal.count(Goal::TrimSet), 1);
    assert!(a.pack.cursor.unwrap().trim().is_some());
}

#[test]
fn every_smithing_template_counts_but_only_eight_distinct_patterns_pay_the_challenge() {
    let mut l = Life::default();
    let mut w = World::new(7);
    let mut a = Explorer::default();
    let required = [
        "Rib",
        "Silence",
        "Snout",
        "Spire",
        "Tide",
        "Vex",
        "Ward",
        "Wayfinder",
    ];
    let mut missing = required.to_vec();
    for id in crate::trim::TEMPLATES
        .into_iter()
        .chain([crate::trim::TIDE])
    {
        a.station = Station::Workshop(SITE, Kind::Smithing);
        a.pack.cursor = None;
        for (slot, item) in [id, 311, 388].into_iter().enumerate() {
            a.pack.grid.slots[slot] = Some(Stack::one(item));
        }
        let offer = a.workshop().unwrap();
        l.take_workshop(&mut w, &mut a, AIM.feet, offer, Target::Cursor);
        let name = a.pack.cursor.unwrap().trim().unwrap().pattern();
        assert_eq!(Some(name), crate::trim::pattern(id));
        missing.retain(|&pattern| pattern != name);
        assert!(a.journal.has(Goal::Trim));
        assert_eq!(a.journal.has(Goal::TrimSet), missing.is_empty());
        assert_eq!(
            a.journal.remaining(Goal::TrimSet).collect::<Vec<_>>(),
            missing
        );
        if !missing.is_empty() {
            assert_eq!((a.gear.levels, a.gear.progress), (0, 0));
        }
        a = serde_json::from_slice(&serde_json::to_vec(&a).unwrap()).unwrap();
    }
    let mut reference = Explorer::default();
    reference.gear.gain(150);
    assert_eq!(
        (a.gear.levels, a.gear.progress),
        (reference.gear.levels, reference.gear.progress)
    );
}

#[test]
fn constructing_uses_the_acting_players_current_height_before_the_next_tick() {
    let mut l = Life::default();
    let mut actor = Explorer::default();
    let feet = [8.5, 110., 8.5];
    l.witnesses_at(&[(actor.owner, Some(feet))]);
    for crawling in [true, false] {
        actor.interaction.crawling = crawling;
        // The observed body is still standing. This action supersedes it.
        l.acting_player = Some((actor.owner, feet, actor.body_height()));
        l.constructed(Creature::IronGolem, [8.5, 116., 8.5]);
        l.deliver_progress(&mut actor);
        assert_eq!(actor.journal.has(Goal::SummonGolem), !crawling);
    }
}

#[test]
fn only_a_complete_iron_frame_rewards_present_witnesses() {
    let mut w = World::new(8);
    let mut l = Life::default();
    l.witnesses_at(&[
        (70, Some(AIM.feet)),
        (71, Some([8.5, 115., 15.])),
        (72, None),
    ]);
    for (x, y) in [(7, 115), (8, 115), (9, 115), (8, 114)] {
        w.set(x, y, 8, IronBlock);
    }
    let mut actor = Explorer::default();
    actor.pack.items.belt[0] = Some(Stack::one(4256));
    let aim = Aim {
        hit: Some(([8, 115, 8], SITE)),
        ..AIM
    };
    l.act(&mut w, &mut actor, aim, false, Some(Command::Use));
    assert!(actor.journal.has(Goal::SummonGolem));
    for owner in [70, 71, 72] {
        let mut witness = Explorer {
            owner,
            ..Default::default()
        };
        l.achievements.deliver(&mut witness);
        assert_eq!(witness.journal.has(Goal::SummonGolem), owner == 70);
    }
}

#[test]
fn a_strike_needs_a_living_spared_villager_and_the_player_within_thirty_metres() {
    for (x, safe) in [(8.5, false), (12.5, true), (23.5, true), (24.5, false)] {
        let mut w = World::new(25);
        let mut l = Life::default();
        l.witnesses_at(&[(1, Some([38.5, 116., 8.5])), (2, Some([38.55, 116., 8.5]))]);
        l.entity([x, 116., 8.5], Body::Creature(Creature::Villager), 20);
        l.lightning_witnesses(&mut w, Lightning { at: SITE, tick: 0 });
        for owner in [1, 2] {
            let mut a = Explorer {
                owner,
                ..Default::default()
            };
            l.achievements.deliver(&mut a);
            assert_eq!(a.journal.has(Goal::SafeLightning), safe && owner == 1);
        }
    }
}

#[test]
fn a_sneaking_step_counts_before_sensor_cooldown_and_never_sounds_it() {
    for (block, range, sneak, earns) in [
        (SculkSensor, 8, true, true),
        (SculkSensor, 9, true, false),
        (SculkShrieker, 1, true, false),
        (CalibratedSculkSensor, 16, true, true),
        (SculkSensorActive, 1, true, true),
        (SculkSensor, 2, false, false),
    ] {
        let mut l = Life::default();
        let mut a = Explorer {
            last_position: Some([7.9, 116., 8.5]),
            ..Default::default()
        };
        let mut w = World::new(7);
        w.set(8, 115, 8, Stone);
        w.set(8 + range, 116, 8, block);
        let mut p = Player::new(7);
        p.relocate([8.5, 116., 8.5]);
        p.sneaking = sneak;
        p.step(&mut w, Default::default(), false, 0.05);
        assert!(p.grounded());
        l.tick_avatar(&mut w, &mut a, &mut p, true);
        assert_eq!(
            a.journal.has(Goal::AvoidVibration),
            earns,
            "{block:?} {range} {sneak}"
        );
        if earns {
            assert_eq!(l.machines.sculk_frequency([8 + range, 116, 8]), 0);
        }
    }
}

#[test]
fn quiet_item_use_requires_a_real_start_finish_or_projectile() {
    for (item, released, sneak, earns) in [
        (261, false, true, false), // No arrows.
        (260, false, true, false), // Full hunger.
        (536, false, true, false), // Charging a spear is silent.
        (536, true, true, false),
        (677, false, true, true),
        (677, false, false, false),
        (677, true, true, true),
        (332, false, true, true),
        (332, false, false, false),
        (4, false, true, false),
    ] {
        let mut l = Life::default();
        let mut w = World::new(7);
        let mut a = Explorer::default();
        a.pack.items.belt[0] = Some(Stack::one(item));
        let mut p = Player::new(7);
        p.relocate(AIM.feet);
        let aim = Aim { hit: None, ..AIM };
        w.set(10, 115, 11, SculkSensor);
        if released {
            l.act_from(&mut w, &mut a, aim, false, Some(Command::Use), Some(&p));
            assert!(a.interaction.eating() || a.charging_spear(aim.slot));
            assert!(!a.journal.has(Goal::AvoidVibration));
            l.time += 1;
        }
        p.sneaking = sneak;
        let cmd = if released && item == 536 {
            Command::ReleaseWeapon
        } else if released {
            Command::EndMeal
        } else {
            Command::Use
        };
        l.act_from(&mut w, &mut a, aim, false, Some(cmd), Some(&p));
        assert_eq!(
            a.journal.has(Goal::AvoidVibration),
            earns,
            "{item} {released} {sneak}"
        );
    }
}

#[test]
fn a_quiet_vertical_landing_needs_a_listener_and_an_audible_surface() {
    for (floor, height, sneaking, sensor, earns) in [
        (Stone, 118., true, true, true),
        (Stone, 118., false, true, false),
        (Stone, 118., true, false, false),
        (Stone, 116., true, true, false),
        (BlackWool, 118., true, true, false),
    ] {
        let mut l = Life::default();
        let mut a = Explorer {
            last_height: Some(height),
            ..Default::default()
        };
        let mut w = World::new(7);
        w.set(8, 115, 8, floor);
        if sensor {
            w.set(10, 116, 8, SculkSensor);
        }
        l.tick_survival(
            &mut w,
            &mut a,
            [8.5, 116., 8.5],
            rustcraft_voxel::player::Descent {
                sneaking,
                ..Default::default()
            },
            true,
        );
        assert_eq!(
            a.journal.has(Goal::AvoidVibration),
            earns,
            "{floor:?} {height} {sneaking} {sensor}"
        );
        if earns {
            assert!(l.machines.listens_for_player(&w, [8, 116, 8]));
        }
    }
}

#[test]
fn a_warden_in_earshot_counts_without_a_sensor_even_through_a_wall() {
    for (range, height, health, earns) in [
        (16, 114., 500, true),
        (16, 116., 500, false),
        (5, 116., 500, true),
        (5, 116., 0, false),
    ] {
        let mut l = Life::default();
        let mut a = Explorer {
            last_position: Some([7.9, 116., 8.5]),
            ..Default::default()
        };
        let mut w = World::new(7);
        w.set(8, 115, 8, Stone);
        w.set(10, 116, 8, Wool);
        l.entity(
            [8.5 + range as f32, height, 8.5],
            Body::Creature(Creature::Warden),
            health,
        );
        let mut p = Player::new(7);
        p.relocate([8.5, 116., 8.5]);
        p.sneaking = true;
        p.step(&mut w, Default::default(), false, 0.05);
        l.tick_avatar(&mut w, &mut a, &mut p, true);
        assert_eq!(
            a.journal.has(Goal::AvoidVibration),
            earns,
            "{range} {height} {health}"
        );
    }
}

#[test]
fn starting_a_record_checks_the_jukebox_habitat() {
    use rustcraft_voxel::climate::Habitat;
    let mut w = World::with_generator(29, Generator::Fields);
    let (x, z) = (-48..=48)
        .flat_map(|x| (-48..=48).map(move |z| (x * 64, z * 64)))
        .find(|&(x, z)| w.habitat(x, 116, z) == Habitat::Meadow)
        .unwrap();
    let mut l = Life::default();
    let mut a = Explorer::default();
    w.set(x, 116, z, Jukebox);
    let aim = Aim {
        feet: [x as f32 + 0.5, 115., z as f32 + 3.5],
        hit: Some(([x, 116, z], [x, 116, z + 1])),
        ..AIM
    };
    a.pack.items.belt[0] = Some(Stack::one(2256));
    l.act(&mut w, &mut a, aim, false, Some(Command::Use));
    assert!(a.journal.has(Goal::MeadowMusic));
    let mut other = Explorer {
        owner: 75,
        ..Default::default()
    };
    other.pack.items.belt[0] = Some(Stack::one(2256));
    l.act(&mut w, &mut other, aim, false, Some(Command::Use));
    assert!(!other.journal.has(Goal::MeadowMusic));
}
