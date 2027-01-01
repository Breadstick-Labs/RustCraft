//! A creature carries two independent addresses. The motion word belongs
//! entirely to the joint (including a hinge or arm socket). Paint never
//! reads, masks or writes it, even when a skin is reloaded.
pub(crate) mod imported;
pub(crate) mod joints;
#[cfg(any(all(feature = "item-studio", not(target_arch = "wasm32")), test))]
pub(crate) mod roster;
pub(crate) mod uv;
use crate::terrain::Vertex as Point;
use bytemuck::{Pod, Zeroable};

/// Editable model space. Each face can request an explicit named painting
/// instead of the skin's box net. Its six vertices retain the same handle.
#[derive(Clone, Copy, Default)]
pub(super) enum Pigment {
    #[default]
    Plain,
    Leather {
        factor: u8,
        lift: u8,
    },
    Reef {
        accent: bool,
        factor: u8,
    },
}

#[derive(Clone, Copy, Default)]
pub(crate) struct Vertex {
    pub pos: [f32; 3],
    pub color: [f32; 3],
    pub tile: u32,
    pub marking: u8,
    pub projectile: bool,
    // Draw membranes and jelly after opaque scenery, with the same
    // UVs, sockets and instancing as the rest of the body.
    pub translucent: bool,
    pub shell: [u16; 2],
    pub(super) pigment: Pigment,
    pub mirror: bool,
    pub imported: Option<&'static imported::Imported>,
}

impl From<Point> for Vertex {
    fn from(Point { pos, color, tile }: Point) -> Self {
        Self {
            pos,
            color,
            tile,
            ..Self::default()
        }
    }
}

impl From<Vertex> for Point {
    fn from(
        Vertex {
            pos, color, tile, ..
        }: Vertex,
    ) -> Self {
        Self { pos, color, tile }
    }
}

/// Byte offsets shared with renderer/pipeline.rs and voxel.wgsl.
///  0..12 XYZ in blocks. 12..16 RGB8 and layer (2 bits), face (3), pigment (3).
/// 16..20 Motion code + 24 bits of joint-local data.
/// 20..24 Independent UV pair in 1/16ths of a texel.
/// No change to the terrain, actor or first-person hand layouts.
#[repr(C)]
#[derive(Clone, Copy, Debug, Pod, Zeroable, PartialEq)]
pub(crate) struct SkinVertex {
    pub pos: [f32; 3],
    pub color: [u8; 4],
    pub motion: u32,
    pub uv: [u16; 2],
}

pub(super) fn cuboid(
    mesh: &mut Vec<Vertex>,
    feet: [f32; 3],
    yaw: f32,
    offset: [f32; 3],
    half: [f32; 3],
    color: [f32; 3],
) {
    super::emit_cuboid(mesh, feet, yaw, offset, half, color);
}

// Nocked arrows and held tridents use the actual projectile mesh. Keep
// their triangular fins and tapered shafts on the same grip as the bow.
pub(super) fn projectile(out: &mut Vec<Vertex>, draw: impl FnOnce(&mut Vec<Point>)) {
    let mut vertices = vec![];
    draw(&mut vertices);
    out.extend(vertices.into_iter().map(|v| Vertex {
        projectile: true,
        ..v.into()
    }));
}

use crate::avatars::CreatureModel;
use rustcraft_survival::life::Creature;

impl CreatureModel {
    pub(crate) fn skin(self) -> &'static str {
        use CreatureModel::*;
        match self {
            Adult(Creature::Zombie, 1..)
            | Young(Creature::Zombie, 1..)
            | Helmeted { outfit: 1.., .. } => "ZombieVillager",
            Adult(kind, _) | Young(kind, _) | Companion { kind, .. } => kind.symbol(),
            Helmeted { .. } => "Zombie",
            TraderDrink { .. } => "TraderDrink",
            Fish(fish) => fish.kind().symbol(),
            Equipment { .. } => "Equipment",
            Carried { .. } => "Weapons",
            Worn { .. } => "Armor",
            WolfArmor { .. } => "WolfArmor",
            Tack(..) => "Tack",
            SaddledPig(_) => "SaddledPig",
            ChargedCreeper => "ChargedCreeper",
        }
    }
}

mod address;
mod overlap;
pub(crate) use address::{BoxKey, STRIDE};

impl BoxKey {
    pub(crate) fn of(part: &[Vertex; 36]) -> Self {
        if let Some(def) = part[0].imported {
            return def.key;
        }
        let [a, b] = [part[0].pos, part[11].pos];
        // One model unit is 1/32 block. Quantize once, independent of
        // look and camera. A small bias stabilizes half-grid vertices
        // around sin/cos pivots on native and WebAssembly.
        let center = std::array::from_fn(|i| ((a[i] + b[i]) * 16. + 0.501).floor() as i16);
        let extent = uv::extent(part).map(|v| (v * 32. + 0.501).floor().clamp(1., 255.) as u8);
        let joint = part[0].tile as u8;
        debug_assert!(
            joints::family(joint).is_some_and(|p| !p.name.is_empty() && !p.sockets.is_empty())
        );
        let faces = std::array::from_fn(|i| part[6 * i].marking);
        Self {
            center,
            extent,
            joint,
            faces,
        }
    }
}

/// Partition once at mesh creation. Stable ordering preserves complete
/// cuboids, projectile triangles and the draw order of coincident faces.
pub(crate) fn opaque_count(points: &mut [Vertex]) -> u32 {
    if points.iter().any(|v| v.translucent) {
        points.sort_by_key(|v| v.translucent);
        points.partition_point(|v| !v.translucent) as u32
    } else {
        points.len() as u32
    }
}

pub(crate) fn bake(model: CreatureModel, points: &[Vertex]) -> Vec<SkinVertex> {
    let boxes = crate::textures::mob::catalog().boxes(model.skin());
    let mut vertices = Vec::with_capacity(points.len());
    let mut panels = overlap::Panels::default();
    let mut rest = points;
    while let Some(first) = rest.first() {
        if first.projectile {
            let face = uv::Face::ALL[vertices.len() / 6 % 6];
            vertices.push(SkinVertex::new(*first, [0; 2], face, 0));
            rest = &rest[1..];
            continue;
        }
        let (part, tail) = rest.split_first_chunk::<36>().expect("complete cuboid");
        rest = tail;
        let id = BoxKey::of(part);
        let bytes = id.bytes();
        let entry = boxes
            .binary_search_by(|slot| slot[..16].cmp(&bytes))
            .unwrap_or_else(|_| panic!("missing {} box {id:?}", model.skin()));
        let region = &boxes[entry];
        let (origin, size) = uv::unpack(region);
        for (face, panel) in uv::Face::ALL.into_iter().zip(part.as_chunks::<6>().0) {
            let rect = uv::net(origin, size, face);
            let layer = panels.add(face, panel);
            for (i, &source) in panel.iter().enumerate() {
                let mut corner = face.corner(i);
                if source.mirror {
                    corner[0] = 1 - corner[0];
                }
                let texel = match source.imported {
                    Some(def) => def.texel(face, origin, corner),
                    None => rect.texel(corner),
                };
                vertices.push(SkinVertex::new(source, texel, face, layer));
            }
        }
    }
    vertices
}

// All models on a page share a small, immutable index buffer. Keep
// arbitrary projectile triangles unindexed, as well as any future mesh
// with a discontinuity across the diagonal or above this capacity.
const MAX_FACES: u16 = 4096;

pub(crate) fn face_indices() -> Vec<u16> {
    (0..MAX_FACES)
        .flat_map(|face| [0, 1, 2, 0, 2, 3].map(|n| face * 4 + n))
        .collect()
}

pub(crate) fn compact(mesh: &mut Vec<SkinVertex>) -> bool {
    let (faces, tail) = mesh.as_chunks::<6>();
    if !tail.is_empty()
        || faces.len() > usize::from(MAX_FACES)
        || !faces.iter().all(|f| f[0] == f[3] && f[2] == f[4])
    {
        return false;
    }
    let count = faces.len();
    for i in 0..count {
        mesh.copy_within(i * 6..i * 6 + 3, i * 4);
        mesh[i * 4 + 3] = mesh[i * 6 + 5];
    }
    mesh.truncate(count * 4);
    true
}

impl SkinVertex {
    fn new(vertex: Vertex, uv: [u16; 2], face: uv::Face, layer: u8) -> Self {
        let channel = |v: f32| (v * 255.).round() as u8;
        let [r, g, b] = vertex.color;
        let mut color = if vertex.shell != [0; 2] {
            let [x, y] = vertex.shell;
            [x as u8, y as u8, ((x >> 8) | ((y >> 8) << 4)) as u8, 0]
        } else if r < 0. {
            [channel(-r), channel(g), 0, 1]
        } else {
            match vertex.pigment {
                Pigment::Plain => [channel(r), channel(g), channel(b), 0],
                Pigment::Leather { factor, lift } => [factor, lift, 0, 2],
                Pigment::Reef { accent, factor } => [factor, 0, 0, 4 + u8::from(accent)],
            }
        };
        color[3] |= (face as u8) << 3 | layer << 6;
        Self {
            pos: vertex.pos,
            color,
            motion: vertex.tile,
            uv,
        }
    }
}

impl CreatureModel {
    /// Take an appearance at the render boundary. Geometry changes for a
    /// cut or pattern. An arbitrary dye or the two fish swatches only change
    /// a 32-bit instance word. World and network selectors are unchanged.
    pub(crate) fn batch(self) -> (Self, u32) {
        use super::creatures::Harness;
        use rustcraft_survival::fish::Fish as Swimmer;
        let color = |[r, g, b]: [u8; 3]| u32::from_le_bytes([r, g, b, 255]);
        match self {
            Self::WolfArmor {
                seated,
                dye: Some(rgb),
                cracks,
            } => (
                Self::WolfArmor {
                    seated,
                    dye: Some([0; 3]),
                    cracks,
                },
                color(rgb),
            ),
            Self::Tack(
                kind,
                Harness::Armor {
                    material,
                    dye: Some(rgb),
                },
            ) => (
                Self::Tack(
                    kind,
                    Harness::Armor {
                        material,
                        dye: Some([0; 3]),
                    },
                ),
                color(rgb),
            ),
            Self::Fish(Swimmer::Tropical(mut t)) => {
                let tint = t.colors;
                t.colors = 0;
                (Self::Fish(Swimmer::Tropical(t)), tint.into())
            }
            Self::Adult(Creature::Sheep, code) | Self::Young(Creature::Sheep, code) => {
                let young = matches!(self, Self::Young(..));
                let clipped = (code & 16) != 0;
                let rainbow = (code & 32) != 0;
                let form = if young { Self::Young } else { Self::Adult };
                if clipped && young {
                    return (form(Creature::Sheep, 16), 0);
                }
                let rgb = super::animals::wool_rgb(code);
                (
                    form(Creature::Sheep, 32 | (code & 16)),
                    if rainbow { 0 } else { color(rgb) },
                )
            }
            _ => (self, 0),
        }
    }
}

#[cfg(test)]
mod tests;
