//! Shared native/WebGPU inspection of generator output. Only selection and
//! section changes rebuild meshes. Orbiting never re-runs world generation.
use super::*;
use anyhow::{Context, Result};
use glam::IVec3;
use rustcraft_survival::eggs::{Egg, configured};
use rustcraft_voxel::{
    Column,
    structures::{Kind, Preview as Sample, catalog, preview},
};

#[cfg(not(target_arch = "wasm32"))]
mod desktop;
#[cfg(not(target_arch = "wasm32"))]
pub(super) use desktop::{Workbench, capture};

/// Export final visible occupancy in the same coordinate system as the
/// inspector. Event builders can overwrite a position as the plan develops.
#[cfg(not(target_arch = "wasm32"))]
pub(super) fn data(index: usize) -> Result<serde_json::Value> {
    use serde_json::json;
    let &kind = catalog().get(index).context("Unknown structure index")?;
    let sample = preview(kind);
    let occupied: std::collections::BTreeMap<_, _> = sample.blocks.into_iter().collect();
    let blocks: Vec<_> = occupied
        .into_iter()
        .filter(|(_, b)| *b != Block::Air)
        .map(|(pos, b)| {
            let mut cell = json!({"pos": pos, "state": format!("{b:?}")});
            if let Some(egg) = configured(b) {
                cell["spawnEgg"] = json!({"name": egg.name, "meta": egg.meta});
            }
            cell
        })
        .collect();
    Ok(json!({
        "name": kind.name(), "seed": sample.seed, "origin": sample.origin,
        "realm": kind.realm(), "blocks": blocks,
    }))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Choice {
    Start(Kind),
    Piece(&'static str, usize),
}

impl From<Kind> for Choice {
    fn from(value: Kind) -> Self {
        Self::Start(value)
    }
}

fn choices() -> &'static [Choice] {
    static ROWS: std::sync::LazyLock<Vec<Choice>> = std::sync::LazyLock::new(|| {
        let mut rows = catalog()
            .iter()
            .copied()
            .map(Choice::Start)
            .collect::<Vec<_>>();
        for piece in rustcraft_voxel::templates::catalog() {
            for variant in 0..piece.variants() {
                if piece.visible(variant) {
                    rows.push(Choice::Piece(piece.name(), variant));
                }
            }
        }
        rows
    });
    &ROWS
}

impl Choice {
    fn name(self) -> String {
        match self {
            Self::Start(k) => k.name().into(),
            Self::Piece(name, 0) => name.into(),
            Self::Piece(name, i) => format!("{name} [palette {i}]"),
        }
    }

    fn realm(self) -> &'static str {
        match self {
            Self::Start(k) => k.realm(),
            Self::Piece(..) => "Pieces",
        }
    }

    fn special(self) -> &'static str {
        match self {
            Self::Start(k) => k.special(),
            Self::Piece(..) => "Template detail",
        }
    }

    fn sample(self) -> Sample {
        let (name, variant) = match self {
            Self::Start(kind) => return preview(kind),
            Self::Piece(name, i) => (name, i),
        };
        let piece = rustcraft_voxel::templates::get(name).unwrap();
        let [w, h, d] = piece.size();
        let mut blocks = Vec::new();
        piece.preview(variant as u64, 0, |[x, y, z], b| {
            if b != Block::Air {
                blocks.push(([x - w / 2, y, z - d / 2], b));
            }
        });
        let distance = |[x, y, z]: [i32; 3]| x.abs() + (y - h / 2).abs() + z.abs();
        let interior = blocks.iter().min_by_key(|(p, _)| distance(*p)).unwrap().0;
        let focus = blocks
            .iter()
            .min_by_key(|(p, b)| {
                let priority = match b {
                    Block::Chest | Block::Spawner => 0,
                    Block::GoldBlock | Block::Bookshelf | Block::CraftingTable => 1,
                    _ => 2,
                };
                (priority, distance(*p))
            })
            .unwrap()
            .0;
        Sample {
            seed: 0,
            origin: [0, 1, 0],
            radius: w.max(d),
            blocks,
            focus,
            interior,
        }
    }
}

#[cfg(not(target_arch = "wasm32"))]
pub(super) fn piece_data(name: &str, variant: usize) -> Result<serde_json::Value> {
    use serde_json::json;
    let piece = rustcraft_voxel::templates::get(name).context("Unknown template")?;
    anyhow::ensure!(variant < piece.variants(), "Unknown palette");
    let mut blocks = Vec::new();
    piece.source(variant as u64, |pos, state, marker| {
        let mut cell = json!({"pos":pos,"state":state});
        if !marker.is_empty() {
            cell["marker"] = json!(marker);
        }
        blocks.push(cell);
    });
    Ok(json!({"name":name,"palette":variant,"size":piece.size(),"blocks":blocks}))
}

pub(super) fn listing(pieces: bool) -> serde_json::Value {
    choices()
        .iter()
        .enumerate()
        .filter(|(_, kind)| matches!(kind, Choice::Piece(..)) == pieces)
        .map(|(index, kind)| {
            serde_json::json!({
                "index": index,
                "key": format!("structure:{}", kind.name()),
                "name": kind.name(),
                "realm": kind.realm(),
                "special": kind.special()
            })
        })
        .collect()
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Angle {
    #[default]
    Global,
    Outside,
    Inside,
    Special,
}

const ANGLES: [(Angle, &str); 4] = [
    (Angle::Global, "Global"),
    (Angle::Outside, "Outside"),
    (Angle::Inside, "Inside"),
    (Angle::Special, "Special"),
];

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub(super) struct Camera {
    angle: Angle,
    pub yaw: f32,
    pub pitch: f32,
    pub zoom: f32,
    pub night: bool,
    pub layer: i32,
}

impl Camera {
    #[cfg(target_arch = "wasm32")]
    pub fn from_index(index: usize) -> Result<Self> {
        Ok(Self {
            angle: ANGLES.get(index).context("Unknown structure view")?.0,
            ..Self::default()
        })
    }

    fn section(self, has_cages: bool) -> Section {
        match self.angle {
            Angle::Global | Angle::Outside => Section::Whole,
            Angle::Inside => Section::Interior(self.layer.clamp(0, 6)),
            Angle::Special if has_cages => Section::Cage(self.layer.clamp(0, 6)),
            Angle::Special => Section::Detail(self.layer.clamp(0, 6)),
        }
    }

    // Project all eight corners onto the camera basis. Using the perspective
    // depth of each corner keeps tall spires and long galleries in frame.
    fn matrix(self, bounds: Bounds, aspect: f32) -> (Vec3, Mat4) {
        let (yaw, pitch) = match self.angle {
            Angle::Global => (2.36, 0.74),
            Angle::Outside => (2.63, 0.26),
            Angle::Inside => (2.96, 0.89),
            Angle::Special => (2.48, 0.65),
        };
        let q = Quat::from_rotation_y(yaw + self.yaw)
            * Quat::from_rotation_x(-(pitch + self.pitch).clamp(-1.5, 1.5));
        let forward = q * Vec3::Z;
        let center = (bounds.low + bounds.high) * 0.5;
        let fov = 38f32.to_radians();
        let slope = (fov * 0.5).tan();
        let mut half = 0f32;
        let mut distance = 0f32;
        for corner in bounds.corners() {
            let p = q.inverse() * (corner - center);
            let extent = (p.x.abs() / aspect).max(p.y.abs()) * 1.12;
            half = half.max(extent);
            distance = distance.max(p.z + extent / slope);
        }
        let scale = (-self.zoom).exp();
        let projection = if self.angle == Angle::Global {
            half *= scale;
            distance = (bounds.high - bounds.low).length().max(4.);
            Mat4::orthographic_rh(-half * aspect, half * aspect, -half, half, 0.05, 512.)
        } else {
            distance *= scale;
            Mat4::perspective_rh(fov, aspect, 0.05, 768.)
        };
        let eye = center + forward * distance;
        (eye, projection * Mat4::look_at_rh(eye, center, Vec3::Y))
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Section {
    Whole,
    Interior(i32),
    Detail(i32),
    Cage(i32),
}

impl Section {
    fn accepts(self, sample: &Sample, cell: [i32; 3]) -> bool {
        let (anchor, width, depth, layer) = match self {
            Self::Whole => return true,
            Self::Interior(n) => (sample.interior, 7, 3, n),
            Self::Detail(n) => (sample.focus, 3, 2, n),
            Self::Cage(n) => {
                // Special looks from +X, -Z. Keep the plinth and rear wall,
                // opening both near faces and the roof above the miniature.
                let [x, y, z] = (IVec3::from(cell) - IVec3::from(sample.focus)).to_array();
                return x.abs() <= 1
                    && (0..=1).contains(&z)
                    && (-1..=n).contains(&y)
                    && (y < 0 || z > 0 || x < 0 || cell == sample.focus);
            }
        };
        let [x, y, z] = (IVec3::from(cell) - IVec3::from(anchor)).to_array();
        x.abs() <= width && (-1..=width).contains(&z) && (-depth..=layer).contains(&y)
    }
}

#[derive(Clone, Copy, Debug)]
struct Bounds {
    low: Vec3,
    high: Vec3,
}

impl Bounds {
    fn corners(self) -> [Vec3; 8] {
        std::array::from_fn(|i| {
            Vec3::new(
                if i & 1 == 0 { self.low.x } else { self.high.x },
                if i & 2 == 0 { self.low.y } else { self.high.y },
                if i & 4 == 0 { self.low.z } else { self.high.z },
            )
        })
    }
}

fn stage_cells(sample: &Sample, section: Section) -> Option<(World, Bounds)> {
    let mut world = World::new(sample.seed);
    let mut bounds = Bounds {
        low: Vec3::splat(f32::INFINITY),
        high: Vec3::splat(f32::NEG_INFINITY),
    };
    for &(p, block) in &sample.blocks {
        if !section.accepts(sample, p) {
            continue;
        }
        let [x, dy, z] = p;
        let y = sample.origin[1] + dy;
        let pos = ChunkPos::at(x, z);
        if world.loaded(pos).is_none() {
            world.install(pos, Column::empty_for(world.generator()));
        }
        if world.set(x, y, z, block) {
            let v = Vec3::new(x as f32, y as f32, z as f32);
            bounds.low = bounds.low.min(v);
            bounds.high = bounds.high.max(v + Vec3::ONE);
        }
    }
    bounds.low.is_finite().then_some((world, bounds))
}

struct Model {
    section: Section,
    bounds: Bounds,
    columns: Columns,
    positions: Vec<ChunkPos>,
    cages: Vec<(Vec3, Egg)>,
}

fn displayed_egg(block: Block) -> Option<Egg> {
    match block.trial_state() {
        Some((cage, _, 1 | 2)) => configured(cage),
        None if block.configured_spawner() => configured(block),
        _ => None,
    }
}

impl Model {
    fn build(state: &RenderState, site: &Site, section: Section) -> Self {
        let sample = &site.sample;
        // A cut through an empty level (e.g. an open-air platform) must
        // still show the site. Never invent cells around sparse samples.
        let (world, bounds) = stage_cells(sample, section)
            .or_else(|| stage_cells(sample, Section::Whole))
            .expect("structure sample contains blocks");
        let cages = site
            .cages
            .iter()
            .filter_map(|&([x, y, z], egg)| {
                let cell = [x, sample.origin[1] + y, z];
                (displayed_egg(world.loaded_block(cell)?)?.preset == egg.preset)
                    .then(|| (Vec3::from(cell.map(|n| n as f32 + 0.5)), egg))
            })
            .collect();
        let mut columns = Columns::new(state);
        let positions: Vec<_> = world.loaded_positions().collect();
        for &pos in &positions {
            let sides = terrain::neighbors(pos).map(|p| world.loaded(p));
            let (quads, light) = terrain::column_quads(pos, world.loaded(pos).unwrap(), sides);
            columns.upload(&state.device, pos, &quads, light);
        }
        Self {
            section,
            bounds,
            columns,
            positions,
            cages,
        }
    }

    fn draw(&mut self, stage: &mut Stage, target: &Target, camera: Camera) {
        // Look through the bars at the creature's face, below the top lattice.
        let mut camera = camera;
        if matches!(self.section, Section::Cage(_)) {
            camera.pitch -= 0.4;
            camera.yaw += 0.3;
        }
        let (eye, view) = camera.matrix(self.bounds, target.aspect);
        // The translucent pass visits columns in reverse distance order.
        let center = ChunkPos::at(eye.x.floor() as i32, eye.z.floor() as i32);
        self.positions
            .sort_unstable_by_key(|p| ((p.x - center.x).pow(2) + (p.z - center.z).pow(2), *p));
        self.columns.set_order(center, &self.positions);
        let state = &stage.state;
        let gpu = &mut stage.gpu;
        let scene = Landscape {
            view,
            eye,
            clock: if camera.night { 18000 } else { 6000 },
            daylight: if camera.night { 0.16 } else { 1. },
            hand: None,
            player_offset: None,
            vision: Default::default(),
            clouds: false,
            medium: Block::Air,
            resolution: 100,
            benchmark_drawn: None,
            dimension: Default::default(),
            radius: 48,
            damage: 0.,
            target: None,
            light: None,
        };
        gpu.lids = Default::default();
        scene.upload_view(gpu, &state.device, &state.queue, 1.);
        let mut encoder = state.device.create_command_encoder(&Default::default());
        {
            let mut pass = target.begin(&mut encoder);
            pass.set_bind_group(0, &gpu.bindings.group, &[]);
            if !self.cages.is_empty() {
                gpu.actors.draw_structure_cages(
                    &mut pass,
                    state,
                    &gpu.pipelines,
                    view,
                    &self.columns,
                    &self.cages,
                );
            }
            let water = self
                .columns
                .draw_opaque(&mut pass, view, eye, &gpu.pipelines);
            if !self.cages.is_empty() {
                gpu.actors.draw_translucent(&mut pass, &gpu.pipelines);
            }
            water.draw(&mut pass, &gpu.pipelines);
        }
        state.queue.submit([encoder.finish()]);
    }
}

pub(super) struct Site {
    kind: Choice,
    sample: Sample,
    cages: Vec<([i32; 3], Egg)>,
    substitutions: usize,
    model: Option<Model>,
}

impl Site {
    fn new(kind: impl Into<Choice>) -> Self {
        let kind = kind.into();
        Self::from_sample(kind, kind.sample())
    }

    fn from_sample(kind: Choice, mut sample: Sample) -> Self {
        // Later writes can replace a cage. Keep only final occupants and
        // prefer the one closest to the generator's original landmark.
        let mut occupants = std::collections::BTreeMap::new();
        for &(pos, block) in &sample.blocks {
            if let Some(egg) = displayed_egg(block) {
                occupants.insert(pos, egg);
            } else {
                occupants.remove(&pos);
            }
        }
        let mut cages: Vec<_> = occupants.into_iter().collect();
        cages.sort_by_key(|(p, _)| IVec3::from(*p).distance_squared(sample.focus.into()));
        if let Some(&(pos, _)) = cages.first() {
            sample.focus = pos;
        }
        Self {
            kind,
            sample,
            cages,
            substitutions: match kind {
                Choice::Piece(name, i) => rustcraft_voxel::templates::get(name)
                    .unwrap()
                    .substituted_cells(i),
                Choice::Start(_) => 0,
            },
            model: None,
        }
    }

    #[cfg(target_arch = "wasm32")]
    pub fn select(slot: &mut Option<Self>, index: usize) -> Result<&mut Self> {
        let &kind = choices().get(index).context("Unknown structure")?;
        if slot.as_ref().is_none_or(|s| s.kind != kind) {
            *slot = Some(Self::new(kind));
        }
        Ok(slot.as_mut().unwrap())
    }

    pub fn description(&self) -> String {
        let s = &self.sample;
        let mut names = Vec::new();
        for (_, egg) in &self.cages {
            if !names.contains(&egg.name) {
                names.push(egg.name);
            }
        }
        let eggs = match names.as_slice() {
            [] => String::new(),
            [name] => format!("  ·  {name} spawn egg"),
            _ => format!("  ·  {} spawn eggs", names.join(", ")),
        };
        if let Choice::Piece(name, i) = self.kind {
            let p = rustcraft_voxel::templates::get(name).unwrap();
            let [w, h, d] = p.size();
            return format!(
                "{w} × {h} × {d}  ·  Palette {i}  ·  {} visible blocks  ·  {} material substitutions{eggs}",
                s.blocks.len(),
                self.substitutions
            );
        }
        let [x, y, z] = s.origin;
        format!(
            "Seed {}  ·  XYZ {x}, {y}, {z}  ·  {} blocks  ·  {}{eggs}",
            s.seed,
            s.blocks.len(),
            self.kind.special()
        )
    }

    pub fn draw(&mut self, stage: &mut Stage, target: &Target, camera: Camera) {
        let section = camera.section(!self.cages.is_empty());
        if self.model.as_ref().is_none_or(|m| m.section != section) {
            self.model = Some(Model::build(&stage.state, self, section));
        }
        self.model.as_mut().unwrap().draw(stage, target, camera);
    }
}

#[cfg(test)]
mod tests;
