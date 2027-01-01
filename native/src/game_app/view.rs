//! User-facing camera modes and scene submission to the terrain renderer.

mod boat;
mod standing;
pub(super) use boat::BoatLook;

use super::{Desktop, Menu, play::PHYSICS_HZ};
use crate::{
    renderer::{ActorFrame, Landscape, Selection, TerrainGpu},
    scene::Scene,
};
use eframe::{egui, egui_wgpu::Callback};
use rustcraft_net::Peer;
#[cfg(test)]
use rustcraft_survival::life::ElixirView;
use rustcraft_survival::life::{Activity, ActorView, Gesture, Station, meal_ticks};
use rustcraft_voxel::{ChunkPos, World, player::Player};

// The draw radius is horizontal. A flight at build height must still see
// the opposite end of a deep shaft, including the farthest column corner.
fn far_plane(min_y: i32, max_y: i32, eye_y: f32, radius: i32) -> f32 {
    if max_y - min_y <= rustcraft_voxel::HEIGHT as i32 {
        return 260.;
    }
    let vertical = (eye_y - min_y as f32)
        .abs()
        .max((max_y as f32 - eye_y).abs())
        + 1.;
    let width = ((radius + 1) * rustcraft_voxel::WIDTH as i32) as f32;
    (vertical * vertical + 2. * width * width).sqrt().max(260.)
}

#[test]
fn projection_reaches_both_limits_in_tall_worlds() {
    assert_eq!(far_plane(0, 128, 65., 8), 260.);
    for eye in [-64., 320., 352.] {
        let vertical = (eye - (-64.0_f32)).abs().max((320. - eye).abs());
        let diagonal = (vertical * vertical + 2. * 208. * 208.).sqrt();
        assert!(far_plane(-64, 320, eye, 12) > diagonal);
    }
}

#[derive(Default)]
pub(super) struct FovEffect {
    pub sprinting: bool,
    extra: f32,
}

impl FovEffect {
    pub fn advance(&mut self, flying: bool, dt: f32) {
        // Halve the remaining change every 50 ms, independently of display Hz.
        let flight = if flying { 1.1 } else { 1. };
        let sprint = if self.sprinting { 1.15 } else { 1. };
        let target = flight * sprint - 1.;
        self.extra += (target - self.extra) * (1. - (-20. * dt).exp2());
    }

    fn degrees(&self, base: f32, strength: f32) -> f32 {
        base * (1. + self.extra * strength)
    }
}

#[test]
fn fov_eases_at_the_same_rate_across_displays_and_respects_strength() {
    for fps in [30, 60, 120, 240] {
        let mut effect = FovEffect {
            sprinting: true,
            ..Default::default()
        };
        for _ in 0..fps / 10 {
            effect.advance(false, 1. / fps as f32);
        }
        assert!((effect.degrees(70., 1.) - 77.875).abs() < 0.001);
        effect.advance(true, 1.);
        assert!((effect.degrees(70., 1.) - 88.55).abs() < 0.001);
        assert_eq!(effect.degrees(90., 0.), 90.);
        effect.sprinting = false;
        effect.advance(true, 1.);
        assert!((effect.degrees(70., 0.5) - 73.5).abs() < 0.001);
        effect.advance(false, 1.);
        assert!((effect.degrees(70., 1.) - 70.).abs() < 0.001);
    }
}

#[derive(Default)]
pub(super) struct Stride {
    phase: f32,
    weight: f32,
    previous: glam::Vec2,
    current: glam::Vec2,
}

impl Stride {
    // The embedded owner updates the gait once per world tick. Spread
    // its camera roll and held-item motion over the same interval.
    fn sample(&self, elapsed: f32) -> glam::Vec2 {
        let t = elapsed / rustcraft_net::TICK_DURATION.as_secs_f32();
        self.previous.lerp(self.current, t.clamp(0., 1.))
    }

    // Drive the gait by actual travel, so pushing against a wall stays still.
    pub fn advance(&mut self, start: [f32; 3], end: [f32; 3], grounded: bool) {
        let distance = (end[0] - start[0]).hypot(end[2] - start[2]);
        let travel = if grounded && distance < 0.5 {
            distance
        } else {
            0.
        };
        self.phase = (self.phase + travel * 2.35) % std::f32::consts::TAU;
        self.weight += ((travel * 13.).min(1.) - self.weight) * 0.22;
        self.previous = self.current;
        self.current = glam::vec2(self.phase.sin(), (self.phase * 2.).cos()) * self.weight;
    }
}

#[test]
fn walking_motion_fades_on_stop_and_ignores_warps() {
    let mut stride = Stride::default();
    stride.advance([0.; 3], [10.; 3], true);
    assert_eq!(stride.current, glam::Vec2::ZERO);
    for _ in 0..12 {
        stride.advance([0.; 3], [0.07, 0., 0.], true);
    }
    assert!(stride.current.x > 0.75);
    let step = (stride.current - stride.previous) / 3.;
    assert!(step.length() > 0.001);
    for i in 0..=3 {
        let shown = stride.sample(i as f32 / PHYSICS_HZ);
        assert!(shown.abs_diff_eq(stride.previous + step * i as f32, 1e-6));
    }
    for _ in 0..40 {
        stride.advance([0.; 3], [0.; 3], true);
    }
    assert!(stride.current.length() < 0.001);
}

#[derive(Default, Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum ViewMode {
    #[default]
    FirstPerson,
    Behind,
    Facing,
}

impl ViewMode {
    pub fn next(self) -> Self {
        match self {
            Self::FirstPerson => Self::Behind,
            Self::Behind => Self::Facing,
            Self::Facing => Self::FirstPerson,
        }
    }
}

// Roll only the projection. Ease in and out over one second so a dose
// does not jerk the view or alter the aim ray or the saved player pose.
fn nausea_roll(remaining: u16, fraction: f32) -> f32 {
    let left = (f32::from(remaining) - fraction.clamp(0., 1.)).max(0.);
    let envelope = (left.min(300. - left) / 20.).clamp(0., 1.);
    (left * std::f32::consts::TAU / 60.).sin() * 0.022 * envelope
}

#[test]
fn aquatic_meal_roll_is_bounded_and_eases_to_rest() {
    assert_eq!(nausea_roll(300, 0.), 0.);
    assert_eq!(nausea_roll(1, 1.), 0.);
    assert!(nausea_roll(75, 0.) > 0.02);
    assert!(nausea_roll(45, 0.) < -0.02);
    for t in 0..=300 {
        assert!(nausea_roll(t, 0.5).abs() <= 0.022);
    }
}

// Smooth only the rendered translation. Look input, collisions and saves always
// use the latest simulation state. Never sweep the camera through a discontinuity.
fn camera_offset(previous: [f32; 3], current: [f32; 3], elapsed: f32) -> glam::Vec3 {
    let step = glam::Vec3::from(current) - glam::Vec3::from(previous);
    if step.length_squared() >= 1. {
        return glam::Vec3::ZERO;
    }
    step * ((elapsed * PHYSICS_HZ).clamp(0., 1.) - 1.)
}

// Use the distance from confirmed feet, even when several unacknowledged
// inputs would carry the preview all the way through a cart. While pushing,
// match the cart's single display sample instead of stepping at 20 Hz.
fn walking_offset(
    feet: [f32; 3],
    mut offset: glam::Vec3,
    carts: &[(rustcraft_voxel::vehicles::VehicleView, glam::Vec3)],
    blend: f32,
) -> glam::Vec3 {
    if offset.y != 0. {
        return offset;
    }
    for &(cart, translation) in carts {
        let next = glam::Vec3::from(feet) + offset;
        let Some((axis, space)) = cart.walking_clearance(feet, next.into()) else {
            continue;
        };
        let toward = (cart.at[axis] - feet[axis]).signum();
        let step = offset[axis] * toward;
        if step < 0. || (step == 0. && offset != glam::Vec3::ZERO) {
            continue;
        }
        // Do not let a lagging pose open a hole through the confirmed cart.
        let limit = space + (translation[axis] * toward).min(0.) * (1. - blend);
        if step > limit {
            offset[axis] = toward * limit;
        }
    }
    offset
}

#[cfg(all(test, not(target_arch = "wasm32")))]
#[test]
fn blocked_cart_stops_both_the_first_preview_and_pending_sprints() -> anyhow::Result<()> {
    use glam::Vec3;
    use rustcraft_net::{Input, SlotState};
    use rustcraft_survival::life::{Explorer, Life};
    use rustcraft_voxel::{Block, World, player::Player, vehicles::VehicleKind};

    let mut slot = SlotState {
        player: &mut Player::new(77),
        explorer: &mut Explorer::default(),
        world: &mut World::new(77),
        life: &mut Life::default(),
        parked: &mut Default::default(),
        other_life: &mut Default::default(),
    };
    slot.life.rules.spawn_animals = false;
    slot.life.rules.spawn_monsters = false;
    for x in -4..=0 {
        slot.world.set(x, 114, 0, Block::Stone);
        slot.world.set(x, 115, 0, Block::Rail);
        slot.world.set(x, 116, 0, Block::Air);
    }
    slot.world.set(1, 115, 0, Block::Stone);
    slot.world.set(1, 116, 0, Block::Stone);
    slot.life
        .fleet
        .launch(slot.world, VehicleKind::Cart, [0, 115, 0], [1., 0., 0.])
        .unwrap();
    slot.player.relocate([-1.5, 115., 0.5]);
    let mut host = slot.open()?;
    let run = Input {
        movement: [0, 1],
        yaw: std::f32::consts::FRAC_PI_2,
        sprint: true,
        ..Default::default()
    };
    for _ in 0..10 {
        host.submit(run)?;
        slot.advance(&mut host);
    }
    let feet = slot.player.feet;
    let cart = slot.life.fleet.views().next().unwrap();
    let at = cart.at;
    assert!((at[0] - feet[0] - 0.78).abs() < 1e-5);
    host.submit(run)?;
    let next = host
        .frame_feet(slot.world, *slot.player, slot.explorer, 0.025)
        .unwrap();
    let sample = Vec3::from(next) - Vec3::from(feet);
    assert!(sample.x > 0.13);
    let carts = [(cart, Vec3::ZERO)];
    let clipped = walking_offset(feet, sample, &carts, 0.5);
    assert!(clipped.x.abs() < 1e-5, "half-tick preview {clipped:?}");
    // Remote motion can have several terrain-only predictions in flight.
    let mut predicted = *slot.player;
    for _ in 0..crate::connection::MAX_PENDING {
        run.step_player(slot.world, &mut predicted, slot.explorer)
            .unwrap();
    }
    let offset = Vec3::from(predicted.feet) - Vec3::from(feet);
    assert!(offset.x > 0.8);
    assert_eq!(walking_offset(feet, offset, &[], 1.), offset);
    assert!(walking_offset(feet, offset, &carts, 1.).x.abs() < 1e-5);
    slot.advance(&mut host);
    assert_eq!(slot.player.feet, feet);
    Ok(())
}

#[test]
fn cart_contact_tracks_one_render_sample_and_allows_escape() {
    use glam::Vec3;
    use rustcraft_voxel::vehicles::{VehicleKind, VehicleView};
    let feet = [0., 115., 0.5];
    let view = VehicleView {
        id: 1,
        kind: VehicleKind::FurnaceCart,
        at: [0.78, 115.14, 0.5],
        yaw: 0.,
    };
    let cart = [(view, Vec3::new(-0.2, 0., 0.))];
    for blend in [0., 0.25, 0.5, 0.75, 1.] {
        let step = Vec3::new(0.28 * blend, 0., 0.04 * blend);
        let clipped = walking_offset(feet, step, &cart, blend);
        let drawn = view.at[0] + cart[0].1.x * (1. - blend);
        assert!(
            (drawn - clipped.x - 0.78).abs() < 1e-5,
            "blend {blend}, gap {}",
            drawn - clipped.x
        );
        assert_eq!(clipped.z, step.z);
    }
    for step in [Vec3::NEG_X, Vec3::Z, Vec3::new(0.2, 0.1, 0.)] {
        assert_eq!(walking_offset(feet, step, &cart, 0.5), step);
    }
    // A pending stride beyond the opposite face must still stop on
    // this side. Do not copy the clipping rule to a boat on the same line.
    for direction in [-1., 1.] {
        let mut across = view;
        across.at = [0., 115.14, feet[2] + direction];
        let step = Vec3::Z * (2. * direction);
        let sample = walking_offset(feet, step, &[(across, Vec3::ZERO)], 1.);
        assert!((sample.z - 0.22 * direction).abs() < 1e-5);
        across.kind = VehicleKind::Boat;
        assert_eq!(
            walking_offset(feet, step, &[(across, Vec3::ZERO)], 1.),
            step
        );
    }
    for from in [[0., 115., 1.5], [0., 116., 0.5]] {
        assert_eq!(walking_offset(from, Vec3::X, &cart, 0.5), Vec3::X);
    }
}

// The actor mesh is uploaded on a world tick. The solo player can take
// several physics steps between uploads. Apply only the displacement since
// that mesh, plus the render adjustment shared with the eye.
fn offset_from_mesh(uploaded: [f32; 3], current: [f32; 3], sample: glam::Vec3) -> glam::Vec3 {
    (glam::Vec3::from(current) - glam::Vec3::from(uploaded)) + sample
}

// The multiplayer endpoint can already be upright when the camera is
// still leaving a tunnel. Hold the low eye until the drawn hull clears.
fn displayed_body(
    world: &World,
    current: Player,
    mut sample: Player,
    offset: glam::Vec3,
) -> Player {
    let feet = (glam::Vec3::from(current.feet) + offset).to_array();
    if current.prone() && !sample.prone() && !sample.can_occupy_loaded_at(world, feet) {
        sample = current;
    }
    sample.feet = feet;
    sample
}

fn travelling_gesture(mut gesture: Gesture, body: Player, wings: bool) -> Gesture {
    gesture.gliding = body.gliding() && wings;
    gesture.crawling = body.prone() && !gesture.gliding;
    gesture
}

#[test]
fn a_low_camera_only_rises_when_its_drawn_position_clears_the_roof() {
    use rustcraft_voxel::{Block, Generator, player::PRONE_EYE};
    let mut world = World::with_generator(77, Generator::Void);
    world.set(8, 120, 8, Block::Stone);
    world.set(8, 120, 7, Block::Stone);
    world.set(8, 122, 8, Block::Stone);
    let mut low = Player::from_pose([8.5, 121.01, 8.5], 0., 0., 0);
    low.reconcile_launch(Some([0., -2., 0.]));
    low.glide_step(&mut world, true, false, false).unwrap();
    assert!(low.prone() && !low.gliding());
    let standing = Player::from_pose([8.5, 121., 7.5], 0., 0., 0);
    let loaded = world.loaded_count();
    for (z, height) in [(8.5, PRONE_EYE), (7.8, PRONE_EYE), (7.7, 1.62)] {
        let offset = glam::Vec3::Z * (z - low.feet[2]);
        let shown = displayed_body(&world, low, standing, offset);
        assert_eq!(shown.eye().y, 121. + height);
        let pose = travelling_gesture(Gesture::default(), shown, true);
        assert_eq!(pose.crawling, height == PRONE_EYE);
        assert!(!pose.gliding);
        assert!(shown.can_occupy_loaded_at(&world, shown.feet));
    }
    let entry = displayed_body(&world, standing, low, glam::Vec3::Z);
    assert_eq!(entry.eye().y, 121. + PRONE_EYE);
    assert!(travelling_gesture(Gesture::default(), entry, false).crawling);
    assert_eq!(world.loaded_count(), loaded);
}

#[test]
fn the_camera_and_local_mesh_share_each_physics_sample_and_host_correction() {
    use glam::Vec3;
    let mut feet = Vec3::new(8., 100., -2.);
    let mut uploaded = feet;
    for step in 0..12 {
        if step % 3 == 0 {
            uploaded = feet;
        }
        let prior = feet;
        feet += Vec3::new(0.08, 0.03, -0.1816);
        for phase in [0., 0.25, 0.5, 0.75, 1.] {
            let sample = camera_offset(prior.into(), feet.into(), phase / PHYSICS_HZ);
            let mesh = uploaded + offset_from_mesh(uploaded.into(), feet.into(), sample);
            assert!(mesh.abs_diff_eq(feet + sample, 0.00001));
        }
        let prediction = Vec3::new(0.023, -0.114, 0.37);
        assert_eq!(
            offset_from_mesh(feet.into(), feet.into(), prediction),
            prediction
        );
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
#[test]
fn the_first_walk_frame_moves_the_view_at_every_tick_phase() -> anyhow::Result<()> {
    use crate::slots::Slot;
    use glam::Vec3;
    use rustcraft_net::Input;
    use rustcraft_voxel::Block;
    let root = tempfile::tempdir()?;
    let (mut slot, mut world) = Slot::create(root.path(), "Preview".into(), 77)?;
    let mut actor = slot.info.explorer.clone();
    let mut life = slot.info.life.clone();
    let mut player = slot.info.player;
    player.feet = [0.5, 117., 0.5];
    for x in -1..=1 {
        for z in -1..=1 {
            world.set(x, 116, z, Block::Stone);
            for y in 117..=120 {
                world.set(x, y, z, Block::Air);
            }
        }
    }
    let mut driver = slot.attach(&mut world, &mut life, &mut player, &mut actor)?;
    let start = player;
    for fps in [30, 60, 120, 144] {
        let mut elapsed = 0.;
        for _ in 0..fps {
            // Try the first press at each possible alignment with a 20 Hz tick.
            player = start;
            driver.suspend();
            driver.submit(Input {
                movement: [0, 1],
                ..Input::default()
            })?;
            let next = driver.preview_feet(&mut world, player, &actor).unwrap();
            let steps = super::embedded::ticks(&mut elapsed, 1. / fps as f32);
            let eye = if steps == 0 {
                let feet = driver
                    .frame_feet(&mut world, player, &actor, elapsed)
                    .unwrap();
                assert_eq!(player.feet, start.feet);
                Vec3::from(feet)
            } else {
                slot.state(&mut world, &mut life, &mut player, &mut actor)
                    .advance(&mut driver);
                assert_eq!(player.feet, next);
                Vec3::from(player.feet)
            };
            assert!(
                eye.x != start.feet[0] || eye.z != start.feet[2],
                "no motion at {fps} Hz"
            );
        }
    }
    Ok(())
}

#[test]
fn camera_tracks_substeps_and_snaps_on_large_movements() {
    let start = [2., 65., 4.];
    let end = [2.0625, 65.125, 4.];
    let offset = |t| camera_offset(start, end, t / PHYSICS_HZ);
    assert_eq!(offset(0.), glam::Vec3::from(start) - glam::Vec3::from(end));
    for i in 1..=4 {
        let t = i as f32 / 4.;
        assert_eq!(offset(t), offset(0.) * (1. - t));
    }
    assert_eq!(offset(2.), glam::Vec3::ZERO);
    assert_eq!(camera_offset(start, [5.; 3], 0.), glam::Vec3::ZERO);
}

// A bed can be several blocks from the point where Use was pressed.
// Center the view on the mattress and look down in both external modes.
// If a nearby wall crowds the view, try the nearer clear shoulder.
fn resting_view(
    world: &mut rustcraft_voxel::World,
    head: [i32; 3],
    foot: [i32; 3],
    yaw: f32,
    facing: bool,
    settle: f32,
) -> (glam::Vec3, glam::Vec3) {
    use glam::Vec3;
    let point = |cell: [i32; 3]| Vec3::from(cell.map(|i| i as f32));
    let center = (point(head) + point(foot)) * 0.5 + Vec3::new(0.5, 0.87, 0.5);
    let mut best = (center, Vec3::NEG_Z);
    let mut distance = 0.;
    for turn in [0., 0.9, -0.9] {
        let angle = yaw + turn;
        let side = Vec3::new(angle.sin(), 0., -angle.cos());
        let away =
            (if facing { side } else { -side } + Vec3::Y * (0.56 + 0.2 * settle)).normalize();
        let eye = rustcraft_voxel::player::third_person_eye(world, center, away);
        let visible = eye.distance_squared(center);
        if visible >= distance {
            best = (eye, -away);
            distance = visible;
        }
        if distance >= 2.4 * 2.4 {
            break;
        }
    }
    best
}

#[test]
fn both_external_views_follow_the_mattress_and_stay_inside_the_room() {
    use glam::Vec3;
    use rustcraft_voxel::{Block, World};
    let mut world = World::new(79);
    for (x, z) in [(0, 1), (1, 0), (-1, 0), (0, -1), (0, 0)] {
        let foot = [5 + x, 116, 5 + z];
        let center = Vec3::new(5.5 + x as f32 * 0.5, 116.87, 5.5 + z as f32 * 0.5);
        for facing in [false, true] {
            for yaw in [0., 1.2, 2.4, -0.8] {
                for settle in [0., 0.25, 1.] {
                    let (eye, look) =
                        resting_view(&mut world, [5, 116, 5], foot, yaw, facing, settle);
                    let offset = center - eye;
                    assert!(look.y < -0.4 && eye.y > center.y);
                    assert!(offset.length() > 3.6 && offset.length() < 3.7);
                    assert!(look.abs_diff_eq(offset.normalize(), 0.00001));
                    let heading = Vec3::new(yaw.sin(), 0., -yaw.cos());
                    assert_eq!(look.dot(heading) < 0., facing);
                }
            }
        }
    }
    for x in 0..11 {
        for z in 0..11 {
            world.set(x, 118, z, Block::Stone);
        }
    }
    let (eye, _) = resting_view(&mut world, [5, 116, 5], [5, 116, 6], 0., true, 1.);
    assert!(eye.y > 117. && eye.y < 118.);
}

// In classic play the remainder belongs to a 60 Hz physics step. Embedded
// play accumulates a whole world tick. Both use the same 20 Hz fleet.
fn craft_blend(tick: u32, elapsed: f32, embedded: bool) -> f32 {
    let steps = super::play::STEPS_PER_TICK;
    let partial = if embedded { 0. } else { (tick % steps) as f32 };
    ((partial + elapsed * PHYSICS_HZ) / steps as f32).clamp(0., 1.)
}

impl Desktop {
    /// The streamer and GPU caches refer to the same world and dimension.
    pub(super) fn reset_scene(&mut self) {
        self.water_vision = Default::default();
        self.boat_look = Default::default();
        self.lake = None;
        self.book = None;
        self.inscription.reset();
        self.chime = Default::default();
        self.audio.reset_wildlife();
        self.lids = Default::default();
        self.audio.reset_masons();
        self.previous_feet = None;
        self.preview_player = None;
        self.subjects.clear();
        self.remote = Default::default();
        self.world.preview_blocks(&[]);
        self.stride = Default::default();
        self.fov = Default::default();
        self.equip = Default::default();
        self.scene = Scene::default();
        self.renderer
            .renderer
            .write()
            .callback_resources
            .get_mut::<TerrainGpu>()
            .expect("GPU initialized")
            .clear();
    }

    pub(super) fn wildlife_sounds(&mut self, entities: &[ActorView]) {
        if matches!(self.menu, Menu::Play) && self.benchmark.is_none() && self.smoke.is_none() {
            let local;
            let village = if self.online.playing {
                &self.remote.village
            } else {
                local = if entities
                    .iter()
                    .any(|e| e.zombie_villager().is_some() || e.villager().is_some())
                {
                    self.life
                        .village_view(self.player.feet, self.explorer.owner, entities)
                } else {
                    Default::default()
                };
                &local
            };
            self.audio.mason_work(
                entities,
                &self.world,
                self.life.time,
                self.life.world_time(),
                self.player.feet,
                self.prefs.sound,
            );
            self.audio.listener_yaw(self.player.yaw);
            let riding = self.explorer.mount;
            let peers = self.online.playing.then_some(&self.remote.horses);
            self.audio.wildlife_with_riders(
                entities,
                self.life.time,
                self.player.feet,
                self.prefs.sound,
                village,
                |id| {
                    matches!(riding, Some(rustcraft_survival::life::Ride::Horse(m)) if m == id)
                        || peers.is_some_and(|h| {
                            h.animal(id).is_some_and(|a| a.rider.is_some())
                                || h.passenger(id).is_some()
                        })
                },
            );
            let seated = matches!(
                self.explorer.mount,
                Some(rustcraft_survival::life::Ride::Craft(_))
            );
            self.audio.ride_sounds(
                entities,
                self.life.time,
                self.player.feet,
                seated.then(|| self.explorer.aiming_player(&self.player).eye()),
                self.prefs.sound,
                &self.world,
            );
        }
    }

    pub(super) fn upload_actors(&self, peers: &[Peer], entities: &[ActorView]) {
        let (local, ropes, patients, mounts, shoal, effects);
        let local_racks;
        let campfires = if self.online.playing {
            &self.remote.campfires
        } else {
            local_racks = self.life.campfire_view(self.player.feet);
            &local_racks
        };
        let (courting, leads, village, horses, fish, elixirs) = if self.online.playing {
            (
                &self.remote.courting,
                &self.remote.leads,
                &self.remote.village,
                &self.remote.horses,
                &self.remote.fish,
                &self.remote.elixirs,
            )
        } else {
            local = self.life.courting_animals(entities);
            ropes = self
                .life
                .lead_views(entities, &self.explorer, self.player.feet, []);
            patients = self
                .life
                .village_view(self.player.feet, self.explorer.owner, entities);
            mounts = self
                .life
                .horse_view(self.player.feet, entities, &self.explorer, []);
            shoal = self.life.fish_view(self.player.feet, entities);
            let avatar = (!peers.is_empty() && !self.explorer.gear.effects.is_empty())
                .then_some(&self.explorer);
            effects = self
                .life
                .elixir_view(self.player.feet, entities, &self.explorer, avatar);
            (&local, &ropes, &patients, &mounts, &shoal, &effects)
        };
        let mut renderer = self.renderer.renderer.write();
        let gpu = renderer
            .callback_resources
            .get_mut::<TerrainGpu>()
            .expect("GPU initialized");
        gpu.gateway_beams(self.life.gateway_beams(&self.world));
        gpu.network_motion(self.online.playing);
        gpu.viewer_meal(crate::held::crumbs::Serving::owner(
            self.displayed_interaction(),
            self.life.time,
        ));
        gpu.update_actors(
            &self.renderer.device,
            &self.renderer.queue,
            ActorFrame {
                local_craft: matches!(
                    self.explorer.mount,
                    Some(rustcraft_survival::life::Ride::Craft(_))
                ),
                #[cfg(feature = "item-studio")]
                shot_seats: None,
                campfires,
                peers,
                entities,
                courting,
                leads,
                cages: if self.online.playing {
                    self.remote.cages.as_slice().into()
                } else {
                    self.life.cage_views(&self.world, self.player.feet).into()
                },
                village: Some(village),
                horses: Some(horses),
                fish: Some(fish),
                elixirs: (!elixirs.shots.is_empty()
                    || !elixirs.clouds.is_empty()
                    || !elixirs.splashes.is_empty()
                    || !elixirs.creatures.is_empty()
                    || elixirs.peers.iter().any(|s| *s != Default::default()))
                .then_some(elixirs),
                notes: &self.life.notes,
                devices: if self.online.playing {
                    self.remote.devices.as_slice().into()
                } else {
                    self.life
                        .machines
                        .audible_devices(self.life.time, self.player.feet)
                        .collect()
                },
                listener: self.player.feet,
                view_yaw: self.player.yaw,
                encounter: &self.encounter,
                furnishings: &self.furnishings,
                daylight: self.life.daylight(),
                tick: self.life.time,
                world: &self.world,
            },
        );
    }

    pub(super) fn self_avatar(&self) -> Option<Peer> {
        (self.view_mode != ViewMode::FirstPerson).then(|| Peer {
            session: 0,
            epoch: 0,
            gesture: {
                let mut gesture = self.displayed_interaction().gesture(self.life.time);
                // A network mesh can follow pending travel before the
                // corresponding gesture reaches us from the server.
                if self.online.playing {
                    let mut body = self.viewing_body();
                    // The endpoint of a pending stride can already stand
                    // while the mesh is still sliding out of a low opening.
                    if self.player.prone() && !body.prone() {
                        let offset = self.walking_sample(self.avatar_offset()).0;
                        body = displayed_body(&self.world, self.player, body, offset);
                    }
                    gesture = travelling_gesture(gesture, body, self.explorer.has_wings());
                }
                gesture.with_mount(self.explorer.mount)
            },
            name: String::new(),
            skin: None,
            armor: self
                .explorer
                .gear
                .armor
                .map(|piece| piece.map_or(0, |s| s.worn_appearance())),
            held: self.explorer.pack.items.belt[self.player.slot],
            swing: ((1. - self.input.swing_progress()) * 6.).round() as u8,
            offhand: self.explorer.offhand_view(),
            weapon_pose: self.explorer.main_pose(),
            sneak: self.player.sneaking,
            pitch: self.player.pitch,
            feet: self.player.feet,
            yaw: self.player.yaw,
        })
    }

    pub(super) fn viewer_offset(&self) -> glam::Vec3 {
        self.viewer_sample().0
    }

    fn viewer_sample(&self) -> (glam::Vec3, Option<f32>, Option<f32>) {
        if matches!(
            self.explorer.mount,
            Some(rustcraft_survival::life::Ride::Craft(_))
        ) {
            let fixed = (!self.online.playing)
                .then(|| craft_blend(self.tick, self.elapsed, self.embedded.is_some()));
            let (offset, blend, heading) = self
                .renderer
                .renderer
                .read()
                .callback_resources
                .get::<TerrainGpu>()
                .expect("GPU initialized")
                .craft_sample(self.player.feet, fixed);
            return (offset, Some(blend), heading);
        }
        if let Some(rustcraft_survival::life::Ride::Horse(id)) = self.explorer.mount {
            let (offset, blend) = self
                .renderer
                .renderer
                .read()
                .callback_resources
                .get::<TerrainGpu>()
                .expect("GPU initialized")
                .horse_sample(id, self.player.feet);
            return (offset, Some(blend), None);
        }
        let offset = if self.online.playing {
            self.remote.offset
        } else if self.menu == Menu::Play && self.explorer.mount.is_none() {
            self.preview_player.map_or(glam::Vec3::ZERO, |shown| {
                glam::Vec3::from(shown.feet) - glam::Vec3::from(self.player.feet)
            })
        } else if matches!(self.menu, Menu::Play)
            && let Some(previous) = self.previous_feet
        {
            camera_offset(
                previous,
                self.player.feet,
                self.elapsed / super::play::STEPS_PER_TICK as f32,
            )
        } else {
            glam::Vec3::ZERO
        };
        self.walking_sample(offset)
    }

    fn walking_sample(&self, offset: glam::Vec3) -> (glam::Vec3, Option<f32>, Option<f32>) {
        if self.explorer.mount.is_none()
            && !self.explorer.flying
            && self.explorer.vitals.health > 0
            && (self.online.playing || self.menu == Menu::Play && self.embedded.is_some())
        {
            let renderer = self.renderer.renderer.read();
            let (carts, blend) = renderer
                .callback_resources
                .get::<TerrainGpu>()
                .expect("GPU initialized")
                .nearby_carts();
            let clipped = walking_offset(self.player.feet, offset, carts, blend);
            if clipped != offset {
                // An edit can close the gap behind a moving cart after
                // the previous sample. Fall back to the confirmed stance.
                let shown = displayed_body(&self.world, self.player, self.viewing_body(), clipped);
                if shown.obstructed_by_edit(&self.world) {
                    return (glam::Vec3::ZERO, None, None);
                }
                return (clipped, Some(blend), None);
            }
        }
        (offset, None, None)
    }

    pub(super) fn camera_pose(&mut self) -> (glam::Vec3, glam::Vec3) {
        self.camera_at(self.viewer_offset())
    }

    fn viewer_eye(&self, offset: glam::Vec3) -> glam::Vec3 {
        let body = displayed_body(&self.world, self.player, self.viewing_body(), offset);
        self.explorer.aiming_player(&body).eye()
    }

    fn camera_at(&mut self, offset: glam::Vec3) -> (glam::Vec3, glam::Vec3) {
        let mut eye = self.viewer_eye(offset);
        let mut view = self.player;
        let settle = self.recline();
        if self.view_mode == ViewMode::FirstPerson && settle > 0. {
            // Stay inside the body's column, including in a low shelter.
            eye.y -= 0.58 * settle;
            view.pitch += (0.38 - view.pitch) * settle;
        }
        let forward = view.forward();
        if self.view_mode == ViewMode::FirstPerson
            || !matches!(self.menu, Menu::Play | Menu::Paused)
        {
            return (eye, forward);
        }
        if let Activity::Resting { head, foot, .. } = self.explorer.interaction.activity {
            return resting_view(
                &mut self.world,
                head,
                foot,
                view.yaw,
                self.view_mode == ViewMode::Facing,
                settle,
            );
        }
        // A downward boarding aim would swing the front camera below
        // the deck or underwater. Only constrain the external camera arm.
        // Neither the player's gaze nor their interaction ray changes.
        if self.view_mode == ViewMode::Facing
            && matches!(
                self.explorer.mount,
                Some(rustcraft_survival::life::Ride::Craft(_))
            )
        {
            view.pitch = seated_front_pitch(view.pitch);
        }
        standing::pose(&mut self.world, eye, view.forward(), self.view_mode)
    }

    pub(super) fn scoping(&self) -> bool {
        self.input.scoping
            && self.view_mode == ViewMode::FirstPerson
            && matches!(self.menu, Menu::Play)
            && self.explorer.vitals.health > 0
            && self.explorer.station == Station::Closed
            && self.explorer.using_spyglass(self.player.slot)
    }

    pub(super) fn walking_motion(&self) -> glam::Vec2 {
        if self.prefs.view_bobbing
            && !self.scoping()
            && self.view_mode == ViewMode::FirstPerson
            && self.explorer.mount.is_none()
        {
            self.stride.sample(self.elapsed)
        } else {
            glam::Vec2::ZERO
        }
    }

    pub(super) fn view_matrix(&self, eye: glam::Vec3, look: glam::Vec3, aspect: f32) -> glam::Mat4 {
        let projection = glam::Mat4::perspective_rh(
            self.fov
                .degrees(self.prefs.field_of_view, self.prefs.fov_effects)
                .to_radians()
                * if self.scoping() { 0.1 } else { 1. },
            aspect.max(0.1),
            0.05,
            far_plane(
                self.world.min_y(),
                self.world.max_y(),
                eye.y,
                self.prefs.view_chunks,
            ),
        );
        // Roll around the sight line so the crosshair still points at the target.
        let mut roll = self.walking_motion().x * 0.006;
        if self.prefs.view_bobbing && self.view_mode == ViewMode::FirstPerson {
            let impact = self.explorer.vitals.hurt_phase();
            roll += 0.065 * (impact * 1.7).sin() * impact;
        }
        if self.prefs.view_bobbing
            && !self.scoping()
            && self.view_mode == ViewMode::FirstPerson
            && let Some(dose) = self
                .explorer
                .gear
                .effects
                .iter()
                .find(|d| d.effect == rustcraft_survival::alchemy::Effect::Nausea)
        {
            let phase = (self.tick % super::play::STEPS_PER_TICK) as f32
                / super::play::STEPS_PER_TICK as f32;
            roll += nausea_roll(dose.ticks, phase);
        }
        projection
            * glam::Mat4::from_rotation_z(roll)
            * glam::Mat4::look_to_rh(eye, look, glam::Vec3::Y)
    }

    pub(super) fn backdrop(&mut self, ctx: &egui::Context) -> Option<[i32; 3]> {
        if self.menu.is_home() {
            // Only one terrain stream and GPU cache live at a time. Returning
            // from play drops every column, worker ticket and actor from it.
            if self.lake.is_none() {
                debug_assert!(self.slot.is_none() && !self.online.playing);
                self.reset_scene();
                self.world = crate::lake::world();
                self.lake = Some(Default::default());
            }
            self.lake.as_mut().unwrap().paint(
                ctx,
                &self.renderer,
                &mut self.scene,
                &mut self.world,
                &self.prefs,
                self.smoke.as_ref().and_then(|s| s.title_seconds()),
            );
            return None;
        }
        let area = ctx.screen_rect();
        let radius = if self.online.playing {
            self.prefs.view_chunks.min(crate::streaming::VIEW_DISTANCE)
        } else {
            self.prefs.view_chunks
        };
        self.scene.set_radius(radius);
        let (sample, rider_blend, heading) = self.viewer_sample();
        self.boat_look
            .sample(self.explorer.mount, heading, &mut self.player.yaw);
        let (eye, look) = self.camera_at(sample);
        let body_visible = self.view_mode != ViewMode::FirstPerson
            && standing::clear_of_body(eye, self.viewer_eye(sample));
        #[cfg(feature = "interaction-trace")]
        crate::interaction::camera(look.x);
        if let Some(benchmark) = &mut self.benchmark {
            benchmark.observe_camera(eye);
        }
        let [x, _, z] = eye.floor().as_ivec3().to_array();
        let center = ChunkPos::at(x, z);
        self.update_lids();
        let belt = &self.explorer.pack.items.belt;
        let hand = self.remote.placements.belt(belt).as_ref().unwrap_or(belt)[self.player.slot];
        // The hand model includes pending placements. Guide marks and outlines
        // must follow the same physical stack as the authoritative ray.
        let aiming = self.explorer.targeting_stack(self.player.slot);
        let indicator = crate::renderer::indicators::held(self.explorer.mode, aiming);
        // Remote clocks are snapshot-based. Keep streak motion smooth
        // between packets. Local weather pauses with the simulation.
        let seconds = if self.online.playing {
            ctx.input(|i| i.time)
        } else {
            self.life.time as f64 / 20. + f64::from(self.elapsed)
        };
        let (player_offset, surroundings) = {
            let mut renderer = self.renderer.renderer.write();
            let gpu = renderer
                .callback_resources
                .get_mut::<TerrainGpu>()
                .expect("GPU initialized");
            let measuring = self.benchmark.is_some();
            #[cfg(not(target_arch = "wasm32"))]
            let measuring = measuring || self.trace.is_some();
            let stream_start = measuring.then(web_time::Instant::now);
            if self.benchmark.is_some() {
                gpu.columns.measure();
            }
            self.scene
                .prepare(&mut self.world, center, gpu, &self.renderer.device);
            // The 0.05 near plane, including its corners at up to 140°,
            // stays inside a one-cell halo through a 4:1 aspect ratio.
            let rect = ctx.screen_rect();
            gpu.columns.enclosure = if rect.width() <= 4. * rect.height() {
                self.scene
                    .enclosure(&self.world, eye.floor().as_ivec3().to_array())
            } else {
                None
            };
            #[cfg(not(target_arch = "wasm32"))]
            if let (Some(trace), Some(start)) = (&mut self.trace, stream_start) {
                trace.scene(start, eye, look, self.scene.metrics);
            }
            if let (Some(benchmark), Some(start)) = (&mut self.benchmark, stream_start) {
                let cell = benchmark.route.edit_cell(self.player.feet[1]);
                benchmark.observe_terrain(start.elapsed(), self.scene.cell_current(cell));
            }
            let surroundings = gpu.precipitation(
                &self.renderer,
                &self.world,
                eye,
                self.life.environment.weather,
                seconds,
            );
            gpu.lids = self.lids.blocks();
            gpu.vehicle_lids(self.lids.vehicles());
            let previews = self.remote.visible_previews(&mut self.world, &self.scene);
            gpu.indicators(&self.renderer, &self.world, eye, indicator, previews);
            #[cfg(all(feature = "interaction-trace", target_arch = "wasm32"))]
            self.trial.bridge_draw(previews, &self.world, &self.scene);
            #[cfg(feature = "interaction-trace")]
            if previews.contains(&([8, 120, 5], rustcraft_voxel::Block::Dirt)) {
                crate::interaction::mark("preview", 1, 0);
            }
            gpu.face_boards(
                &self.renderer.device,
                &self.renderer.queue,
                &self.world,
                &self.furnishings,
                eye.to_array(),
            );
            (
                body_visible.then(|| offset_from_mesh(gpu.viewer_feet(), self.player.feet, sample)),
                surroundings,
            )
        };
        if self.menu == Menu::Loading {
            if self.scene.spawn_progress() < 1. {
                crate::lake::loading(ctx);
                return None;
            }
            // World loading time must not become a burst of simulation steps.
            if self.smoke.is_none() && !ctx.input(|i| i.focused) {
                self.pause(ctx);
            } else {
                self.resume(ctx);
            }
        }
        let aimed = (matches!(self.menu, Menu::Play)
            && !self.explorer.interaction.resting()
            && matches!(self.explorer.station, Station::Closed))
        .then(|| self.aimed_block())
        .flatten();
        let target = aimed.map(|hit| hit.hit.0).filter(|&cell| {
            self.world.loaded_block(cell).is_none_or(|b| {
                !matches!(b.launch_id(), 4389..=4391)
                    || indicator.is_some_and(|id| b.operator_indicator(id))
            })
        });
        let outline = target.or_else(|| {
            let cell = aimed?.hit.0;
            let block = self.world.loaded_block(cell)?;
            crate::renderer::indicators::light_outline(block, aiming).then_some(cell)
        });
        if target.is_some() {
            self.input.continue_swing();
        }
        #[cfg(feature = "interaction-trace")]
        if self.online.playing {
            crate::interaction::mark(
                "aim",
                u64::from(target == Some([8, 120, 5])),
                u64::from(self.input.swing_progress() < 1.),
            );
        }
        let hand = (self.view_mode == ViewMode::FirstPerson
            && !self.scoping()
            && !self.explorer.interaction.resting()
            && !self.hide_hud
            && matches!(self.menu, Menu::Play | Menu::Paused)
            && self.book.is_none()
            && !super::input::locked(&self.explorer))
        .then(|| {
            let hand = self.equip.view_hands(
                (hand, self.explorer.main_pose()),
                self.explorer.offhand_view(),
                if self.smoke.as_ref().is_some_and(|smoke| smoke.mining) {
                    0.27
                } else if self.smoke.as_ref().is_some_and(|smoke| smoke.demo) {
                    let fraction = (self.tick % super::play::STEPS_PER_TICK) as f32
                        / super::play::STEPS_PER_TICK as f32;
                    1. - (f32::from(self.explorer.swing) - fraction).max(0.) / 6.
                } else {
                    self.input.swing_progress()
                },
                self.walking_motion(),
                area.aspect_ratio(),
                (self.prefs.view_bobbing && matches!(self.menu, Menu::Play))
                    .then_some(glam::vec2(self.player.yaw, self.player.pitch)),
            );
            let action = self.displayed_interaction();
            let serving = crate::held::crumbs::Serving::owner(action, self.life.time);
            let hand = hand.finished(serving, |at, ticks| self.action_fraction(at, ticks));
            if let Activity::Eating { item, started, .. } = action.activity {
                hand.eating(item, self.action_fraction(started, meal_ticks(item)))
            } else {
                hand
            }
        });
        use rustcraft_survival::alchemy::Effect;
        let medium = self.world.medium(eye.to_array());
        if self.gameplay_audio() {
            self.audio
                .water(eye, medium, surroundings, self.life.time, self.prefs.sound);
        }
        let local_effects;
        let effects = if self.online.playing {
            &self.remote.elixirs
        } else {
            local_effects = self.life.viewer_effects(&self.explorer);
            &local_effects
        };
        let cb = Landscape {
            vision: crate::renderer::Vision {
                water: self.water_vision.sample(self.life.time, medium.is_water()),
                night: self.explorer.gear.active(Effect::NightVision).is_some(),
                invisible: self.explorer.gear.active(Effect::Invisibility).is_some(),
                darkness: effects.darkness,
                blindness: effects.blindness,
            },
            hand,
            player_offset,
            clouds: self.prefs.clouds,
            medium,
            resolution: self.world_scale.percent,
            benchmark_drawn: {
                let receipt = self.benchmark.as_ref().map(|b| b.drawn.clone());
                #[cfg(not(target_arch = "wasm32"))]
                let receipt = receipt.or_else(|| self.trace.as_ref().map(|t| t.receipt.clone()));
                receipt
            },
            eye,
            dimension: rustcraft_survival::travel::Dimension::of(&self.world),
            daylight: self.life.daylight(),
            radius,
            clock: self.life.world_time(),
            light: if self.online.playing {
                self.remote.light
            } else {
                self.life.nearest_light(self.player.feet)
            },

            damage: self.mining_progress(target),
            view: self.view_matrix(eye, look, area.aspect_ratio()),
            target: outline.filter(|_| !self.hide_hud).and_then(|cell| {
                if !self.input.mine_held
                    && let Some(aim) = aimed
                {
                    if let Some((at, bounds)) = aim
                        .slab_preview(&self.player)
                        .or_else(|| aim.wall_preview(&self.player))
                    {
                        return Some(Selection::single(at, bounds));
                    }
                    if let Some((at, mask)) = aim.stair_preview(&self.player) {
                        return Some(Selection::stairs(at, mask));
                    }
                }
                let block = self.world.get(cell[0], cell[1], cell[2]);
                if let Some(stair) = block.stair() {
                    let neighbors = rustcraft_voxel::shape::horizontal(cell, |[x, y, z]| {
                        self.world.get(x, y, z)
                    });
                    return Some(Selection::stairs(cell, stair.octants(neighbors)));
                }
                rustcraft_voxel::player::selection_bounds(&mut self.world, cell).map(|bounds| {
                    if block.launch_id() == 55 {
                        let base = self.world.get(cell[0], cell[1] - 1, cell[2]);
                        return Selection::wire(cell, bounds, base);
                    }
                    Selection::for_block(cell, bounds, self.furnishings.board(cell, block))
                })
            }),
        };
        ctx.layer_painter(egui::LayerId::background())
            .add(Callback::new_paint_callback(
                area,
                cb.onscreen_at(self.menu == Menu::Paused, rider_blend),
            ));
        if self.menu == Menu::Play && !self.hide_hud && self.book.is_none() {
            let timers = effects.timers().collect::<Vec<_>>();
            if !timers.is_empty() {
                let painter = ctx.layer_painter(egui::LayerId::background());
                #[cfg(not(target_arch = "wasm32"))]
                let (top, pad) = (36., None);
                #[cfg(target_arch = "wasm32")]
                let (top, pad) = (crate::web::hud_top(ctx, 36., Some(164.)), action_pad());
                effect_timers(&painter, area, top, timers, pad);
            }
        }
        if self.view_mode == ViewMode::FirstPerson && !self.hide_hud {
            let frost = effects.frost;
            if frost > 0 {
                ctx.layer_painter(egui::LayerId::background())
                    .add(frost_border(area, frost));
            }
        }
        target
    }

    pub(super) fn mining_progress(&self, target: Option<[i32; 3]>) -> f32 {
        if !self.input.mine_held || target.is_none() {
            return 0.;
        }
        if !self.online.playing && target == self.explorer.mining_cell() {
            return self.explorer.progress.clamp(0., 1.);
        }
        self.remote
            .mining_progress(target, self.explorer.progress)
            .clamp(0., 1.)
    }
}

// #touch and the canvas share safe-area insets. The stick mirrors this
// action grid in CSS pixels. Eat or Drink sits above its right column.
#[cfg(target_arch = "wasm32")]
pub(super) fn action_pad() -> Option<egui::Rect> {
    use wasm_bindgen::JsCast;
    let actions = web_sys::window()?
        .document()?
        .get_element_by_id("actions")?
        .dyn_into::<web_sys::HtmlElement>()
        .ok()?;
    let width = actions.offset_width();
    (width > 0).then(|| {
        egui::Rect::from_min_size(
            egui::pos2(actions.offset_left() as f32, actions.offset_top() as f32),
            egui::Vec2::splat(width as f32),
        )
    })
}

// Width in egui points for short notices above and below the sight.
// On taller devices the notices can sit entirely above the controls.
#[cfg(target_arch = "wasm32")]
pub(super) fn touch_gap(ctx: &egui::Context) -> Option<f32> {
    let zoom = ctx.zoom_factor();
    let pad = action_pad()?;
    let screen = ctx.screen_rect().size() * zoom;
    if screen.y > 420. && screen.y * 0.66 + 32. < pad.top() {
        return None;
    }
    let room = if screen.y * 0.5 + 48. < pad.top() {
        screen.x - 32.
    } else {
        2. * pad.left() - screen.x - 10.
    };
    Some(room.max(52.) / zoom)
}

fn effect_timers(
    painter: &egui::Painter,
    area: egui::Rect,
    inset: f32,
    timers: Vec<String>,
    pad: Option<egui::Rect>,
) {
    let zoom = painter.ctx().zoom_factor();
    let mut top = area.right_top() + egui::vec2(-12., inset);
    let mut size = (area.width() / 26.)
        .min(area.height() / 20.)
        .clamp(11., 14.);
    let mut padding = egui::vec2(6., 3.);
    let color = egui::Color32::from_rgb(230, 234, 239);
    let mut bounds = egui::Rect::NOTHING;
    // A full stack can run behind the action buttons. Reserve the 44px
    // consume button and its 8px gap even during a change of held item.
    let bottom = inset + timers.len() as f32 * (1.3 * size + 8.);
    let short = area.height() * zoom <= 320.5;
    let band = pad
        .filter(|pad| short || bottom * zoom + 56. > pad.top())
        .map(|pad| {
            // On short screens game.css puts Eat/Drink beside the toolbar.
            // Use the strip below that row, clear of both the pads and
            // the mirrored prompt for a trade or another serving.
            let left = 5.;
            let right = if short {
                area.width() * zoom - left
            } else {
                pad.center().x
            };
            top = area.left_top() + egui::vec2(left, if short { 49. } else { 56. }) / zoom;
            size = if short { 9. } else { 11. } / zoom;
            padding = egui::vec2(2., 0.25) / zoom;
            if short {
                // At minimum height even the second row would cover the
                // stick. Fit the actual text including the level and time.
                let available = right - left - 7. * timers.len().saturating_sub(1) as f32 - 2.;
                while size * zoom > 6. {
                    let font = egui::FontId::proportional(size);
                    let width = timers
                        .iter()
                        .map(|text| {
                            painter
                                .layout_no_wrap(text.clone(), font.clone(), color)
                                .size()
                                .x
                        })
                        .sum::<f32>();
                    if width * zoom <= available {
                        break;
                    }
                    size -= 0.5 / zoom;
                }
            }
            (top.x, area.left() + right / zoom)
        });
    for text in timers {
        let galley = painter.layout_no_wrap(text, egui::FontId::proportional(size), color);
        let at = if let Some((left, right)) = band {
            if top.x > left && top.x + galley.size().x + padding.x > right {
                top.x = left;
                top.y += galley.size().y + 0.75 / zoom;
            }
            let at = top;
            top.x += galley.size().x + 7. / zoom;
            at
        } else {
            let at = top - egui::vec2(galley.size().x, 0.);
            top.y += galley.size().y + 8.;
            at
        };
        let rect = egui::Rect::from_min_size(at, galley.size()).expand2(padding);
        bounds = bounds.union(rect);
        painter.rect_filled(rect, 2., egui::Color32::from_black_alpha(178));
        painter.galley(at, galley, egui::Color32::WHITE);
    }
    // These panels are painted on the background, outside egui's Area
    // tracking. Reserve their bounds for this pass only.
    let ctx = painter.ctx();
    let pass = ctx.cumulative_pass_nr();
    ctx.data_mut(|d| d.insert_temp("effect_timers".into(), (pass, bounds)));
}

pub(super) fn timer_bounds(ctx: &egui::Context) -> Option<egui::Rect> {
    let pass = ctx.cumulative_pass_nr();
    ctx.data(|d| d.get_temp::<(u64, egui::Rect)>("effect_timers".into()))
        .filter(|(drawn, _)| *drawn == pass)
        .map(|(_, bounds)| bounds)
}

#[test]
fn target_name_avoids_timers_only_while_they_are_visible() {
    let effects = ElixirView {
        bad_omen: Some((4, 120_000)),
        trial_omen: 90_000,
        ..Default::default()
    };
    for (h, left, top, span) in [
        (321.0_f32, 222., 129., 92.),
        (481., 222., 289., 92.),
        (568., 191.2, 344.08, 116.),
    ] {
        let zoom = (320_f32 / 364.).min(h / 376.);
        let area = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(320., h) / zoom);
        let pad = egui::Rect::from_min_size(egui::pos2(left, top), egui::Vec2::splat(span));
        let ctx = egui::Context::default();
        super::theme::configure_theme(&ctx);
        ctx.options_mut(|options| options.zoom_factor = zoom);
        for active in [true, false] {
            let mut label = None;
            let out = ctx.run(
                egui::RawInput {
                    screen_rect: Some(area),
                    ..Default::default()
                },
                |ctx| {
                    if active {
                        effect_timers(
                            &ctx.layer_painter(egui::LayerId::background()),
                            area,
                            62. / zoom,
                            effects.timers().collect(),
                            Some(pad),
                        );
                    }
                    label = super::hud::target_rect(
                        ctx,
                        62. / zoom,
                        46. / zoom,
                        None,
                        None,
                        false,
                        Some(pad),
                    );
                },
            );
            let label = label.expect("room for Stone above the sight");
            assert!(label.bottom() < area.center().y);
            let mut panels = 0;
            for s in out.shapes {
                if let egui::Shape::Rect(panel) = s.shape {
                    panels += 1;
                    assert!(
                        !panel.rect.intersects(label),
                        "{h}: {:?} {label:?}",
                        panel.rect
                    );
                }
            }
            assert_eq!(panels, if active { 2 } else { 0 });
            if !active {
                assert!((label.top() * zoom - 62.).abs() < 0.1);
            }
        }
    }
}
#[test]
fn target_name_keeps_wheat_clear_of_touch_buttons() {
    // At 375 × 321 the first choice for the label is taken by timers.
    // Both alternate positions cross the action buttons and thumbstick.
    let area = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(375., 321.));
    let pad = egui::Rect::from_min_size(egui::pos2(246., 113.), egui::Vec2::splat(116.));
    let ctx = egui::Context::default();
    super::theme::configure_theme(&ctx);
    let _ = ctx.run(
        egui::RawInput {
            screen_rect: Some(area),
            ..Default::default()
        },
        |ctx| {
            let painter = ctx.layer_painter(egui::LayerId::background());
            let width = painter
                .layout_no_wrap(
                    "Growing wheat".into(),
                    egui::FontId::proportional(16.),
                    egui::Color32::WHITE,
                )
                .size()
                .x;
            let label = |w| super::hud::target_rect(ctx, 62., w, None, None, false, Some(pad));
            assert!(label(width).is_some());
            effect_timers(
                &painter,
                area,
                62.,
                vec!["Bad Omen IV 100:00".into(), "Trial Omen 75:00".into()],
                Some(pad),
            );
            assert_eq!(label(width), None);
            assert!(label(46.).is_some());
        },
    );
}

#[test]
fn omen_timers_fit_beside_the_sight_and_below_the_touch_toolbar() {
    let effects = ElixirView {
        blindness: 400,
        darkness: 260,
        mining_fatigue: 6000,
        bad_omen: Some((4, 120_000)),
        trial_omen: 90_000,
        ..Default::default()
    };
    let ctx = egui::Context::default();
    for (w, h) in [(320., 240.), (320., 568.), (568., 320.), (1280., 720.)] {
        let area = egui::Rect::from_min_size(egui::Pos2::ZERO, egui::vec2(w, h));
        let out = ctx.run(
            egui::RawInput {
                screen_rect: Some(area),
                ..Default::default()
            },
            |ctx| {
                effect_timers(
                    &ctx.layer_painter(egui::LayerId::background()),
                    area,
                    62.,
                    effects.timers().collect(),
                    None,
                );
            },
        );
        let mut labels = Vec::new();
        let mut bottom = 56.;
        for shape in &out.shapes {
            if let egui::Shape::Text(t) = &shape.shape {
                let bounds = t.visual_bounding_rect();
                assert!(area.contains_rect(bounds));
                assert!(bounds.top() >= bottom && bounds.left() > area.center().x + 12.);
                bottom = bounds.bottom();
                labels.push(t.galley.text());
            }
        }
        assert_eq!(
            labels,
            [
                "Blindness 0:20",
                "Darkness 0:13",
                "Mining fatigue III 5:00",
                "Bad Omen IV 100:00",
                "Trial Omen 75:00"
            ]
        );
    }
}

#[test]
fn omen_timers_clear_touch_stick_actions_and_drink() {
    let one = ElixirView {
        bad_omen: Some((5, 120_000)),
        ..Default::default()
    };
    let pair = ElixirView {
        trial_omen: 90_000,
        ..one.clone()
    };
    let all = ElixirView {
        blindness: 400,
        darkness: 260,
        mining_fatigue: 6000,
        bad_omen: Some((4, 120_000)),
        ..pair.clone()
    };
    // CSS pixels from game.css, including the short landscape override.
    for (w, h, edge, side, base) in [
        (320.0_f32, 240.0_f32, 6., 44., 86.),
        (320., 256., 6., 44., 100.),
        (320., 321., 6., 44., 100.),
        (320., 320., 6., 44., 100.),
        (568., 320., 6., 44., 100.),
        (320., 568., 12.8, 54., 107.92),
    ] {
        let zoom = (w / 364.).min(h / 376.).clamp(0.65, 1.);
        let css = |x, y, width, height| {
            egui::Rect::from_min_size(egui::pos2(x, y) / zoom, egui::vec2(width, height) / zoom)
        };
        let area = css(0., 0., w, h);
        let top = if (w - 254.) / (2. * zoom) < 164. {
            62. / zoom
        } else {
            36.
        };
        let span = side * 2. + if side == 44. { 4. } else { 8. };
        let pad = h - base - span;
        let toolbar = if h <= 320. { 2. } else { 9. };
        let consume = if h <= 320. { toolbar } else { pad - 52. };
        let obstacles = [
            css(w / 2. - 127., toolbar, 254., 44.),
            css(edge, pad, span, span),
            css(w - edge - span, pad, span, span),
            css(w - edge - side, consume, side, 44.),
            egui::Rect::from_center_size(area.center(), egui::vec2(24., 24.)),
        ];
        for effects in [&one, &pair, &all] {
            let ctx = egui::Context::default();
            super::theme::configure_theme(&ctx);
            ctx.options_mut(|options| options.zoom_factor = zoom);
            let out = ctx.run(
                egui::RawInput {
                    screen_rect: Some(area),
                    ..Default::default()
                },
                |ctx| {
                    effect_timers(
                        &ctx.layer_painter(egui::LayerId::background()),
                        area,
                        top,
                        effects.timers().collect(),
                        Some(obstacles[2] * zoom),
                    );
                },
            );
            let mut labels = Vec::new();
            let mut panels = Vec::new();
            for shape in &out.shapes {
                let bounds = match &shape.shape {
                    egui::Shape::Text(t) => {
                        labels.push(t.galley.text());
                        t.visual_bounding_rect()
                    }
                    egui::Shape::Rect(r) => {
                        assert!(panels.iter().all(|&other| !r.rect.intersects(other)));
                        panels.push(r.rect);
                        r.rect
                    }
                    _ => continue,
                };
                assert!(area.contains_rect(bounds), "{w}×{h} {bounds:?}");
                if pad < 96. {
                    // Even the tallest fishing quote can move above the sight
                    // to clear absorption hearts. Keep that entire gap free.
                    assert!(
                        bounds.bottom() * zoom < 62.,
                        "{w}×{h} {bounds:?} {labels:?}"
                    );
                }
                for obstacle in obstacles {
                    assert!(
                        !bounds.intersects(obstacle),
                        "{w}×{h} {bounds:?} covers {obstacle:?}"
                    );
                }
            }
            assert_eq!(labels, effects.timers().collect::<Vec<_>>());
        }
    }
}

#[test]
fn camera_cycles_from_first_person_to_behind_then_facing() {
    let first = ViewMode::default();
    assert_eq!(first, ViewMode::FirstPerson);
    assert_eq!(first.next(), ViewMode::Behind);
    assert_eq!(first.next().next(), ViewMode::Facing);
    assert_eq!(first.next().next().next(), first);
}
// A translucent, faceted border grows inwards from the four corners.
// Keep the center and interaction hints legible even at full chill.
fn frost_border(rect: egui::Rect, chill: u8) -> egui::Mesh {
    let mut mesh = egui::Mesh::default();
    let strength = f32::from(chill.min(140)) / 140.;
    let alpha = |v| egui::Color32::from_rgba_unmultiplied(155, 216, 251, (v * strength) as u8);
    for (side, (from, to)) in [
        (rect.left_top(), rect.right_top()),
        (rect.right_top(), rect.right_bottom()),
        (rect.right_bottom(), rect.left_bottom()),
        (rect.left_bottom(), rect.left_top()),
    ]
    .into_iter()
    .enumerate()
    {
        let span = to - from;
        let inward = egui::vec2(-span.y, span.x).normalized();
        let segments = (span.length() / 14.).ceil().clamp(8., 128.) as usize;
        let start = mesh.vertices.len() as u32;
        for i in 0..=segments {
            let phase = i as f32 / segments as f32;
            let edge = from + span * phase;
            let corner = (2. * phase - 1.).abs().powi(4);
            let jitter = ((11 * i + side * 17) % 23) as f32 / 23.;
            let inset = rect.width().min(rect.height())
                * strength
                * (0.026 + 0.046 * jitter + 0.078 * corner);
            let inner = edge + inward * inset;
            mesh.colored_vertex(edge, alpha(95. + 70. * corner));
            mesh.colored_vertex(inner, alpha(0.));
            if i > 0 {
                let a = start + 2 * i as u32;
                mesh.add_triangle(a - 2, a - 1, a);
                mesh.add_triangle(a, a - 1, a + 1);
            }
        }
    }
    mesh
}

#[test]
fn chill_stays_at_the_edge_and_scales_with_the_timer() {
    for size in [
        egui::vec2(320., 180.),
        egui::vec2(1920., 1080.),
        egui::vec2(640., 960.),
    ] {
        let area = egui::Rect::from_min_size(egui::Pos2::ZERO, size);
        let alpha = |n| {
            let ice = frost_border(area, n);
            let middle = area.shrink(size.x.min(size.y) * 0.16);
            assert!(ice.is_valid());
            assert!(ice.vertices.iter().all(|v| !middle.contains(v.pos)));
            ice.vertices.iter().map(|v| v.color.a()).max().unwrap()
        };
        assert_eq!(alpha(0), 0);
        assert!(alpha(70) < alpha(140));
        assert_eq!(alpha(140), alpha(255));
    }
}

#[test]
fn private_vehicle_clock_tracks_render_time_across_substeps_and_catch_up() {
    for hz in [24, 30, 60, 90, 120, 144, 240] {
        for embedded in [false, true] {
            let mut elapsed = 0.;
            let mut ticks = 0;
            for frame in 1..=hz * 3 {
                if embedded {
                    ticks += super::embedded::ticks(&mut elapsed, 1. / hz as f32)
                        * super::play::STEPS_PER_TICK;
                } else {
                    elapsed += 1. / hz as f32;
                    while elapsed >= super::play::PHYSICS_STEP - 1e-7 {
                        ticks += 1;
                        elapsed = (elapsed - super::play::PHYSICS_STEP).max(0.);
                    }
                }
                let time = (ticks / super::play::STEPS_PER_TICK) as f32
                    + craft_blend(ticks, elapsed, embedded);
                let expected = frame as f32 * 20. / hz as f32;
                assert!(
                    (expected - time).abs() < 0.0001,
                    "{hz} Hz embedded={embedded} frame={frame}"
                );
            }
        }
    }
}

fn seated_front_pitch(pitch: f32) -> f32 {
    // At full extension (3.68) allow at most 0.66 below the seated eye.
    // Ease into the limit so small movements around level are one-to-one.
    const LIMIT: f32 = 0.18;
    if pitch < 0. {
        LIMIT * (pitch / LIMIT).tanh()
    } else {
        pitch
    }
}

#[test]
fn seated_front_camera_stays_above_the_deck_without_reversing_look() {
    for pitch in [-1.54, -0.62, -0.53, -0.1, 0., 0.45, 1.54] {
        let arm = seated_front_pitch(pitch);
        assert!(0.835 + arm.sin() * 3.68 > 0.17);
        assert!(arm >= seated_front_pitch(pitch - 0.01));
        if pitch >= 0. {
            assert_eq!(arm, pitch);
        }
    }
}

/// Camera adaptation follows host time in solo and multiplayer. Rendering
/// extra frames at the same tick cannot speed it up or consume player air.
#[derive(Default)]
pub(super) struct WaterVision {
    last: Option<u64>,
    ticks: u64,
}

impl WaterVision {
    fn sample(&mut self, now: u64, submerged: bool) -> f32 {
        let elapsed = self
            .last
            .replace(now)
            .map_or(0, |last| now.saturating_sub(last));
        if !submerged {
            self.ticks = self.ticks.saturating_sub(elapsed.saturating_mul(10));
            return 0.;
        }
        self.ticks = self.ticks.saturating_add(elapsed).min(600);
        let early = self.ticks.min(100) as f32 / 100.;
        let late = self.ticks.saturating_sub(100) as f32 / 500.;
        0.6 * early + 0.4 * late
    }
}

#[test]
fn water_vision_adapts_on_simulation_ticks_and_recovers_in_air() {
    let mut vision = WaterVision::default();
    assert_eq!(vision.sample(700, true), 0.);
    assert_eq!(vision.sample(800, true), 0.6);
    assert_eq!(vision.sample(800, true), 0.6);
    assert_eq!(vision.sample(1300, true), 1.);
    assert_eq!(vision.sample(1350, false), 0.);
    assert_eq!(vision.sample(1350, true), 0.6);
    assert_eq!(vision.sample(1360, false), 0.);
    assert_eq!(vision.sample(1360, true), 0.);
}
