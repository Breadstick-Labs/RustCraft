use crate::climate::{Biome, Habitat, SEA_LEVEL, field, hash, watershed};
use crate::sites;

mod apiary;
mod bamboo;
mod carver;
mod cave_rock;
mod density;
pub(crate) use density::Caverns;
mod copper;
mod emeralds;
mod garden;
mod lodes;
pub(crate) use garden::lush;
mod basin;
mod reefs;
mod regional;
mod seep;
pub(crate) mod spring;
mod transition;
pub(crate) mod woodlands;
use crate::{Block, ChunkPos, Column, Generator, HEIGHT, WIDTH};

// Correlated fields cross chunk boundaries. Shafts join low tunnels
// to the deep galleries without drilling through the spawn platform.
fn galleries(seed: u64, x: i64, z: i64, cave: i32, tunnel_y: i32) -> impl Fn(i32) -> bool {
    let gallery = field(seed ^ 0x393a, x, z, 52).abs();
    let level = -28 + field(seed ^ 0xb210, x, z, 76) / 39;
    let shaft = field(seed ^ 0x2ca2, x, z, 24).abs();
    move |y| {
        y < 32
            && ((gallery < 190 && (y - level).abs() <= 3 + (190 - gallery) / 49)
                || (shaft < 70 && cave < 145 && (level - 3..=tunnel_y).contains(&y))
                || (cave > 670 && (y + 53 + (level / 6)).abs() < 5))
    }
}

fn lower_tunnel(cave: i32, tunnel_y: i32, y: i32) -> bool {
    cave < 145 && (y - tunnel_y).abs() < 4
}

// Faces touching the deepslate transition in tall worlds are above lava
// and below ravines and upper caves. Replay the same openings across seams.
pub(crate) fn transition_air(seed: u64, x: i64, y: i32, z: i64) -> bool {
    debug_assert!((0..=16).contains(&y));
    let cave = field(seed ^ 110, x, z, 39).abs();
    let tunnel_y = 19 + field(seed ^ 113, x, z, 71) / 49;
    y > 4 && lower_tunnel(cave, tunnel_y, y) || galleries(seed, x, z, cave, tunnel_y)(y)
}

fn ground(
    generator: Generator,
    seed: u64,
    column: &mut Column,
    x: i64,
    z: i64,
    [lx, lz]: [usize; 2],
    openings: &mut cave_rock::Openings,
) -> crate::climate::Surface {
    use Block::*;
    let region = generator.has_watersheds().then(|| watershed(seed, x, z));
    let habitat = region.as_ref().map(|r| r.habitat);
    let s = region
        .as_ref()
        .map_or_else(|| generator.base_surface(seed, x, z), |r| r.surface);
    let caverns = region.as_ref().map(|r| Caverns::sample(seed, x, z, r));
    if let Some(caverns) = &caverns {
        openings.record(lx + 1, lz + 1, caverns);
    }
    let modern = generator.uplands() && x.abs().max(z.abs()) > 16;
    let bluffs = s.biome == Biome::SandstoneBluffs;
    let dry = matches!(s.biome, Biome::Desert | Biome::MushroomShore) || bluffs;
    let mushroom = matches!(s.biome, Biome::MushroomIsland);
    let cold = habitat.map_or_else(
        || {
            matches!(
                s.biome,
                Biome::IcePlains | Biome::FrozenRiver | Biome::HighPeaks
            ) || modern && s.biome == Biome::Taiga
        },
        regional::cold,
    );
    let roof = s.height;
    let legacy = |salt, period| {
        if region.is_none() {
            field(seed ^ salt, x, z, period)
        } else {
            0
        }
    };
    let cave = legacy(110, 39).abs();
    let tunnel_y = 19 + legacy(113, 71) / 49;
    let cave_y = 43 + legacy(114, 52) / 73;
    let ravine = legacy(160, 94).abs();
    let ravine_region = legacy(171, 180) > 428;
    let shore = roof < SEA_LEVEL + 1 && !mushroom;
    let protected = x.abs().max(z.abs()) <= if region.is_some() { 6 } else { 3 };

    let patch = hash(seed ^ 69, x, 0, z);
    let noise = if region.is_some() {
        field(seed ^ 0xdf68, x, z, 11)
    } else {
        0
    };
    let crust = habitat.and_then(|h| regional::crust(h, noise, patch, roof < SEA_LEVEL));
    let bend = if region.is_some() && bluffs {
        field(seed ^ 0xde2a, x, z, 67)
    } else {
        0
    };
    let scree = modern
        && matches!(s.biome, Biome::ExtremeHills | Biome::HighPeaks)
        && field(seed ^ 0x6a31, x, z, 12) > 790 - (roof - 80) * 40;
    let marsh = modern && matches!(s.biome, Biome::Swamp | Biome::MangroveSwamp);
    let floor = generator.min_y();
    let deep = (floor < 0 && region.is_none()).then(|| galleries(seed, x, z, cave, tunnel_y));
    column.fill_vertical(lx, lz, (roof.max(SEA_LEVEL) + 1) as usize, |y| {
        let row = y - floor;
        let floor_cell = if region.is_some() {
            transition::floor(seed, x, row, z)
        } else {
            row == 0 || (row < 4 && (patch >> (row * 2)) & 3 == 0)
        };
        if floor_cell {
            Bedrock
        } else if let Some(fluid) = caverns.as_ref().and_then(|b| b.fill(y)) {
            fluid
        } else if deep.as_ref().is_some_and(|opens| opens(y)) {
            if y <= -54 { Lava } else { Air }
        } else if y < 0 {
            let vein = hash(
                seed ^ 112,
                x.div_euclid(3),
                i64::from(y.div_euclid(2)),
                z.div_euclid(3),
            );
            // Preserve Tall's signed density and cave openings. Only the
            // host material changes below zero in the new generations.
            match vein % 220 {
                0..=12 if region.is_some() => Deepslate,
                0..=1 if generator.has_copper_veins() => DeepslateDiamondOre,
                2..=5 if generator.has_copper_veins() => DeepslateRedstoneOre,
                6..=7 if generator.has_copper_veins() => DeepslateLapisOre,
                8..=9 if generator.has_copper_veins() => DeepslateGoldOre,
                10..=12 if generator.has_copper_veins() => DeepslateIronOre,
                0..=1 => DiamondOre,
                2..=5 => RedstoneOre,
                6..=7 => LapisOre,
                8..=9 => GoldOre,
                10..=12 => IronOre,
                13..=17 => Tuff,
                _ => Deepslate,
            }
        } else if y > roof {
            if cold && y == SEA_LEVEL { Ice } else { Water }
        } else if region.is_none()
            && ((!protected || y < roof - 4)
                && (lower_tunnel(cave, tunnel_y, y)
                    || (cave > 665 && (y - cave_y).abs() < 4)
                    || (ravine_region && ravine < 65 && y > 24 + ravine / 4 && !shore)))
            && y > 4
        {
            if y < 10 && floor == 0 { Lava } else { Air }
        } else if y == roof
            && let Some(material) = crust
        {
            material
        } else if bluffs && region.is_some() && (roof - 26..roof).contains(&y) {
            regional::strata(y, bend)
        } else if y >= roof - 3
            && let Some(grain @ (Sand | Stone | Gravel | Snow | PackedIce)) = crust
        {
            grain
        } else if bluffs && (roof - 14..roof).contains(&y) {
            if (y + 2).rem_euclid(7) == 0 {
                Clay
            } else {
                Sandstone
            }
        } else if scree && y >= roof - 3 {
            if y == roof && cold && roof >= 100 {
                Snow
            } else {
                Stone
            }
        } else if y == roof {
            if s.biome == Biome::MangroveSwamp && !patch.is_multiple_of(7) {
                Mud
            } else if marsh && shore {
                if patch.is_multiple_of(5) { Clay } else { Dirt }
            } else if mushroom {
                Mycelium
            } else if dry || shore {
                Sand
            } else {
                Grass
            }
        } else if y >= roof - 3 {
            if dry || shore { Sand } else { Dirt }
        } else if dry && y >= roof - 6 {
            Sandstone
        } else {
            let vein = hash(
                seed ^ 112,
                x.div_euclid(3),
                i64::from(y.div_euclid(2)),
                z.div_euclid(3),
            );
            match vein % 220 {
                26..=29 => Gravel,
                30..=34 => Dirt,
                _ if region.is_some() => {
                    transition::grade(Stone, transition::host(seed, x, y as usize, z))
                }
                0..=1 if y < 16 => DiamondOre,
                2..=5 if y < 17 => RedstoneOre,
                6..=7 if y < 32 => LapisOre,
                8..=9 if y < 32 => GoldOre,
                10..=15 if y < 64 => IronOre,
                16..=25 => CoalOre,
                _ => Stone,
            }
        }
    });
    if let Some(h @ (Habitat::FrozenOcean | Habitat::DeepFrozenOcean)) = habitat {
        regional::floe(
            column,
            [lx, lz],
            roof,
            seed,
            [x, z],
            h == Habitat::DeepFrozenOcean,
        );
        return s;
    }
    if marsh && roof < SEA_LEVEL && patch.is_multiple_of(13) {
        column.set(lx, (SEA_LEVEL + 1) as usize, lz, LilyPad);
    }
    let top = roof as usize;
    if top + 1 >= column.max_y() as usize || column.get(lx, top + 1, lz) != Air {
        return s;
    }
    let floor_block = column.get(lx, top, lz);
    if habitat.is_some() && floor_block == MossyCobblestone {
        for dy in 1..=1 + (noise - 738) / 165 {
            column.set_signed(lx, roof + dy, lz, MossyCobblestone);
        }
        return s;
    }
    if habitat == Some(Habitat::IceSpikes) && floor_block == Snow {
        regional::ice_spire(column, [lx, lz], roof, regional::spire(seed, x, z));
        return s;
    }
    let vegetation = match floor_block {
        Grass if cold => SnowLayer,
        Sand if habitat == Some(Habitat::SnowyBeach) => SnowLayer,
        Grass if let Some(bloom) = habitat.and_then(|h| regional::flowers(h, patch, noise)) => {
            bloom
        }
        RedSand if region.is_some() && patch.is_multiple_of(203) => Cactus,
        RedSand if patch.is_multiple_of(27) => DeadBush,
        Grass if modern && s.biome == Biome::BirchGrove && patch.is_multiple_of(23) => Flower,
        Grass
            if modern
                && s.biome == Biome::Plains
                && patch.is_multiple_of(5)
                && field(seed ^ 0x2146, x, z, 10) > 100 =>
        {
            TallGrass
        }
        Grass if marsh && patch.is_multiple_of(9) => BrownMushroom,
        Grass if habitat == Some(Habitat::PaleGarden) => return s,
        Grass if patch.is_multiple_of(121) => Rose,
        Grass if patch.is_multiple_of(97) => Flower,
        Grass if patch.is_multiple_of(13) => TallGrass,
        Mycelium if patch.is_multiple_of(8) => {
            if patch & 256 != 0 {
                RedMushroom
            } else {
                BrownMushroom
            }
        }
        Sand if dry
            && (!modern || s.biome != Biome::MushroomShore)
            && patch.is_multiple_of(101) =>
        {
            Cactus
        }
        Sand if dry && patch.is_multiple_of(83) => DeadBush,
        _ => return s,
    };
    if !protected {
        let count = if modern && vegetation == Cactus {
            // Leave the same side clearance that a player needs to plant
            // cactus. Sample across borders without loading the next column.
            for (nx, nz) in [(x - 1, z), (x + 1, z), (x, z - 1), (x, z + 1)] {
                let other = hash(seed ^ 69, nx, 0, nz);
                let conflict = if region.is_some() {
                    (other.is_multiple_of(101) || other.is_multiple_of(203))
                        && (other, nx, nz) < (patch, x, z)
                } else {
                    other.is_multiple_of(101) && other < patch
                };
                if generator.base_surface(seed, nx, nz).height > roof || conflict {
                    return s;
                }
            }
            1 + ((patch >> 32) % 3) as usize
        } else {
            1
        };
        for dy in 1..=count {
            column.set(lx, top + dy, lz, vegetation);
        }
        if region.is_some() && vegetation == Cactus && (patch >> 23).is_multiple_of(7) {
            column.set(lx, top + count + 1, lz, CactusFlower);
        }
    }
    s
}

fn forest(
    generator: Generator,
    seed: u64,
    column: &mut Column,
    x0: i64,
    z0: i64,
    colonies: &mut apiary::Colonies,
) {
    use Block::*;
    // An acacia's bend and the extra row of a 2x2 trunk can take a
    // crown one cell farther than a launch tree on either axis.
    let margin = if generator.has_woodlands() { 4 } else { 3 };
    for gz in (z0 - margin).div_euclid(7)..=(z0 + 15 + margin).div_euclid(7) {
        for gx in (x0 - margin).div_euclid(7)..=(x0 + 15 + margin).div_euclid(7) {
            let h = hash(seed ^ 27, gx, 0, gz);
            let ax = gx * 7 + (h % 7) as i64;
            let az = gz * 7 + ((h >> 16) % 7) as i64;
            if generator.uplands()
                && generator.has_millwater()
                && crate::millwater::reshapes(ax, az)
            {
                continue;
            }
            let region = generator.has_watersheds().then(|| watershed(seed, ax, az));
            let habitat = region.as_ref().map(|r| r.habitat);
            if let Some(key) = habitat
                && (ax.abs().max(az.abs()) <= 8
                    || key.is_beach()
                    || matches!(
                        key,
                        Habitat::StonyShore | Habitat::IceSpikes | Habitat::SnowySlopes
                    )
                    || regional::bare(seed, key, ax, az)
                    || key == Habitat::SparseJungle && !(h >> 20).is_multiple_of(5))
            {
                continue;
            }
            let s = region
                .as_ref()
                .map_or_else(|| generator.base_surface(seed, ax, az), |r| r.surface);
            if region
                .as_ref()
                .is_some_and(|r| Caverns::breaches(seed, ax, az, r))
            {
                continue;
            }
            let modern = generator.uplands() && ax.abs().max(az.abs()) > 16;
            // The closed canopy also has occasional gaps containing an
            // oak, birch, or a broad mushroom. Plan from the same anchor.
            let clearing = habitat == Some(Habitat::DarkForest) && (h >> 42).is_multiple_of(3);
            if !clearing
                && generator.has_woodlands()
                && woodlands::stand(
                    generator,
                    column,
                    seed,
                    [[x0, z0], [ax, az]],
                    (s, habitat),
                    h,
                    colonies,
                )
            {
                continue;
            }
            let chance = match s.biome {
                Biome::DarkForest if clearing => 2,
                Biome::Plains if habitat == Some(Habitat::Meadow) => 78,
                Biome::BirchGrove => 1,
                Biome::SandstoneBluffs if habitat == Some(Habitat::WoodedBadlands) => 4,
                // Cluster trees into stands and leave walkable clearings.
                // Keep the full cutout canopy of each tree, including on mobile.
                Biome::Forest | Biome::Taiga if modern => match field(seed ^ 0x6d19, ax, az, 26) {
                    450.. => 1,
                    -300.. => 2,
                    _ => 5,
                },
                Biome::Forest | Biome::Taiga => 2,
                Biome::Swamp => 4,
                Biome::ExtremeHills => 9,
                Biome::Plains | Biome::IcePlains => 31,
                Biome::MushroomIsland => 8,
                _ => continue,
            };
            if !(h >> 24).is_multiple_of(chance)
                || s.height < SEA_LEVEL
                || modern && s.height == SEA_LEVEL
                || ax.abs().max(az.abs()) < 5
            {
                continue;
            }
            // Ravines are open at the surface; skip anchors over their entrances.
            if region.is_none()
                && field(seed ^ 171, ax, az, 180) > 428
                && field(seed ^ 160, ax, az, 94).abs() < 65
            {
                continue;
            }
            let mushroom =
                s.biome == Biome::MushroomIsland || clearing && (h >> 48).is_multiple_of(5);
            if mushroom && generator.has_copper_veins() {
                // Plan the whole cap from the shared anchor before clipping it
                // to this column. Include the tall variant and exposed pores.
                let kind = if h & 1 == 0 {
                    RedMushroom
                } else {
                    BrownMushroom
                };
                let plan = crate::realms::huge_mushroom(kind, h >> 41).unwrap();
                for ([dx, dy, dz], block) in plan {
                    let x = (ax - x0 + i64::from(dx)) as usize;
                    let z = (az - z0 + i64::from(dz)) as usize;
                    let y = (s.height + 1 + dy) as usize;
                    if x < WIDTH
                        && z < WIDTH
                        && (column.get(x, y, z) == Air
                            || habitat.is_some()
                                && dx == 0
                                && dz == 0
                                && !column.get(x, y, z).is_solid())
                    {
                        column.set(x, y, z, block);
                    }
                }
                continue;
            }
            let spruce = s.biome == Biome::Taiga
                || habitat == Some(Habitat::SnowyPlains)
                || matches!(
                    habitat,
                    Some(
                        Habitat::WindsweptHills
                            | Habitat::WindsweptForest
                            | Habitat::WindsweptGravellyHills
                    )
                ) && !(h >> 37).is_multiple_of(3);
            let birch = s.biome == Biome::BirchGrove
                || habitat == Some(Habitat::Meadow) && h & 1 == 1
                || modern
                    && (clearing
                        || s.biome == Biome::Forest && habitat != Some(Habitat::WindsweptForest))
                    && (h >> 32).is_multiple_of(5);
            let trunk = if mushroom {
                BrownMushroomBlock
            } else if birch {
                BirchLog
            } else if spruce && modern {
                SpruceLog
            } else {
                Log
            };
            let cap = if mushroom {
                if h & 1 == 0 {
                    RedMushroomBlock
                } else {
                    BrownMushroomBlock
                }
            } else if birch {
                BirchLeaves
            } else if spruce && modern {
                SpruceLeaves
            } else {
                Leaves
            };
            let age = match habitat {
                Some(Habitat::OldGrowthBirchForest) if h & 1 == 0 => 4 + ((h >> 16) % 4) as i32,
                Some(Habitat::OldGrowthSpruceTaiga | Habitat::OldGrowthPineTaiga) => {
                    ((h >> 53) % 5) as i32
                }
                Some(Habitat::Meadow) => 3,
                _ => 0,
            };
            let top = s.height
                + age
                + 4
                + ((h >> 41) % 3) as i32
                + if spruce {
                    2
                } else if birch {
                    1
                } else {
                    0
                };
            for wz in (az - 3).max(z0)..=(az + 3).min(z0 + 15) {
                for wx in (ax - 3).max(x0)..=(ax + 3).min(x0 + 15) {
                    let dx = (wx - ax).abs();
                    let dz = (wz - az).abs();
                    let (lx, lz) = ((wx - x0) as usize, (wz - z0) as usize);
                    for y in s.height + 1..=top + 1 {
                        let b = if dx == 0 && dz == 0 && y <= top {
                            trunk
                        } else {
                            let r = if mushroom {
                                if y == top { 3 } else { 0 }
                            } else if spruce && modern {
                                match top - y {
                                    -1 => {
                                        if dx == 0 && dz == 0 {
                                            1
                                        } else {
                                            0
                                        }
                                    }
                                    0 | 1 | 3 => 1,
                                    2 | 4 => 2,
                                    _ => 0,
                                }
                            } else if spruce {
                                if y >= top {
                                    1
                                } else if y >= top - 4 {
                                    2 - (top - y) % 2
                                } else {
                                    0
                                }
                            } else if y >= top {
                                1
                            } else if y >= top - 2 {
                                2
                            } else {
                                0
                            };
                            if r == 0
                                || dx.max(dz) > r as i64
                                || (dx == r as i64 && dz == r as i64 && h & 4 == 0)
                            {
                                continue;
                            }
                            if column.get(lx, y as usize, lz) != Air {
                                continue;
                            }
                            cap
                        };
                        column.set(lx, y as usize, lz, b);
                    }
                    if habitat == Some(Habitat::Swamp) && dx + dz == 2 {
                        let strands = hash(h, wx, 0, wz);
                        let low = top - 2;
                        if column.get_signed(lx, low, lz) == Leaves {
                            for i in 1..=1 + (strands % 4) as i32 {
                                if column.get_signed(lx, low - i, lz) != Air {
                                    break;
                                }
                                column.set_signed(lx, low - i, lz, Vines);
                            }
                        }
                    }
                }
            }
            colonies.offer([ax, az], s.biome, habitat, s.height + 1, top);
        }
    }
}

// Reserve both the footprint and the foundations of nearby buildings.
// Decide in world space before clipping a spring or basin to either edge.
fn built(
    g: Generator,
    seed: u64,
    [x, z]: [i64; 2],
    reach: i32,
    span: std::ops::RangeInclusive<i32>,
) -> bool {
    if !g.structures() {
        return false;
    }
    let pos = ChunkPos {
        x: x.div_euclid(16) as i32,
        z: z.div_euclid(16) as i32,
    };
    crate::structures::sites_near(g, seed, pos, reach)
        .into_iter()
        .any(|s| {
            let [a, y, b] = s.origin;
            let radius = s.radius() + 3;
            let height = radius.max(24);
            (i64::from(a) - x).abs().max((i64::from(b) - z).abs()) <= i64::from(radius + reach)
                && y + height >= *span.start()
                && y - height <= *span.end()
        })
}

pub fn launch_column(seed: u64, pos: ChunkPos) -> Column {
    column(seed, pos, Generator::Launch)
}
pub(crate) fn column(seed: u64, pos: ChunkPos, generator: Generator) -> Column {
    let (x0, z0) = (i64::from(pos.x) * 16, i64::from(pos.z) * 16);
    let mut column = Column::empty_for(generator);
    // Retain the exact ground samples through ore placement so the
    // quarry pass need not resample woodland climate for each cell.
    let mut openings = cave_rock::Openings::default();
    let surfaces = std::array::from_fn(|lz| {
        std::array::from_fn(|lx| {
            ground(
                generator,
                seed,
                &mut column,
                x0 + lx as i64,
                z0 + lz as i64,
                [lx, lz],
                &mut openings,
            )
        })
    });
    if generator.has_watersheds() {
        openings.border(seed, [x0, z0]);
        seep::place(generator, seed, [x0, z0], &mut column, &openings);
        basin::place(generator, seed, [x0, z0], &mut column);
    }
    if generator.has_emeralds() && !generator.has_watersheds() {
        emeralds::place(generator, seed, &mut column, pos);
    }
    if generator.has_quarry() {
        crate::quarry::overworld(generator, seed, pos, &mut column, &surfaces);
    }
    let mut colonies = apiary::Colonies::new(generator, seed, [x0, z0]);
    forest(generator, seed, &mut column, x0, z0, &mut colonies);
    if generator.structures() && !generator.has_landmarks() {
        sites::place(seed, pos, &mut column, generator);
    }
    if generator.has_bamboo() {
        bamboo::place(generator, seed, &mut column, [x0, z0], &surfaces);
    }
    if generator.has_gardens() {
        garden::place(generator, seed, &mut column, [x0, z0], &surfaces, &openings);
    }
    if generator.has_reefs() {
        reefs::place(generator, seed, &mut column, [x0, z0], &surfaces);
    }
    colonies.place(&mut column);
    // Landmark foundations, vaults and portals are drawn after this pass.
    if generator.has_copper_veins() {
        copper::place(
            seed,
            &mut column,
            pos,
            &surfaces,
            generator.has_watersheds(),
        );
        if !generator.has_watersheds() {
            crate::quarry::ores::deep(seed, pos, &mut column, &surfaces);
        }
    }
    if generator.has_watersheds() {
        cave_rock::strata(generator, seed, [x0, z0], &mut column);
        lodes::place(seed, pos, &mut column, &surfaces, &openings);
    }
    if generator.has_trials() || generator.has_watersheds() {
        cave_rock::place(
            generator,
            seed,
            [x0, z0],
            &mut column,
            &surfaces,
            &mut openings,
        );
    }
    column.compact();
    column
}

// Trials uses a regional field until the terrain sampler has a sulfur cave biome.
// Share the boundary between the underground bands and surface spring attempts.
pub(crate) fn sulfur_cave(seed: u64, x: i64, z: i64) -> bool {
    field(seed ^ 0x7375_6c66, x, z, 96) > 250
}
