//! Studio. The window and batch review sheets share
//! this stage and the game's actual landscape, actor, and hand passes.
mod actors;
mod catalog;
mod cinema;
#[cfg(not(target_arch = "wasm32"))]
mod export;
#[cfg(not(target_arch = "wasm32"))]
mod pack;
mod readback;
mod seats;
mod structures;
#[cfg(test)]
mod tests;
#[cfg(not(target_arch = "wasm32"))]
mod ui;

use super::{ActorFrame, Columns, Landscape, TerrainGpu, upload_mesh};
use crate::chest;
use crate::textures::{Art, Look};
use crate::{held, item_art, skin, terrain, textures};
use catalog::Entry;
use eframe::{
    egui,
    egui_wgpu::{RenderState, WgpuConfiguration},
};
use glam::{Mat4, Quat, Vec2, Vec3};
use rustcraft_net::Peer;
use rustcraft_survival::{
    Stack,
    life::{Activity, Body, Interaction, Life, MEAL_TICKS, consumable_stack, meal_ticks},
};
use rustcraft_voxel::{Block, ChunkPos, HEIGHT, WIDTH, World, vehicles::VehicleKind};
#[cfg(not(target_arch = "wasm32"))]
use std::error::Error;
use std::{
    ffi::OsString,
    path::{Path, PathBuf},
};

pub(crate) const USAGE: &str = "Usage: rustcraft-studio [--look classic] [--pack terrain.png] [--skins DIRECTORY] [--texture NAME FILE.png]... [--mcp [DIRECTORY] | actors [list | coverage] | structures [list | pieces | substitutions | data INDEX FILE.json | piece NAME PALETTE FILE.json] | preview structure:NAME FILE.png [global|outside|inside|special] | export DIRECTORY | edit [SCRIPT [--prepare]] | compare BASE TAKE [--art] | check SCRIPT | movie SCRIPT (FILE.webm | FILE.mp4) [--preview] | film SCRIPT DIRECTORY [--preview] [--webm | --mp4] [--range FIRST LAST] [--step N] | preview KEY FILE.png [underside | row-x | row-z | corner | cross | rise-east | rise-west | rise-north | rise-south | wall | floor | inner-left | inner-right | outer-left | outer-right | explorer [set|meal] | (16:9|4:3|9:16|21:9) [meal] [at #state]] | preview (mob:NAME|projectile:NAME) FILE.png [young] [biome NAME] [job NAME] [curing] [coat NAME] [marking NAME] [saddle] [armor MATERIAL] [tint RRGGBB] [size NAME] [puff STAGE] [preset NAME | pattern NAME [base 0-15] [accent 0-15]] [dye 0-15] [shorn] [jeb_] [walk] [front|side|back|iso] [night] [field] [frame N]]";

// Keep the same ratios for interactive and batch inspections. The day
// and night cards use the first size, cropped to the lower-right quarter.
const HAND_FRAMES: [(&str, [u32; 2]); 4] = [
    ("16:9", [448, 252]),
    ("4:3", [320, 240]),
    ("9:16", [144, 256]),
    ("21:9", [448, 192]),
];

#[cfg(not(target_arch = "wasm32"))]
fn studio_icon() -> egui::IconData {
    eframe::icon_data::from_png_bytes(include_bytes!("../../assets/studio.png"))
        .expect("valid embedded Studio icon")
}

#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn run(args: &[OsString]) -> Result<(), Box<dyn Error>> {
    if matches!(args, [opt] if opt == "--smoke-test") {
        return cinema::smoke_test().map_err(Into::into);
    }
    let mut library = cinema::Library::default();
    let (art, pack, args) = pack::parse(args, &mut library)?;
    let config = WgpuConfiguration {
        #[cfg(target_os = "windows")]
        wgpu_setup: crate::windows_gpu::setup(),
        ..Default::default()
    };
    match args {
        [mode, rest @ ..] if mode == "--mcp" && rest.len() <= 1 => {
            cinema::mcp::serve(config, &art, library, rest.first().map(Path::new))
                .map_err(|e| format!("{e:#}"))?;
        }
        [mode, cmd] if mode == "actors" && cmd == "list" => println!("{}", actors::listing()),
        [mode, cmd] if mode == "actors" && cmd == "coverage" => println!("{}", actors::report()?),
        [mode, cmd, index, path] if mode == "structures" && cmd == "data" => {
            let index = index
                .to_str()
                .ok_or("Expected a structure index")?
                .parse()?;
            let sample = structures::data(index)?;
            std::io::Write::write_all(
                &mut std::fs::File::create_new(path)?,
                &serde_json::to_vec(&sample)?,
            )?;
        }
        [mode, cmd] if mode == "structures" && cmd == "substitutions" => {
            println!(
                "{}",
                serde_json::to_string(&rustcraft_voxel::templates::substitutions())?
            );
        }
        [mode, cmd, name, variant, path] if mode == "structures" && cmd == "piece" => {
            let sample = structures::piece_data(
                name.to_str().ok_or(USAGE)?,
                variant.to_str().ok_or(USAGE)?.parse()?,
            )?;
            std::io::Write::write_all(
                &mut std::fs::File::create_new(path)?,
                &serde_json::to_vec(&sample)?,
            )?;
        }
        [mode, cmd] if mode == "structures" && (cmd == "list" || cmd == "pieces") => {
            println!("{}", structures::listing(cmd == "pieces"));
        }
        args if args.is_empty()
            || matches!(args,[mode] if mode=="actors" || mode=="structures")
            || (args[0] == "edit"
                && (args.len() <= 2 || matches!(args,[_,_,opt] if opt=="--prepare"))) =>
        {
            cinema::recover_movies();
            let actors = matches!(args,[mode] if mode=="actors");
            let structures = matches!(args, [mode] if mode=="structures");
            let scripting = !args.is_empty() && !actors && !structures;
            let prepare = args.len() == 3;
            let path = args.get(1).map(PathBuf::from);
            let options = eframe::NativeOptions {
                renderer: eframe::Renderer::Wgpu,
                wgpu_options: config,
                persist_window: false,
                viewport: egui::ViewportBuilder::default()
                    .with_inner_size([1240., 800.])
                    .with_min_inner_size([900., 630.])
                    .with_icon(studio_icon()),
                ..Default::default()
            };
            eframe::run_native(
                "RustCraft Studio",
                options,
                Box::new(move |cc| {
                    let mut studio = ui::Studio::new(
                        &cc.egui_ctx,
                        cc.wgpu_render_state
                            .clone()
                            .ok_or("RustCraft Studio needs WGPU")?,
                        &art,
                        pack,
                    );
                    studio.bind_textures(library);
                    if actors {
                        studio.open_actors();
                    } else if structures {
                        studio.open_structures();
                    } else if scripting {
                        studio.open_scripts(path.as_deref(), prepare);
                    }
                    Ok(Box::new(studio))
                }),
            )?;
        }
        [mode, ..] if mode == "check" || mode == "movie" || mode == "film" || mode == "compare" => {
            cinema::run(config, &art, &library, args).map_err(|e| format!("{e:#}"))?;
        }
        [mode, dir] if mode == "export" => export::run(config, Path::new(dir), &art, pack)?,
        [mode, key, path, rest @ ..]
            if mode == "preview"
                && key.to_str().is_some_and(|key| {
                    key.starts_with("mob:") || key.starts_with("projectile:")
                }) =>
        {
            actors::preview(
                &config,
                &art,
                key.to_str().ok_or(USAGE)?,
                rest,
                Path::new(path),
            )
            .map_err(|e| format!("{e:#}"))?;
        }
        [mode, key, path, rest @ ..]
            if mode == "preview" && key.to_str().is_some_and(|s| s.starts_with("structure:")) =>
        {
            structures::capture(
                &config,
                &art,
                &key.to_str().ok_or(USAGE)?["structure:".len()..],
                rest,
                Path::new(path),
            )
            .map_err(|e| format!("{e:#}"))?
        }
        [mode, key, path, rest @ ..] if mode == "preview" => export::preview(
            config,
            Preview::parse(key, rest)?,
            Path::new(path),
            &art,
            pack,
        )?,
        _ => return Err(USAGE.into()),
    }
    Ok(())
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum View {
    Model,
    Drop,
    Hand,
    Explorer,
}

const VIEWS: [View; 4] = [View::Model, View::Drop, View::Hand, View::Explorer];

impl View {
    fn label(self, entry: &Entry) -> &'static str {
        match self {
            Self::Model => entry.model_label(),
            Self::Drop => "On the ground",
            Self::Hand => "First person",
            Self::Explorer => "Explorer",
        }
    }
}

// Supply real neighboring cells to the terrain pass. Isolated placement is
// still the default so every existing state card keeps its original camera.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Neighbors {
    #[default]
    Solo,
    RowX,
    RowZ,
    Corner,
    Cross,
    RiseEast,
    RiseWest,
    RiseSouth,
    RiseNorth,
    Wall,
    Floor,
    InnerLeft,
    InnerRight,
    OuterLeft,
    OuterRight,
}

impl Neighbors {
    // Keep the four level layouts and the exported sheet format stable.
    const CONNECTIONS: [Self; 4] = [Self::RowX, Self::RowZ, Self::Corner, Self::Cross];

    const TURNS: [Self; 4] = [
        Self::InnerLeft,
        Self::InnerRight,
        Self::OuterLeft,
        Self::OuterRight,
    ];

    /// A perpendicular stair at the low end adds an inside corner.
    /// The same neighbor at the high end removes an outside corner.
    fn companion(self, block: Block) -> Option<([i32; 3], Block)> {
        let stair = block.stair()?;
        let (opposite, turn) = match self {
            Self::InnerLeft => (2, 3),
            Self::InnerRight => (2, 1),
            Self::OuterLeft => (0, 3),
            Self::OuterRight => (0, 1),
            _ => return None,
        };
        let side = usize::from(stair.facing ^ opposite);
        let offset = [[0, 0, -1], [1, 0, 0], [0, 0, 1], [-1, 0, 0]][side];
        Some((
            offset,
            stair.block((stair.facing + turn) % 4, stair.upper, stair.wet),
        ))
    }

    fn patterns() -> impl Iterator<Item = Self> {
        Self::CONNECTIONS
            .into_iter()
            .chain([
                Self::RiseEast,
                Self::RiseWest,
                Self::RiseSouth,
                Self::RiseNorth,
                Self::Wall,
                Self::Floor,
            ])
            .chain(Self::TURNS)
    }

    fn name(self) -> &'static str {
        match self {
            Self::Solo => "solo",
            Self::RowX => "row-x",
            Self::RowZ => "row-z",
            Self::Corner => "corner",
            Self::Cross => "cross",
            Self::RiseEast => "rise-east",
            Self::RiseWest => "rise-west",
            Self::RiseSouth => "rise-south",
            Self::RiseNorth => "rise-north",
            Self::Wall => "wall",
            Self::Floor => "floor",
            Self::InnerLeft => "inner-left",
            Self::InnerRight => "inner-right",
            Self::OuterLeft => "outer-left",
            Self::OuterRight => "outer-right",
        }
    }

    fn offsets(self) -> &'static [[i32; 3]] {
        // The selected cell is always the origin. Grow the wall upward
        // from its center foot so the existing floor can stay in place.
        const WALL: [[i32; 3]; 8] = [
            [-1, 0, 0],
            [1, 0, 0],
            [-1, 1, 0],
            [0, 1, 0],
            [1, 1, 0],
            [-1, 2, 0],
            [0, 2, 0],
            [1, 2, 0],
        ];
        const FLOOR: [[i32; 3]; 8] = [
            [-1, 0, -1],
            [0, 0, -1],
            [1, 0, -1],
            [-1, 0, 0],
            [1, 0, 0],
            [-1, 0, 1],
            [0, 0, 1],
            [1, 0, 1],
        ];
        match self {
            Self::Solo => &[],
            Self::RowX => &[[-1, 0, 0], [1, 0, 0]],
            Self::RowZ => &[[0, 0, -1], [0, 0, 1]],
            Self::Corner => &[[-1, 0, 0], [0, 0, -1]],
            Self::Cross => &[[-1, 0, 0], [1, 0, 0], [0, 0, -1], [0, 0, 1]],
            Self::RiseEast => &[[-1, 0, 0], [1, 1, 0]],
            Self::RiseWest => &[[1, 0, 0], [-1, 1, 0]],
            Self::RiseSouth => &[[0, 0, -1], [0, 1, 1]],
            Self::RiseNorth => &[[0, 0, 1], [0, 1, -1]],
            Self::Wall => &WALL,
            Self::Floor => &FLOOR,
            Self::InnerLeft | Self::InnerRight | Self::OuterLeft | Self::OuterRight => &[],
        }
    }

    fn label(self) -> &'static str {
        match self {
            Self::Solo => "Isolated",
            Self::RowX => "Row along X",
            Self::RowZ => "Row along Z",
            Self::Corner => "Corner",
            Self::Cross => "Four-way",
            Self::RiseEast => "Rise east",
            Self::RiseWest => "Rise west",
            Self::RiseSouth => "Rise south",
            Self::RiseNorth => "Rise north",
            Self::Wall => "Wall 3 × 3",
            Self::Floor => "Floor 3 × 3",
            Self::InnerLeft => "Inner left",
            Self::InnerRight => "Inner right",
            Self::OuterLeft => "Outer left",
            Self::OuterRight => "Outer right",
        }
    }

    /// Match a connected layout to the game's stored rail shapes. The
    /// isolated view keeps the exact selected state, including its slope.
    fn place_track(self, world: &mut World, at: [i32; 3], block: Block) {
        use rustcraft_voxel::vehicles::{RailPath, rail};

        if self == Self::Solo || !rail(block) {
            return;
        }
        let [x, y, z] = at;
        for [dx, dy, dz] in std::iter::once([0; 3]).chain(self.offsets().iter().copied()) {
            let cell = [x + dx, y + dy, z + dz];
            let rail = RailPath::place(world, cell, block, [0., 0., 1.]);
            world.set(cell[0], cell[1], cell[2], rail);
        }
    }

    fn supports(self, block: Block) -> bool {
        match self {
            Self::Solo => true,
            Self::Wall if block.is_wall() || block == Block::NetherPortal => true,
            Self::Floor if block == Block::EndPortal => true,
            Self::Wall | Self::Floor
                if block.is_wood_shelf()
                    || matches!(block.launch_id(), 4389..=4391)
                    || block == Block::EndGateway =>
            {
                true
            }
            Self::Floor if block.is_campfire() => true,
            Self::Floor | Self::Wall if block.compost_level().is_some() => true,
            Self::Wall | Self::Floor if matches!(block.launch_id(), 4317..=4319 | 4380 | 4381) => {
                true
            }
            // Pots stack flush at the shoulder and retain the exposed lip.
            Self::Wall | Self::Floor if block.launch_id() == 4328 => true,
            Self::Wall | Self::Floor if block.is_shulker_box() => true,
            Self::Wall | Self::Floor => {
                block.is_solid()
                    && !terrain::partial_block(block)
                    && !terrain::plant(block)
                    && !crate::machine_art::special(block)
            }
            Self::RiseEast | Self::RiseWest | Self::RiseSouth | Self::RiseNorth => {
                matches!(block.launch_id(), 27 | 28 | 55 | 66 | 211)
            }
            Self::InnerLeft | Self::InnerRight | Self::OuterLeft | Self::OuterRight => {
                block.stair().is_some()
            }
            _ if block.stair().is_some() => false,
            _ if block.launch_id() == 248 || rustcraft_voxel::shape::connected(block) => true,
            Self::RowX | Self::RowZ => {
                matches!(block.launch_id(), 27 | 28 | 52 | 66 | 211 | 4318 | 4319)
            }
            Self::Corner => block.launch_id() == 66,
            Self::Cross => false,
        }
    }
}

struct Preview<'a> {
    key: &'a str,
    view: View,
    ratio: usize,
    meal: bool,
    pin: Option<Block>,
    armor_set: bool,
    underside: bool,
    neighbors: Neighbors,
}

impl<'a> Preview<'a> {
    fn parse(key: &'a std::ffi::OsStr, options: &[OsString]) -> Result<Self, &'static str> {
        let (options, pin) = match options {
            [rest @ .., marker, key] if marker == "at" => {
                let state = key
                    .to_str()
                    .and_then(catalog::state_query)
                    .filter(|&b| b != Block::Air)
                    .ok_or("Choose a non-air #state after at")?;
                (rest, Some(state))
            }
            _ => (options, None),
        };
        let meal = matches!(options, [_, action] if action == "meal");
        let armor_set = matches!(options, [view, action] if view == "explorer" && action == "set");
        let underside = matches!(options, [view] if view == "underside");
        let neighbors = Neighbors::patterns()
            .find(|p| matches!(options, [view] if view == p.name()))
            .unwrap_or_default();
        if options.len() > 1 && !meal && !armor_set {
            return Err(USAGE);
        }
        let (view, ratio) = match options.first() {
            None => (View::Model, 0),
            Some(_) if underside || neighbors != Neighbors::Solo => (View::Model, 0),
            Some(s) if s == "explorer" => (View::Explorer, 0),
            Some(s) => (
                View::Hand,
                HAND_FRAMES
                    .iter()
                    .position(|(name, _)| s == name)
                    .ok_or(USAGE)?,
            ),
        };
        if pin.is_some() && view != View::Hand {
            return Err(USAGE);
        }
        Ok(Self {
            key: key.to_str().ok_or(USAGE)?,
            pin,
            view,
            ratio,
            meal,
            armor_set,
            underside,
            neighbors,
        })
    }
}

#[derive(Clone, Copy, PartialEq, Default)]
struct Controls {
    riders: [usize; 2],
    rowing: bool,
    yaw: f32,
    pitch: f32,
    zoom: f32,
    tick: u64,
    night: bool,
    swing: f32,
    lid: f32,
    large: Option<bool>,
    meal: Option<f32>,
    armor_set: bool,
    pose: Option<u8>,
    state: Option<Block>,
    pin: Option<Block>,
    grip: bool,
    underside: bool,
    neighbors: Neighbors,
}

// A vehicle carries a single wooden chest regardless of the hull material.
fn preview_chest(block: Option<Block>, stack: Option<Stack>) -> Option<Block> {
    if let Some(b) = block {
        return (b.is_chest() || b.is_shulker_box()).then_some(b);
    }
    match VehicleKind::from_item(stack?.id)? {
        VehicleKind::ChestBoat(_) | VehicleKind::ChestCart => Some(Block::Chest),
        _ => None,
    }
}

impl Controls {
    fn chest_size(self, b: Block) -> Block {
        if b.is_chest()
            && b.launch_id() != 240
            && let Some(large) = self.large
        {
            return b.chest_pose(
                b.chest_turn(),
                if large { b.chest_side().max(1) } else { 0 },
            );
        }
        b
    }

    fn stage_y(self) -> i32 {
        if self.underside
            || self.state.is_some_and(|b| {
                (b.is_upper_stair() && self.neighbors.companion(b).is_some())
                    || (b.is_shulker_box() && b.shulker_face() == [0, -1, 0])
            })
        {
            Y + 8
        } else {
            Y
        }
    }

    fn hand(self, stack: Stack, aspect: f32) -> held::Hand {
        let hand = held::Equip::default().view(
            Some(stack),
            self.pose,
            self.swing,
            Vec2::ZERO,
            aspect,
            None,
        );
        if let Some(t) = self.meal.filter(|_| consumable_stack(stack)) {
            hand.eating(stack.id, t)
        } else {
            hand
        }
    }
}

// A fixed column in memory, independent of the player's profiles, worlds,
// preferences or streaming workers. Keep the floor mesh between selections.
const POS: ChunkPos = ChunkPos { x: 0, z: 0 };
const Y: i32 = 104;
const FEET: Vec3 = Vec3::new(8.5, Y as f32, 8.5);

struct Stage {
    state: RenderState,
    gpu: TerrainGpu,
    world: World,
    display: Exhibit,
    pinned: Option<Exhibit>,
}

fn mesh(state: &RenderState, world: &World, columns: &mut Columns) {
    let (vertices, light) = terrain::column_quads(POS, world.loaded(POS).unwrap(), [None; 8]);
    columns.upload(&state.device, POS, &vertices, light);
    columns.set_order(POS, &[POS]);
}

// A pinned first-person background can differ from the model tile.
// Cache the two independently to avoid remeshing while scrubbing a pose.
struct Exhibit {
    columns: Columns,
    placed: Option<(Block, i32, Neighbors)>,
}

// Only the inspected half carries water. Giving its companion the same
// state would hide which of the two cells is actually waterlogged.
fn small_pair(block: Block) -> [Block; 2] {
    let turn = block.plant_turn().unwrap();
    [false, true].map(|upper| {
        Block::small_leaf(
            turn,
            upper,
            block.small_upper() == upper && block.is_waterlogged(),
        )
    })
}

// Hang the specimen from its real support without replacing the floor.
fn hanging_anchor(block: Block) -> Option<Block> {
    if matches!(block.icicle(), Some((true, _))) || block.ice_crystal_facing() == Some([0, -1, 0]) {
        Some(Block::PackedIce)
    } else if block.launch_id() == 4299 && block.workshop_pose().unwrap().0 == 2 {
        Some(Block::Stone)
    } else if matches!(
        block.bell_state(),
        Some((_, rustcraft_voxel::BellMount::Ceiling, _))
    ) {
        Some(Block::Planks)
    } else if matches!(block.launch_id(), 190 | 195 | 196 | 199) {
        Some(match block.launch_id() {
            190 => Block::PaleMossBlock,
            195 => Block::RootedDirt,
            _ => Block::MossBlock,
        })
    } else if let Some(board) = block.sign() {
        use rustcraft_voxel::{signs::Mount, wood};
        match board.mount {
            Mount::Parallel => Some(wood::ALL[board.kind as usize].planks),
            Mount::Converging => Some(Block::IronChain),
            _ => None,
        }
    } else if block.nether_vine() < 0 {
        Some(Block::NetherWartBlock)
    } else if block.hanging_propagule().is_some() {
        Some(Block::MangroveLeaves)
    } else {
        None
    }
}

fn bell_supports(b: Block) -> Vec<[i32; 2]> {
    use rustcraft_voxel::BellMount::*;
    let Some((turn, mount, _)) = b.bell_state() else {
        return vec![];
    };
    let [x, z] = [[0, -1], [1, 0], [0, 1], [-1, 0]][turn as usize];
    match mount {
        SingleWall => vec![[x, z]],
        DoubleWall => vec![[x, z], [-x, -z]],
        _ => vec![],
    }
}

impl Exhibit {
    fn new(state: &RenderState) -> Self {
        Self {
            columns: Columns::new(state),
            placed: None,
        }
    }

    fn place(
        &mut self,
        state: &RenderState,
        world: &mut World,
        block: Block,
        y: i32,
        neighbors: Neighbors,
    ) {
        if self.placed == Some((block, y, neighbors)) {
            return;
        }
        self.placed = Some((block, y, neighbors));
        // Mesh both halves together, then leave the floor clear for pickups.
        let at = [8, y, 8];
        let support = match block.launch_id() {
            59 | 104 | 105 | 180 | 4255 | 4273 | 4274 | 4367 | 4368 | 4371 => Block::Farmland,
            4387 | 4388 => Block::PackedIce,
            81 | 4376 => Block::Sand,
            111 | 4374 => Block::Water,
            115 => Block::SoulSand,
            200 => Block::MossBlock,
            4301 | 4302 => Block::EndStone,
            158 if block.nether_vine() < 0 => Block::Grass,
            158 if matches!(block.variant(), 0 | 2) => Block::CrimsonNylium,
            158 => Block::WarpedNylium,
            _ => Block::Grass,
        };
        // In underside mode the air below the block lets the game's
        // mesher emit its lower faces, including downward devices.
        // The stage is only a block thick. Back the transparent hatchery
        // with sand so its water doesn't look through to the sky below.
        let bed = (y == Y && block == Block::Frogspawn).then(|| {
            let previous = world.get(8, Y - 2, 8);
            world.set(8, Y - 2, 8, Block::Sand);
            previous
        });
        if y == Y {
            world.set(8, Y - 1, 8, support);
        }
        let small = block.launch_id() == 200;
        if matches!(block.launch_id(), 4280 | 4283) {
            // Both halves depend on the other for a coherent silhouette.
            let (lower, upper) = if block == Block::KelpPlant {
                (block, Block::Kelp)
            } else {
                (Block::TallSeagrass, Block::TallSeagrassUpper)
            };
            world.set(8, y, 8, lower);
            world.set(8, y + 1, 8, upper);
        } else if small {
            let [lower, upper] = small_pair(block);
            world.set(8, y, 8, lower);
            world.set(8, y + 1, 8, upper);
        } else if let Some((_, other)) = block.meadow_partner(at) {
            let (bottom, top) = if block.meadow_half() == Some(true) {
                (other, block)
            } else {
                (block, other)
            };
            world.set(8, y, 8, bottom);
            world.set(8, y + 1, 8, top);
        } else {
            world.set(8, y, 8, block);
        }
        if let Some(anchor) = hanging_anchor(block) {
            world.set(8, y + 1, 8, anchor);
        }
        if matches!(block.launch_id(), 64 | 71 | 228) {
            rustcraft_voxel::machines::Machines::default().edit(
                world,
                at,
                [0., 0., 1.],
                [0, -1, 0],
            );
        }
        let moss_walls = Block::MOSS_SIDES
            .into_iter()
            .enumerate()
            .filter_map(|(i, d)| (block.moss_fringe_mask() & (1 << i) != 0).then_some(d));
        for [dx, _, dz] in moss_walls.clone() {
            world.set(8 + dx, y, 8 + dz, Block::Stone);
        }
        // Give a single wall deposit a real support. Leave multi-face
        // samples open so surrounding logs cannot conceal their contents.
        let resin_wall = match block.resin_faces() {
            1 | 2 | 16 | 32 if neighbors == Neighbors::Solo => {
                Some(Block::RESIN_SUPPORTS[block.resin_faces().trailing_zeros() as usize])
            }
            _ => None,
        };
        if let Some([x, _, z]) = resin_wall {
            world.set(8 + x, y, 8 + z, Block::PaleOakLog);
        }
        // Show the mounting plate or angled torch against the selected wall.
        let support_wall = match block.launch_id() {
            4299 if block.workshop_pose().unwrap().0 == 1 => {
                let turn = block.workshop_pose().unwrap().1;
                Some([[0, 0, 1], [-1, 0, 0], [0, 0, -1], [1, 0, 0]][usize::from(turn)])
            }
            4320..=4326 => block.head().filter(|h| h.wall).map(|h| {
                [[0, 0, -1], [1, 0, 0], [0, 0, 1], [-1, 0, 0]][usize::from(h.rotation / 4)]
            }),
            4387 => block.support().filter(|offset| offset[1] == 0),
            75 | 76 | 247 | 4304 => block.support(),
            _ if block.banner().is_some_and(|b| b.wall) => block.support(),
            _ => None,
        };
        if let Some([x, _, z]) = support_wall {
            let support = if block.shelf().is_some() {
                Block::Log
            } else {
                Block::Stone
            };
            world.set(8 + x, y, 8 + z, support);
        }
        let bell_walls = bell_supports(block);
        for [x, z] in &bell_walls {
            world.set(8 + x, y, 8 + z, Block::Stone);
        }
        let partner = block
            .bed_partner(at)
            .or_else(|| block.chest_partner(at))
            .or_else(|| {
                let other = match block.launch_id() {
                    4254 => Block::JungleLog,
                    4273 => Block::Melon,
                    4274 => Block::Pumpkin,
                    _ => return None,
                };
                let [x, z] =
                    [[0, -1], [1, 0], [0, 1], [-1, 0]][usize::from(block.plant_turn().unwrap())];
                Some(([8 + x, y, 8 + z], other))
            });
        if let Some(([x, y, z], other)) = partner {
            world.set(x, y, z, other);
        }
        // The elevated neighbor needs a real riser. The underside camera
        // lifts the whole fixture away from the grass, so use glass feet.
        let step = match neighbors.offsets() {
            [_, [x, 1, z]] => Some((*x, *z)),
            _ => None,
        };
        if let Some((x, z)) = step {
            world.set(8 + x, y, 8 + z, Block::Stone);
            if y != Y {
                world.set(8, y - 1, 8, Block::Glass);
                world.set(8 - x, y - 1, 8 - z, Block::Glass);
            }
        }
        for &[x, dy, z] in neighbors.offsets() {
            world.set(8 + x, y + dy, 8 + z, block);
        }
        neighbors.place_track(world, at, block);
        let turn = neighbors.companion(block);
        if let Some(([x, _, z], other)) = turn {
            world.set(8 + x, y, 8 + z, other);
        }
        mesh(state, world, &mut self.columns);
        if let Some(([x, _, z], _)) = turn {
            world.set(8 + x, y, 8 + z, Block::Air);
        }
        for &[x, dy, z] in neighbors.offsets() {
            world.set(8 + x, y + dy, 8 + z, Block::Air);
        }
        if let Some((x, z)) = step {
            world.set(8 + x, y, 8 + z, Block::Air);
            if y != Y {
                world.set(8, y - 1, 8, Block::Air);
                world.set(8 - x, y - 1, 8 - z, Block::Air);
            }
        }
        if let Some([x, _, z]) = support_wall {
            world.set(8 + x, y, 8 + z, Block::Air);
        }
        if let Some([x, _, z]) = resin_wall {
            world.set(8 + x, y, 8 + z, Block::Air);
        }
        if let Some(([x, y, z], _)) = partner {
            world.set(x, y, z, Block::Air);
        }
        for [dx, _, dz] in moss_walls {
            world.set(8 + dx, y, 8 + dz, Block::Air);
        }
        for [x, z] in bell_walls {
            world.set(8 + x, y, 8 + z, Block::Air);
        }
        world.set(8, y, 8, Block::Air);
        world.set(8, y + 1, 8, Block::Air);
        world.set(8, Y - 1, 8, Block::Grass);
        if let Some(previous) = bed {
            world.set(8, Y - 2, 8, previous);
        }
    }
}

impl Stage {
    #[cfg(not(target_arch = "wasm32"))]
    fn new(ctx: &egui::Context, state: RenderState, art: &Art) -> Self {
        Self::build(state, art, Some(ctx))
    }

    // A 3D preview needs neither a UI context nor the inventory icon pages.
    fn scene(state: RenderState, art: &Art) -> Self {
        Self::build(state, art, None)
    }

    fn build(mut state: RenderState, art: &Art, inventory: Option<&egui::Context>) -> Self {
        state.target_format = wgpu::TextureFormat::Rgba8Unorm;
        let mut gpu = TerrainGpu::new(&state, art, inventory);
        // Explorer previews use the local layer. Named riders use the
        // default peer layer when they have no custom skin.
        let ranger = skin::ranger();
        gpu.upload_skin(&state.queue, 0, ranger.as_raw());
        gpu.upload_skin(&state.queue, 1, ranger.as_raw());
        let mut world = World::new(73);
        for x in 0..WIDTH as i32 {
            for z in 0..WIDTH as i32 {
                world.set(x, Y - 1, z, Block::Grass);
                for y in Y..world.max_y() {
                    world.set(x, y, z, Block::Air);
                }
            }
        }
        mesh(&state, &world, &mut gpu.columns);
        let display = Exhibit::new(&state);
        Self {
            state,
            gpu,
            display,
            world,
            pinned: None,
        }
    }

    fn render(&mut self, image: &Target, entry: Option<&Entry>, view: View, controls: Controls) {
        let stack = entry.map(|e| e.stack);
        let state = &self.state;
        let gpu = &mut self.gpu;
        let showcase = view == View::Model && !controls.grip;
        let hand = view == View::Hand;
        let block = if hand {
            controls.pin
        } else {
            controls
                .state
                .or_else(|| entry?.placed())
                .map(|b| controls.chest_size(b))
        };
        // A wall banner hangs below its anchor. Leave a cell for the hem.
        let lift = i32::from(block.and_then(Block::banner).is_some_and(|b| b.wall));
        let y = if hand { Y } else { controls.stage_y() } + lift;
        gpu.lids = Default::default();
        let angle = controls.lid.clamp(0., 90.).to_radians();
        if showcase && let Some(b) = block.filter(|b| b.is_chest() || b.is_shulker_box()) {
            let angle = if b.is_shulker_box() {
                controls.lid.clamp(0., 270.).to_radians()
            } else {
                angle
            };
            gpu.lids[0] = chest::transform(b, chest::center([8, y, 8], b), angle);
        }
        let mut exhibit = None;
        if let Some(b) = block.filter(|_| showcase || hand) {
            let (display, neighbors) = if hand {
                (
                    self.pinned.get_or_insert_with(|| Exhibit::new(state)),
                    Neighbors::Solo,
                )
            } else {
                (&mut self.display, controls.neighbors)
            };
            debug_assert!(neighbors.supports(b));
            display.place(state, &mut self.world, b, y, neighbors);
            std::mem::swap(&mut gpu.columns, &mut display.columns);
            exhibit = Some(display);
        }
        let placed = exhibit.is_some();
        let aspect = image.aspect;
        let mut life = Life::default();
        let mut subjects = Vec::new();
        let start = if controls.night { 18000 } else { 6000 };
        life.time = start + controls.tick % 3000;
        if view == View::Drop
            && let Some(stack) = stack
        {
            // Fix the initial phase without copying the renderer's bob formula.
            subjects.push(rustcraft_survival::life::ActorView::staged(
                31,
                FEET.to_array(),
                Body::Drop(stack),
                rustcraft_survival::life::Form::Natural,
            ));
        }
        // The terrain reserves cells for signs. The board, post and
        // inscription are supplied by the world's furnishings instead.
        if placed && let Some(board) = block.and_then(Block::sign) {
            use rustcraft_voxel::signs::Mount;
            let at = [8, y, 8];
            let support = match board.mount {
                Mount::Post => Some([8, y - 1, 8]),
                Mount::Wall if block == Some(Block::WallSign) => Some([8, y, 7]),
                Mount::Wall => {
                    let [nx, _, nz] = board.normal();
                    Some([8 - nx as i32, y, 8 - nz as i32])
                }
                Mount::Parallel | Mount::Converging => Some([8, y + 1, 8]),
                Mount::Bracket => None,
            };
            if let Some(p) = support {
                life.furnishings.attachments.insert(at, p);
            }
            life.furnishings.signs.insert(at, Default::default());
        }
        let mut peers = Vec::new();
        if showcase && let Some(stack) = stack {
            if let Some(vehicle) = VehicleKind::from_item(stack.id) {
                seats::stage(&mut subjects, &mut peers, vehicle, controls);
            } else if stack.id == 321 {
                life.furnishings
                    .picture([8, Y, 8], [0, 1], self.world.seed());
            }
        }
        gpu.vehicle_lids(subjects.iter().filter_map(|entity| {
            matches!(
                entity.body,
                Body::Vehicle(VehicleKind::ChestBoat(_) | VehicleKind::ChestCart, _)
            )
            .then_some((entity.id, angle))
        }));
        let isolated = view == View::Model
            && !placed
            && subjects.is_empty()
            && life.furnishings.paintings.is_empty();
        if let Some(s) = stack.filter(|_| view == View::Explorer) {
            peers.push(explorer(s, controls));
        }
        let design = stack.filter(|s| {
            showcase
                && placed
                && s.banner_layers().next().is_some()
                && block.is_some_and(|b| b.launch_id() == s.id)
        });
        if let Some(s) = design {
            life.furnishings.banners.insert([8, y, 8], s);
        }
        let pot = stack.filter(|s| {
            showcase
                && placed
                && s.id == 4328
                && s.meta != 0
                && s.valid()
                && block.is_some_and(|b| b.launch_id() == s.id)
        });
        // Exhibit::place clears the stage after meshing. The actor pass
        // reads the live block for signs, finds, banners, sherds and cages.
        let mut framing = controls;
        if !showcase
            || !subjects
                .iter()
                .any(|e| matches!(e.body, Body::Vehicle(..)) && e.ride().seats.count() != 0)
        {
            framing.riders = [0; 2];
        }
        // Leave room for both stowed blades and the full lid arc, even
        // in square exports. A crew uses its own wider camera below.
        if showcase
            && framing.riders == [0; 2]
            && let Some(kind) = stack.and_then(|s| VehicleKind::from_item(s.id))
        {
            if kind.boat() {
                framing.zoom -= 0.29;
            } else if kind == VehicleKind::ChestCart && angle > 0. {
                framing.zoom -= 0.16;
            }
        }
        // Start at the shoulder for folded elytra. Orbit controls still
        // describe an offset from the initial view, as for other wearables.
        if view == View::Explorer && stack.is_some_and(|s| s.id == 842) {
            framing.yaw -= 2.24;
        }
        let (eye, view_proj) = camera(view, block, aspect, framing);
        // Reinstall particle sources for the actor pass. The terrain
        // preview removes its temporary blocks once the mesh is built.
        let particles = |b: Block| {
            b.is_bubble_column()
                || b.configured_spawner()
                || matches!(b.launch_id(), 4318 | 4319)
                || matches!(b, Block::SporeBlossom | Block::FireflyBush)
                || matches!(b.dried_ghast_state(), Some((_, _, true)))
                || b.honey() == Some(5)
                || b.campfire_lit()
        };
        let actor_block = block.filter(|b| {
            placed
                && (matches!(b.launch_id(), 4389..=4391)
                    || b.is_sign()
                    || b.test_status().is_some_and(|s| s > 0)
                    || b.brush_face().is_some()
                    || design.is_some()
                    || pot.is_some()
                    || particles(*b)
                    || b.bell_state().is_some())
        });
        // Powered previews show the same initial strike as an in-game edge.
        if matches!(actor_block.and_then(Block::bell_state), Some((_, _, true))) {
            life.notes.push(rustcraft_voxel::machines::Note {
                at: [8, y, 8],
                tick: life.time.saturating_sub(controls.tick),
                instrument: rustcraft_voxel::machines::Instrument::Chime,
                pitch: 12,
            });
        }
        let neighbors = if hand {
            Neighbors::Solo
        } else {
            controls.neighbors
        };
        let actor_cells = std::iter::once([0; 3]).chain(neighbors.offsets().iter().copied());
        if let Some(b) = actor_block {
            for [x, dy, z] in actor_cells.clone() {
                self.world.set(8 + x, y + dy, 8 + z, b);
                if let Some(stack) = pot {
                    life.furnishings.pots.insert([8 + x, y + dy, 8 + z], stack);
                }
            }
        }
        // A model exhibits its own guide. A pinned first-person view
        // reproduces the live matching-tool filter, including a wrong hand.
        let indicator = if hand {
            stack.map(|s| s.id)
        } else {
            actor_block.map(Block::launch_id)
        };
        gpu.indicators(
            state,
            &self.world,
            eye,
            indicator.filter(|id| matches!(id, 4389..=4391)),
            &[],
        );
        gpu.update_actors(
            &state.device,
            &state.queue,
            ActorFrame {
                cages: life
                    .cage_views(&self.world, [8.5, y as f32 + 0.5, 8.5])
                    .into(),
                local_craft: false,
                #[cfg(feature = "item-studio")]
                shot_seats: None,
                campfires: &[],
                peers: &peers,
                entities: &subjects,
                courting: &[],
                leads: &[],
                village: None,
                horses: None,
                fish: None,
                elixirs: None,
                notes: &life.notes,
                devices: life
                    .machines
                    .audible_devices(life.time, [8.5, y as f32 + 0.5, 8.5])
                    .collect(),
                listener: match actor_block {
                    Some(b) if particles(b) => (eye - Vec3::Y * 1.62).into(),
                    Some(_) => [8.5, y as f32 + 0.5, 8.5],
                    None => [0.; 3],
                },
                view_yaw: 0.,
                encounter: &Default::default(),
                furnishings: &life.furnishings,
                daylight: life.daylight(),
                tick: life.time,
                world: &self.world,
            },
        );
        if actor_block.is_some() {
            for [x, dy, z] in actor_cells {
                self.world.set(8 + x, y + dy, 8 + z, Block::Air);
            }
        }
        let scene = Landscape {
            player_offset: Some(glam::Vec3::ZERO),
            hand: stack
                .filter(|_| view == View::Hand)
                .map(|s| controls.hand(s, aspect)),
            view: view_proj,
            eye,
            clock: life.time,
            daylight: life.daylight(),
            dimension: Default::default(),
            medium: Block::Air,
            vision: Default::default(),
            clouds: false,
            radius: 8,
            damage: 0.,
            target: None,
            light: None,
            resolution: 100,
            benchmark_drawn: None,
        };
        let mut camera = super::CameraUniform::new(&scene, 1.);
        // The 3,000-tick lighting preview repeats mid-cycle for the gateway.
        camera.gateway_clock(start.wrapping_add(controls.tick));
        scene.upload_camera(gpu, &state.device, &state.queue, camera, None);
        if isolated && let Some(stack) = stack {
            centered_model(&mut gpu.hand_vertices, stack, aspect, controls);
            gpu.columns
                .illuminate_at(&mut gpu.hand_vertices, eye.to_array());
            upload_mesh(
                &mut gpu.hand,
                &gpu.hand_vertices,
                &state.device,
                &state.queue,
            );
        }
        let mut encoder = state.device.create_command_encoder(&Default::default());
        {
            let mut pass = image.begin(&mut encoder);
            if isolated {
                pass.set_bind_group(0, &gpu.bindings.group, &[]);
                scene.draw_hand(gpu, &mut pass);
            } else {
                scene.draw(gpu, &mut pass);
            }
        }
        state.queue.submit([encoder.finish()]);
        if let Some(display) = exhibit {
            std::mem::swap(&mut gpu.columns, &mut display.columns);
        }
    }
}

fn explorer(stack: Stack, controls: Controls) -> Peer {
    let mut armor = [0; 4];
    let trophy = Block::from_launch_id(stack.id).is_some_and(Block::is_head);
    let wearable =
        trophy || matches!(stack.id, 4256 | 842) || item_art::armor_tile(stack.id).is_some();
    if trophy || matches!(stack.id, 4256 | rustcraft_survival::alchemy::SHELL) {
        armor[0] = stack.id;
    } else if stack.id == 842 {
        armor[1] = stack.id;
    } else if wearable {
        let slot = u16::from(
            rustcraft_survival::equipment(stack.id)
                .armor_slot()
                .unwrap(),
        );
        if controls.armor_set {
            armor = std::array::from_fn(|i| stack.id - slot + i as u16);
        } else {
            armor[usize::from(slot)] = stack.id;
        }
    }
    let gesture = controls
        .meal
        .filter(|_| consumable_stack(stack))
        .map(|t| {
            let activity = Activity::Eating {
                started: 0,
                item: stack.id,
                slot: 0,
            };
            Interaction {
                activity,
                ..Default::default()
            }
            .gesture((t * meal_ticks(stack.id) as f32).round() as u64)
        })
        .unwrap_or_default();
    Peer {
        session: 0,
        epoch: 0,
        gesture,
        name: String::new(),
        feet: FEET.to_array(),
        yaw: 0.,
        pitch: 0.,
        armor,
        held: (!wearable).then_some(stack),
        swing: if controls.swing == 0. {
            0
        } else {
            (6. * (1. - controls.swing)).round() as u8
        },
        offhand: None,
        weapon_pose: controls.pose,
        sneak: false,
        skin: None,
    }
}

// An unturned shelf is mounted on the south wall and opens north.
fn shelf_yaw(block: Block) -> f32 {
    std::f32::consts::PI - f32::from(block.storage_turn()) * std::f32::consts::FRAC_PI_2
}

fn wall_yaw([x, _, z]: [i32; 3]) -> f32 {
    (-(x as f32)).atan2(-(z as f32))
}

fn camera(view: View, block: Option<Block>, aspect: f32, controls: Controls) -> (Vec3, Mat4) {
    if view == View::Hand
        && let Some(target) = controls.pin
    {
        // Look down from the standing player's actual eye and FOV. Step
        // close to see over the cauldron rim even at its lowest waterline.
        let (height, distance): (f32, f32) = if target.launch_id() == 118 {
            (0.79, 1.12)
        } else if target.is_banner()
            || (matches!(target.launch_id(), 64 | 71 | 228) && !target.is_upper_door())
        {
            (1., 2.25)
        } else if target.bed_partner([8, Y, 8]).is_some() {
            (0.35, 2.6)
        } else {
            (0.5, 1.8)
        };
        let distance = (distance / controls.zoom.exp()).clamp(1.05, 4.5);
        let mut player = rustcraft_voxel::player::Player::new(73);
        let mut yaw = controls.yaw;
        if let Some([x, 0, z]) = target.ice_crystal_facing() {
            yaw += (x as f32).atan2(z as f32) + 0.92;
        }
        if target.is_wood_shelf() {
            yaw += shelf_yaw(target);
        }
        if matches!(target.launch_id(), 75 | 76)
            && let Some(support) = target.support()
        {
            yaw += wall_yaw(support);
        }
        player.feet = (FEET + Quat::from_rotation_y(yaw) * Vec3::Z * distance).to_array();
        player.yaw = -yaw;
        let aim = (FEET.y + height - player.eye().y).atan2(distance);
        player.pitch = (aim - controls.pitch).clamp(-1.55, 1.55);
        return (player.eye(), player.camera(aspect));
    }
    let (mut focus, distance, mut yaw, mut pitch) = match view {
        View::Model if controls.riders != [0; 2] && !controls.grip => {
            (FEET + Vec3::Y * 0.72, 3.8, 1.29, 0.32)
        }
        View::Model => (FEET + Vec3::Y * 0.47, 2.85, 0.62, 0.45),
        View::Drop => (FEET + Vec3::Y * 0.25, 0.91, -0.32, 0.38),
        View::Explorer if block.is_some_and(|b| b.launch_id() == 4321) => {
            (FEET + Vec3::Y, 3.65, 2.65, 0.14)
        }
        View::Explorer => (FEET + Vec3::Y * 0.92, 3.5, 2.65, 0.14),
        View::Hand => (FEET + Vec3::Y * 1.32, 1., 0., 0.3),
    };
    let mut distance = distance;
    if view == View::Model
        && !controls.grip
        && let Some(b) = block
    {
        focus.y += (controls.stage_y() - Y) as f32;
        if b == Block::EnchantingTable {
            focus.y += 0.13;
        }
        if b.is_shulker_box() {
            let axis = Vec3::from(b.shulker_face().map(|n| n as f32));
            focus = chest::center([8, controls.stage_y(), 8], b) + axis * 0.25;
            distance = 3.5;
        }
        if b.is_chest() {
            focus = chest::center([8, controls.stage_y(), 8], b) + Vec3::Y * 0.32;
            distance = if b.chest_side() == 0 { 3.25 } else { 4.25 };
        }
        if let Some((turn, _, _)) = b.dried_ghast_state() {
            yaw += std::f32::consts::PI - f32::from(turn) * std::f32::consts::FRAC_PI_2;
            focus.y -= 0.14;
            distance = if b.is_waterlogged() { 2.85 } else { 1.95 };
        }
        if b == Block::Frogspawn {
            focus.y -= 0.43;
            pitch = 1.12;
            distance = 2.3;
        }
        if let Some((count, _)) = b.turtle_eggs() {
            focus.y -= 0.26;
            distance = if count == 1 { 1.15 } else { 2.1 };
        }
        if b.is_wood_shelf() {
            let angle = shelf_yaw(b);
            yaw += angle;
            focus -= Quat::from_rotation_y(angle) * Vec3::Z * 0.34;
            pitch = 0.24;
            distance = 2.45;
        }
        if let Some(head) = b.head() {
            pitch = 0.27;
            distance = if matches!(b.launch_id(), 4321 | 4322) {
                1.84
            } else {
                1.45
            };
            if head.wall {
                let angle = -(head.rotation as f32) * std::f32::consts::TAU / 16.;
                yaw += angle;
                focus -= Quat::from_rotation_y(angle) * Vec3::Z * 0.20;
            } else {
                focus.y -= if b.launch_id() == 4321 { 0.13 } else { 0.21 };
            }
        }
        if let Some((_, large)) = b.shelf() {
            let [x, _, z] = b.support().unwrap();
            yaw += (-(x as f32)).atan2(-(z as f32));
            focus += Vec3::new(x as f32, 0., z as f32) * if large { 0.0625 } else { 0.25 };
            distance = if large { 2.65 } else { 2. };
        }
        if matches!(b.launch_id(), 4284 | 4285) {
            focus.y -= 0.27;
            pitch = 0.76;
        }
        if let Some(banner) = b.banner() {
            focus.y += 0.53;
            distance = 3.85;
            pitch = 0.19;
            if banner.wall {
                let normal = Vec3::from(banner.normal());
                focus -= normal * 0.35;
                yaw = normal.x.atan2(normal.z) + 0.38;
            }
        } else if matches!(b.launch_id(), 4254 | 4256 | 4273 | 4274) {
            let angle = f32::from(b.plant_turn().unwrap()) * std::f32::consts::FRAC_PI_2;
            yaw -= angle;
            match b.launch_id() {
                4256 => yaw += std::f32::consts::PI,
                4254 => {
                    focus += Quat::from_rotation_y(-angle) * Vec3::new(0., 0.08, -0.23);
                    distance = 1.95;
                }
                _ => {
                    focus += Quat::from_rotation_y(-angle) * Vec3::new(0., -0.08, -0.43);
                    yaw += 0.51;
                    distance = 3.4;
                }
            }
        }
        if matches!(b.launch_id(), 75 | 76 | 247)
            && let Some([x, _, z]) = b.support()
        {
            // Look from the free side, independently of the mounting wall.
            yaw += wall_yaw([x, 0, z]);
            if b.launch_id() == 247 {
                focus += Vec3::new(x as f32 * 0.19, -0.17, z as f32 * 0.19);
                distance = 1.6;
            } else {
                focus += Vec3::new(x as f32 * 0.375, 0.12, z as f32 * 0.375);
                distance = 1.8;
            }
        }
        if let Some((turn, mount, _)) = b.bell_state() {
            use rustcraft_voxel::BellMount::*;
            pitch = 0.14;
            yaw = if matches!(mount, SingleWall | DoubleWall) {
                1.34
            } else {
                0.3
            } - f32::from(turn) * std::f32::consts::FRAC_PI_2;
        }
        if b.launch_id() == 4289 {
            pitch = 1.02;
        }
        if b.launch_id() == 4290 {
            pitch = 0.62;
        }
        if let Some((1, turn)) = b.workshop_pose() {
            // View the axle from the exposed side of the wall.
            yaw += std::f32::consts::PI - f32::from(turn) * std::f32::consts::FRAC_PI_2;
        }
        if b.launch_id() == 247 {
            let [x, _, z] = b.support().unwrap();
            // Look from the front of the hook, independently of its wall.
            yaw += (-(x as f32)).atan2(-(z as f32));
            focus += Vec3::new(x as f32 * 0.19, -0.17, z as f32 * 0.19);
            distance = 1.6;
        }
        if b.resin_faces().count_ones() == 1 && controls.neighbors == Neighbors::Solo {
            let [x, y, z] = Block::RESIN_SUPPORTS[b.resin_faces().trailing_zeros() as usize];
            focus += Vec3::new(x as f32, y as f32, z as f32) * 0.45;
            if y == 0 {
                yaw = (-(x as f32)).atan2(-(z as f32)) + 0.35;
                pitch = 0.24;
            } else {
                pitch = 1.1;
            }
            distance = 2.45;
        }
        if b.is_flower_pot() {
            let empty = b.potted_plant().is_none();
            focus.y -= if empty { 0.3 } else { 0.05 };
            distance = if empty { 1.55 } else { 2.65 };
        }
        if let Some([x, y, z]) = b.ice_crystal_facing() {
            distance = 2.0;
            if y == 0 {
                yaw = (x as f32).atan2(z as f32) + 1.15;
                pitch = 0.12;
                focus -= Vec3::new(x as f32, 0., z as f32) * 0.23;
            } else {
                focus.y -= 0.25 * y as f32;
                pitch = if y < 0 { 0.04 } else { 0.31 };
            }
        }
        if let Some((down, _)) = b.icicle() {
            yaw = 0.29;
            pitch = if down { 0.07 } else { 0.22 };
            distance = 2.55;
        }
        if b.launch_id() == 248 && controls.neighbors == Neighbors::Solo {
            focus.y -= 0.38;
            pitch = 0.85;
            distance = 1.25;
        }
        if matches!(b.launch_id(), 200 | 4280 | 4283) || b.meadow_half().is_some() {
            focus.y += 0.51;
            distance = 3.9;
        }
        if controls.underside {
            pitch = -0.98;
        } else if b.workshop_pose().is_some_and(|(mount, _)| mount == 2) {
            pitch = 0.08;
        } else if hanging_anchor(b).is_some() && b.is_garden() {
            pitch = 0.12;
            distance = 3.3;
        } else if b.flower_count().is_some() {
            focus.y -= 0.4;
            pitch = 1.04;
            distance = 2.45;
        } else if b.launch_id() == 198 {
            pitch = 0.88;
        } else if b.launch_id() == 118 {
            // Clear the front wall even when only one measure remains.
            pitch = 0.94;
        }
        match controls.neighbors {
            Neighbors::Wall => {
                focus.y = FEET.y + (controls.stage_y() - Y) as f32 + 1.5;
                yaw = 0.18;
                pitch = if controls.underside { -0.55 } else { 0.16 };
                distance = 5.85;
            }
            Neighbors::Floor => {
                yaw = 0.16;
                pitch = if controls.underside { -1.22 } else { 1.22 };
                distance = 6.35;
            }
            Neighbors::Solo => {}
            Neighbors::InnerLeft
            | Neighbors::InnerRight
            | Neighbors::OuterLeft
            | Neighbors::OuterRight => {
                if let Some((offset, _)) = controls.neighbors.companion(b) {
                    focus += Vec3::from(offset.map(|v| v as f32)) * 0.5;
                    let facing = b.stair().unwrap().facing;
                    yaw = 0.72 - f32::from(facing) * std::f32::consts::FRAC_PI_2;
                    pitch = if controls.stage_y() > Y { -0.85 } else { 0.85 };
                    distance = 4.35;
                }
            }
            Neighbors::RiseEast
            | Neighbors::RiseWest
            | Neighbors::RiseNorth
            | Neighbors::RiseSouth => {
                pitch = if controls.underside { -0.52 } else { 0.52 };
                yaw = match controls.neighbors {
                    Neighbors::RiseEast => -0.47,
                    Neighbors::RiseWest => 0.47,
                    Neighbors::RiseSouth => 2.04,
                    _ => 1.10,
                };
                distance = 5.5;
            }
            _ => {
                if matches!(b.launch_id(), 27 | 28 | 66 | 211) {
                    focus.y -= 0.4;
                }
                distance = 5.1;
            }
        }
        if matches!(b.launch_id(), 64 | 71 | 228) && !b.is_upper_door() {
            focus.y += 0.5;
            distance = 4.1;
        }
        if let Some(([x, _, z], _)) = b.bed_partner([8, Y, 8]) {
            focus += Vec3::new((x - 8) as f32, -0.3, (z - 8) as f32) * 0.5;
            distance = 3.65;
        }
    }
    let hand = view == View::Hand;
    let low = if pitch < 0. { -1.55 } else { 0.025 };
    let pitch = (pitch + controls.pitch).clamp(low, 1.55);
    let orbit = Quat::from_rotation_y(yaw + controls.yaw) * Quat::from_rotation_x(-pitch);
    let eye = focus + orbit * Vec3::Z * distance / aspect.min(1.);
    let fov = if hand {
        70_f32.to_radians()
    } else {
        0.68 / controls.zoom.exp()
    };
    let projection = Mat4::perspective_rh(fov, aspect, 0.025, 260.);
    (eye, projection * Mat4::look_at_rh(eye, focus, Vec3::Y))
}

// Center the unposed grip mesh without changing its shape or material.
// The separate first-person view keeps the actual wrist crop and projection.
fn centered_model(out: &mut Vec<terrain::Vertex>, stack: Stack, aspect: f32, controls: Controls) {
    // Polearms point along -Z in a wrist pose. Inspect them broadside
    // so the tines are separated and the point clears the grip. Tilt
    // the crossbow to expose both the stock and the loaded channel.
    let rest = match stack.id {
        531 | 533..=539 => {
            Quat::from_rotation_z(0.88)
                * Quat::from_rotation_y(-std::f32::consts::FRAC_PI_2)
                * Quat::from_rotation_z(std::f32::consts::FRAC_PI_2)
        }
        262 | 280 | 352 | 369 | 581 | 582 | 591 => Quat::from_rotation_z(-0.56),
        704 => Quat::from_rotation_x(0.29) * Quat::from_rotation_y(0.5),
        532 => Quat::from_rotation_x(0.83) * Quat::from_rotation_y(-0.32),
        _ => Quat::IDENTITY,
    };
    let rotation = Quat::from_rotation_x(0.12 + controls.pitch)
        * Quat::from_rotation_y(-0.28 - controls.yaw)
        * rest;
    held::inspect_model(
        out,
        Some(stack),
        controls.pose,
        false,
        Vec3::ZERO,
        Quat::IDENTITY,
        1.,
    );
    let (mut low, mut high) = (Vec3::splat(f32::INFINITY), Vec3::splat(f32::NEG_INFINITY));
    for v in out.iter() {
        let p = Vec3::from(v.pos);
        low = low.min(p);
        high = high.max(p);
    }
    // Fit the *unrotated* mesh to a sphere so spinning a thin item does
    // not change scale or pull the camera through it. The hand projection
    // uses a focal length of 1.6 and a near plane at three source texels.
    let center = (low + high) * 0.5;
    let radius = out
        .iter()
        .map(|v| (Vec3::from(v.pos) - center).length_squared())
        .fold(0., f32::max)
        .sqrt();
    let focal = 1.6 / (0.85 * aspect.min(1.) * controls.zoom.exp());
    let depth = (radius * focal.hypot(1.)).max(radius + 3.1);
    for v in out {
        v.pos = (rotation * (Vec3::from(v.pos) - center) - Vec3::Z * depth).to_array();
    }
}

struct Target {
    color: wgpu::TextureView,
    depth: wgpu::TextureView,
    aspect: f32,
}

fn texture(
    device: &wgpu::Device,
    [width, height]: [u32; 2],
    format: wgpu::TextureFormat,
    extra: wgpu::TextureUsages,
) -> wgpu::Texture {
    device.create_texture(&wgpu::TextureDescriptor {
        label: Some("Studio"),
        size: wgpu::Extent3d {
            width,
            height,
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format,
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | extra,
        view_formats: if format == wgpu::TextureFormat::Rgba8Unorm {
            &[wgpu::TextureFormat::Rgba8UnormSrgb]
        } else {
            &[]
        },
    })
}

impl Target {
    fn new(state: &RenderState, size: [u32; 2]) -> (Self, egui::TextureId) {
        // The game writes display-ready RGB to an unorm attachment. egui
        // expects to sample linear RGB and applies its own gamma transfer.
        let frame = texture(
            &state.device,
            size,
            state.target_format,
            wgpu::TextureUsages::TEXTURE_BINDING,
        );
        let color = frame.create_view(&Default::default());
        let sampled = frame.create_view(&wgpu::TextureViewDescriptor {
            format: Some(wgpu::TextureFormat::Rgba8UnormSrgb),
            ..Default::default()
        });
        let depth = texture(
            &state.device,
            size,
            wgpu::TextureFormat::Depth24Plus,
            wgpu::TextureUsages::empty(),
        )
        .create_view(&Default::default());
        let id = state.renderer.write().register_native_texture(
            &state.device,
            &sampled,
            wgpu::FilterMode::Linear,
        );
        (
            Self {
                color,
                depth,
                aspect: size[0] as f32 / size[1] as f32,
            },
            id,
        )
    }

    fn begin<'a>(&self, encoder: &'a mut wgpu::CommandEncoder) -> wgpu::RenderPass<'a> {
        encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
            label: Some("Studio scene"),
            color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                view: &self.color,
                resolve_target: None,
                ops: wgpu::Operations {
                    load: wgpu::LoadOp::Clear(wgpu::Color {
                        r: 0.12,
                        g: 0.15,
                        b: 0.18,
                        a: 1.,
                    }),
                    store: wgpu::StoreOp::Store,
                },
            })],
            depth_stencil_attachment: Some(wgpu::RenderPassDepthStencilAttachment {
                view: &self.depth,
                stencil_ops: None,
                depth_ops: Some(wgpu::Operations {
                    load: wgpu::LoadOp::Clear(1.),
                    store: wgpu::StoreOp::Discard,
                }),
            }),
            ..Default::default()
        })
    }
}

fn slot(p: &egui::Painter, rect: egui::Rect, stack: Stack) {
    p.rect_filled(rect, 2., egui::Color32::from_rgb(43, 44, 61));
    item_art::paint_slot(p, rect, rustcraft_survival::Slot::Belt(0), Some(stack));
}
