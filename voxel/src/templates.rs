//! Structure piece library. Source positions, state properties, palette
//! alternatives and placement markers remain available independently of the
//! block types the simulation can currently represent.
use crate::Block;
use std::{
    collections::BTreeMap,
    sync::{LazyLock, OnceLock},
};

mod mapping;

/// Select once per template. Existing worlds must keep the original
/// material substitutions even when the catalog gains new block states.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(crate) enum Materials {
    Historical,
    Extended,
}

impl Materials {
    fn states(self) -> &'static [State] {
        static HISTORICAL: LazyLock<Vec<State>> =
            LazyLock::new(|| load_states(Materials::Historical));
        static EXTENDED: LazyLock<Vec<State>> = LazyLock::new(|| load_states(Materials::Extended));
        match self {
            Self::Historical => &HISTORICAL,
            Self::Extended => &EXTENDED,
        }
    }
}

struct State {
    key: &'static str,
    marker: &'static str,
    blocks: [Option<Block>; 4],
    substitute: Option<&'static str>,
}

/// A structure void leaves the destination intact. Explicit air clears it.
pub fn structure_cell(block: Block) -> Option<Block> {
    (block != Block::StructureVoid).then_some(block)
}

fn resolve(materials: Materials, key: &str, marker: &str, turn: u64) -> Option<Block> {
    let key = match key.split('[').next()? {
        // Shipwreck and End City use a marker *above* an actual container.
        "rustcraft:structure_block" => {
            return matches!(
                marker,
                "chest" | "ChestNorth" | "ChestSouth" | "ChestEast" | "ChestWest"
            )
            .then_some(Block::Chest);
        }
        "rustcraft:jigsaw" if marker.is_empty() => {
            return None;
        }
        "rustcraft:jigsaw" => marker,
        _ => key,
    };
    structure_cell(if key.split('[').next()? == "rustcraft:structure_void" {
        Block::StructureVoid
    } else {
        mapping::map(materials, key, turn)
    })
}

fn load_states(materials: Materials) -> Vec<State> {
    include_str!("templates/states.txt")
        .lines()
        .map(|line| {
            let (key, marker) = line.split_once('|').unwrap_or((line, ""));
            let name = if key.starts_with("rustcraft:jigsaw") {
                marker
            } else {
                key
            };
            let name = name
                .split('[')
                .next()
                .unwrap()
                .trim_start_matches("rustcraft:");
            let substitute = mapping::is_substitute(materials, name).then_some(name);
            State {
                key,
                marker,
                substitute,
                blocks: std::array::from_fn(|turn| resolve(materials, key, marker, turn as u64)),
            }
        })
        .collect()
}

struct Piece {
    name: &'static str,
    size: [i32; 3],
    palette: &'static str,
    runs: &'static str,
    layout: OnceLock<Layout>,
}

struct Layout {
    palettes: Vec<Vec<usize>>,
    runs: Vec<(usize, i32)>,
}

static PIECES: LazyLock<Vec<Piece>> = LazyLock::new(|| {
    include_str!("templates/pieces.txt")
        .lines()
        .map(|line| {
            let mut fields = line.split('\t');
            let name = fields.next().unwrap();
            let mut dims = fields.next().unwrap().split_whitespace();
            Piece {
                name,
                size: std::array::from_fn(|_| dims.next().unwrap().parse().unwrap()),
                palette: fields.next().unwrap(),
                runs: fields.next().unwrap(),
                layout: OnceLock::new(),
            }
        })
        .collect()
});
static INDEX: LazyLock<BTreeMap<&'static str, Template>> = LazyLock::new(|| {
    PIECES
        .iter()
        .map(|piece| (piece.name, Template(piece)))
        .collect()
});

#[derive(Clone, Copy)]
pub struct Template(&'static Piece);

pub fn get(name: &str) -> Option<Template> {
    INDEX.get(name).copied()
}

pub fn catalog() -> impl ExactSizeIterator<Item = Template> {
    INDEX.values().copied()
}

/// Count material substitutions per placement record, including alternate
/// palettes. Property differences on supported materials are separate.
pub fn substitutions() -> BTreeMap<&'static str, BTreeMap<String, usize>> {
    substitutions_for(Materials::Extended)
}

fn substitutions_for(materials: Materials) -> BTreeMap<&'static str, BTreeMap<String, usize>> {
    let states = materials.states();
    let mut counts = vec![0usize; states.len()];
    for piece in catalog() {
        let layout = piece.layout();
        for &(slot, len) in &layout.runs {
            if slot > 0 {
                for &state in &layout.palettes[slot - 1] {
                    counts[state] += len as usize;
                }
            }
        }
    }
    let mut report = BTreeMap::<_, BTreeMap<_, usize>>::new();
    for (state, count) in states.iter().zip(counts) {
        if let (Some(name), Some(block)) = (state.substitute, state.blocks[0]) {
            *report
                .entry(name)
                .or_default()
                .entry(format!("{block:?}"))
                .or_default() += count;
        }
    }
    report
}

impl Template {
    pub fn name(self) -> &'static str {
        self.0.name
    }
    pub fn size(self) -> [i32; 3] {
        self.0.size
    }
    pub fn variants(self) -> usize {
        self.0
            .palette
            .split_whitespace()
            .next()
            .unwrap()
            .split(',')
            .count()
    }

    // Decode the text table only on first use, keeping the cost of ordinary
    // terrain independent of the number of pieces in the library.
    fn layout(self) -> &'static Layout {
        self.0.layout.get_or_init(|| {
            let palettes = self
                .0
                .palette
                .split_whitespace()
                .map(|row| row.split(',').map(|v| v.parse().unwrap()).collect())
                .collect();
            let runs = self
                .0
                .runs
                .split_whitespace()
                .map(|run| {
                    let (slot, len) = run.split_once('*').unwrap_or((run, "1"));
                    (slot.parse().unwrap(), len.parse().unwrap())
                })
                .collect();
            Layout { palettes, runs }
        })
    }

    fn cells(self, materials: Materials, variant: u64, mut f: impl FnMut([i32; 3], &State)) {
        let [w, h, d] = self.size();
        let layout = self.layout();
        let states = materials.states();
        let index = (variant % layout.palettes[0].len() as u64) as usize;
        let mut offset = 0;
        for &(slot, len) in &layout.runs {
            if slot != 0 {
                let state = &states[layout.palettes[slot - 1][index]];
                for i in offset..offset + len {
                    f([i % w, i / (w * d), i / w % d], state);
                }
            }
            offset += len;
        }
        debug_assert_eq!(offset, w * h * d);
    }

    fn placement(self, state: &State, turn: usize) -> Option<Block> {
        // The igloo marker reserves clearance over the chest already in the
        // palette. A ruin uses the same marker for the container itself.
        if state.marker == "chest" && !self.name().starts_with("underwater_ruin/") {
            return Some(Block::Air);
        }
        if !state.marker.is_empty()
            && let Some(side) = ["ChestNorth", "ChestEast", "ChestSouth", "ChestWest"]
                .iter()
                .position(|name| *name == state.marker)
        {
            return Some(Block::Chest.chest_pose(((side + turn) % 4) as u8, 0));
        }
        let block = state.blocks[turn]?;
        if matches!(block, Block::Spawner | Block::TrialSpawner) {
            // Cage configuration is block entity data, not a shared palette
            // property. Every source piece containing one has a single profile.
            let profile = match self.name() {
                "woodland_mansion/1x1_as2" => Block::SpiderSpawner,
                "bastion/treasure/bases/lava_basin" => Block::MagmaCubeSpawner,
                "trial_chambers/spawner/melee/zombie" => Block::TrialZombieSpawner,
                "trial_chambers/spawner/melee/husk" => Block::TrialHuskSpawner,
                "trial_chambers/spawner/melee/spider" => Block::TrialSpiderSpawner,
                "trial_chambers/spawner/small_melee/cave_spider" => Block::TrialCaveSpiderSpawner,
                "trial_chambers/spawner/small_melee/silverfish" => Block::TrialSilverfishSpawner,
                "trial_chambers/spawner/small_melee/slime" => Block::TrialSlimeSpawner,
                "trial_chambers/spawner/small_melee/baby_zombie" => Block::TrialBabyZombieSpawner,
                "trial_chambers/spawner/ranged/skeleton" => Block::TrialSkeletonSpawner,
                "trial_chambers/spawner/ranged/stray" => Block::TrialStraySpawner,
                "trial_chambers/spawner/ranged/poison_skeleton" => Block::TrialBoggedSpawner,
                "trial_chambers/spawner/slow_ranged/skeleton" => Block::TrialSlowSkeletonSpawner,
                "trial_chambers/spawner/slow_ranged/stray" => Block::TrialSlowStraySpawner,
                "trial_chambers/spawner/slow_ranged/poison_skeleton" => {
                    Block::TrialSlowBoggedSpawner
                }
                "trial_chambers/spawner/breeze/breeze" => Block::TrialBreezeSpawner,
                name => panic!("missing spawner profile for {name}"),
            };
            return Some(if block == Block::TrialSpawner {
                profile
                    .as_trial_spawner()
                    .expect("trial piece has a configured species")
            } else {
                profile
            });
        }
        Some(block)
    }

    /// Source cells in this palette that use a different material in game.
    /// This excludes orientation and other property changes.
    pub fn substituted_cells(self, variant: usize) -> usize {
        let states = Materials::Extended.states();
        let layout = self.layout();
        layout
            .runs
            .iter()
            .filter_map(|&(slot, len)| {
                let row = &layout.palettes[slot.checked_sub(1)?];
                let state = &states[row[variant % row.len()]];
                state.substitute.map(|_| len as usize)
            })
            .sum()
    }

    /// Some connector and spawn templates have no geometry to render.
    pub fn visible(self, variant: usize) -> bool {
        let states = Materials::Extended.states();
        self.layout().palettes.iter().any(|row| {
            self.placement(&states[row[variant % row.len()]], 0)
                .is_some_and(|b| b != Block::Air)
        })
    }

    /// Source coordinates and unmodified palette states, including explicit
    /// air. The last field is the jigsaw final state or structure marker.
    pub fn source(self, variant: u64, mut f: impl FnMut([i32; 3], &'static str, &'static str)) {
        self.cells(Materials::Extended, variant, |p, s| f(p, s.key, s.marker));
    }

    /// Preview the extended palette with rotated block properties. The caller
    /// transforms positions and clips the assembly to its destination column.
    pub fn visit(self, variant: u64, turn: u64, mut f: impl FnMut([i32; 3], Block)) {
        self.visit_named_for(Materials::Extended, variant, turn, |p, b, _| f(p, b));
    }

    /// Studio can show newer surface properties without revising old worlds.
    pub fn preview(self, variant: u64, turn: u64, mut f: impl FnMut([i32; 3], Block)) {
        self.visit_named_for(Materials::Extended, variant, turn, |p, b, key| {
            f(p, mapping::attachment(key, turn).unwrap_or(b));
        });
    }

    // Processors must distinguish source materials even when two of them
    // map to the same simulation block (for example candles and torches).
    pub(crate) fn visit_named_for(
        self,
        materials: Materials,
        variant: u64,
        turn: u64,
        mut f: impl FnMut([i32; 3], Block, &'static str),
    ) {
        self.cells(materials, variant, |p, state| {
            if let Some(block) = self.placement(state, (turn % 4) as usize) {
                f(p, block, state.key);
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use sha2::{Digest, Sha256};
    use std::io::Write;

    #[test]
    fn isolated_wire_preview_preserves_the_generated_palette() {
        let key = "rustcraft:redstone_wire[east=none,north=none,power=9,south=none,west=none]";
        for turn in 0..4 {
            assert_eq!(mapping::attachment(key, turn), Some(Block::LitRedstoneDot));
            assert_eq!(
                mapping::attachment(&key.replace("power=9", "power=0"), turn),
                Some(Block::RedstoneDot)
            );
            assert_eq!(
                mapping::attachment(&key.replace("east=none", "east=side"), turn),
                Some(Block::LitWire)
            );
            assert_eq!(
                resolve(Materials::Extended, key, "", turn),
                Some(Block::LitWire)
            );
        }
    }

    #[test]
    fn pale_carpet_preview_rotates_upper_edges_without_changing_generated_cells() {
        let key =
            "rustcraft:pale_moss_carpet[bottom=false,east=low,north=low,south=none,west=none]";
        for (turn, mask) in [6, 10, 9, 5].into_iter().enumerate() {
            let turn = turn as u64;
            assert_eq!(mapping::attachment(key, turn), Block::moss_fringe(mask));
            assert_eq!(
                resolve(Materials::Extended, key, "", turn),
                Some(Block::PaleMossCarpet)
            );
        }
    }

    #[test]
    fn preview_preserves_control_mounts_without_rewriting_saved_structures() {
        for (name, legacy) in [
            ("lever", Block::OnLever),
            ("stone_button", Block::DownButton),
        ] {
            for (turn, wall) in [[0, 0, 1], [-1, 0, 0], [0, 0, -1], [1, 0, 0]]
                .into_iter()
                .enumerate()
            {
                for (face, support) in [
                    ("floor", [0, -1, 0]),
                    ("wall", wall),
                    ("ceiling", [0, 1, 0]),
                ] {
                    let key = format!("rustcraft:{name}[face={face},facing=north,powered=true]");
                    let block = mapping::attachment(&key, turn as u64).unwrap();
                    assert_eq!(block.control_turn(), Some(turn));
                    assert_eq!(block.support(), Some(support));
                    assert!(block.control_powered());
                    for materials in [Materials::Historical, Materials::Extended] {
                        assert_eq!(resolve(materials, &key, "", turn as u64), Some(legacy));
                    }
                }
            }
        }
    }

    #[test]
    fn preview_reads_left_iron_hinges_without_rewriting_saved_structures() {
        let key = "rustcraft:iron_door[facing=north,half=upper,hinge=left,open=true,powered=true]";
        for turn in 0..4 {
            let preview = mapping::attachment(key, turn).unwrap();
            assert!(preview.left_hinge() && preview.is_upper_door() && preview.is_open_door());
            for materials in [Materials::Historical, Materials::Extended] {
                assert_eq!(
                    resolve(materials, key, "", turn),
                    Some(preview.with_hinge(false))
                );
            }
        }
    }

    #[test]
    fn preview_turns_vine_strips_and_preserves_snow_depth_without_revising_saved_layouts() {
        let key = "rustcraft:vine[east=true,north=true,south=false,up=true,west=false]";
        for (turn, sides) in [16 | 2, 2 | 32, 32 | 1, 1 | 16].into_iter().enumerate() {
            let turn = turn as u64;
            assert_eq!(mapping::attachment(key, turn), Block::vine(8 | sides));
            for n in 1..=8 {
                let snow = format!("rustcraft:snow[layers={n}]");
                assert_eq!(mapping::attachment(&snow, turn), Block::snow_layer(n));
                for materials in [Materials::Historical, Materials::Extended] {
                    assert_eq!(resolve(materials, key, "", turn), Some(Block::Vines));
                    assert_eq!(
                        resolve(materials, &snow, "", turn),
                        Some(if n == 8 {
                            Block::Snow
                        } else {
                            Block::SnowLayer
                        })
                    );
                }
            }
        }
    }

    #[test]
    fn operator_blocks_structure_void_preserves_a_destination_while_air_clears_it() {
        for materials in [Materials::Historical, Materials::Extended] {
            for turn in 0..4 {
                let mut destination = Block::Stone;
                for (key, marker, expected) in [
                    ("rustcraft:structure_void", "", Block::Stone),
                    ("rustcraft:jigsaw", "rustcraft:structure_void", Block::Stone),
                    ("rustcraft:air", "", Block::Air),
                ] {
                    if let Some(block) = resolve(materials, key, marker, turn) {
                        destination = block;
                    }
                    assert_eq!(destination, expected);
                }
            }
        }
    }

    #[test]
    fn historical_placements_match_every_palette_and_turn() {
        // A stamp from before the Cages generator replaces the profile
        // with a generic spawner. All other placements must be identical.
        let mut profiles = Sha256::new();
        let mut hash = Sha256::new();
        let mut configured = Vec::new();
        let mut bytes = Vec::new();
        for piece in catalog() {
            for variant in 0..piece.variants() as u64 {
                for turn in 0..4 {
                    bytes.clear();
                    configured.clear();
                    piece.visit_named_for(Materials::Historical, variant, turn, |pos, block, _| {
                        let pos = pos.map(|v| u8::try_from(v).unwrap());
                        configured.extend(pos);
                        configured.extend(block.state_id().to_le_bytes());
                        let old = if block.configured_spawner() {
                            Block::Spawner
                        } else {
                            block
                        };
                        bytes.extend(pos);
                        bytes.extend(old.state_id().to_le_bytes());
                    });
                    writeln!(
                        profiles,
                        "{} {variant} {turn} {}",
                        piece.name(),
                        configured.len()
                    )
                    .unwrap();
                    profiles.update(&configured);
                    writeln!(hash, "{} {variant} {turn} {}", piece.name(), bytes.len()).unwrap();
                    hash.update(&bytes);
                }
            }
        }
        assert_eq!(
            format!("{:x}", profiles.finalize()),
            "956d765ac4447a72e01ec24ca4de72e3affc63c0333f204e4d825db644736289"
        );
        assert_eq!(
            format!("{:x}", hash.finalize()),
            "27278a7f11f1e6e9a16db6087d96e111711ef5dab83a349e9b6e7cf3453c039d"
        );
    }

    #[test]
    fn preview_replaces_only_the_expected_source_materials_in_every_turn() {
        use Block::*;
        let replacements = [
            ("campfire", 129, Campfire),
            ("candle", 263, Candle),
            (
                "infested_chiseled_stone_bricks",
                2,
                InfestedChiseledStoneBricks,
            ),
            ("infested_cobblestone", 24, InfestedCobblestone),
            ("infested_mossy_stone_bricks", 1, InfestedMossyStoneBricks),
            ("infested_stone_bricks", 6, InfestedStoneBricks),
            ("magma_block", 287, MagmaBlock),
            ("red_candle", 2, RedCandle),
            ("reinforced_deepslate", 168, ReinforcedDeepslate),
            ("resin_block", 3, ResinBlock),
            ("soul_fire", 173, SoulFire),
            ("white_candle", 57, WhiteCandle),
            ("barrel", 228, Barrel),
            ("sulfur_spike", 161, SulfurSpike),
            ("pointed_dripstone", 102, PointedDripstone),
            ("potent_sulfur", 11, PotentSulfur),
            ("oxidized_copper_lantern", 23, OxidizedCopperLantern),
            ("brown_wall_banner", 77, BrownBanner),
            ("sweet_berry_bush", 72, SweetBerryBush),
            ("white_wall_banner", 16, WhiteBanner),
            ("cocoa", 13, Cocoa),
            ("magenta_wall_banner", 8, MagentaBanner),
            ("potatoes", 5, Potatoes),
            ("carved_pumpkin", 3, CarvedPumpkin),
            ("light_gray_wall_banner", 3, LightGrayBanner),
            ("black_wall_banner", 2, BlackBanner),
            ("gray_wall_banner", 1, GrayBanner),
            ("redstone_lamp", 50, RedstoneLamp),
            ("seagrass", 47, Seagrass),
            ("comparator", 19, Comparator),
            ("redstone_block", 6, RedstoneBlock),
            ("target", 3, Target),
            ("sea_pickle", 2, SeaPickle),
            ("iron_trapdoor", 1, IronTrapdoor),
            ("bell", 39, Bell),
            ("loom", 20, Loom),
            ("composter", 19, Composter),
            ("grindstone", 13, Grindstone),
            ("lectern", 11, Lectern),
            ("blast_furnace", 11, BlastFurnace),
            ("smoker", 9, Smoker),
            ("smithing_table", 7, SmithingTable),
            ("cartography_table", 7, CartographyTable),
            ("fletching_table", 6, FletchingTable),
            ("damaged_anvil", 2, DamagedAnvil),
            ("mushroom_stem", 16, MushroomStem),
            ("closed_eyeblossom", 13, ClosedEyeblossom),
            ("creaking_heart", 1, CreakingHeart),
            ("oxidized_copper_golem_statue", 9, OxidizedCopperGolemStatue),
            ("trial_spawner", 14, TrialSpawner),
            ("vault", 2, Vault),
            ("skeleton_skull", 2, SkeletonSkull),
            ("dragon_wall_head", 1, DragonHead),
            ("decorated_pot", 5, DecoratedPot),
            ("sculk_sensor", 10, SculkSensor),
            ("suspicious_sand", 1, DesertWellSand),
            ("blue_ice", 88, BlueIce),
            ("cactus_flower", 8, CactusFlower),
            ("cinnabar", 841, Cinnabar),
            ("end_rod", 58, EndRod),
            ("firefly_bush", 14, FireflyBush),
            ("lantern", 206, Lantern),
            ("large_fern", 212, LargeFern),
            ("lilac", 42, Lilac),
            ("packed_ice", 270, PackedIce),
            ("peony", 34, Peony),
            ("pink_petals", 72, PinkPetals),
            ("powder_snow", 398, PowderSnow),
            ("purpur_block", 2233, PurpurBlock),
            ("purpur_pillar", 561, PurpurPillar),
            ("purpur_slab", 79, PurpurSlab),
            ("purpur_stairs", 845, PurpurStairs),
            ("rose_bush", 84, RoseBush),
            ("short_dry_grass", 17, ShortDryGrass),
            ("soul_lantern", 131, SoulLantern),
            ("straw_bed", 600, StrawBedFootNorth),
            ("sulfur", 985, Sulfur),
            ("tall_dry_grass", 36, TallDryGrass),
            ("waxed_copper_bulb", 924, WaxedCopperBulb),
            ("wildflowers", 107, Wildflowers),
            ("packed_mud", 68, PackedMud),
            ("mud_bricks", 3889, MudBricks),
            ("mud_brick_slab", 118, MudBrickSlab),
            ("mud_brick_stairs", 177, MudBrickStairs),
            ("mud_brick_wall", 16, MudBrickWall),
            ("bone_block", 762, BoneBlock),
            ("coal_block", 2, CoalBlock),
            ("hay_block", 56, HayBlock),
            ("prismarine", 31, Prismarine),
            ("sea_lantern", 28, SeaLantern),
            ("tripwire", 13, Tripwire),
            ("tripwire_hook", 6, TripwireHook),
            ("allium", 15, Allium),
            ("azure_bluet", 16, AzureBluet),
            ("blue_orchid", 16, BlueOrchid),
            ("cornflower", 8, Cornflower),
            ("lily_of_the_valley", 14, LilyOfTheValley),
            ("orange_tulip", 8, OrangeTulip),
            ("oxeye_daisy", 7, OxeyeDaisy),
            ("pink_tulip", 11, PinkTulip),
            ("red_tulip", 9, RedTulip),
            ("white_tulip", 6, WhiteTulip),
            ("flower_pot", 1, FlowerPot),
            ("potted_dandelion", 6, PottedDandelion),
            ("potted_birch_sapling", 4, PottedBirchSapling),
            ("potted_cactus", 55, PottedCactus),
            ("potted_dead_bush", 20, PottedDeadBush),
            ("potted_spruce_sapling", 1, PottedSpruceSapling),
            ("potted_allium", 9, PottedAllium),
            ("potted_azure_bluet", 3, PottedAzureBluet),
            ("potted_blue_orchid", 3, PottedBlueOrchid),
            ("potted_oxeye_daisy", 4, PottedOxeyeDaisy),
            ("potted_poppy", 3, PottedPoppy),
            ("potted_red_tulip", 5, PottedRedTulip),
            ("potted_white_tulip", 6, PottedWhiteTulip),
        ];
        let mut remaining = substitutions_for(Materials::Historical);
        assert_eq!(remaining.len(), 115);
        assert_eq!(
            remaining
                .values()
                .flat_map(|poses| poses.values())
                .sum::<usize>(),
            16_427
        );
        let mut expected = BTreeMap::new();
        for (name, count, block) in replacements {
            let poses = remaining.remove(name).unwrap();
            assert_eq!(poses.values().sum::<usize>(), count, "{name}");
            expected.insert(name, (count, block));
        }
        assert_eq!(remaining, substitutions());
        // These aliases never counted as reported substitutions.
        expected.insert("tall_grass", (528, DoubleTallGrass));
        expected.insert("poppy", (57, Poppy));

        let mut old = Vec::new();
        for turn in 0..4 {
            let mut counts = BTreeMap::new();
            for piece in catalog() {
                for variant in 0..piece.variants() as u64 {
                    old.clear();
                    piece.cells(Materials::Historical, variant, |p, state| {
                        if let Some(block) = piece.placement(state, turn) {
                            let key = match state.key {
                                "rustcraft:poppy" => Some("poppy"),
                                k if k.starts_with("rustcraft:tall_grass[") => Some("tall_grass"),
                                _ => state.substitute,
                            };
                            old.push((p, block, key, state.key));
                        }
                    });
                    let mut previous = old.iter();
                    piece.visit(variant, turn as u64, |pos, block| {
                        let &(p, before, key, source) = previous.next().unwrap();
                        assert_eq!(pos, p);
                        // Legacy structures flattened all currents into one state.
                        // New placements keep the original level in every rotation.
                        if let Some(level) = source
                            .strip_prefix("rustcraft:lava[level=")
                            .and_then(|s| s.strip_suffix(']'))
                        {
                            let level = level.parse::<u8>().unwrap();
                            assert_eq!(before, if level == 0 { Lava } else { FlowingLava });
                            assert_eq!(block.lava_level(), Some(level.min(8)));
                            return;
                        }
                        if block != before {
                            let name =
                                key.expect("unexpected change to an exact material or marker");
                            let (_, base) = expected[name];
                            if base == TrialSpawner {
                                let (old, ominous, phase) = block.trial_state().unwrap();
                                assert_eq!(
                                    old,
                                    before,
                                    "trial species at {pos:?} in {}",
                                    piece.name()
                                );
                                assert!(!ominous);
                                assert_eq!(phase, 1, "trial chamber must wait for players");
                            }
                            match base {
                                Candle | WhiteCandle | RedCandle => {
                                    assert_eq!(block.launch_id(), base.launch_id(), "{name}");
                                    let (n, lit) = block.candle().unwrap();
                                    let wet = block.is_waterlogged();
                                    assert_eq!(
                                        source,
                                        format!("rustcraft:{name}[candles={n},lit={lit},waterlogged={wet}]"),
                                        "{} {pos:?}, turn {turn}",
                                        piece.name()
                                    );
                                    assert_eq!(block.emission(), if lit { n * 3 } else { 0 });
                                }
                                MudBrickSlab
                                | MudBrickStairs
                                | MudBrickWall
                                | BoneBlock
                                | HayBlock
                                | Tripwire
                                | TripwireHook
                                | PurpurPillar
                                | PurpurSlab
                                | PurpurStairs
                                | LargeFern
                                | RoseBush
                                | Lilac
                                | Peony
                                | DoubleTallGrass
                                | PinkPetals
                                | Wildflowers
                                | Lantern
                                | SoulLantern
                                | EndRod
                                | StrawBedFootNorth
                                | WaxedCopperBulb
                                | Campfire
                                | Barrel
                                | PointedDripstone
                                | SulfurSpike
                                | PotentSulfur
                                | OxidizedCopperLantern
                                | BrownBanner
                                | SweetBerryBush
                                | WhiteBanner
                                | Cocoa
                                | MagentaBanner
                                | Potatoes
                                | CarvedPumpkin
                                | LightGrayBanner
                                | BlackBanner
                                | GrayBanner
                                | RedstoneLamp
                                | Seagrass
                                | Comparator
                                | RedstoneBlock
                                | Target
                                | SeaPickle
                                | IronTrapdoor
                                | Bell
                                | Loom
                                | Composter
                                | Grindstone
                                | Lectern
                                | BlastFurnace
                                | Smoker
                                | SmithingTable
                                | CartographyTable
                                | FletchingTable
                                | DamagedAnvil
                                | MushroomStem
                                | CreakingHeart
                                | OxidizedCopperGolemStatue
                                | TrialSpawner
                                | Vault
                                | SkeletonSkull
                                | DragonHead
                                | DecoratedPot
                                | SculkSensor => {
                                    assert_eq!(block.launch_id(), base.launch_id(), "{name}")
                                }
                                _ => assert_eq!(block, base, "{name}"),
                            }
                            *counts.entry(name).or_insert(0) += 1;
                        }
                    });
                    assert!(previous.next().is_none());
                }
            }
            for (&name, &(count, _)) in &expected {
                assert_eq!(counts[name], count, "{name}, turn {turn}");
            }
        }
    }

    #[test]
    fn substitutions_are_reported_for_every_alternate_palette() {
        let report = substitutions();
        assert!(report.is_empty());
        assert_eq!(
            report
                .values()
                .flat_map(|poses| poses.values())
                .sum::<usize>(),
            0
        );
        let by_piece: usize = catalog()
            .map(|p| {
                (0..p.variants())
                    .map(|i| p.substituted_cells(i))
                    .sum::<usize>()
            })
            .sum();
        assert_eq!(by_piece, 0);
        assert!(!report.contains_key("purpur_block"));
        assert!(!report.contains_key("stone"));
    }

    #[test]
    fn every_source_cell_round_trips_in_every_palette() {
        let mut hash = Sha256::new();
        let mut cells = 0;
        let mut variants = 0;
        assert_eq!(INDEX.len(), PIECES.len());
        for raw in PIECES.iter() {
            let piece = get(raw.name).unwrap();
            let [w, h, d] = piece.size();
            for i in 0..piece.variants() {
                variants += 1;
                writeln!(hash, "{} {i} {w} {h} {d}", piece.name()).unwrap();
                piece.source(i as u64, |[x, y, z], state, marker| {
                    cells += 1;
                    writeln!(hash, "{x} {y} {z} {state} {marker}").unwrap();
                });
            }
        }
        assert_eq!((PIECES.len(), variants, cells), (1511, 1651, 1_234_741));
        assert_eq!(
            format!("{:x}", hash.finalize()),
            include_str!("templates/cells.sha256").trim()
        );
    }
}
