use super::*;
use crate::{Block, Generator, World, structures::view};

#[test]
fn city_candles_keep_the_center_poses_across_chunk_edges() {
    // The two low bits rotate the start. Each turn visits all three centers.
    for variant in 0..12u64 {
        let site = Site {
            kind: AncientCity,
            generator: Generator::Trials,
            origin: [0, -30, 0],
            variant,
        };
        let turn = variant % 4;
        let choice = variant.rotate_right(2);
        let center = 1 + choice % 3;
        let piece =
            templates::get(&format!("ancient_city/city_center/city_center_{center}")).unwrap();
        let preview = view::isolated(site);
        let mut count = 0;
        piece.visit(choice, turn, |[x, y, z], block| {
            if block.candle().is_some() {
                let p = Brush::turn_point([x - 9, y, z - 20], turn);
                assert!(
                    preview.blocks.contains(&(p, block)),
                    "{center} {turn} {p:?}"
                );
                count += 1;
            }
        });
        assert_eq!(count, if center == 2 { 52 } else { 50 });
    }
}

#[test]
fn reward_pieces_follow_the_room_turn_and_preserve_supplies_and_species() {
    // Expected device cells relative to the root, independent of the socket
    // math. Facing counts clockwise from north. Each first entry is ominous.
    let rooms: [&[([i32; 3], u8)]; 8] = [
        &[([-11, 4, 0], 1)],
        &[([-4, 3, 0], 3)],
        &[([-8, 9, -11], 2), ([-10, 3, -8], 1), ([9, 8, 7], 3)],
        &[
            ([-8, 19, 2], 1),
            ([-5, 3, 4], 0),
            ([5, 3, 4], 0),
            ([0, 18, -5], 2),
        ],
        &[
            ([2, 14, -12], 2),
            ([12, 3, -4], 2),
            ([-6, 8, 0], 1),
            ([-15, 10, -5], 1),
            ([-15, 10, 5], 1),
        ],
        &[([12, 9, 0], 3)],
        &[([2, 8, 14], 0)],
        &[([0, 8, 4], 2)],
    ];
    for (room, expected) in rooms.into_iter().enumerate() {
        for turn in 0..4 {
            let site = Site {
                kind: TrialChambers,
                generator: Generator::Trials,
                origin: [0, -30, 0],
                variant: ((room as u64) << 2) | turn,
            };
            let old = view::isolated(Site {
                generator: Generator::CopperVeins,
                ..site
            });
            let new = view::isolated(site);
            let rotate = |p| Brush::turn_point(p, turn);
            let at = |p| {
                new.blocks
                    .iter()
                    .find(|(pos, _)| *pos == rotate(p))
                    .map_or(Air, |(_, b)| *b)
            };
            assert!(old.blocks.iter().all(|(_, b)| b.vault_state().is_none()));
            assert_eq!(
                new.blocks
                    .iter()
                    .filter(|(_, b)| b.vault_state().is_some())
                    .count(),
                expected.len()
            );
            for (i, &([x, y, z], facing)) in expected.iter().enumerate() {
                let (dx, dz) = [(0, -1), (1, 0), (0, 1), (-1, 0)][facing as usize];
                assert_eq!(
                    at([x, y, z]),
                    Block::vault((facing + turn as u8) % 4, i == 0, 0)
                );
                assert_eq!(at([x + dx, y, z + dz]), Air);
                assert_eq!(at([x + dx, y + 1, z + dz]), Air);
                assert_eq!(at([x, y + 1, z]), Air);
                if i == 0 {
                    // The ominous entrance has three red candles to its local
                    // west and four to its east, one block in front of the vault.
                    assert_eq!(at([x + dx + dz, y, z + dz - dx]), LitThreeRedCandle);
                    assert_eq!(at([x + dx - dz, y, z + dz + dx]), LitFourRedCandle);
                }
            }
            if room == 5 {
                for x in -1..=0 {
                    for z in -1..=1 {
                        assert_eq!(at([x, 1, z]), MagmaBlock, "turn {turn}, x={x}, z={z}");
                    }
                }
            }
            if room == 7 {
                assert_eq!(at([0, 8, 6]), WaxedOxidizedCopperGrate);
            }
            assert_eq!(new.blocks.iter().filter(|(_, b)| b.is_chest()).count(), 4);
            assert_eq!(
                new.blocks
                    .iter()
                    .filter(|(_, b)| b.trial_state().is_some())
                    .count(),
                5
            );
            for (pos, block) in old.blocks {
                if let Some((cage, false, 1)) = block.trial_state() {
                    let p = if room == 5 && cage == TrialBreezeSpawner {
                        rotate([11, 4, 0])
                    } else {
                        pos
                    };
                    assert!(new.blocks.contains(&(p, block)));
                    let [x, y, z] = p;
                    assert!(
                        !new.blocks.iter().any(|(q, _)| *q == [x, y + 1, z]),
                        "reward obstructed in room {room}, turn {turn}, {p:?}"
                    );
                }
            }
        }
    }
}

#[test]
fn accepted_chamber_rewards_match_studio_across_negative_chunk_edges() {
    let origin = [792, -22, -1368];
    let site = crate::structures::sites_in(
        Generator::Trials,
        view::SEED,
        crate::ChunkPos::at(origin[0], origin[2]),
    )
    .into_iter()
    .find(|s| s.kind == TrialChambers && s.origin == origin)
    .unwrap();
    let preview = view::isolated(site);
    let mut world = World::with_generator(view::SEED, Generator::Trials);
    let mut old = World::with_generator(view::SEED, Generator::CopperVeins);
    for (p, b) in [
        ([9, 8, 7], VaultWest),
        ([-8, 9, -11], OminousVaultSouth),
        ([-7, 9, -10], LitThreeRedCandle),
        ([-9, 9, -10], LitFourRedCandle),
        ([-10, 3, -8], VaultEast),
    ] {
        let [x, y, z] = std::array::from_fn(|i| origin[i] + p[i]);
        assert!(preview.blocks.contains(&(p, b)));
        assert_eq!(world.get(x, y, z), b);
        let previous = old.get(x, y, z);
        assert_eq!(previous.vault_state(), None);
        assert_eq!(previous.candle(), None);
    }
}

#[test]
fn fields_pots_rotate_with_the_four_trial_supply_pads() {
    for variant in 0..32_u64 {
        let site = Site {
            kind: TrialChambers,
            generator: Generator::Fields,
            origin: [0, -30, 0],
            variant,
        };
        let turn = variant % 4;
        let room = variant >> 2;
        let chamber = view::isolated(site);
        let older = view::isolated(Site {
            generator: Generator::Watersheds,
            ..site
        });
        assert!(!older.blocks.iter().any(|(_, b)| b.launch_id() == 4328));
        assert_eq!(
            chamber
                .blocks
                .iter()
                .filter(|(_, b)| b.launch_id() == 4328)
                .count(),
            4
        );
        for x in [-6i32, 6] {
            for z in [-4, 4] {
                let (x, z) = if room == 3 && z == 4 {
                    (x / 2, 2)
                } else {
                    (x, z)
                };
                let p = Brush::turn_point([x + x.signum(), 2, z], turn);
                let chest = Brush::turn_point([x, 2, z], turn);
                let outward = if x < 0 { 3 } else { 1 };
                let pot = Block::decorated_pot(((turn + outward) % 4) as u8, false, false);
                assert!(chamber.blocks.contains(&(p, pot)), "{room} {turn} {p:?}");
                assert!(
                    chamber
                        .blocks
                        .iter()
                        .any(|(q, b)| *q == chest && b.is_chest())
                );
                assert!(!older.blocks.iter().any(|(q, _)| *q == p));
            }
        }
    }
}
