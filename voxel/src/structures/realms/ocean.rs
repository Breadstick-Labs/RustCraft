use super::{Block::*, Brush};

pub(super) fn monument(b: &mut Brush) {
    // The footprint, garden rolls and flooded passages are shared with older saves.
    let trials = b.trials();
    let pier = if trials {
        PrismarineBricks
    } else {
        PolishedTuff
    };
    let stone = if trials { Prismarine } else { PolishedTuff };
    let brick = if trials { PrismarineBricks } else { TuffBricks };
    let wall = if trials { Prismarine } else { WarpedPlanks };
    let post = if trials { DarkPrismarine } else { WarpedStem };
    let lintel = if trials { DarkPrismarine } else { WarpedHyphae };
    let light = if trials { SeaLantern } else { Glowstone };

    // Each flooded hall has both a direct route and a way around the core.
    // Piers support the floor across sloping seabeds.
    for x in [-12, -6, 0, 6, 12] {
        for z in [-10, -5, 0, 5, 10] {
            b.fill([x - 1, -6, z - 1], [x + 1, -1, z + 1], pier);
        }
    }
    b.fill([-13, 0, -11], [13, 0, 11], brick);
    b.fill([-13, 1, -11], [13, 4, 11], wall);
    b.fill([-12, 1, -10], [12, 4, 10], Water);
    b.fill([-13, 5, -11], [13, 5, 11], stone);
    for s in [-1, 1] {
        let x = 9 * s;
        // Split the wings into a colonnade and two pools. Each side can
        // independently have a hanging sponge garden.
        b.fill([6 * s, 1, -10], [6 * s, 4, 10], brick);
        b.fill([6 * s, 1, -8], [6 * s, 3, -6], Water);
        b.fill([6 * s, 1, 6], [6 * s, 3, 8], Water);
        b.fill([x - 2, 1, 0], [x + 2, 4, 0], brick);
        b.fill([x, 1, -2], [x, 3, 2], Water);
        for z in [-6, 6] {
            b.fill([x - 3, 6, z - 3], [x + 3, 6, z + 3], wall);
            b.fill([x - 2, 7, z - 2], [x + 2, 7, z + 2], brick);
            b.fill([x - 1, 8, z - 1], [x + 1, 8, z + 1], wall);
            b.set(x, 9, z, light);
            b.set(x, 5, z, light);
            for d in [-1, 1] {
                b.fill([x + 2 * d, 1, z], [x + 2 * d, 4, z], stone);
                b.set(x + 2 * d, 3, z, light);
            }
        }
        if b.variant() & (if s < 0 { 1 } else { 2 }) != 0 {
            for dz in 0..3 {
                b.fill([x - 1, 4, 4 + dz], [x + 1, 4, 4 + dz], Sponge);
                b.set(x + dz - 1, 3, 6 - dz, Sponge);
            }
        }
        for z in [-9, -3, 3, 9] {
            b.fill([s * 14, 0, z], [s * 14, 4, z], brick);
            b.set(s * 14, 5, z, light);
            b.fill([z, 0, s * 12], [z, 4, s * 12], brick);
            b.set(z, 5, s * 12, light);
        }
        b.fill([-5, 1, 5 * s], [5, 4, 5 * s], wall);
        b.fill([-1, 1, 5 * s], [1, 3, 5 * s], Water);
        b.fill([5 * s, 1, -4], [5 * s, 4, 4], wall);
        b.fill([3 * s, 0, -14], [3 * s, 1, -12], stone);
        b.fill([3 * s, 2, -13], [3 * s, 4, -13], post);
        b.set(3 * s, 5, -13, light);
    }
    // A raised crown chamber can be entered from the gold room below.
    b.fill([-5, 6, -5], [5, 8, 5], brick);
    b.fill([-4, 6, -4], [4, 8, 4], Water);
    b.fill([-1, 5, -3], [1, 5, -2], Water);
    b.fill([-5, 9, -5], [5, 9, 5], wall);
    b.fill([-3, 10, -3], [3, 10, 3], stone);
    b.fill([-1, 11, -1], [1, 11, 1], wall);
    for x in [-3, 3] {
        for z in [-3, 3] {
            b.fill([x, 1, z], [x, 4, z], post);
            b.set(x, 4, z, light);
            b.set(x, 9, z, light);
            b.set(x, 11, z, light);
        }
    }
    // Enclose the treasure above its old plinth, leaving a flooded lane
    // along either side and a clear ascent to the crown in front.
    if trials {
        b.fill([-1, 1, 0], [2, 4, 3], DarkPrismarine);
    } else {
        b.fill([-1, 1, 0], [2, 1, 3], PolishedTuff);
    }
    b.fill([0, 2, 1], [1, 3, 2], GoldBlock);
    b.fill([-2, 0, -14], [2, 0, -11], wall);
    b.fill([-2, 1, -14], [2, 4, -11], Water);
    b.fill([-2, 5, -13], [2, 5, -12], lintel);
    b.interior(0, 2, -3);
    b.focus(0, 2, if trials { 0 } else { 1 });
}

pub(super) fn ruins(b: &mut Brush, warm: bool) {
    let (brick, trim, tile, crown) = if warm {
        (Sandstone, CutSandstone, SmoothSandstone, ChiseledSandstone)
    } else {
        (
            StoneBricks,
            MossyStoneBricks,
            CrackedStoneBricks,
            ChiseledStoneBricks,
        )
    };
    b.fill([-5, -3, -5], [5, 0, 5], brick);
    b.fill([-4, 1, -4], [4, 5, 4], Water);
    b.fill([-2, 0, -2], [2, 0, 2], tile);
    for s in [-1, 1] {
        b.fill([5 * s, 1, -5], [5 * s, 1, 5], trim);
        b.fill([-5, 1, 5 * s], [5, 1, 5 * s], trim);
        for z in [-4, 0, 4] {
            let x = s * 4;
            let y = 2 + (b.variant().rotate_left((z + 8 + x) as u32) % 3) as i32;
            b.fill([x, 1, z], [x, y, z], brick);
            b.set(x, y + 1, z, crown);
        }
        // Fragments of neighboring dwellings.
        let x = 8 * s;
        b.fill([x - 1, -3, 6 * s - 1], [x + 1, 0, 6 * s + 1], trim);
        b.fill([x, 1, 6 * s], [x, 3, 6 * s], brick);
        b.set(x, 4, 6 * s, crown);
        b.set(x + s, 1, 6 * s, WetDeadBrainCoral);
    }
    b.fill([-1, 1, -5], [1, 3, -5], Water);
    b.fill([-2, 1, 3], [2, 3, 3], trim);
    b.fill([-1, 1, 3], [1, 3, 3], Water);
    b.fill([-2, 4, 3], [2, 4, 3], tile);
    if warm {
        b.fill([-2, 1, -4], [-2, 4, -4], CutSandstone);
        b.fill([2, 1, -4], [2, 4, -4], CutSandstone);
        b.fill([-3, 5, -4], [3, 5, -4], SmoothSandstone);
        b.set(0, 6, -4, ChiseledSandstone);
        b.fill([-1, 0, -1], [1, 0, 1], Sand);
        b.set(2, 1, 2, WetTubeCoralFan);
        b.set(-3, 1, -1, WetHornCoral);
        b.focus(0, 6, -4);
    } else {
        b.fill([-2, 4, 3], [-2, 5, 3], StoneBricks);
        b.fill([2, 4, 3], [2, 5, 3], StoneBricks);
        b.fill([-1, 4, 3], [1, 4, 3], Water);
        b.fill([-2, 6, 3], [2, 6, 3], MossyStoneBricks);
        b.fill([0, 4, 3], [0, 5, 3], WeatheredCopper);
        b.set(0, 3, 3, Glowstone);
        b.fill([-1, 0, -1], [1, 0, 1], Gravel);
        b.set(-3, 1, -1, WetDeadTubeCoralFan);
        b.focus(0, 4, 3);
    }
    b.chest(-2, 1, 2);
    b.interior(0, 2, 0);
}

pub(super) fn wreck(b: &mut Brush) {
    let trim = if b.variant() & 1 == 0 {
        SprucePlanks
    } else {
        MangrovePlanks
    };
    let torn_bow = b.variant() & 2 != 0;
    // Narrow keel and two progressively wider strakes. Break off the bow
    // on some wrecks and leave the flooded hold open to the sea.
    for z in (if torn_bow { -4i32 } else { -11i32 })..=9 {
        let width = (z + 12).min(4).min(12 - z);
        let beam = (width - 1).max(1);
        b.fill([-width, -3, z], [width, 0, z], Water);
        b.fill([-width, 1, z], [width, 4, z], Air);
        b.fill([-beam, -4, z], [beam, -4, z], DarkOakPlanks);
        for s in [-1, 1] {
            b.set(s * beam, -3, z, trim);
            b.fill([s * width, -2, z], [s * width, 1, z], DarkOakPlanks);
            if z % 3 == 0 {
                b.fill([s * width, -2, z], [s * width, 1, z], SpruceLog);
            }
        }
        if z >= 2 || z <= -5 {
            b.fill([1 - width, 0, z], [width - 1, 0, z], trim);
        } else {
            for x in [1 - width, 2 - width, width - 1] {
                b.set(x, 0, z, trim);
            }
        }
    }
    if !torn_bow {
        b.chest(1, -3, -7);
        b.fill([-1, 1, -11], [1, 2, -11], SpruceLog);
        b.set(0, 3, -11, Fence);
    }
    b.fill([-3, -3, 9], [3, 0, 9], DarkOakPlanks);
    b.fill([-3, 1, 4], [3, 4, 9], trim);
    b.fill([-2, 1, 5], [2, 3, 8], Air);
    b.fill([-1, 1, 4], [0, 3, 4], Air);
    b.fill([-2, 2, 9], [2, 2, 9], GlassPane);
    b.fill([-3, 2, 6], [-3, 2, 7], GlassPane);
    b.fill([3, 2, 6], [3, 2, 7], GlassPane);
    b.fill([-3, 4, 4], [3, 4, 9], DarkOakSlab);
    b.set(0, 3, 8, Glowstone);
    b.chest(1, 1, 8);
    b.chest(-1, -3, 6);
    b.set(-2, 1, 7, CraftingTable);
    b.set(2, 1, 6, Bookshelf);
    b.fill([0, -3, 1], [0, 10, 1], SpruceLog);
    b.fill([-4, 8, 1], [4, 8, 1], SpruceWood);
    b.fill([1, 10, 1], [3, 10, 1], RedWool);
    for x in -3i32..=3 {
        let bottom = 4 + (b.variant().rotate_left((x + 3) as u32) % 3) as i32;
        b.fill([x, bottom, 0], [x, 8, 0], Wool);
        if x % 3 == 0 {
            b.set(x, 7, 0, RedWool);
        }
    }
    b.fill([-4, -1, -3], [-4, 0, -2], Water);
    b.fill([-4, 1, -3], [-4, 1, -2], Air);
    b.interior(0, 2, 6);
    b.focus(1, 1, 8);
}

pub(super) fn cache(b: &mut Brush) {
    // The sand cap is supported by sandstone until a player digs down.
    let depth = 2 + (b.variant() & 1) as i32;
    b.fill([-1, -depth - 1, -1], [1, -1, 1], Sandstone);
    b.fill([-1, 0, -1], [1, 0, 1], Sand);
    b.chest(0, -depth, 0);
    b.interior(0, -depth + 1, 0);
    b.focus(0, -depth, 0);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        ChunkPos,
        Generator::*,
        World,
        player::Player,
        structures::{Kind::OceanMonument, Site, plan, sites_in, view},
    };

    #[test]
    fn monument_materials_match_generated_columns_in_every_turn() {
        // Accepted starts on the Studio seed covering each garden mask once.
        for (x, z, turn, sponges) in [
            (-20152, -5352, 0, 12),
            (728, 5400, 1, 0),
            (-8872, -264, 2, 12),
            (712, -2360, 3, 24),
        ] {
            let site = sites_in(Trials, view::SEED, ChunkPos::at(x, z))
                .into_iter()
                .find(|s| s.kind == OceanMonument)
                .unwrap();
            assert_eq!(site.variant % 4, turn);
            let p = view::isolated(site);
            let [a, b, c] = p.origin;
            let mut world = World::with_generator(p.seed, Trials);
            let count = |block| p.blocks.iter().filter(|(_, k)| *k == block).count();
            assert_eq!(count(Prismarine), 1580);
            assert_eq!(count(PrismarineBricks), 2428);
            assert_eq!(count(DarkPrismarine), 84);
            assert_eq!(count(SeaLantern), 46);
            assert_eq!(count(WetSponge), sponges);
            assert_eq!(count(GoldBlock), 8);
            assert_eq!(p.blocks.len(), 4146 + sponges);
            for &([dx, dy, dz], block) in p.blocks.iter().rev() {
                assert_eq!(world.get(a + dx, b + dy, c + dz), block);
            }

            let point = |local| {
                let [u, v, w] = Brush::turn_point(local, turn);
                [a + u, b + v, c + w]
            };
            let mut at = |local| {
                let [u, v, w] = point(local);
                world.get(u, v, w)
            };
            assert_eq!(at([12, -6, 10]), PrismarineBricks);
            assert_eq!(at([0, 5, -13]), DarkPrismarine);
            assert_eq!(at([3, 5, -13]), SeaLantern);
            assert_eq!(at([13, 2, 0]), Prismarine);
            assert_eq!(p.focus, Brush::turn_point([0, 2, 0], turn));
            for x in -1..=2 {
                for y in 1..=4 {
                    for z in 0..=3 {
                        let inside =
                            (0..=1).contains(&x) && (2..=3).contains(&y) && (1..=2).contains(&z);
                        assert_eq!(
                            at([x, y, z]),
                            if inside { GoldBlock } else { DarkPrismarine }
                        );
                    }
                }
            }

            // Both lanes join in front and behind, below the opening to the crown.
            for y in [1, 2] {
                for x in -2..=4 {
                    for z in -2..=4 {
                        if x == -2 || x == 4 || z == -2 || z == 4 {
                            assert_eq!(at([x, y, z]), Water);
                        }
                    }
                }
                for z in -14..=-2 {
                    assert_eq!(at([0, y, z]), Water);
                }
            }
            for y in 2..=8 {
                assert_eq!(at([0, y, -2]), Water);
            }
            // Pick through water at normal reach. Remove only the targeted
            // block, then acquire the next target through the flooded hole.
            let mut player = Player::new(p.seed);
            player.yaw = (2. + turn as f32) * std::f32::consts::FRAC_PI_2;
            for x in [0, 1] {
                for y in [2, 3] {
                    let [u, v, w] = point([x, y - 1, -2]);
                    player.relocate([u as f32 + 0.5, v as f32, w as f32 + 0.5]);
                    for z in 0..=2 {
                        let hit = player.target(&mut world).unwrap().cell.to_array();
                        assert_eq!(hit, point([x, y, z]));
                        let [u, v, w] = hit;
                        assert!(world.set(u, v, w, Water));
                    }
                }
            }
        }
    }

    #[test]
    fn earlier_monuments_keep_the_exposed_gold_and_original_materials() {
        let site = plan::legacy_example(OceanMonument);
        for generator in [Landmarks, Natural, Cages, Tall, CopperVeins] {
            let p = view::isolated(Site { generator, ..site });
            let mut world = World::with_generator(p.seed, generator);
            let [a, b, c] = p.origin;
            let sponge = if generator == CopperVeins {
                WetSponge
            } else {
                Sponge
            };
            for (material, count) in [
                (PolishedTuff, 2062),
                (TuffBricks, 1078),
                (WarpedPlanks, 884),
                (WarpedStem, 18),
                (WarpedHyphae, 10),
                (Glowstone, 46),
                (GoldBlock, 8),
                (sponge, 24),
            ] {
                assert_eq!(
                    p.blocks.iter().filter(|(_, k)| *k == material).count(),
                    count
                );
            }
            assert_eq!(p.blocks.len(), 4130);
            for ([x, y, z], block) in p.blocks {
                assert_eq!(world.get(a + x, b + y, c + z), block);
            }
            assert_eq!(world.get(a, b + 2, c), Water);
            let [x, y, z] = p.focus;
            assert_eq!(world.get(a + x, b + y, c + z), GoldBlock);
        }
    }
}
