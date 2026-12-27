//! Non-humanoid creatures. Author in local texels, looking along -Z. The
//! instance renderer supplies position, heading, light and damage tint.
mod bees;
pub(super) use bees::bee;
mod classic;
mod crawlers;
mod elementals;
mod glow;
pub(super) mod hatchlings;
mod hides;
pub(super) use glow::glow_squid;
mod tide;

use super::{
    Vertex, cuboid,
    paint::{self, Face},
};
use glam::Vec3;
use hides::Coat;
pub(in crate::avatars) use hides::HIDES;
use rustcraft_survival::life::{Creature, Point};

pub(super) fn draw(
    vertices: &mut Vec<Vertex>,
    at: Point,
    kind: Creature,
    charged: bool,
    ornate: bool,
) {
    use Creature::*;
    // Finer grids for the two small crawlers keep the joints readable.
    let unit = match kind {
        Silverfish if !ornate => 1. / 72.,
        Silverfish => 1. / 64.,
        CaveSpider if !ornate => 1. / 54.,
        CaveSpider => 1. / 52.,
        Squid if !ornate => 1. / 34.,
        _ => 1. / 32.,
    };
    let mut model = Model { vertices, at, unit };
    if kind == Breeze {
        return elementals::breeze(&mut model, ornate);
    }
    if kind == Slime {
        let first = model.vertices.len();
        if ornate {
            tide::slime(&mut model);
        } else {
            classic::draw(&mut model, kind, charged);
        }
        model.element(first, 160);
        return;
    }
    if kind == Silverfish {
        let start = model.vertices.len();
        if ornate {
            crawlers::silverfish(&mut model);
        } else {
            classic::draw(&mut model, kind, charged);
        }
        model.joint(start, 224);
        return;
    }
    if !ornate {
        return classic::draw(&mut model, kind, charged);
    }
    match kind {
        Ghast => elementals::ghast(&mut model),
        Blaze => elementals::blaze(&mut model),
        MagmaCube => elementals::magma_cube(&mut model),
        Squid => tide::squid(&mut model),
        Spider | CaveSpider => crawlers::spider(&mut model, kind == CaveSpider),
        Creeper => crawlers::seedpod(&mut model, charged),
        _ => unreachable!("non-wild creature {kind:?}"),
    }
}

// The rider folds at the hip, above the small gap between a spider's
// head and abdomen. Arch the thorax under that pivot so the archer can
// turn without lifting off the shell or sinking the bow into the ground.
pub(super) fn arched_back(vertices: &mut Vec<Vertex>, at: Point, ornate: bool) {
    let mut m = Model {
        vertices,
        at,
        unit: 1. / 32.,
    };
    let (shell, coat) = if ornate {
        ([91, 58, 56], Coat::OrbStripe)
    } else {
        ([85, 60, 55], Coat::Fleck)
    };
    m.block([0, 16, 1], [14, 12, 13], shell);
    m.wrap(coat);
    m.paint(Face::Top, coat);
    m.block([0, 23, 0], [11, 7, 9], shell);
    m.wrap(coat);
    m.paint(Face::Top, if ornate { Coat::Rosette } else { coat });
}

type Rgb = [u8; 3];
type Grid = [i16; 3];

struct Model<'a> {
    vertices: &'a mut Vec<Vertex>,
    at: Point,
    unit: f32,
}

impl Model<'_> {
    /// Center and full dimensions in model texels.
    fn block(&mut self, center: Grid, size: Grid, tint: Rgb) {
        cuboid(
            self.vertices,
            self.at,
            0.,
            center.map(|n| f32::from(n) * self.unit),
            size.map(|n| f32::from(n) * self.unit * 0.5),
            tint.map(|n| f32::from(n) / 255.),
        );
    }

    /// A pose changes the low byte only. Leave the atlas coordinates
    /// intact, and keep unpainted surfaces out of the atlas.
    fn joint(&mut self, start: usize, tag: u32) {
        for v in &mut self.vertices[start..] {
            v.tile = if v.tile == u32::MAX {
                tag
            } else {
                (v.tile & !255) | tag
            };
        }
    }

    // Paired elemental joints share a transform. The odd joint
    // retains the self-light flag on all faces, including painted ones.
    fn element(&mut self, start: usize, tag: u32) {
        for v in &mut self.vertices[start..] {
            if v.tile == u32::MAX {
                v.tile = tag;
            } else {
                v.tile = (v.tile & !255) | (tag + u32::from(v.tile & 255 == paint::GLOW));
            }
        }
    }

    fn paint(&mut self, face: Face, coat: Coat) {
        paint::hide(self.vertices, face, coat as usize);
    }

    fn sides(&mut self, coat: Coat) {
        self.paint(Face::NegX, coat);
        self.paint(Face::PosX, coat);
    }

    fn wrap(&mut self, coat: Coat) {
        self.sides(coat);
        self.paint(Face::Front, coat);
        self.paint(Face::Back, coat);
    }

    fn glow(&mut self, center: Grid, size: Grid, tint: Rgb) {
        self.block(center, size, tint);
        self.ignite();
    }

    // Mark the newest part before assigning any painted faces.
    fn ignite(&mut self) {
        for vertex in self.vertices.iter_mut().rev().take(36) {
            vertex.tile = paint::GLOW;
        }
    }

    /// Tilt the pupils far enough to show in profile, but keep both
    /// visible together in the standard three-quarter view.
    fn eye(&mut self, center: Grid, size: Grid, coat: Coat) {
        let yaw = f32::from(center[0].signum()) * std::f32::consts::FRAC_PI_6;
        let anchor = std::array::from_fn(|i| self.at[i] + f32::from(center[i]) * self.unit);
        cuboid(
            self.vertices,
            anchor,
            yaw,
            [0.; 3],
            size.map(|n| f32::from(n) * self.unit * 0.5),
            [0.14, 0.18, 0.27],
        );
        self.paint(Face::Front, coat);
    }

    /// A square shaft between two points, one edge held horizontal.
    fn taper(&mut self, from: Grid, to: Grid, widths: [f32; 2], tint: Rgb) {
        let axis = direction(from, to);
        let side = Vec3::Y.cross(axis).normalize_or(Vec3::X);
        self.section([from, to], widths, side, [side.cross(axis); 2], tint);
    }

    /// Use one shared cross section at the bend so neither segment
    /// pokes through the other or leaves a gap on the outside of the turn.
    fn bend(
        &mut self,
        [a, b, c]: [Grid; 3],
        [u, v, w]: [f32; 3],
        tint: [Rgb; 2],
        band: Option<Coat>,
    ) {
        let first = direction(a, b);
        let last = direction(b, c);
        let side = first
            .cross(last)
            .normalize_or(Vec3::Y.cross(first).normalize_or(Vec3::X));
        let middle = side.cross((first + last).normalize_or(first));
        self.section([a, b], [u, v], side, [side.cross(first), middle], tint[0]);
        if let Some(band) = band {
            self.wrap(band);
        }
        self.section([b, c], [v, w], side, [middle, side.cross(last)], tint[1]);
    }

    fn section(
        &mut self,
        ends: [Grid; 2],
        widths: [f32; 2],
        side: Vec3,
        normals: [Vec3; 2],
        tint: Rgb,
    ) {
        let start = self.vertices.len();
        cuboid(
            self.vertices,
            [0.; 3],
            0.,
            [0.; 3],
            [0.5; 3],
            tint.map(|n| f32::from(n) / 255.),
        );
        let points = ends.map(|point| Vec3::from(point.map(f32::from)));
        for vertex in &mut self.vertices[start..] {
            let [x, y, z] = vertex.pos;
            let i = usize::from(y > 0.);
            let mut local = points[i] + (side * x + normals[i] * z) * widths[i];
            // Plant the entire tip of a toe on the ground.
            if ends[i][1] == 0 {
                local.y = 0.;
            }
            vertex.pos = (Vec3::from(self.at) + local * self.unit).to_array();
        }
    }
}

fn direction(from: Grid, to: Grid) -> Vec3 {
    (Vec3::from(to.map(f32::from)) - Vec3::from(from.map(f32::from))).normalize()
}

#[test]
fn wild_meshes_fit_their_stages_and_keep_expected_joints() {
    use super::CreatureModel;
    use Creature::*;
    // Include articulation at the ends of the legs and trailing arms.
    for (kind, charged, reach, ceiling) in [
        (Blaze, false, 0.5, 1.6),
        (Breeze, false, 0.5, 1.6),
        (CaveSpider, false, 0.45, 0.65),
        (Spider, false, 0.7, 0.65),
        (Silverfish, false, 0.35, 0.65),
        (Creeper, false, 0.4, 1.6),
        (Creeper, true, 0.5, 1.6),
        (Ghast, false, 0.95, 1.9),
        (Slime, false, 0.5, 0.95),
        (MagmaCube, false, 0.5, 0.95),
        (Squid, false, 0.45, 0.95),
    ] {
        let model = if charged {
            CreatureModel::ChargedCreeper
        } else {
            CreatureModel::Adult(kind, 0)
        };
        for ornate in [false, true] {
            // Classic's larger cloud fills more of the four-block
            // selection volume. Storybook keeps its compact lantern.
            let (reach, ceiling) = if kind == Ghast && !ornate {
                (2., 4.)
            } else {
                (reach, ceiling)
            };
            let mut mesh = vec![];
            model.append_with_style(&mut mesh, [0.; 3], ornate);
            assert!(
                !mesh.is_empty() && mesh.len().is_multiple_of(36),
                "{kind:?}"
            );
            for triangle in mesh.as_chunks::<3>().0 {
                let p = |i: usize| Vec3::from(triangle[i].pos);
                assert!(
                    (p(1) - p(0)).cross(p(2) - p(0)).length_squared() > 0.,
                    "degenerate face on {kind:?}"
                );
            }
            for v in &mesh {
                let [x, y, z] = v.pos;
                assert!(
                    x.abs() <= reach && z.abs() <= reach && (0. ..=ceiling).contains(&y),
                    "{kind:?} outside its stage at {:?}",
                    v.pos
                );
                assert!(
                    matches!(v.tile & 255, 255 | paint::GLOW)
                        || (matches!(kind, Spider | CaveSpider)
                            && matches!(v.tile & 255, 222..=223))
                        || (kind == Silverfish && v.tile & 255 == 224)
                        || (kind == Squid && matches!(v.tile & 255, 225..=240))
                        || (kind == Creeper && matches!(v.tile & 255, 86..=94))
                        || (kind == Ghast && matches!(v.tile & 255, 140..=147))
                        || (matches!(kind, Blaze | Breeze) && matches!(v.tile & 255, 148..=159))
                        || (kind == Slime && matches!(v.tile & 255, 160..=161))
                        || (kind == MagmaCube && matches!(v.tile & 255, 162..=167)),
                    "leg joint on {kind:?}"
                );
            }
            if kind == Creeper {
                let has_joint = |joint: u32| mesh.iter().any(|v| v.tile & 255 == joint);
                assert!(has_joint(if ornate { 87 } else { 86 }));
                assert_eq!(has_joint(91), charged);
                assert_eq!(has_joint(92), charged);
                for side in [-1., 1.] {
                    for front in [-1., 1.] {
                        assert!(mesh.iter().any(|v| v.tile & 255
                            == 88 + u32::from(side * front > 0.)
                            && v.pos[1] == 0.
                            && v.pos[0] * side > 0.
                            && v.pos[2] * front > 0.));
                    }
                }
            }
            if !matches!(kind, Blaze | Breeze | Ghast | Squid) {
                assert!(mesh.iter().any(|v| v.pos[1] == 0.), "{kind:?} floats");
            }
        }
    }
}

#[test]
fn squid_arms_keep_their_sockets_and_paint_at_both_scales() {
    use super::CreatureModel;
    for (ornate, first, grid, y, sockets) in [
        (
            false,
            225u32,
            34.,
            16.,
            [(2., -4.), (4., -1.), (4., 1.), (2., 4.)],
        ),
        (
            true,
            233,
            32.,
            12.,
            [(3., -4.), (5., -1.), (5., 3.), (2., 5.)],
        ),
    ] {
        for (model, scale) in [
            (CreatureModel::Adult(Creature::Squid, 0), 1.),
            (CreatureModel::Young(Creature::Squid, 0), 0.58),
        ] {
            let mut mesh = vec![];
            model.append_with_style(&mut mesh, [0.; 3], ornate);
            for arm in 0..8 {
                let strip: Vec<_> = mesh
                    .iter()
                    .filter(|v| v.tile & 255 == first + arm)
                    .collect();
                let pair = (arm % 4) as usize;
                let pieces = if ornate {
                    2 + usize::from(pair != 2)
                } else {
                    1
                };
                assert_eq!(strip.len(), 36 * pieces);
                assert_eq!(
                    strip.iter().filter(|v| v.tile > 255).count(),
                    if ornate { 24 } else { 0 }
                );
                // The first shaft's bottom face is its socket in section().
                let root = strip[12..18]
                    .iter()
                    .map(|v| Vec3::from(v.pos))
                    .sum::<Vec3>()
                    / 6.;
                let (x, z) = sockets[pair];
                let socket = Vec3::new(if arm < 4 { -x } else { x }, y, z) * (scale / grid);
                assert!(root.distance(socket) < 1e-6);
            }
        }
    }
}

#[test]
fn classic_bodies_stay_selectable_through_a_full_turn() {
    use super::CreatureModel;
    use Creature::*;
    use rustcraft_survival::life::{Body, Life};

    for kind in [
        Blaze, CaveSpider, Spider, Silverfish, Creeper, Ghast, Slime, MagmaCube, Squid,
    ] {
        let mut life = Life::default();
        life.entity([0.; 3], Body::Creature(kind), 1);
        let mut mesh = vec![];
        CreatureModel::Adult(kind, 0).append_with_style(&mut mesh, [0.; 3], false);
        for v in mesh {
            // Rotate each vertex to its widest projection. The game applies
            // the same selection margin on both horizontal axes.
            let [x, y, z] = v.pos;
            let eye = [x.hypot(z), y, 3.];
            assert!(
                life.creature_target(eye, [0., 0., -1.], 4.).is_some(),
                "{kind:?} beyond its selection box at {:?}",
                v.pos
            );
        }
    }
}
