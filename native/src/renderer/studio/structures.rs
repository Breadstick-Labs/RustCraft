//! Shared native/WebGPU inspection of generator output. Only selection and
//! section changes rebuild meshes. Orbiting never re-runs world generation.
use super::*;
use anyhow::{Context, Result};
use glam::IVec3;
use rustcraft_voxel::{
    Column,
    structures::{Kind, Preview as Sample, catalog, preview},
};

#[cfg(not(target_arch = "wasm32"))]
mod desktop;
#[cfg(not(target_arch = "wasm32"))]
pub(super) use desktop::{Workbench, capture};

pub(super) fn listing() -> serde_json::Value {
    catalog()
        .iter()
        .enumerate()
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

    fn section(self) -> Section {
        match self.angle {
            Angle::Global | Angle::Outside => Section::Whole,
            Angle::Inside => Section::Interior(self.layer.clamp(0, 6)),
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
}

impl Section {
    fn accepts(self, sample: &Sample, cell: [i32; 3]) -> bool {
        let (anchor, width, depth, layer) = match self {
            Self::Whole => return true,
            Self::Interior(n) => (sample.interior, 7, 3, n),
            Self::Detail(n) => (sample.focus, 3, 2, n),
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
            world.install(pos, Column::empty());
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
}

impl Model {
    fn build(state: &RenderState, sample: &Sample, section: Section) -> Self {
        // A cut through an empty level (e.g. an open-air platform) must
        // still show the site. Never invent cells around sparse samples.
        let (world, bounds) = stage_cells(sample, section)
            .or_else(|| stage_cells(sample, Section::Whole))
            .expect("structure sample contains blocks");
        let mut columns = Columns::new(&state.device);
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
        }
    }

    fn draw(&mut self, stage: &mut Stage, target: &Target, camera: Camera) {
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
            pass.set_pipeline(&gpu.pipelines.terrain);
            self.columns.draw(&mut pass, view, false);
            pass.set_pipeline(&gpu.pipelines.water);
            self.columns.draw(&mut pass, view, true);
        }
        state.queue.submit([encoder.finish()]);
    }
}

pub(super) struct Site {
    kind: Kind,
    sample: Sample,
    model: Option<Model>,
}

impl Site {
    pub fn new(kind: Kind) -> Self {
        Self {
            kind,
            sample: preview(kind),
            model: None,
        }
    }

    #[cfg(target_arch = "wasm32")]
    pub fn select(slot: &mut Option<Self>, index: usize) -> Result<&mut Self> {
        let &kind = catalog().get(index).context("Unknown structure")?;
        if slot.as_ref().is_none_or(|s| s.kind != kind) {
            *slot = Some(Self::new(kind));
        }
        Ok(slot.as_mut().unwrap())
    }

    pub fn description(&self) -> String {
        let s = &self.sample;
        let [x, y, z] = s.origin;
        format!(
            "Seed {}  ·  XYZ {x}, {y}, {z}  ·  {} blocks  ·  {}",
            s.seed,
            s.blocks.len(),
            self.kind.special()
        )
    }

    pub fn draw(&mut self, stage: &mut Stage, target: &Target, camera: Camera) {
        let section = camera.section();
        if self.model.as_ref().is_none_or(|m| m.section != section) {
            self.model = Some(Model::build(&stage.state, &self.sample, section));
        }
        self.model.as_mut().unwrap().draw(stage, target, camera);
    }
}

#[cfg(test)]
mod tests;
