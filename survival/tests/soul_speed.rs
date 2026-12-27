use rustcraft_survival::{
    Stack,
    enchant::{FROST_WALKER, SOUL_SPEED},
    life::{Explorer, Station},
    workshop::Kind,
};
use rustcraft_voxel::{Block, World, player::Player};

fn book(soul: u64, frost: u64) -> Stack {
    Stack {
        meta: if soul == 0 {
            frost - 1
        } else {
            256 | soul << 6 | frost << 4
        },
        ..Stack::one(403)
    }
}

#[test]
fn book_ranks_and_all_usable_boot_damage_values_round_trip() {
    for soul in 0..=3 {
        for frost in 0..=2 {
            if soul == 0 && frost == 0 {
                continue;
            }
            let book = book(soul, frost);
            assert!(book.valid_for_transfer(), "{book:?}");
            let spells = book.spells();
            assert_eq!(spells.level(SOUL_SPEED), soul as u8);
            assert_eq!(spells.level(FROST_WALKER), frost as u8);
            let mut written = Stack::one(403);
            written.enchant(spells);
            assert_eq!(written, book);
            for id in [301, 305, 309, 313, 317, 671] {
                let total = Stack::one(id).durability().unwrap().total;
                for damage in 0..total {
                    let mut boots = Stack {
                        meta: u64::from(damage),
                        ..Stack::one(id)
                    };
                    boots.enchant(spells);
                    assert!(boots.valid_for_transfer(), "{boots:?}");
                    assert_eq!(boots.damage(), damage);
                    assert_eq!(boots.spells(), spells);
                    let mut slot = Some(boots);
                    rustcraft_survival::wear_tool(&mut slot, total - damage);
                    assert_eq!(slot, None);
                    if damage == total - 1 {
                        let saved = serde_json::to_value(boots).unwrap();
                        assert_eq!(saved["meta"]["material"], boots.meta);
                        assert_eq!(serde_json::from_value::<Stack>(saved).unwrap(), boots);
                        let broken = Stack {
                            meta: boots.meta + 1,
                            ..boots
                        };
                        assert!(!broken.valid_for_transfer());
                        assert!(
                            serde_json::from_value::<Stack>(serde_json::to_value(broken).unwrap())
                                .is_err()
                        );
                    }
                }
            }
        }
    }
}

#[test]
fn feet_change_only_soul_routes_and_cancel_the_sand_penalty() {
    let mut w = World::new(77);
    let mut actor = Explorer::default();
    for (block, y) in [
        (Block::Stone, 116.),
        (Block::SoulSand, 115.875),
        (Block::SoulSoil, 116.),
    ] {
        for z in 0..=9 {
            w.set(8, 115, z, block);
            for h in 116..=119 {
                w.set(8, h, z, Block::Air);
            }
        }
        for soul in 0..=3 {
            let mut boots = Stack::one(309);
            if soul > 0 {
                boots.enchant(book(soul, 0).spells());
            }
            actor.gear.armor[3] = Some(boots);
            let mut player = Player::new(77);
            player.relocate([8.5, y, 8.5]);
            player.yaw = 0.;
            for _ in 0..60 {
                actor.move_player(&mut w, &mut player, [0., 1.], false, false, false);
            }
            let factor = match (block, soul) {
                (Block::SoulSand, 0) => 0.5,
                (Block::Stone, _) | (_, 0) => 1.,
                _ => 1.3 + 0.105 * soul as f32,
            };
            let distance = 8.5 - player.feet[2];
            assert!(
                (distance - 4.317 * factor).abs() < 0.001,
                "{block:?} {soul} {distance}"
            );
        }
    }
}

#[test]
fn invalid_tags_do_not_reinterpret_broken_gear_or_old_books() {
    for meta in [2, 256, 272, 288, 304, 368, 512, 768, 1 << 16] {
        assert!(
            !Stack {
                meta,
                ..Stack::one(403)
            }
            .valid_for_transfer(),
            "book {meta}"
        );
    }
    for id in [301, 305, 309, 313, 317, 671] {
        for tag in [11_u64, 13, 14, 15] {
            assert!(
                !Stack {
                    meta: tag << 9,
                    ..Stack::one(id)
                }
                .valid_for_transfer()
            );
        }
        for (tag, frost) in [(0_u64, 0), (10, 1), (12, 2)] {
            let old = Stack {
                meta: (tag << 9) + 1,
                ..Stack::one(id)
            };
            assert!(old.valid_for_transfer());
            assert_eq!(
                (
                    old.damage(),
                    old.frost_walker_boots(),
                    old.soul_speed_boots()
                ),
                (1, frost, 0)
            );
            let mut current = old;
            current.enchant(old.spells());
            assert_eq!(current, old);
        }
    }
    for id in [261, 533, 539, 276, 312, 346] {
        let mut other = Stack::one(id);
        other.enchant(book(3, 2).spells());
        assert_eq!(other, Stack::one(id));
    }
}

#[test]
fn anvils_grindstones_and_upgrades_keep_wear_separate_from_the_two_ranks() {
    let mut actor = Explorer::default();
    let mut offer = |kind, items: &[Stack]| {
        actor.station = Station::Workshop([0; 3], kind);
        actor.pack.grid.slots.fill(None);
        for (s, i) in actor.pack.grid.slots.iter_mut().zip(items) {
            *s = Some(*i);
        }
        actor.workshop()
    };
    let mixed = offer(Kind::Anvil, &[book(0, 2), book(2, 0)]).unwrap();
    assert_eq!(mixed.levels, 8);
    assert_eq!(mixed.result.spells(), book(2, 2).spells());
    assert!(offer(Kind::Anvil, &[Stack::one(312), mixed.result]).is_none());
    let diamond = Stack {
        meta: 370,
        ..Stack::one(313)
    };
    let pair = offer(Kind::Anvil, &[diamond, mixed.result]).unwrap();
    assert_eq!(pair.levels, 13);
    assert_eq!(pair.result.damage(), 370);
    let raised = offer(Kind::Anvil, &[pair.result, book(2, 0)])
        .unwrap()
        .result;
    assert_eq!(raised.spells(), book(3, 2).spells());
    assert!(offer(Kind::Anvil, &[raised, book(3, 0)]).is_none());
    let repaired = offer(Kind::Anvil, &[raised, Stack::one(264)])
        .unwrap()
        .result;
    assert!(repaired.damage() < 370);
    assert_eq!(repaired.spells(), raised.spells());
    let upgraded = offer(
        Kind::Smithing,
        &[Stack::one(662), repaired, Stack::one(644)],
    )
    .unwrap()
    .result;
    assert_eq!(
        upgraded,
        Stack {
            id: 671,
            ..repaired
        }
    );
    assert_eq!(
        offer(Kind::Grindstone, &[upgraded]).unwrap().result,
        Stack {
            meta: repaired.damage().into(),
            ..Stack::one(671)
        }
    );
    assert_eq!(
        offer(Kind::Grindstone, &[mixed.result]).unwrap().result,
        Stack::one(340)
    );
}

#[test]
fn landing_resets_a_jump_bonus_even_when_reloaded_in_flight() {
    let mut w = World::new(42);
    for z in -8..=12 {
        w.set(
            8,
            120,
            z,
            if z == 12 {
                Block::SoulSoil
            } else {
                Block::Stone
            },
        );
    }
    let mut actor = Explorer::default();
    let mut boots = Stack::one(309);
    boots.enchant(book(3, 0).spells());
    actor.gear.armor[3] = Some(boots);
    for sprint in [false, true] {
        let mut player = Player::new(42);
        player.relocate([8.5, 121., 12.5]);
        player.yaw = 0.;
        for tick in 0..18 {
            let z = player.feet[2];
            for _ in 0..3 {
                actor.move_player(&mut w, &mut player, [0., 1.], tick == 0, false, sprint);
            }
            if tick == 5 {
                let data = serde_json::to_vec(&player).unwrap();
                player = serde_json::from_slice(&data).unwrap();
            }
            if tick == 6 {
                assert!(!player.grounded());
                assert!(z - player.feet[2] > 0.34);
            }
            if tick == 17 {
                assert!(player.grounded());
                assert!(z - player.feet[2] < 0.30);
                assert!(player.feet[2] < 7.5);
            }
        }
    }
}

#[test]
fn wear_rolls_only_on_a_committed_survival_step_and_respects_unbreaking() {
    use rustcraft_survival::progress::Mode;
    let mut w = World::new(42);
    let mut actor = Explorer::default();
    let mut trials = |surface, walk, creative, unbreaking| {
        actor.mode = if creative {
            Mode::Creative
        } else {
            Mode::Survival
        };
        let mut boots = Stack::one(309);
        boots.enchant(book(3, 0).spells());
        boots.meta |= unbreaking << 58;
        for z in [7, 8] {
            w.set(8, 120, z, surface);
        }
        let mut player = Player::new(42);
        player.relocate([8.5, 121., 8.02]);
        player.yaw = 0.;
        let mut hits = 0;
        for i in 0..5000 {
            actor.gear.armor[3] = Some(boots);
            actor.journal.ticks = i;
            let mut p = player;
            let step = actor.move_player(&mut w, &mut p, [0., walk], false, false, false);
            assert_eq!(actor.gear.armor[3], Some(boots));
            step.apply(&mut actor);
            hits += u32::from(actor.gear.armor[3].unwrap().damage());
        }
        hits
    };
    let plain = trials(Block::SoulSoil, 1., false, 0u64);
    let protected = trials(Block::SoulSoil, 1., false, 3u64);
    assert!((150..250).contains(&plain), "{plain}");
    assert!((plain / 2..plain).contains(&protected), "{protected}");
    assert_eq!(trials(Block::SoulSoil, 0., false, 0), 0);
    assert_eq!(trials(Block::Stone, 1., false, 0), 0);
    assert_eq!(trials(Block::SoulSoil, 1., true, 0), 0);
}
