//! Bridge network frames to the desktop world and renderer.
mod inventory;
mod mining;
mod movement;
mod placement;

use super::{Desktop, Menu, input};
use crate::connection::Update;
use eframe::egui;
use glam::Vec3;
use rustcraft_net::{Arrival, Edit, Frame, Input, Patch, Peer, SKIN_BYTES};
use rustcraft_survival::{
    Furnace, Stack,
    life::{ActorView, Explorer, FieldAction, Life},
};
use rustcraft_voxel::{
    Block, ChunkPos, WIDTH, World,
    player::{Player, PlayerBody},
};
use web_time::Instant;

// The wire protocol accepts only -1, 0 and 1. Quantize by direction,
// never truncate fractional stick values to a stationary packet.
fn network_direction(walk: glam::Vec2) -> [i8; 2] {
    let threshold = walk.abs().max_element() * (std::f32::consts::SQRT_2 - 1.);
    walk.to_array().map(|v| {
        if v.abs() > threshold {
            v.signum() as i8
        } else {
            0
        }
    })
}

#[test]
fn stick_sectors_preserve_small_motion_and_diagonals() {
    use glam::vec2;
    assert_eq!(network_direction(vec2(0., 0.)), [0, 0]);
    assert_eq!(network_direction(vec2(0.02, -0.1)), [0, -1]);
    assert_eq!(network_direction(vec2(-0.6, 0.7)), [-1, 1]);
}

/// Server-owned data and render-only state for a connected session.
#[derive(Default)]
pub(super) struct RemoteView {
    pub(super) pack: inventory::Personal,
    motion: movement::Motion,
    mining: mining::Mining,
    pub(super) placements: placement::Placements,
    peer_bodies: Vec<PlayerBody>,
    uploaded_peers: Vec<(u64, u64)>,
    through: u64,
    resolved: rustcraft_net::Resolution,
    last_tick: Option<u64>,
    action_clock: Option<u64>,
    pub names: Vec<String>,
    pub offset: Vec3,
    pub furnace: Option<Furnace>,
    pub open_chests: Vec<rustcraft_survival::life::OpenChest>,
    pub campfires: rustcraft_survival::life::CampfireView,
    pub devices: Vec<rustcraft_voxel::machines::DeviceEvent>,
    pub chest: Option<Vec<Option<Stack>>>,
    pub mining_cell: Option<[i32; 3]>,
    pub courting: Vec<u64>,
    pub leads: Vec<rustcraft_survival::life::LeadView>,
    pub fish: rustcraft_survival::life::schools::FishView,
    pub elixirs: rustcraft_survival::life::ElixirView,
    pub horses: rustcraft_survival::life::horses::HorseView,
    pub cages: Vec<rustcraft_survival::life::CageView>,
    pub village: rustcraft_survival::life::recovery::VillageView,
    pub light: Option<[i32; 3]>,
}

impl RemoteView {
    pub(super) fn observe_bodies(&mut self, peers: &[Peer]) {
        self.peer_bodies.clear();
        self.peer_bodies.extend(
            peers
                .iter()
                .map(|p| PlayerBody::at(p.feet, p.gesture.gliding || p.gesture.crawling)),
        );
    }

    pub(super) fn cancel_local(&mut self, world: &mut World) {
        self.placements.suspend(world);
        self.pack = Default::default();
        self.mining = Default::default();
    }

    pub(super) fn mining_progress(&self, target: Option<[i32; 3]>, confirmed: f32) -> f32 {
        self.mining.progress(target).unwrap_or_else(|| {
            if target == self.mining_cell {
                confirmed
            } else {
                0.
            }
        })
    }

    fn previous_action_tick(&mut self, now: u64) -> u64 {
        // The first snapshot establishes a baseline. Overlapping or older
        // replies cannot advance a cue twice. A new scene gets a fresh clock.
        let previous = self.action_clock.unwrap_or(now);
        self.action_clock = Some(previous.max(now));
        previous
    }
}

fn confirmed_block(receipt: Option<(u64, u16)>, previous: u64, now: u64) -> Option<Block> {
    let (tick, state) = receipt?;
    if !(previous < tick && tick <= now && now - tick < rustcraft_voxel::SOUND_WINDOW) {
        return None;
    }
    Block::from_state_id(state).filter(|&b| b != Block::Air)
}

fn confirmed_field_actions(
    events: &[(u64, FieldAction)],
    mut previous: u64,
    now: u64,
    feet: [f32; 3],
    height: std::ops::Range<i32>,
) -> impl Iterator<Item = FieldAction> + '_ {
    events
        .iter()
        .take(rustcraft_voxel::SOUND_WINDOW as usize)
        .filter_map(move |&(tick, action)| {
            if tick <= previous || tick > now || now - tick >= rustcraft_voxel::SOUND_WINDOW {
                return None;
            }
            if let FieldAction::BreakIce(cell) = action {
                let center = Vec3::from(cell.map(|i| i as f32 + 0.5));
                if !height.contains(&cell[1]) || center.distance_squared(feet.into()) > 16. * 16. {
                    return None;
                }
            }
            previous = tick;
            Some(action)
        })
}

// A column patch may include old edits, fluid updates or a whole machine.
// Only consider the first block under a swinging peer's sight, and only in
// resident terrain. A visual effect must never generate missing columns.
fn observed_swings(
    world: &mut World,
    viewer: Player,
    peers: &[Peer],
    pending: Option<[i32; 3]>,
) -> Vec<([i32; 3], Block)> {
    let mut hits = Vec::new();
    for peer in peers {
        if peer.swing == 0 || Vec3::from(viewer.feet).distance_squared(peer.feet.into()) > 32. * 32.
        {
            continue;
        }
        // Only the peer's eye belongs to this ray. The viewer may still
        // be crawling while the swinging player is already standing.
        let mut actor = Player::from_pose(peer.feet, peer.yaw, peer.pitch, 0);
        actor.sneaking = peer.sneak;
        if peer.gesture.crawling || peer.gesture.gliding {
            let eye = peer.feet[1] + rustcraft_voxel::player::PRONE_EYE;
            let offset = eye - actor.eye().y;
            actor.feet[1] += offset;
        }
        let [x, _, z] = actor.eye().floor().as_ivec3().to_array();
        // Five blocks of reach, plus one neighbor for connected shapes.
        if ![-6, 6].into_iter().all(|dx| {
            [-6, 6]
                .into_iter()
                .all(|dz| world.loaded(ChunkPos::at(x + dx, z + dz)).is_some())
        }) {
            continue;
        }
        if let Some(hit) = actor.target(world) {
            let cell @ [x, y, z] = hit.cell.to_array();
            if pending == Some(cell) {
                continue;
            }
            let entry = (cell, world.get(x, y, z));
            if !hits.contains(&entry) {
                hits.push(entry);
            }
        }
    }
    hits
}

fn needs_actor_upload(
    newest: bool,
    peers: &[Peer],
    displayed: &[(u64, u64)],
    entities: &[ActorView],
    previous: &[ActorView],
) -> bool {
    // A later frame may reference a texture sent only once. Likewise a
    // departure must retire the animation history before the same actor
    // can reenter. Preserve damage and death transitions across a burst.
    // A vehicle and a resident can have the same number and health.
    let visible = |e: &ActorView| (e.id, std::mem::discriminant(&e.body), e.health);
    newest
        || !peers
            .iter()
            .map(|p| (p.session, p.epoch))
            .eq(displayed.iter().copied())
        || !entities
            .iter()
            .map(visible)
            .eq(previous.iter().map(visible))
        || peers
            .iter()
            .any(|peer| peer.skin.as_ref().is_some_and(|pixels| !pixels.is_empty()))
}

// A queued Use needs the stance that belonged to its press, while the
// latest sample drives movement. Restore it without a second action.
fn use_stance(input: Input, sneak: bool, actor: &Explorer) -> (Input, Option<Input>) {
    if sneak == input.descend || actor.mount.is_some() || actor.flying {
        return (input, None);
    }
    let live = Input {
        command: None,
        edit: input.edit.filter(|edit| matches!(edit, Edit::Mine(_))),
        ..input
    };
    (
        Input {
            descend: sneak,
            ..input
        },
        Some(live),
    )
}

#[test]
fn carrot_use_keeps_one_press_and_restores_live_motion() {
    use rustcraft_survival::life::{Command, Ride};
    let mut actor = Explorer::default();
    let live = Input {
        command: Some(Command::Use),
        movement: [0, 1],
        descend: true,
        ..Default::default()
    };
    let (press, resume) = use_stance(live, false, &actor);
    let mut queue = rustcraft_net::InputBuffer::default();
    queue.push(press);
    queue.push(resume.unwrap());
    let first = queue.sample();
    assert!(matches!(first.command, Some(Command::Use)));
    assert!(!first.descend);
    let next = queue.sample();
    assert!(next.command.is_none() && next.descend);
    assert_eq!(next.movement, live.movement);

    actor.flying = true;
    assert!(use_stance(live, false, &actor).1.is_none());
    actor.flying = false;
    actor.mount = Some(Ride::Horse(3));
    assert!(use_stance(live, false, &actor).1.is_none());
}

impl input::FrameInput {
    // Resolve all earlier presses before any prediction changes the view.
    // A press in air is still an action, but has no terrain hint.
    pub(super) fn earlier_clicks(
        &self,
        input: Input,
        mut aim: impl FnMut(input::SlotPress) -> Option<Edit>,
    ) -> Vec<Input> {
        use rustcraft_survival::life::Command;
        let mut samples = Vec::with_capacity(self.earlier.len() * 2);
        for press in &self.earlier {
            let mine = press.intent == input::EditIntent::Mine;
            let hit = Input {
                slot: press.slot,
                edit: aim(*press),
                command: Some(if mine { Command::Attack } else { Command::Use }),
                descend: press.sneak.unwrap_or(input.descend),
                ..input
            };
            samples.push(hit);
            if mine && hit.edit.is_some() {
                samples.push(Input {
                    edit: None,
                    command: None,
                    ..hit
                });
            }
        }
        samples
    }

    // Repeated clicks in the final slot share the same sampled ray.
    pub(super) fn clicks(&self, input: Input) -> impl Iterator<Item = Input> + use<> {
        use rustcraft_survival::life::Command;
        let extra = match (self.edit, input.command) {
            (Some(input::EditIntent::Mine), Some(Command::Attack))
            | (Some(input::EditIntent::Use), Some(Command::Use)) => self.extra_clicks,
            _ => 0,
        };
        let release = (matches!(input.command, Some(Command::Attack))
            && matches!(input.edit, Some(Edit::Mine(_))))
        .then_some(Input {
            edit: None,
            command: None,
            ..input
        });
        release
            .filter(|_| self.mine_restart)
            .into_iter()
            .chain([input])
            .chain((0..extra).flat_map(move |_| release.into_iter().chain([input])))
            .chain(release.filter(|_| self.mine_ended))
    }

    // An input batch can contain an entire press before the first step.
    // Deliver that prefix at rest to both owners, then the tap (if any)
    // and live controls. Each aim is resolved before prediction begins.
    pub(super) fn ordered(
        &self,
        input: Input,
        tap: Option<Input>,
        earlier: Vec<Input>,
    ) -> impl Iterator<Item = (Input, Option<bool>)> + use<> {
        let mut clicks = earlier.into_iter().chain(self.clicks(input)).peekable();
        let mut stationary = Vec::new();
        let mut count = 0;
        let mut jump = self.jump_press;
        while count < self.before_motion {
            let Some(mut press) = clicks.next() else {
                break;
            };
            let with_jump = count >= self.before_jump && press.command.is_some();
            let rising = with_jump && jump == Some(true);
            press.movement = [0, 0];
            press.jump = rising || (with_jump && input.jump);
            stationary.push((press, Some(rising)));
            count += usize::from(press.command.is_some());
            if rising {
                jump = Some(false);
            }
        }
        let next_slot = clicks.peek().map_or(input.slot, |click| click.slot);
        let restore = (!stationary.is_empty() && clicks.peek().is_none()).then_some(Input {
            command: None,
            edit: input
                .edit
                .filter(|edit| matches!(edit, Edit::Mine(_)) && !self.mine_ended),
            ..input
        });
        let live = tap
            .filter(|_| self.walk_tap != glam::Vec2::ZERO || jump == Some(true))
            .map(|tap| Input {
                slot: next_slot,
                jump: input.jump || jump == Some(true),
                ..tap
            })
            .into_iter()
            .chain(clicks)
            .chain(restore)
            .enumerate()
            .map(move |(i, sample)| (sample, jump.map(|pressed| i == 0 && pressed)));
        stationary.into_iter().chain(live)
    }

    // A complete down/up pair in one draw must never become held input
    // during a stall. Queue the press before the real state. Only the
    // latter can carry an action, so the tap cannot duplicate a use.
    pub(super) fn tap(&self, held: Input) -> Option<Input> {
        let jump = self.jump_press == Some(true) && !held.jump;
        (jump || self.walk_tap != glam::Vec2::ZERO).then(|| Input {
            movement: network_direction(self.walk_tap + self.walk),
            slot: self.earlier.first().map_or(held.slot, |press| press.slot),
            jump: jump || held.jump,
            // A fresh Attack carries its own edit. Giving this movement
            // pulse the same edit would queue two mining ticks for one tap.
            edit: held.edit.filter(|edit| {
                self.earlier.is_empty()
                    && matches!(edit, Edit::Mine(_))
                    && !matches!(
                        held.command,
                        Some(rustcraft_survival::life::Command::Attack)
                    )
            }),
            command: None,
            ..held
        })
    }
}

// The owner can look, change slots or press Sneak between movement
// samples. Keep those live controls with the sampled body and eye height.
fn with_live_controls(mut sample: Player, live: Player) -> Player {
    sample.yaw = live.yaw;
    sample.pitch = live.pitch;
    sample.slot = live.slot;
    sample.sneaking = live.sneaking;
    sample
}

impl Desktop {
    #[cfg(not(target_arch = "wasm32"))]
    pub fn direct(&mut self, address: std::net::SocketAddr, probe: bool) {
        if probe {
            self.peer_probe = Some(self.root.clone());
            #[cfg(debug_assertions)]
            if address.ip().is_loopback() && std::env::var_os("RUSTCRAFT_DATA_DIR").is_some() {
                self.walkthrough = super::walkthrough::Walkthrough::peer();
            }
        }
        self.menu = Menu::Multiplayer;
        self.online.direct(address);
    }

    pub(super) fn viewing_body(&self) -> Player {
        if self.explorer.mount.is_some() {
            return self.player;
        }
        let sample = if self.online.playing {
            self.remote.motion.predicted_player()
        } else {
            self.preview_player
        };
        sample.map_or(self.player, |p| with_live_controls(p, self.player))
    }

    // The last rendered offset predates this packet's correction and can
    // still refer to the previous position, even in another dimension.
    pub(super) fn avatar_offset(&self) -> Vec3 {
        self.remote
            .motion
            .preview_position(Instant::now())
            .map_or(Vec3::ZERO, |feet| feet - Vec3::from(self.player.feet))
    }

    // Collision and picking use the same physical pose. Eased camera
    // corrections and interpolated seats must never extend the ray.
    pub(super) fn aiming_view(&self) -> Player {
        self.explorer.aiming_player(&self.viewing_body())
    }

    pub(super) fn aimed_block(&mut self) -> Option<rustcraft_survival::placement::Target> {
        self.aimed_block_in(&self.aiming_view(), false)
    }

    fn aimed_block_in(
        &mut self,
        player: &Player,
        repeat: bool,
    ) -> Option<rustcraft_survival::placement::Target> {
        rustcraft_survival::placement::target(
            &mut self.world,
            player,
            self.explorer.targeting_for_use(player.slot, repeat),
        )
    }

    fn press_view(&self, slot: u8, sneak: Option<bool>) -> Player {
        let mut view = self.explorer.action_view(self.aiming_view(), sneak);
        view.slot = usize::from(slot);
        view
    }

    fn edit_hint(
        &mut self,
        slot: u8,
        intent: input::EditIntent,
        sneak: Option<bool>,
        repeat: bool,
    ) -> Option<Edit> {
        let player = self.press_view(slot, sneak);
        self.aimed_block_in(&player, repeat)
            .map(|hit| match intent {
                input::EditIntent::Mine => Edit::Mine(hit.hit.0),
                input::EditIntent::Use => Edit::Place(hit.destination),
            })
    }

    pub(super) fn ordered_inputs(
        &mut self,
        frame: &input::FrameInput,
        input: Input,
        tap: Option<Input>,
    ) -> impl Iterator<Item = (Input, Option<bool>)> + use<> {
        let earlier =
            frame.earlier_clicks(input, |p| self.edit_hint(p.slot, p.intent, p.sneak, false));
        frame.ordered(input, tap, earlier)
    }

    pub(super) fn send_network_input(&mut self, ctx: &egui::Context, frame: input::FrameInput) {
        let jump_press = frame.jump_press;
        let (mut input, resume) = self.authoritative_input(&frame, false);
        input.epoch = Some(self.remote.resolved.epoch);
        let command = input.command;
        // The sender already latches jump presses until the next packet.
        let tap = frame
            .tap(input)
            .filter(|_| frame.walk_tap != glam::Vec2::ZERO);
        let mut sequence = 0;
        for (click, jump) in self.ordered_inputs(&frame, input, tap) {
            #[cfg(feature = "interaction-trace")]
            crate::interaction::input("sample", click);
            let submitted = self.online.input(click, jump, self.input.repeating_use());
            // A synthetic release must not take ownership of the preview.
            if click.command.is_some() || input.command.is_none() {
                sequence = submitted;
            }
            self.predict_placement(click, submitted);
        }
        let mut movement = frame.tap(input).unwrap_or(input);
        movement.jump |= jump_press == Some(true);
        let now = Instant::now();
        if jump_press.is_none() {
            self.remote.motion.cancel_draft(now);
        }
        self.remote
            .motion
            .live(now, movement, &self.explorer, &mut self.world);
        self.predict_mining(input, sequence);
        if self
            .remote
            .pack
            .submit(&mut self.explorer, command, sequence)
        {
            self.capture(ctx, !input::locked(&self.explorer));
        }
        if let Some(live) = resume {
            self.online.input(
                Input {
                    epoch: input.epoch,
                    ..live
                },
                jump_press.map(|_| false),
                false,
            );
        }
    }

    pub(super) fn authoritative_input(
        &mut self,
        frame: &input::FrameInput,
        defer_repeat: bool,
    ) -> (Input, Option<Input>) {
        let input::FrameInput {
            walk, jump, edit, ..
        } = *frame;
        // Between embedded ticks, preserve a fresh held press for
        // the actual tick instead of queuing a repeat on every redraw.
        let (command, sneak) = if (defer_repeat && self.input.repeating_use())
            || (self.remote.pack.waiting() && self.input.needs_inventory_ack())
        {
            (None, self.input.descend)
        } else {
            self.input.next_action()
        };
        // A place packet without a command is itself a fresh Use in the
        // protocol. Never turn a deferred press or a repeat into two uses.
        let edit = edit.filter(|intent| {
            *intent != input::EditIntent::Use
                || matches!(
                    command,
                    Some(
                        rustcraft_survival::life::Command::Use
                            | rustcraft_survival::life::Command::RepeatUse
                    )
                )
        });
        let edit = edit.and_then(|intent| {
            self.edit_hint(
                self.player.slot as u8,
                intent,
                (intent == input::EditIntent::Use).then_some(sneak),
                matches!(command, Some(rustcraft_survival::life::Command::RepeatUse)),
            )
        });
        use_stance(
            Input {
                epoch: None,
                movement: network_direction(walk),
                jump,
                // Boats, carts and pigs send the queued Dismount once. A held modifier
                // must not trigger the host's compatibility fallback again.
                descend: self.input.descend
                    && !matches!(
                        self.explorer.mount,
                        Some(
                            rustcraft_survival::life::Ride::Craft(_)
                                | rustcraft_survival::life::Ride::Pig(_)
                                | rustcraft_survival::life::Ride::Cushion(_)
                        )
                    ),
                sprint: self.input.sprint,
                scoping: self.input.scoping,
                yaw: self.player.yaw,
                pitch: self.player.pitch,
                slot: self.player.slot as u8,
                edit,
                command,
            },
            sneak,
            &self.explorer,
        )
    }

    pub(super) fn leave_network(&mut self, ctx: &egui::Context) {
        self.chat.clear();
        self.online.leave();

        self.reset_scene();
        self.capture(ctx, false);
    }

    pub(super) fn network_updates(&mut self, ctx: &egui::Context) {
        if self
            .peer_probe
            .as_ref()
            .is_some_and(|p| p.join("stop").is_file())
        {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
        // Apply every world patch. Skip only superseded poses with
        // unchanged membership, health and textures.
        let updates = self.online.poll();
        let newest = updates.iter().rposition(|u| matches!(u, Update::Frame(..)));
        for (index, update) in updates.into_iter().enumerate() {
            self.apply_network_update(ctx, update, newest == Some(index));
        }
        self.remote.offset = self
            .remote
            .motion
            .position(Instant::now())
            .map_or(Vec3::ZERO, |pos| pos - Vec3::from(self.player.feet));
    }

    pub(super) fn apply_network_update(
        &mut self,
        ctx: &egui::Context,
        update: Update,
        newest: bool,
    ) {
        match update {
            #[cfg(not(target_arch = "wasm32"))]
            Update::Info(_) => {}
            Update::Closed(msg) => {
                self.leave_network(ctx);
                self.error = msg;
                self.menu = Menu::Multiplayer;
            }
            Update::Welcome(arrival) => self.join_world(ctx, arrival),
            Update::Sent(at, sample) => {
                if sample
                    .input
                    .epoch
                    .is_none_or(|epoch| epoch == self.remote.resolved.epoch)
                {
                    self.remote
                        .motion
                        .sent_sample(at, sample, &self.explorer, &mut self.world);
                }
            }
            Update::Frame(frame, pending, through) => {
                if self.remote.last_tick.is_some_and(|t| frame.tick < t)
                    || through < self.remote.through
                {
                    return;
                }
                // A packet count only retires samples when the simulation
                // has processed this exact prefix. Never continue from an
                // ambiguous baseline after a skipped or duplicated reply.
                if self
                    .remote
                    .resolved
                    .through
                    .checked_add(frame.acknowledged.into())
                    != Some(frame.resolved.through)
                {
                    self.leave_network(ctx);
                    self.error = "World updates lost synchronization. Rejoin the game.".into();
                    self.menu = Menu::Multiplayer;
                    return;
                }
                let changed = self.world.generator() != frame.generator;
                if changed || frame.resolved.epoch != self.remote.resolved.epoch {
                    self.input.reset_commands();
                    self.palette.cancel_drag();
                    self.online.reset_input(Input {
                        epoch: Some(frame.resolved.epoch),
                        yaw: self.player.yaw,
                        pitch: self.player.pitch,
                        slot: self.player.slot as u8,
                        ..Default::default()
                    });
                    if changed {
                        self.world = World::with_generator(self.world.seed(), frame.generator);
                        self.reset_scene();
                    } else {
                        // The terrain and peer texture cache remain valid.
                        // Only controls and predictions belong to the old body.
                        self.world.preview_blocks(&[]);
                        self.remote = Default::default();
                        self.previous_feet = None;
                        self.preview_player = None;
                        self.boat_look = Default::default();
                    }
                }
                self.remote.resolved = frame.resolved;
                self.remote.through = through;
                self.remote.last_tick = Some(frame.tick);
                self.chat.receive(&frame.chat);
                #[cfg(feature = "interaction-trace")]
                let tick = frame.tick;
                #[cfg(feature = "interaction-trace")]
                crate::interaction::mark("peers", frame.peers.len() as u64, tick);
                #[cfg(all(feature = "interaction-trace", target_arch = "wasm32"))]
                self.trial.observe_bridge(&frame);
                self.apply_frame(ctx, *frame, pending, newest);
                #[cfg(feature = "interaction-trace")]
                crate::interaction::mark("applied", tick, pending as u64);
            }
        }
    }

    fn join_world(&mut self, ctx: &egui::Context, arrival: Arrival) {
        self.chat.clear();
        self.life = Life::default();
        self.explorer = Explorer::default();
        self.journal = super::journal::Journal::start(arrival.completed);
        self.journal.seen_recipes = arrival.learned_recipes;
        self.input.reset_commands();
        self.world = World::with_generator(arrival.seed, arrival.generator);
        self.player = arrival.player;
        self.slot = None;
        self.embedded = None;

        self.reset_scene();
        self.menu = Menu::Play;
        self.error.clear();
        self.saves.dirty = false;
        self.capture(ctx, true);
    }

    fn record_peer_probe(&self, frame: &Frame) {
        if let Some(path) = &self.peer_probe
            && !frame.peers.is_empty()
            && !path.join("joined").exists()
        {
            let remote = frame
                .peers
                .iter()
                .filter(|p| {
                    p.skin.as_ref().is_some_and(|skin| {
                        skin.len() == SKIN_BYTES && skin != self.wardrobe.pixels.as_raw()
                    })
                })
                .count();
            let _ = std::fs::write(
                path.join("joined"),
                format!(
                    "tick {} peers {} remote skins {remote}",
                    frame.tick,
                    frame.peers.len()
                ),
            );
        }
    }

    fn apply_frame(&mut self, ctx: &egui::Context, mut frame: Frame, pending: usize, newest: bool) {
        self.record_peer_probe(&frame);
        #[cfg(feature = "interaction-trace")]
        self.remote
            .placements
            .trace_outcome(self.remote.through, frame.placed());
        frame.explorer.interaction = frame.interaction;
        if self
            .remote
            .pack
            .reconcile(&mut frame.explorer, self.remote.through)
        {
            self.input.discard_gestures(
                frame.explorer.station == rustcraft_survival::life::Station::Pack,
            );
            self.palette.cancel_drag();
        }
        let locked = input::locked(&frame.explorer);
        if input::locked(&self.explorer) != locked {
            self.capture(ctx, !locked);
        }
        self.encounter = frame.encounter;
        self.world
            .set_frame_eyes(self.encounter.filled.iter().copied());
        self.furnishings = frame.furnishings;
        if self.gameplay_audio()
            && self.remote.action_clock.is_some_and(|tick| {
                frame.simulation_clock > tick
                    && frame.simulation_clock - tick <= rustcraft_voxel::SOUND_WINDOW
            })
            && let Some(order) = crate::audio::stonecutter::Order::active(&self.explorer)
        {
            self.audio
                .cutter_result(order, &frame.explorer, self.prefs.sound);
        }
        self.journal.observe(&frame.explorer.journal);
        self.explorer = frame.explorer;
        let previous = self.life.time;
        self.life.time = frame.simulation_clock;
        self.life.set_world_time(frame.clock);
        self.life.notes = frame.notes;
        // Piston strokes remain visible when sound is turned off.
        self.remote.devices = frame.devices;
        self.life.environment.weather = frame.weather;
        self.life.environment.lightning = frame.lightning;
        self.player = with_live_controls(frame.player, self.player);
        if self.remote.action_clock.is_none() {
            self.chime.begin_scene(self.life.time);
        }
        let since = self.remote.previous_action_tick(self.life.time);
        self.collections(since, &frame.collections);
        self.action_sounds(since, &frame.peers, newest);
        if self.gameplay_audio() {
            self.audio.brewing(
                &frame.brewing,
                since,
                self.life.time,
                self.player.feet,
                self.prefs.sound,
            );
            self.audio.devices(
                self.remote.devices.iter().copied(),
                since,
                self.life.time,
                self.player.feet,
                self.prefs.sound,
            );
        }
        let placed = confirmed_block(
            frame.placement.map(|p| (p.tick, p.state)),
            since,
            self.life.time,
        );
        if self.gameplay_audio()
            && let Some(block) = placed
        {
            self.audio.edit(true, block, self.prefs.sound);
        }
        self.blast_feedback(previous, &frame.blast_effects);
        self.tick = frame.tick as u32;
        let mined = frame.mined.and_then(|receipt| {
            let point = Vec3::from(receipt.cell.map(|v| v as f32 + 0.5));
            if !self.world.contains_y(receipt.cell[1])
                || point.distance_squared(self.player.feet.into()) > 16. * 16.
            {
                return None;
            }
            let block =
                confirmed_block(Some((receipt.tick, receipt.state)), since, self.life.time)?;
            Some((receipt.cell, block))
        });
        let mut swings = if frame.patches.is_empty() {
            Vec::new()
        } else {
            observed_swings(
                &mut self.world,
                self.player,
                &frame.peers,
                mined.map(|(cell, _)| cell),
            )
        };
        for action in confirmed_field_actions(
            &frame.field_actions,
            since,
            self.life.time,
            self.player.feet,
            self.world.min_y()..self.world.max_y(),
        ) {
            if let FieldAction::BreakIce(cell) = action {
                // The same cell may also be under a peer's crosshair or
                // still awaiting a patch in the local mining tracker.
                swings.retain(|&(hit, _)| hit != cell);
            }
            if self.gameplay_audio() {
                self.field_feedback(action);
            }
        }
        for patch in frame.patches {
            self.apply_patch(patch);
        }
        // A competing miner's patch is visible to both participants.
        // Only the recipient of the removal gets the local completion cue.
        if let Some((cell, block)) = mined {
            if super::living::ignition(block, self.explorer.mode, None) {
                if self.gameplay_audio() {
                    self.audio.ignite(self.prefs.sound);
                }
            } else {
                if self.gameplay_audio() {
                    self.audio.edit(false, block, self.prefs.sound);
                }
                self.break_effect(cell, block);
            }
        }
        if self.remote.placements.reconcile(
            &mut self.world,
            self.remote.through,
            &self.explorer.pack.items.belt,
        ) {
            self.remote.motion.correct();
        }
        if newest {
            self.remote.observe_bodies(&frame.peers);
        }
        // Sample each confirmed step after its terrain arrives. View prediction
        // and eased corrections must never count as additional distance.
        self.footsteps(self.life.time.saturating_sub(since));
        // Predict only the view, against the terrain the server just confirmed.
        // Never overwrite the server position with the rendered position.
        self.remote.motion.sampled_at(frame.resolved.sampled_at);
        self.remote.motion.receive(
            Instant::now(),
            frame.tick,
            frame.player,
            pending,
            &self.explorer,
            &mut self.world,
        );
        self.remote.mining_cell = frame.mining_cell;
        self.remote.furnace = frame.furnace;
        self.remote.open_chests = frame.open_chests;
        self.remote.campfires = frame.campfires;
        self.remote.chest = frame.chest;
        self.remote.light = frame.light;
        for (cell @ [x, y, z], before) in swings {
            if super::living::mined(before, self.world.get(x, y, z)) {
                self.break_effect(cell, before);
            }
        }
        self.remote.mining.grounded = frame.player.grounded();
        let material = self
            .remote
            .mining
            .cell()
            .and_then(|cell| self.world.loaded_block(cell));
        self.remote.mining.reconcile(
            self.remote.through,
            frame.mining_cell,
            self.explorer.progress,
            material,
            frame.mining_delay,
        );
        if newest
            && !self
                .remote
                .names
                .iter()
                .eq(frame.peers.iter().map(|p| &p.name))
        {
            self.remote.names = frame.peers.iter().map(|p| p.name.clone()).collect();
        }
        if needs_actor_upload(
            newest,
            &frame.peers,
            &self.remote.uploaded_peers,
            &frame.entities,
            &self.subjects,
        ) {
            self.remote.uploaded_peers.clear();
            self.remote
                .uploaded_peers
                .extend(frame.peers.iter().map(|p| (p.session, p.epoch)));
            let mut peers = frame.peers;
            self.remote.elixirs = frame.elixirs;
            if let Some(avatar) = self.self_avatar() {
                let status = rustcraft_survival::life::Status::read(&self.explorer.gear.effects);
                if status != Default::default() {
                    // Older servers omit this stream entirely. Keep the
                    // third-person viewer behind every remote peer.
                    self.remote
                        .elixirs
                        .peers
                        .resize(peers.len(), Default::default());
                    self.remote.elixirs.peers.push(status);
                }
                peers.push(avatar);
            }
            self.remote.courting = frame.courting;
            self.remote.leads = frame.leads;
            self.remote.cages = frame.cages;
            self.remote.village = frame.village;
            self.remote.fish = frame.fish;
            self.remote.horses = frame.horses;
            if newest {
                self.wildlife_sounds(&frame.entities);
            }
            self.subjects = frame.entities;
            self.upload_actors(&peers, &self.subjects);
        }
    }

    fn apply_patch(&mut self, patch: Patch) {
        let pos = ChunkPos {
            x: patch.x,
            z: patch.z,
        };
        const MAX_BLOCK_COORDINATE: i64 = 16_001_000;
        if [pos.x, pos.z]
            .into_iter()
            .any(|coord| (i64::from(coord) * WIDTH as i64).abs() > MAX_BLOCK_COORDINATE)
        {
            return;
        }
        let cells: Option<Vec<_>> = patch
            .cells
            .iter()
            .map(|&(i, b)| Some((i, *Block::ALL.get(b as usize)?)))
            .collect();

        if let Some(cells) = cells
            && self.world.apply_edits(pos, &cells)
        {
            self.scene.invalidate_patch(pos, &cells);
            #[cfg(feature = "interaction-trace")]
            if pos == ChunkPos::at(8, 5) {
                crate::interaction::mark(
                    "patch",
                    u64::from(self.world.block_state([8, 120, 5]) == Block::Dirt),
                    0,
                );
            }
        }
    }
}

#[cfg(test)]
fn guest() -> Peer {
    Peer {
        session: 0,
        epoch: 0,
        gesture: Default::default(),
        name: "Guest".into(),
        armor: [0; 4],
        held: None,
        swing: 0,
        offhand: None,
        weapon_pose: None,
        sneak: false,
        pitch: 0.,
        yaw: 0.,
        feet: [0.; 3],
        skin: None,
    }
}

#[test]
fn remote_swing_targets_are_loaded_distinct_and_exclude_the_local_edit() {
    let mut world = World::new(42);
    let mut viewer = Player::new(42);
    viewer.feet = [8.5, 120., 8.5];
    let mut peer = guest();
    peer.feet = viewer.feet;
    peer.swing = 4;
    let trace = |w: &mut World, p: &Peer, pending| {
        observed_swings(w, viewer, &[p.clone(), p.clone()], pending)
    };
    assert!(trace(&mut world, &peer, None).is_empty());
    assert_eq!(world.loaded_count(), 0);
    let cell = [8, 121, 5];
    world.set(8, 121, 5, Block::Log);
    world.set(8, 121, 4, Block::Stone);
    assert_eq!(trace(&mut world, &peer, None), [(cell, Block::Log)]);
    assert!(trace(&mut world, &peer, Some(cell)).is_empty());
    peer.swing = 0;
    assert!(trace(&mut world, &peer, None).is_empty());
    assert_eq!(world.loaded_count(), 1);
}

#[test]
fn placement_preview_reserves_only_the_cells_occupied_by_the_peer() {
    let mut remote = RemoteView::default();
    let mut world = World::with_generator(42, rustcraft_voxel::Generator::Void);
    world.set(8, 121, 5, Block::Stone);
    let builder = Player::from_pose([8.5, 120., 8.5], 0., 0., 0);
    let target =
        rustcraft_survival::placement::target(&mut world, &builder, Some(Stack::one(3))).unwrap();
    assert_eq!(target.destination, [8, 121, 6]);
    let mut peer = guest();
    peer.feet = [8.5, 120., 6.5];
    for (glide, crawl) in [(true, false), (false, false), (false, true)] {
        peer.gesture.gliding = glide;
        peer.gesture.crawling = crawl;
        remote.observe_bodies(std::slice::from_ref(&peer));
        assert_eq!(remote.peer_bodies.len(), 1);
        assert_eq!(target.clear_of_body(remote.peer_bodies[0]), glide || crawl);
        assert!(remote.peer_bodies[0].overlaps([8, 120, 6].into()));
    }
}

#[test]
fn observed_swings_use_the_peers_low_eye_independently_of_the_viewer() {
    let mut world = World::with_generator(42, rustcraft_voxel::Generator::Void);
    world.set(8, 121, 5, Block::Stone);
    world.set(8, 120, 5, Block::Log);
    let mut viewer = Player::from_pose([8.5, 120., 8.5], 0., 0., 0);
    let mut peer = guest();
    peer.feet = viewer.feet;
    peer.swing = 4;
    for gliding in [false, true] {
        if gliding {
            viewer.glide_step(&mut world, true, false, false).unwrap();
        }
        for (flight, crawl) in [(true, false), (false, true), (false, false)] {
            peer.gesture.gliding = flight;
            peer.gesture.crawling = crawl;
            let swings = observed_swings(&mut world, viewer, std::slice::from_ref(&peer), None);
            let expected = if flight || crawl {
                ([8, 120, 5], Block::Log)
            } else {
                ([8, 121, 5], Block::Stone)
            };
            assert_eq!(swings, [expected]);
        }
    }
    assert_eq!(world.loaded_count(), 1);
}

#[test]
fn batched_frames_preserve_one_time_skin_uploads_and_actor_lifetimes() {
    let mut peers = [guest(), guest()];
    peers[0].session = 7;
    peers[1].session = 8;
    let upload =
        |newest, peers: &[Peer]| needs_actor_upload(newest, peers, &[(7, 0), (8, 0)], &[], &[]);
    assert!(!upload(false, &peers));
    peers[1].skin = Some(vec![1; SKIN_BYTES]);
    assert!(upload(false, &peers));
    peers[1].skin = Some(Vec::new());
    assert!(!upload(false, &peers));
    assert!(upload(true, &peers));
    assert!(upload(false, &[]));
    peers[0].epoch += 1;
    assert!(upload(false, &peers));

    let mut life = Life::default();
    life.entity(
        [0.; 3],
        rustcraft_survival::life::Body::Drop(Stack::one(3)),
        5,
    );
    let old = life.visible([0.; 3]);
    assert_eq!(old.len(), 1);
    let mut next = old.clone();
    next[0].at[0] += 0.1;
    assert!(!needs_actor_upload(false, &[], &[], &next, &old));
    next[0].health = 0;
    assert!(needs_actor_upload(false, &[], &[], &next, &old));
    assert!(needs_actor_upload(false, &[], &[], &[], &old));

    use rustcraft_survival::life::Body;
    use rustcraft_voxel::vehicles::VehicleKind;
    next[0].health = old[0].health;
    next[0].body = Body::Vehicle(VehicleKind::ChestCart, 0.);
    assert!(needs_actor_upload(false, &[], &[], &next, &old));
}

#[test]
fn peer_render_data_allows_default_cached_and_full_skins() {
    let mut peer = guest();
    assert!(peer.valid());
    peer.skin = Some(Vec::new());
    assert!(peer.valid());
    peer.skin = Some(vec![0; SKIN_BYTES]);
    assert!(peer.valid());
    peer.skin = Some(vec![0; SKIN_BYTES - 1]);
    assert!(!peer.valid());
    peer.skin = None;
    peer.feet[2] = f32::NAN;
    assert!(!peer.valid());
}

#[test]
fn resting_pose_points_along_the_bed_without_a_held_item_or_standing_armor() {
    for (dx, dz) in [(1, 0), (-1, 0), (0, 1), (0, -1)] {
        let mut peer = guest();
        peer.gesture.bed = Some(([0, 110, 0], [dx, 110, dz]));
        peer.feet = [0.5, 110., 2.];
        peer.armor = [310, 311, 312, 313];
        peer.held = Some(Stack::one(5));
        let mut vertices = Vec::new();
        crate::avatars::append_peer(&mut vertices, &peer, 0, 0.75);
        let mut no_item = Vec::new();
        peer.held = None;
        crate::avatars::append_peer(&mut no_item, &peer, 0, 0.);
        assert_eq!(vertices.len(), no_item.len());
        let mut furthest = 0f32;
        for vertex in vertices {
            let [x, y, z] = vertex.pos;
            assert!((110.54..111.17).contains(&y), "body height {y}");
            let along = (x - 0.5) * dx as f32 + (z - 0.5) * dz as f32;
            assert!((-0.41..1.56).contains(&along), "extent {along}");
            furthest = furthest.max(along);
        }
        assert!(furthest > 1.49);
    }
}

#[test]
fn collection_feedback_ignores_history_duplicates_and_invalid_positions() {
    use rustcraft_survival::life::{Collected, Collection};
    let event = Collection {
        tick: 112,
        at: [0.; 3],
        feet: [0.; 3],
        local: true,
        kind: Collected::Item {
            entity: 42,
            stack: Stack::one(45),
            complete: true,
        },
    };
    let receive = |remote: &mut RemoteView, now| {
        event.confirmed(remote.previous_action_tick(now), now, [0.; 3])
    };
    let mut remote = RemoteView::default();
    assert!(!receive(&mut remote, 110));
    assert!(receive(&mut remote, 116));
    for now in [116, 113, 117, 119] {
        assert!(!receive(&mut remote, now));
    }
    assert!(!receive(&mut RemoteView::default(), 113));
    assert!(!event.confirmed(110, 120, [0.; 3]));
    assert!(!event.confirmed(110, 112, [16., 0., 0.]));
    assert!(
        !Collection {
            feet: [f32::NAN; 3],
            ..event
        }
        .confirmed(110, 112, [0.; 3])
    );
}

#[test]
fn placement_receipts_are_recent_valid_and_new_to_this_scene() {
    let mut remote = RemoteView::default();
    let mut observe = |now, tick, b: Block| {
        confirmed_block(
            Some((tick, b.state_id())),
            remote.previous_action_tick(now),
            now,
        )
    };
    assert_eq!(observe(100, 100, Block::Stone), None);
    assert_eq!(observe(103, 102, Block::WoodDoor), Some(Block::WoodDoor));
    for now in [103, 101, 103, 104] {
        assert_eq!(observe(now, 102, Block::WoodDoor), None);
    }
    assert_eq!(observe(110, 105, Block::Stone), Some(Block::Stone));
    assert_eq!(
        confirmed_block(Some((105, Block::Stone.state_id())), 104, 113),
        None
    );
    assert_eq!(observe(111, 112, Block::Stone), None);
    assert_eq!(observe(112, 112, Block::Air), None);
    assert_eq!(confirmed_block(Some((113, u16::MAX)), 112, 113), None);
}

#[test]
fn field_feedback_filters_overlapping_baseline_old_and_invalid_receipts() {
    use FieldAction::*;
    let ice = BreakIce([0, 116, -2]);
    let events = [
        (10, Till),
        (11, ice),
        (11, ice),
        (12, Grow),
        (13, BreakIce([0, -1, 0])),
        (14, BreakIce([500, 116, 0])),
        (15, Till),
    ];
    let mut remote = RemoteView::default();
    let mut receive = |now| {
        let since = remote.previous_action_tick(now);
        confirmed_field_actions(&events, since, now, [0.5, 116., 0.5], 0..128).collect::<Vec<_>>()
    };
    assert!(receive(10).is_empty());
    assert_eq!(receive(12), [ice, Grow]);
    assert!(receive(12).is_empty());
    assert!(receive(11).is_empty());
    assert!(receive(14).is_empty());
    assert_eq!(receive(22), [Till]);
    assert!(
        confirmed_field_actions(&events, 0, 23, [0.; 3], 0..128)
            .next()
            .is_none()
    );
}

#[test]
fn ice_feedback_tracks_the_active_generator_height() {
    for y in [-65, -64, -1, 127, 128, 319, 320] {
        let ice = FieldAction::BreakIce([0, y, 0]);
        for height in [0..128, -64..320, 0..256] {
            let expected = height.contains(&y).then_some(ice);
            let feet = [0., y as f32, 0.];
            assert_eq!(
                confirmed_field_actions(&[(1, ice)], 0, 1, feet, height).next(),
                expected
            );
        }
    }
}
