//! Shot-local, fixed-rate simulation. Advancing a frame never requires a GPU.
//! A seek replays every edit and actor snapshot leading up to the target.
use super::*;
use script::{Model, Part, Prop, Role};
use std::collections::BTreeSet;

const CENTER: Vec3 = Vec3::new(0.5, 0., 0.5);

struct Lid {
    cell: [i32; 3],
    block: Block,
    phase: f32,
    opening: bool,
}

pub(super) struct Scene {
    lids: Vec<Lid>,
    pub world: World,
    pub origin: IVec3,
    pub order: Vec<ChunkPos>,
    pub peers: Vec<Peer>,
    pub life: Life,
    pub entities: Vec<rustcraft_survival::life::ActorView>,
    pub encounter: rustcraft_survival::encounter::View,
    pub courting: Vec<u64>,
    pub fish: rustcraft_survival::life::schools::FishView,
    pub viewer: Option<Peer>,
    pub skins: Vec<(&'static str, Vec<u8>)>,
    pub layers: Vec<u32>,
    pub seats: crate::renderer::ShotSeats,
    // Stable entity IDs include hidden roles but skip player roles.
    entity_ids: Vec<u64>,
    // Only visible consecutive poses contribute to the model's facing.
    motion: Vec<Option<(Vec3, Vec3)>>,
    live: bool,
    dirty: BTreeSet<ChunkPos>,
    trace: Sha256,
    next: u32,
}

#[derive(Clone, Copy, PartialEq, serde::Serialize, serde::Deserialize)]
pub(super) struct Camera {
    pub eye: [f32; 3],
    pub aim: [f32; 3],
    pub fov: f32,
    pub clock: u64,
    pub daylight: f32,
}

pub(super) struct Frame {
    pub local: u32,
    pub tick: u64,
    pub cameras: Vec<Camera>,
    pub effects: Vec<([i32; 3], Block)>,
    pub refresh: BTreeSet<ChunkPos>,
    pub digest: String,
}

fn tick(frame: u32, fps: u32) -> u64 {
    u64::from(frame) * 20 / u64::from(fps)
}

impl Scene {
    #[cfg(test)]
    pub fn new(shot: &Shot) -> Result<Self> {
        Self::load(shot, &mut || Ok(()))
    }

    pub fn load(shot: &Shot, check: &mut dyn FnMut() -> Result<()>) -> Result<Self> {
        let origin = shot.origin;
        let mut scene = Self {
            lids: vec![],
            // Film v1 validates and fingerprints a 128-row wilderness stage.
            world: World::with_generator(shot.seed, Generator::NaturalWilderness),
            origin,
            order: vec![],
            peers: vec![],
            life: Life::default(),
            entities: Vec::new(),
            encounter: Default::default(),
            courting: vec![],
            fish: Default::default(),
            viewer: None,
            skins: vec![],
            layers: vec![],
            seats: Default::default(),
            entity_ids: shot
                .cast
                .iter()
                .scan(0u64, |id, role| {
                    *id += u64::from(matches!(role.part, Part::ActorView(_)));
                    Some(*id)
                })
                .collect(),
            motion: vec![None; shot.cast.len()],
            live: shot.live_circuit(),
            dirty: BTreeSet::new(),
            trace: Sha256::new(),
            next: 0,
        };
        let center = ChunkPos::at(origin.x, origin.z);
        let radius = shot.radius;
        for x in -radius - 1..=radius + 1 {
            for z in -radius - 1..=radius + 1 {
                let pos = ChunkPos {
                    x: center.x + x,
                    z: center.z + z,
                };
                check()?;
                scene.world.column(pos);
                if x.abs() <= radius && z.abs() <= radius {
                    scene.order.push(pos);
                }
            }
        }
        scene
            .order
            .sort_by_key(|p| i64::from(p.x - center.x).pow(2) + i64::from(p.z - center.z).pow(2));
        for &set in &shot.sets {
            check()?;
            scene.build(set, check)?;
        }

        // Fingerprint actual voxels (including the lighting border), not their
        // textures. A changed generator or set must not pass as a new atlas.
        scene.trace.update(serde_json::to_vec(&(
            shot.seed,
            origin.to_array(),
            radius,
            shot.remesh(),
        ))?);
        let ids = std::array::from_fn(|i| Block::ALL[i].state_id().to_le_bytes());
        let mut row = Vec::with_capacity(WIDTH * HEIGHT * WIDTH * 2);
        for x in center.x - radius - 1..=center.x + radius + 1 {
            for z in center.z - radius - 1..=center.z + radius + 1 {
                check()?;
                let col = scene.world.loaded(ChunkPos { x, z }).unwrap();
                row.clear();
                for y in 0..HEIGHT {
                    for z in 0..WIDTH {
                        row.extend_from_slice(col.map_row(y, z, &ids).as_flattened());
                    }
                }
                scene.trace.update(&row);
            }
        }
        for role in &shot.cast {
            check()?;
            if let Part::Player(style) = role.part {
                scene
                    .trace
                    .update(serde_json::to_vec(&(&role.name, style))?);
                if !scene.skins.iter().any(|(name, _)| *name == style) {
                    scene
                        .skins
                        .push((style, skin::load(Path::new(""), style)?.into_raw()));
                }
            }
        }
        Ok(scene)
    }

    fn direct_lid(&mut self, local: IVec3, target: Option<bool>) -> Result<()> {
        let mut cell = (self.origin + local).to_array();
        let mut block = self
            .world
            .loaded_block(cell)
            .filter(|b| b.is_chest() || b.is_shulker_box())
            .with_context(|| format!("lid needs a chest at {local:?}"))?;
        if let Some((mate, other)) = block.chest_partner(cell) {
            ensure!(
                self.world.loaded_block(mate) == Some(other),
                "incomplete large chest at {local:?}"
            );
            if block.chest_side() == 2 {
                (cell, block) = (mate, other);
            }
        }
        if let Some(lid) = self.lids.iter_mut().find(|l| l.cell == cell) {
            lid.opening = target.unwrap_or(!lid.opening);
        } else if target != Some(false) {
            ensure!(
                self.lids.len() < crate::renderer::ChestLids::default().len(),
                "too many active chest lids"
            );
            self.lids.push(Lid {
                cell,
                block,
                phase: 0.,
                opening: true,
            });
        }
        Ok(())
    }

    pub fn lid_transforms(&self) -> crate::renderer::ChestLids {
        let mut data = crate::renderer::ChestLids::default();
        for (slot, lid) in data.iter_mut().zip(&self.lids) {
            *slot = chest::transform(
                lid.block,
                chest::center(lid.cell, lid.block),
                chest::angle(lid.block, lid.phase),
            );
        }
        data
    }

    pub(super) fn changed(&mut self, p: IVec3, b: Block) {
        self.lids.retain(|l| {
            l.cell != p.to_array()
                && !l
                    .block
                    .chest_partner(l.cell)
                    .is_some_and(|(q, _)| q == p.to_array())
        });
        self.trace.update(bytemuck::bytes_of(&p.to_array()));
        self.trace.update(b.state_id().to_le_bytes());
        let pos = ChunkPos::at(p.x, p.z);
        self.dirty.insert(pos);
    }

    fn edit(
        &mut self,
        cue: &Cue,
        input_tick: u64,
        frame: &mut Frame,
        check: &mut dyn FnMut() -> Result<()>,
    ) -> Result<()> {
        match *cue {
            Cue::Paint(lo, hi, b) => {
                for x in lo.x..=hi.x {
                    check()?;
                    for y in lo.y..=hi.y {
                        for z in lo.z..=hi.z {
                            let p = self.origin + IVec3::new(x, y, z);
                            if self.world.set(p.x, p.y, p.z, b) {
                                if self.live {
                                    self.wire_device(p, b);
                                }
                                self.changed(p, b);
                            }
                        }
                    }
                }
            }
            Cue::Expect(local, b) | Cue::Break(local, b) => {
                let p = self.origin + local;
                let found = self
                    .world
                    .loaded_block(p.to_array())
                    .context("unloaded edit")?;
                // Film v1 originally named only the repeater's power state.
                // Directional cues also require the specified output face.
                let legacy = matches!(b, Block::Repeater | Block::PoweredRepeater);
                ensure!(
                    found == b || legacy && found.launch_id() == b.launch_id(),
                    "expected {b:?} at {local:?}, found {found:?}"
                );
                if matches!(cue, Cue::Break(..)) {
                    self.world.set(p.x, p.y, p.z, Block::Air);
                    if self.live {
                        self.wire_device(p, Block::Air);
                    }
                    self.changed(p, Block::Air);
                    frame.effects.push((p.to_array(), found));
                }
            }
            Cue::Lid(local, open) => self.direct_lid(local, Some(open))?,
            Cue::Use(local) => {
                let p = self.origin + local;
                let b = self
                    .world
                    .loaded_block(p.to_array())
                    .context("unloaded interaction")?;
                if b.is_chest() || b.is_shulker_box() {
                    return self.direct_lid(local, None);
                }
                if self.live && matches!(b.launch_id(), 69 | 77 | 93 | 94) {
                    ensure!(
                        self.life
                            .machines
                            .interact(&mut self.world, p.to_array(), input_tick),
                        "cannot use {b:?} at {local:?}"
                    );
                    return Ok(());
                }
                ensure!(
                    matches!(b.launch_id(), 64 | 96 | 107)
                        && self
                            .life
                            .machines
                            .interact(&mut self.world, p.to_array(), input_tick),
                    "use needs a chest, wooden door, trapdoor or gate at {local:?}, found {b:?}"
                );
                self.changed(p, self.world.loaded_block(p.to_array()).unwrap());
                if b.launch_id() == 64 {
                    let other = if b.is_upper_door() {
                        p - IVec3::Y
                    } else {
                        p + IVec3::Y
                    };
                    self.changed(other, self.world.loaded_block(other.to_array()).unwrap());
                }
            }
        }
        Ok(())
    }

    pub fn advance(
        &mut self,
        film: &Script,
        shot: &Shot,
        f: u32,
        check: &mut dyn FnMut() -> Result<()>,
    ) -> Result<Frame> {
        ensure!(
            f == self.next && f < shot.length,
            "expected next local frame {}",
            self.next
        );
        self.next += 1;
        let mut frame = Frame {
            local: f,
            tick: tick(f, film.fps),
            cameras: Vec::with_capacity(film.samples as usize),
            effects: vec![],
            refresh: BTreeSet::new(),
            digest: String::new(),
        };
        // Step past any unfilmed ticks before applying this frame's inputs.
        // Fast frame rates and extra shutter samples never repeat a tick.
        let next_tick = if f == 0 { 0 } else { tick(f - 1, film.fps) + 1 };
        if self.live {
            for t in next_tick..frame.tick {
                check()?;
                self.tick_circuit(t)?;
            }
        }
        let input_tick = if self.live {
            next_tick.max(frame.tick)
        } else {
            frame.tick
        };
        // Advance the previous interval before applying this frame's direction changes.
        self.lids.retain_mut(|lid| {
            let step = 1. / (film.fps as f32 * chest::duration(lid.block));
            lid.phase = (lid.phase + if lid.opening { step } else { -step }).clamp(0., 1.);
            lid.opening || lid.phase > 0.
        });
        let cues = shot.events.get(&f).map_or(&[][..], Vec::as_slice);
        for (line, cue) in cues {
            if !(self.live && matches!(cue, Cue::Expect(..))) {
                self.edit(cue, input_tick, &mut frame, check)
                    .with_context(|| format!("line {line}"))?;
            }
        }
        if self.live {
            if next_tick <= frame.tick {
                self.tick_circuit(frame.tick)?;
            }
            // Observations in a live circuit read the settled terrain.
            for (line, cue) in cues {
                if matches!(cue, Cue::Expect(..)) {
                    self.edit(cue, input_tick, &mut frame, check)
                        .with_context(|| format!("line {line}"))?;
                }
            }
        }
        if f.is_multiple_of(shot.remesh()) || f + 1 == shot.length {
            // Include diagonal neighbors for the lighting solver.
            for pos in std::mem::take(&mut self.dirty) {
                frame.refresh.insert(pos);
                frame.refresh.extend(terrain::neighbors(pos));
            }
            let center = ChunkPos::at(self.origin.x, self.origin.z);
            frame.refresh.retain(|p| {
                (p.x - center.x).abs() <= shot.radius && (p.z - center.z).abs() <= shot.radius
            });
        }

        let mut vars = Vec::with_capacity(shot.vars.len() + expr::BUILTINS.len());
        self.layers.clear();
        for sample in 0..film.samples {
            check()?;
            let t = f as f32 + (sample as f32 + 0.5) * film.shutter / film.samples as f32;
            vars.clear();
            vars.extend([
                t,
                t / shot.length as f32,
                f as f32,
                frame.tick as f32,
                std::f32::consts::PI,
            ]);
            for (i, binding) in shot.vars.iter().enumerate() {
                if i.is_multiple_of(1024) {
                    check()?;
                }
                match binding {
                    script::Binding::Scalar(e) => vars.push(e.eval(&vars)?),
                    script::Binding::SinCos(e) => {
                        // Pair the two evaluations just as a native orbit does.
                        // Separate libm calls can differ by one unit in the last place.
                        let (s, c) = e.eval(&vars)?.sin_cos();
                        vars.extend([s, c]);
                    }
                }
            }
            if sample == 0 {
                self.actors(shot, f, film.fps, &vars, check)?;
            }
            frame.cameras.push(self.camera(shot, f, &vars)?);
        }
        // A cumulative digest retains past movement, debris and delayed remesh
        // history even when an export writes just one frame.
        serde_json::to_writer(
            &mut self.trace,
            &(
                f,
                frame.tick,
                &frame.cameras,
                &self.peers,
                &self.viewer,
                &self.entities,
                &self.courting,
            ),
        )?;
        if !self.seats.players.is_empty() || !self.seats.mobs.is_empty() {
            self.trace.update(b"\0seats\0");
            serde_json::to_writer(&mut self.trace, &self.seats)?;
        }
        if !self.fish.patterns.is_empty() {
            self.trace.update(b"\0fish\0");
            self.trace.update(serde_json::to_vec(&self.fish.patterns)?);
        }
        // Keep existing film fingerprints unchanged when no encounter is staged.
        if self.encounter.dragon.is_some() || !self.encounter.eyes.is_empty() {
            self.trace.update(b"\0encounter\0");
            self.trace.update(serde_json::to_vec(&self.encounter)?);
        }
        for (p, b) in &frame.effects {
            self.trace.update(bytemuck::bytes_of(p));
            self.trace.update(b.state_id().to_le_bytes());
        }
        if !self.lids.is_empty() {
            self.trace.update(b"\0lids\0");
            self.trace
                .update(bytemuck::bytes_of(&self.lid_transforms()));
        }
        frame.digest = hex::encode(self.trace.clone().finalize());
        Ok(frame)
    }

    fn actors(
        &mut self,
        shot: &Shot,
        frame: u32,
        fps: u32,
        vars: &[f32],
        check: &mut dyn FnMut() -> Result<()>,
    ) -> Result<()> {
        self.peers.clear();
        self.viewer = None;
        self.entities.clear();
        self.encounter.dragon = None;
        self.encounter.eyes.clear();
        self.courting.clear();
        self.fish.patterns.clear();
        self.seats.players.clear();
        self.seats.mobs.clear();
        for (i, role) in shot.cast.iter().enumerate() {
            if i.is_multiple_of(1024) {
                check()?;
            }
            let pov = shot.pov.is_some_and(|(index, _)| index == i);
            let id = self.entity_ids[i];
            if matches!(role.visible.at(frame), Some((_, false))) {
                self.motion[i] = None;
                ensure!(!pov, "cannot hide the pov player");
                continue;
            }
            let [x, y, z, yaw, pitch] = shot.actor_pose(i, frame, vars)?;
            let local = vec3(x, y, z);
            ensure!(
                local.is_finite()
                    && x.abs().max(z.abs()) <= (shot.radius * WIDTH as i32) as f32
                    && y.abs() <= 256.
                    && yaw.is_finite()
                    && pitch.abs() <= std::f32::consts::FRAC_PI_2,
                "invalid position or angle for {}",
                role.name
            );
            // Round the hull to world coordinates first, exactly as for the
            // corresponding vehicle entity. Otherwise the seat lookup can
            // disagree by an entire float step on distant sets.
            let position = if let Some((hull, seat)) = role.ride(frame) {
                let binding = (self.entity_ids[hull], seat);
                if matches!(role.part, Part::ActorView(_)) {
                    self.seats.mobs.insert(id, binding);
                } else if !pov {
                    self.seats.players.insert(self.peers.len(), binding);
                }
                let vehicle = &shot.cast[hull];
                let [x, y, z, yaw, _] = vehicle.pose.sample(frame, vars)?;
                rustcraft_voxel::vehicles::VehicleView {
                    id: 0,
                    kind: vehicle.vehicle(frame).context("missing vehicle")?,
                    at: (self.origin.as_vec3() + vec3(x, y, z) + CENTER).to_array(),
                    yaw,
                }
                .seat(seat)
                .context("missing seat")?
            } else {
                (self.origin.as_vec3() + local + CENTER).to_array()
            };
            match role.part {
                Part::Player(style) => {
                    let mut peer = role.player(self.origin, frame, fps, vars)?;
                    peer.feet = position;
                    peer.yaw = yaw;
                    peer.pitch = pitch;
                    if let Some((head, foot)) = peer.gesture.bed {
                        let b = self.world.loaded_block(head).context("unloaded bed")?;
                        ensure!(
                            b.is_bed_head()
                                && b.bed_partner(head).is_some_and(|(at, block)| at == foot
                                    && self.world.loaded_block(foot) == Some(block)),
                            "invalid bed for {}",
                            role.name
                        );
                    }
                    if pov {
                        ensure!(
                            peer.gesture.bed.is_none(),
                            "pov needs a standing or crouching player"
                        );
                        self.viewer = Some(peer);
                    } else {
                        let layer = self
                            .skins
                            .iter()
                            .position(|(name, _)| *name == style)
                            .context("missing stage costume")?;
                        self.layers.push(layer as u32 + 2);
                        self.peers.push(peer);
                    }
                }
                Part::ActorView(ref track) => {
                    let (start, model) = track.at(frame).unwrap();

                    let hearts = matches!(role.hearts.at(frame), Some((_, true)));
                    let mut facing = |default: Vec3| {
                        // Preserve the heading when an actor stops. A new model or
                        // an arrival after a hidden span starts from its default.
                        let direction = match self.motion[i] {
                            Some((from, prior)) if start != frame => {
                                let delta = local - from;
                                if delta == Vec3::ZERO
                                    || (matches!(model, Model::Dragon)
                                        && delta.x == 0.
                                        && delta.z == 0.)
                                {
                                    prior
                                } else {
                                    delta
                                }
                            }
                            _ => default,
                        };
                        self.motion[i] = Some((local, direction));
                        direction.to_array()
                    };
                    let (body, ride) = match *model {
                        Model::Vehicle(kind) => {
                            // Scene replays every frame even when the renderer skips
                            // to a range. Derive movement here and phase from shot time.
                            let seats = role.seats.at(frame).map(|(_, n)| *n).unwrap_or_default();
                            let moving = self.motion[i]
                                .is_some_and(|(at, prior)| at != local || prior.x != yaw);
                            self.motion[i] = Some((local, Vec3::X * yaw));
                            (
                                Body::Vehicle(kind, yaw),
                                Some(rustcraft_voxel::vehicles::RideState::staged(
                                    kind, seats, moving,
                                )),
                            )
                        }
                        Model::Creature(actors::Mob::Fish(fish)) => {
                            ensure!(!hearts, "Fish cannot court");
                            self.entities.push(self.fish.staged(fish, id, position));
                            continue;
                        }
                        Model::Creature(mob) => (mob.body(), None),
                        Model::Drop(stack) => (Body::Drop(stack), None),
                        Model::Projectile(projectile) => (projectile.body(facing(Vec3::X)), None),
                        Model::Dragon => {
                            ensure!(!hearts, "hearts need an adult creature");
                            ensure!(
                                self.encounter.dragon.is_none(),
                                "only one dragon can be visible"
                            );
                            self.encounter.dragon =
                                Some(rustcraft_survival::dragon::Dragon::staged(
                                    shot.seed,
                                    position,
                                    facing(Vec3::Z),
                                    tick(frame, fps),
                                ));
                            continue;
                        }
                        Model::Eye => {
                            ensure!(!hearts, "hearts need an adult creature");
                            self.encounter.eyes.push(position);
                            continue;
                        }
                    };
                    // Hidden actors keep their identity across arrivals and exits.
                    let mut entity = rustcraft_survival::life::ActorView::staged(
                        id,
                        position,
                        body,
                        rustcraft_survival::life::Form::Natural,
                    );
                    if let Some(state) = ride {
                        entity.stage_ride(state);
                    }
                    if let Model::Creature(mob) = *model {
                        mob.configure(&mut entity, tick(frame, fps) as u32);
                    }
                    self.entities.push(entity);
                    if hearts {
                        ensure!(
                            matches!(body, Body::Creature(_)),
                            "hearts need an adult creature"
                        );
                        self.courting.push(id);
                    }
                }
            }
        }
        Ok(())
    }

    fn camera(&self, shot: &Shot, frame: u32, vars: &[f32]) -> Result<Camera> {
        let (eye, aim, fov) = if let Some((index, fov)) = shot.pov {
            let [x, y, z, yaw, pitch] = shot.actor_pose(index, frame, vars)?;
            let mut player = rustcraft_voxel::player::Player::new(shot.seed);
            player.feet = (CENTER + vec3(x, y, z)).to_array();
            player.yaw = yaw;
            player.pitch = pitch;
            player.sneaking = self.viewer.as_ref().unwrap().sneak;
            let eye = if shot.cast[index].ride(frame).is_some() {
                Vec3::from(player.feet) + Vec3::Y * rustcraft_voxel::vehicles::SEATED_EYE
            } else {
                player.eye()
            };
            (eye, eye + player.forward(), fov)
        } else {
            let [x, y, z, a, b, c, fov] = shot.camera.sample(frame, vars)?;
            (vec3(x, y, z) + CENTER, vec3(a, b, c) + CENTER, fov)
        };
        let clock = if shot.clock.is_empty() {
            6000.
        } else {
            shot.clock.sample(frame, vars)?[0]
        };
        ensure!((0.0..=16_777_216.).contains(&clock), "clock out of range");
        check_fov(fov)?;
        ensure!(
            eye.is_finite()
                && aim.is_finite()
                && eye.abs().max_element()
                    <= ((shot.radius + 1) * WIDTH as i32).max(HEIGHT as i32) as f32
                && aim.abs().max_element() <= 1_000_000.
                && (aim - eye).length_squared() > 1e-10,
            "invalid camera direction (use different eye and aim points)"
        );
        let cell = eye.floor().as_ivec3() + self.origin;
        let block = self
            .world
            .loaded_block(cell.to_array())
            .context("camera outside loaded world")?;
        let pos = ChunkPos::at(cell.x, cell.z);
        ensure!(
            self.order.contains(&pos),
            "camera outside drawn columns at {cell:?}"
        );
        ensure!(
            !block.is_solid(),
            "camera obstructed by {block:?} at {cell:?}"
        );
        let daylight = if shot.daylight.is_empty() {
            rustcraft_survival::environment::Weather::Clear.daylight(clock as u64)
        } else {
            shot.daylight.sample(frame, vars)?[0]
        };
        ensure!(
            (0.0..=1.).contains(&daylight),
            "daylight must be between 0 and 1"
        );
        Ok(Camera {
            daylight,
            eye: eye.to_array(),
            aim: aim.to_array(),
            fov,
            clock: clock as u64,
        })
    }
}

#[test]
fn meal_cues_release_the_bottle_on_the_completion_tick() -> Result<()> {
    let film = Script::parse(
        "film 1
fps 20
shot Test 64
world 73 8 95 8 1
stage meadow 6 6
camera 0,2,5 | 0,1,0 | 48
player A coast
pose A 0,0,-1 | 0,0
at 3 meal A 620:0
player B coast
pose B 1,0,-1 | 0,0
at 3 meal B 373:0",
    )?;
    let cast = &film.shots[0].cast;
    for (role, id, duration) in [(&cast[0], 620, 40), (&cast[1], 373, 32)] {
        for frame in 0..=44 {
            let peer = role.player(IVec3::ZERO, frame, film.fps, &[])?;
            let active = (3..3 + duration).contains(&frame);
            assert_eq!(peer.held.map(|s| s.id), active.then_some(id));
            let expected = active.then(|| ((frame - 3) * 32 / duration) as u8);
            assert_eq!(peer.gesture.meal_tick, expected);
        }
    }
    Ok(())
}

impl Role {
    fn player(&self, origin: IVec3, frame: u32, fps: u32, vars: &[f32]) -> Result<Peer> {
        let now = tick(frame, fps);
        let mut peer = Peer {
            session: 0,
            epoch: 0,
            skin: None,
            name: self.name.clone(),
            yaw: 0.,
            pitch: 0.,
            feet: [0.; 3],
            armor: self.armor.at(frame).map_or([0; 4], |(_, armor)| *armor),
            swing: 0,
            offhand: None,
            weapon_pose: None,
            sneak: matches!(self.crouch.at(frame), Some((_, true))),
            gesture: Default::default(),
            held: None,
        };
        if let Some((at, prop)) = self.prop.at(frame) {
            match *prop {
                Prop::Held(stack) => peer.held = stack,
                Prop::Meal(stack) => {
                    let started = tick(at, fps);
                    if now - started < meal_ticks(stack.id) {
                        peer.held = Some(stack);
                        peer.gesture = Interaction {
                            activity: Activity::Eating {
                                started,
                                item: stack.id,
                                slot: 0,
                            },
                            ..Default::default()
                        }
                        .gesture(now);
                    }
                }
            }
        }
        if let Some((_, Some((head, foot)))) = self.bed.at(frame) {
            ensure!(
                peer.gesture.meal_tick.is_none(),
                "cannot sleep during a meal"
            );
            peer.gesture.bed = Some(((origin + *head).to_array(), (origin + *foot).to_array()));
        }
        if let Some((at, phase)) = self.swing.at(frame) {
            peer.swing = if let Some(e) = phase {
                let n = e.eval(vars)?;
                ensure!((0.0..=6.).contains(&n), "swing must be between 0 and 6");
                n as u8
            } else {
                6_u64.saturating_sub(now - tick(at, fps)) as u8
            };
        }
        Ok(peer)
    }
}
