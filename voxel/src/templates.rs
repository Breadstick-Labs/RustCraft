//! Structure piece library. Source positions, state properties, palette
//! alternatives and placement markers remain available independently of the
//! block types the simulation can currently represent.
use crate::Block;
use std::{
    collections::BTreeMap,
    sync::{LazyLock, OnceLock},
};

mod mapping;

struct State {
    key: &'static str,
    marker: &'static str,
    blocks: [Option<Block>; 4],
    substitute: Option<&'static str>,
}

fn resolve(key: &str, marker: &str, turn: u64) -> Option<Block> {
    let key = match key.split('[').next()? {
        "minecraft:structure_void" => return None,
        // Shipwreck and End City use a marker *above* an actual container.
        "minecraft:structure_block" => {
            return matches!(
                marker,
                "chest" | "ChestNorth" | "ChestSouth" | "ChestEast" | "ChestWest"
            )
            .then_some(Block::Chest);
        }
        "minecraft:jigsaw" if marker.is_empty() || marker == "minecraft:structure_void" => {
            return None;
        }
        "minecraft:jigsaw" => marker,
        _ => key,
    };
    Some(mapping::map(key, turn))
}

static STATES: LazyLock<Vec<State>> = LazyLock::new(|| {
    include_str!("templates/states.txt")
        .lines()
        .map(|line| {
            let (key, marker) = line.split_once('|').unwrap_or((line, ""));
            let name = if key.starts_with("minecraft:jigsaw") {
                marker
            } else {
                key
            };
            let name = name
                .split('[')
                .next()
                .unwrap()
                .trim_start_matches("minecraft:");
            let substitute = mapping::is_substitute(name).then_some(name);
            State {
                key,
                marker,
                substitute,
                blocks: std::array::from_fn(|turn| resolve(key, marker, turn as u64)),
            }
        })
        .collect()
});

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
    let mut counts = vec![0usize; STATES.len()];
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
    for (state, count) in STATES.iter().zip(counts) {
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

    fn cells(self, variant: u64, mut f: impl FnMut([i32; 3], &State)) {
        let [w, h, d] = self.size();
        let layout = self.layout();
        let index = (variant % layout.palettes[0].len() as u64) as usize;
        let mut offset = 0;
        for &(slot, len) in &layout.runs {
            if slot != 0 {
                let state = &STATES[layout.palettes[slot - 1][index]];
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
        if block == Block::Spawner {
            // Cage configuration is block entity data, not a shared palette
            // property. Every source piece containing one has a single profile.
            return Some(match self.name() {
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
            });
        }
        Some(block)
    }

    /// Source cells in this palette that use a different material in game.
    /// This excludes orientation and other property changes.
    pub fn substituted_cells(self, variant: usize) -> usize {
        let layout = self.layout();
        layout
            .runs
            .iter()
            .filter_map(|&(slot, len)| {
                let row = &layout.palettes[slot.checked_sub(1)?];
                let state = &STATES[row[variant % row.len()]];
                state.substitute.map(|_| len as usize)
            })
            .sum()
    }

    /// Some connector and spawn templates have no geometry to render.
    pub fn visible(self, variant: usize) -> bool {
        self.layout().palettes.iter().any(|row| {
            self.placement(&STATES[row[variant % row.len()]], 0)
                .is_some_and(|b| b != Block::Air)
        })
    }

    /// Source coordinates and unmodified palette states, including explicit
    /// air. The last field is the jigsaw final state or structure marker.
    pub fn source(self, variant: u64, mut f: impl FnMut([i32; 3], &'static str, &'static str)) {
        self.cells(variant, |p, s| f(p, s.key, s.marker));
    }

    /// Rotate block properties. The caller transforms positions and clips
    /// the resulting assembly to its destination column.
    pub fn visit(self, variant: u64, turn: u64, mut f: impl FnMut([i32; 3], Block)) {
        self.visit_named(variant, turn, |p, b, _| f(p, b));
    }

    // Processors must distinguish source materials even when two of them
    // map to the same simulation block (for example candles and torches).
    pub(crate) fn visit_named(
        self,
        variant: u64,
        turn: u64,
        mut f: impl FnMut([i32; 3], Block, &'static str),
    ) {
        self.cells(variant, |p, state| {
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
    fn substitutions_are_reported_for_every_alternate_palette() {
        let report = substitutions();
        assert_eq!(report.len(), 115);
        assert_eq!(
            report
                .values()
                .flat_map(|poses| poses.values())
                .sum::<usize>(),
            16_427
        );
        let by_piece: usize = catalog()
            .map(|p| {
                (0..p.variants())
                    .map(|i| p.substituted_cells(i))
                    .sum::<usize>()
            })
            .sum();
        assert_eq!(by_piece, 16_427);
        assert!(report.contains_key("purpur_block"));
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
