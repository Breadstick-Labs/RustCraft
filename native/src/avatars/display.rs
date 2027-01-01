//! Display forms are static poses. Give each its own geometry cache entry
//! so distant mannequins do not breathe, walk, or turn toward visitors.
use super::rig;
use glam::{Quat, Vec3};
use rustcraft_survival::life::{ActorView, Body, Creature, DisplayGear, Point, form::DisplayPose};

const UNIT: f32 = 1.8 / 32.;

struct Stance {
    arms: [f32; 2],
    thighs: [f32; 2],
    knee: f32,
    lower: f32,
}

impl Stance {
    fn new(kind: Creature, pose: DisplayPose) -> Self {
        let (arms, thighs, knee) = match pose {
            DisplayPose::Standing => ([0.; 2], [0.; 2], 0.),
            DisplayPose::Waving => ([2.23, 0.], [0.; 2], 0.),
            DisplayPose::Striding => ([0.57, -0.57], [-0.33, 0.33], 0.),
            DisplayPose::Crouching => ([0.55; 2], [1.16; 2], -2.32),
        };
        // Keep the lowest boot corner planted as the knees bend.
        let (sin, cos) = f32::sin_cos(thighs[0]);
        Self {
            arms,
            thighs,
            knee,
            lower: 12. * (1. - cos)
                - 2. * sin.abs()
                - if kind == Creature::ArmorStand { 3. } else { 0. },
        }
    }

    fn bend(&self, mut p: Vec3, center: Point, pivot: f32) -> Vec3 {
        let i = usize::from(center[0] < 0.);
        let angle = match pivot {
            23. => self.arms[i],
            12. => {
                if self.knee != 0. && center[1] < 6. {
                    let knee = Vec3::Y * 6.;
                    p = knee + Quat::from_rotation_x(self.knee) * (p - knee);
                }
                self.thighs[i]
            }
            _ => 0.,
        };
        let joint = Vec3::Y * pivot;
        joint + Quat::from_rotation_x(angle) * (p - joint) - Vec3::Y * self.lower
    }
}

pub(super) fn draw(mesh: &mut Vec<rig::Vertex>, at: Point, kind: Creature, variant: u8) {
    let pose = DisplayPose::ALL
        .get(variant as usize)
        .copied()
        .unwrap_or_default();
    let stance = Stance::new(kind, pose);
    if kind == Creature::ArmorStand {
        // The stone base never follows a bent knee.
        rig::cuboid(
            mesh,
            at,
            0.,
            [0., 1.5 * UNIT, 0.],
            [7. * UNIT, 1.5 * UNIT, 6. * UNIT],
            [1.; 3],
        );
    }
    let mut piece = |center, half, pivot| {
        let start = mesh.len();
        rig::cuboid(mesh, [0.; 3], 0., center, half, [1.; 3]);
        for v in &mut mesh[start..] {
            v.pos = (Vec3::from(at) + stance.bend(v.pos.into(), center, pivot) * UNIT).to_array();
        }
    };
    if kind == Creature::ArmorStand {
        piece([0., 28., 0.], [1.5, 4., 1.5], 24.);
        piece([0., 22.5, 0.], [6., 1.5, 2.], 18.);
        piece([0., 24.5, 0.], [2., 0.5, 2.], 18.);
        piece([0., 12., 0.], [4., 1., 1.5], 18.);
        for side in [-1., 1.] {
            piece([2. * side, 17., 0.], [1., 4., 1.], 18.);
            piece([6. * side, 18., 0.], [1., 6., 1.], 23.);
            piece([6. * side, 13., 0.], [1.5, 1., 1.5], 23.);
            piece([2. * side, 9., 0.], [1., 3., 1.], 12.);
            piece([2. * side, 3., 0.], [1., 3., 2.], 12.);
        }
        return;
    }
    piece([0., 28., 0.], [4., 4., 4.], 24.);
    piece([0., 18., 0.], [4., 6., 2.], 18.);
    piece([0., 13., 0.], [4.25, 1., 2.25], 18.);
    for side in [-1., 1.] {
        piece([6. * side, 18., 0.], [2., 6., 2.], 23.);
        piece([6. * side, 15.5, 0.], [2.2, 1., 2.2], 23.);
        for y in [3., 9.] {
            piece([2. * side, y, 0.], [2., 3., 2.], 12.);
        }
    }
}

/// The armor outline uses the same landmarks as a player. Attach each
/// plate and both grips to the saved pose rather than an animation clock.
pub(crate) fn append_gear(vertices: &mut Vec<super::Vertex>, actor: &ActorView, gear: DisplayGear) {
    let Body::Creature(kind) = actor.body else {
        return;
    };
    let pose = Stance::new(kind, actor.form.display_pose());
    let yaw = actor.aim_yaw().unwrap_or_default();
    let turn = Quat::from_rotation_y(-yaw);
    let place = |p: Vec3, center: Point, pivot| {
        Vec3::from(actor.at) + turn * pose.bend(p, center, pivot) * UNIT
    };
    if let Some(head) =
        rustcraft_voxel::Block::from_launch_id(gear.armor[0]).filter(|b| b.is_head())
    {
        crate::terrain::heads::portable(vertices, head, None, |v| {
            let offset = (v - Vec3::new(8., 0., 8.)) * Vec3::new(-1.15, 1.15, -1.15);
            place(Vec3::Y * 24. + offset, [0.; 3], 24.)
        });
    } else if gear.armor[0] == 4256 {
        let start = vertices.len();
        super::miniature_block(
            vertices,
            [0.; 3],
            0.,
            rustcraft_voxel::Block::CarvedPumpkin,
            None,
        );
        for v in &mut vertices[start..] {
            let p = Vec3::from(v.pos) * (10. / 0.28) + Vec3::Y * 28.;
            v.pos = place(p, [0.; 3], 24.).to_array();
        }
    }
    if gear.armor[1] == 842 {
        super::wings::draw(vertices, false, |point| place(point, [0., 18., 0.], 18.));
    }
    super::worn::outline(|slot, center, half, pivot, finish| {
        let start = vertices.len();
        super::worn::plate(vertices, gear.armor[slot], center, half, finish);
        for v in &mut vertices[start..] {
            v.pos = place(v.pos.into(), center, pivot).to_array();
        }
    });
    for (index, side) in [1., -1.].into_iter().enumerate() {
        if let Some(item) = gear.hand(index) {
            let palm = [6. * side, 13., -3.5];
            let grip = place(palm.into(), palm, 23.);
            super::miniature(vertices, grip.to_array(), yaw + side * 0.3, item);
        }
    }
}

#[test]
fn display_poses_are_fixed_painted_and_grounded() {
    use super::CreatureModel;
    use rustcraft_survival::life::Form;
    let mut meshes = Vec::new();
    for (kind, count, step) in [
        (Creature::Mannequin, 11, 0.),
        (Creature::ArmorStand, 15, UNIT * 3.),
    ] {
        for pose in DisplayPose::ALL {
            let actor = ActorView::staged(
                1,
                [0.; 3],
                Body::Creature(kind),
                Form::Display { pose, yaw: 0 },
            );
            let model = CreatureModel::of(&actor).unwrap();
            let mut mesh = vec![];
            model.build(&mut mesh, actor.at);
            let baked = rig::bake(model, &mesh);
            assert_eq!(baked.len(), count * 36);
            assert!(baked.iter().all(|v| v.motion == u32::MAX));
            let bottom = baked.iter().map(|v| v.pos[1]).fold(f32::INFINITY, f32::min);
            let top = baked
                .iter()
                .map(|v| v.pos[1])
                .fold(f32::NEG_INFINITY, f32::max);
            assert!(bottom.abs() < 0.001, "{pose:?} {bottom}");
            let height = if pose == DisplayPose::Crouching {
                1.5
            } else {
                1.8
            };
            assert!((top - height - step).abs() < 0.01, "{pose:?} {top}");
            assert!(!meshes.contains(&baked));
            meshes.push(baked);
        }
    }
}

#[test]
fn display_equipment_rotates_with_both_grips_and_keeps_the_plate_materials() {
    use rustcraft_survival::life::{Form, MobSignal};
    let gear: DisplayGear = serde_json::from_value(serde_json::json!({
        "armor": [310,311,312,313], "hands": [[280,0],[35,4]]
    }))
    .unwrap();
    let draw = |yaw, pose| {
        let actor = ActorView::staged(
            4,
            [2., 90., 6.],
            Body::Creature(Creature::ArmorStand),
            Form::Display { pose, yaw: 0 },
        )
        .with_mob_pose(MobSignal::Rest, yaw, 0., false);
        let mut mesh = vec![];
        append_gear(&mut mesh, &actor, gear);
        mesh
    };
    let front = draw(0., DisplayPose::Standing);
    let back = draw(std::f32::consts::PI, DisplayPose::Standing);
    let wave = draw(0., DisplayPose::Waving);
    assert!(front.len() > 16 * 36);
    assert_eq!(front.len(), back.len());
    assert_eq!(front.len(), wave.len());
    for (a, b) in front.iter().zip(&back) {
        assert!((a.pos[0] + b.pos[0] - 4.).abs() < 0.001);
        assert_eq!(a.pos[1], b.pos[1]);
        assert!((a.pos[2] + b.pos[2] - 12.).abs() < 0.001);
        assert_eq!((a.tile, a.color), (b.tile, b.color));
    }
    assert!(
        front
            .iter()
            .zip(&wave)
            .any(|(a, b)| b.pos[1] > a.pos[1] + 0.6)
    );
    assert_eq!(front.last().unwrap().pos, wave.last().unwrap().pos);
}
