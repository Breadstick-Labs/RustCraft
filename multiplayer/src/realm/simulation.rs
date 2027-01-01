//! The fixed 50 ms step. No I/O, wall clock, tasks or transport.
use super::*;

/// A completed step. Every entry belongs to this tick. Action dimensions
/// are captured before travel, player views after all transfers commit.
#[derive(Default)]
pub struct Tick {
    pub tick: u64,
    pub players: Vec<PlayerView>,
    pub changes: Vec<Change>,
    pub actions: Vec<ActionResult>,
    /// Local presentation only. Never serialized or collected by the network host.
    pub effects: LocalEffects,
}

#[derive(Default)]
pub struct LocalEffects {
    /// A player arrived in the streamed layer. Their gate or platform
    /// can change terrain beyond the individual cell effects.
    pub arrival: bool,
    pub changed_cells: Vec<[i32; 3]>,
    pub shelf_bounce: Option<bool>,
    pub owner_hit: Option<([i32; 3], rustcraft_voxel::Block)>,
    pub owner_resolution: Resolution,
    pub owner_placement: Option<crate::wire::EditReceipt>,
}
pub struct PlayerView {
    pub id: Id,
    pub sequence: u64,
    pub dimension: Dimension,
    pub player: Player,
}
#[derive(PartialEq, Eq, PartialOrd, Ord)]
pub struct Change {
    pub dimension: Dimension,
    pub chunk: ChunkPos,
}
pub struct ActionResult {
    pub id: Id,
    pub sequence: u64,
    pub dimension: Dimension,
    pub command: Option<Command>,
    pub changed: Option<[i32; 3]>,
    pub field_action: Option<FieldAction>,
    pub teleport: Option<[f32; 3]>,
}

impl Simulation {
    /// Start a fresh in-memory world. Loading a save is an adapter concern.
    pub fn new(
        seed: u64,
        home: rustcraft_voxel::Generator,
        mode: rustcraft_survival::progress::Mode,
    ) -> Result<Self> {
        ensure!(home.is_overworld(), "Expected an overworld generator");
        let layers = [Dimension::Overworld, Dimension::Nether, Dimension::End]
            .into_iter()
            .map(|dim| {
                let mut life = Life::default();
                life.rules.difficulty = life.rules.difficulty.for_mode(mode);
                (
                    dim,
                    Layer::new(World::with_generator(seed, dim.generator_for(home)), life),
                )
            })
            .collect();
        Ok(Self {
            mode,
            layers,
            explorers: Default::default(),
            tick: 0,
            storage: (),
            locations: Default::default(),
            online: Default::default(),
            offline: Default::default(),
            #[cfg(test)]
            trial: None,
            #[cfg(test)]
            palette_snapshot: false,
        })
    }
}

impl<S> Simulation<S> {
    /// Dedicated hosts already track per-recipient revisions and effects.
    /// Compile out the local event sink instead of building unused views.
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn step(&mut self) {
        // A transport fixture can include transient or unsupported poses that
        // would be replaced on the first update. Keep the host clock and real
        // network sessions running while reading that exact saved palette.
        #[cfg(test)]
        if self.palette_snapshot {
            return;
        }
        self.drive(None, |_| {}, |_| {});
    }

    pub fn advance(&mut self) -> Tick {
        self.advance_with_stream(None)
    }

    // The local terrain streamer owns eviction for its visible layer.
    pub(super) fn advance_with_stream(&mut self, streamed: Option<Dimension>) -> Tick {
        let mut tick = Tick::default();
        self.drive(
            streamed.map(|dim| (dim, &mut tick.effects)),
            |change| tick.changes.push(change),
            |action| tick.actions.push(action),
        );
        tick.tick = self.tick;
        if streamed.is_some()
            && let Some(owner) = self.online.get(&session::OWNER)
        {
            tick.effects.owner_resolution = owner.resolved;
            tick.effects.owner_placement = owner
                .placement
                .filter(|p| p.sequence == owner.resolved.through);
        }
        tick.changes.sort_unstable();
        tick.changes.dedup();
        tick.players = self
            .online
            .iter_mut()
            .map(|(&id, p)| PlayerView {
                id,
                sequence: p.inbox.get_mut().expect("player inbox").pending.applied,
                dimension: self.explorers[&id].journey.dimension,
                player: p.player,
            })
            .collect();
        tick
    }

    fn bind_local_owner(&mut self, owner: u64) {
        for layer in self.layers.values_mut() {
            layer.life.assign_solo_owner(owner);
        }
        for actor in self.explorers.values_mut() {
            actor.assign_solo_attacker(owner);
        }
    }

    fn drive(
        &mut self,
        mut local: Option<(Dimension, &mut LocalEffects)>,
        mut change: impl FnMut(Change),
        mut action: impl FnMut(ActionResult),
    ) {
        let streamed = local.as_ref().map(|(dim, _)| *dim);
        let solo = self
            .explorers
            .get(&session::OWNER)
            .is_some_and(|a| a.owner == 0);
        // A private world's first tame normally derives an ID from the pet
        // and clock. In a shared save that ID could already belong to a
        // guest. Reserve a free number, including offline players in the
        // search, without dismounting the host or interrupting a cast.
        if solo
            && self.explorers.len() > 1
            && self.explorers[&session::OWNER].reserved_owner.is_none()
        {
            let reserved = self.available_owner(1);
            self.explorers
                .get_mut(&session::OWNER)
                .unwrap()
                .reserved_owner = Some(reserved);
        }
        self.locations.take();
        self.tick = self.tick.wrapping_add(1);
        let mut transfers = Vec::new();
        let mut walkers = Vec::new();
        let mut charges = Vec::new();
        let mut promotions = BTreeSet::new();
        let mut members = BTreeMap::<Dimension, std::collections::BTreeSet<Id>>::new();
        // A first tame can bind owner zero on the first layer's turn.
        // Later layers still use the original IDs until bind_local_owner.
        let mut roster = Vec::with_capacity(self.online.len());
        for id in self.online.keys() {
            roster.push(self.explorers[id].owner);
            members
                .entry(self.explorers[id].journey.dimension)
                .or_default()
                .insert(*id);
        }
        for (&dim, layer) in &mut self.layers {
            let Some(ids) = members.get(&dim) else {
                continue;
            };
            layer.life.set_combat_roster(roster.iter().copied());
            let mut terrain = layer.world.prepare_columns(
                ids.iter()
                    .filter(|id| Input::can_stride(&self.explorers[*id]))
                    .map(|id| center(&self.online[id].player)),
            );
            for (&id, p) in self.online.iter_mut().filter(|(id, _)| ids.contains(*id)) {
                let inbox = p.inbox.get_mut().expect("player inbox");
                let mut strides = inbox
                    .pending
                    .strides(local.is_some() && id == session::OWNER);
                p.input = inbox.pending.sample_for_tick();
                if p.resolved.through != inbox.pending.applied {
                    p.blocking = None;
                    p.resolved.through = inbox.pending.applied;
                    p.resolved.sampled_at = self.tick;
                }
                // Expire held controls, but keep simulating gravity between requests.
                if self.tick.saturating_sub(inbox.input_at) > 5 {
                    p.input = p.input.released();
                    strides = Default::default();
                    if self.explorers[&id].holding_meal() {
                        p.input.command = Some(Command::EndMeal);
                    } else if self.explorers[&id].using_spyglass(p.player.slot) {
                        p.input.command = Some(Command::CancelWeapon);
                    }
                }
                let actor = self.explorers.get_mut(&id).expect("connected explorer");
                actor.visible_blindness(layer.life.blindness(actor.owner));
                Life::refresh_deck(&mut p.player, &layer.life.entities);
                if let Some(steps) = p.input.player_strides(
                    &mut terrain,
                    &mut p.player,
                    actor,
                    &strides,
                    |_, world, player, landed| {
                        // A shelf can reverse velocity during the first of three strides.
                        if landed
                            && let Some((_, effects)) = &mut local
                            && id == session::OWNER
                            && rustcraft_voxel::player::support(world, player.feet)
                                .is_some_and(|b| b.shelf().is_some())
                        {
                            effects.shelf_bounce = Some(player.throw_motion()[1] > 0.);
                        }
                    },
                ) {
                    // Apply effort in substep order to preserve rounding.
                    for step in steps {
                        step.apply(actor);
                    }
                }
                // Any earlier participant may detonate a block before
                // this avatar's turn. Resolve protection from this input.
                actor.select_hand(p.player.slot);
                // Accept Sneak from older clients too. A command or edit
                // already queued for this tick must never be overwritten.
                if matches!(
                    actor.mount,
                    Some(
                        rustcraft_survival::life::Ride::Craft(_)
                            | rustcraft_survival::life::Ride::Pig(_)
                            | rustcraft_survival::life::Ride::Cushion(_)
                    )
                ) && p.input.descend
                    && p.input.command.is_none()
                    && p.input.edit.is_none()
                    && actor.station == Station::Closed
                {
                    p.input.command = Some(Command::Dismount);
                }
                if matches!(actor.mount, Some(rustcraft_survival::life::Ride::Horse(_))) {
                    if p.input.descend && actor.station == Station::Closed {
                        p.input.command = Some(Command::Dismount);
                    }
                    let live = self.tick.saturating_sub(inbox.input_at) <= 5
                        && !matches!(
                            p.input.command,
                            Some(Command::Dismount | Command::Inventory | Command::CancelWeapon)
                        );
                    layer.life.control_mount(
                        actor,
                        &p.player,
                        live.then_some((p.input.movement.map(f32::from), p.input.jump)),
                        p.input.sprint,
                    );
                }
                layer
                    .life
                    .control_carts(actor, &p.player, p.input.movement.map(f32::from));
            }
            drop(terrain);
            if layer.life.rules.pvp {
                crate::realm::pvp::melee(&mut self.online, &mut self.explorers, ids, layer);
            }
            layer
                .life
                .begin_sleep_tick(ids.iter().map(|id| &self.explorers[id]));
            let mut bodies = layer.life.tick_players(
                &mut layer.world,
                ids.iter()
                    .map(|id| (&self.explorers[id], &self.online[id].player)),
            );
            let mut impulses = Vec::new();
            for (index, &id) in ids.iter().enumerate() {
                let p = self.online.get_mut(&id).unwrap();
                p.player.apply_push(&layer.world);
                let actor = self.explorers.entry(id).or_default();
                let inbox = p.inbox.get_mut().expect("player inbox");
                let wake = std::mem::take(&mut inbox.wake_requested);
                let moving = matches!(actor.station, Station::Closed)
                    && (p.input.movement != [0, 0]
                        || (p.input.jump || wake) && actor.interaction.resting());
                layer
                    .life
                    .tick_avatar_for_action(&mut layer.world, actor, &mut p.player, moving);
                let view = actor.action_view(p.player, inbox.pending.use_sneak);
                let targeting = actor.targeting_for_use(
                    p.player.slot,
                    matches!(p.input.command, Some(Command::RepeatUse)),
                );
                let target = rustcraft_survival::placement::target(
                    &mut layer.world,
                    &actor.aiming_player(&view),
                    targeting,
                );
                let hit = target.map(|t| t.hit);
                let edit = p.input.edit.take();
                let mine = matches!((edit,hit),(Some(Edit::Mine(req)),Some((cell,_))) if req==cell);
                let place =
                    matches!((edit,target),(Some(Edit::Place(req)),Some(t)) if req==t.destination);
                // Peers still awaiting their turn already include this tick's
                // piston pushes. Keep each one's own standing or low height.
                bodies[index] = p.player.body();
                let can_place =
                    target.is_some_and(|t| bodies.iter().all(|&body| t.clear_of_body(body)));
                let aim = Aim {
                    feet: p.player.feet,
                    direction: p.player.forward().to_array(),
                    slot: p.player.slot,
                    hit,
                    can_place,
                };
                // In transit the host ray can cross onto a different block
                // before the click arrives. A rejected placement hint must
                // not turn into a Use on the newly targeted block.
                // A peer may also have filled the requested cell earlier
                // in this very tick. Do not silently spend a block on the
                // new near face. Direct use and tool commands keep their ray.
                let stale = matches!(edit, Some(Edit::Place(_)))
                    && !place
                    && (matches!(actor.mount, Some(rustcraft_survival::life::Ride::Craft(_)))
                        || targeting
                            .and_then(rustcraft_survival::placement::block)
                            .is_some());
                if stale
                    && let (Some(Edit::Place(cell)), Some((surface, _))) = (edit, hit)
                    && cell == surface
                {
                    // The ray hit the requested cube itself. Send its real
                    // state with the rejection, even behind dense columns.
                    // A hint alone cannot select the priority patch.
                    p.blocking = Some(surface);
                }
                let cmd = p
                    .input
                    .command
                    .take()
                    .filter(|c| !stale || !matches!(c, Command::Use | Command::RepeatUse))
                    .or(place.then_some(Command::Use));
                if let Some((_, effects)) = &mut local
                    && id == session::OWNER
                    && (cmd.is_some() || edit.is_some())
                    && let Some((cell @ [x, y, z], _)) = hit
                {
                    effects.owner_hit = Some((cell, layer.world.get(x, y, z)));
                }
                let before_blasts = layer.life.blasts().len();
                let outcome = if p.logic_access {
                    layer
                        .life
                        .operator_action(&mut layer.world, actor, aim, mine, cmd, &view)
                } else {
                    layer
                        .life
                        .act_from(&mut layer.world, actor, aim, mine, cmd, Some(&view))
                };
                if cmd.is_some() || edit.is_some() || outcome.changed.is_some() {
                    action(ActionResult {
                        id,
                        sequence: inbox.pending.applied,
                        dimension: dim,
                        command: cmd,
                        changed: outcome.changed,
                        field_action: outcome.field_action,
                        teleport: outcome.teleport,
                    });
                }
                // A successful use, including a change to sign ink, need not
                // alter a terrain cell. Any edit hint must still match the ray.
                if let Some(action) = outcome.field_action
                    && (edit.is_none() || mine || place)
                {
                    let now = layer.life.time;
                    p.field_actions.retain(|(tick, _)| {
                        now.wrapping_sub(*tick) < rustcraft_voxel::SOUND_WINDOW
                    });
                    p.field_actions.push((now, action));
                }
                if let Some((cell, block)) = outcome.mined {
                    if let Some((_, effects)) = &mut local
                        && id == session::OWNER
                    {
                        effects.owner_hit = Some((cell, block));
                    }
                    // Ice has its own field cue. Never emit two bursts.
                    if outcome.field_action.is_none() {
                        p.mined = Some(crate::wire::EditReceipt {
                            sequence: inbox.pending.applied,
                            tick: layer.life.time,
                            state: block.state_id(),
                            cell,
                        });
                    }
                }
                if let Some(pos) = outcome.changed {
                    if outcome.mined.is_none()
                        && outcome.field_action.is_none()
                        && matches!(cmd, Some(Command::Use | Command::RepeatUse))
                        && target.is_some_and(|t| t.destination == pos)
                        && !actor.interaction.sounded_use(layer.life.time)
                    {
                        let block = layer.world.get(pos[0], pos[1], pos[2]);
                        if block != rustcraft_voxel::Block::Air {
                            p.placement = Some(crate::wire::EditReceipt {
                                sequence: inbox.pending.applied,
                                tick: layer.life.time,
                                state: block.state_id(),
                                cell: pos,
                            });
                        }
                    }
                    change(Change {
                        dimension: dim,
                        chunk: ChunkPos::at(pos[0], pos[2]),
                    });
                    layer.revision += 1;
                    layer
                        .revisions
                        .insert(ChunkPos::at(pos[0], pos[2]), layer.revision);
                }
                // Actions run with their original aim and item. Idle draws
                // resubmit the displayed slot, so returning an older queued
                // selection would feed it back into the next tick as new input.
                if local.is_some() && id == session::OWNER {
                    inbox
                        .pending
                        .restore_owner_view(&mut p.player, Input::can_stride(actor));
                }
                if let Some(feet) = outcome.teleport {
                    if matches!(cmd, Some(Command::Respawn)) {
                        p.player = Player::in_world(&layer.world);
                        p.relocate(feet);
                    } else if actor.mount.is_none() && !matches!(cmd, Some(Command::Dismount)) {
                        // A short teleport is just as discontinuous as a
                        // long one. Following a moving seat is continuous.
                        p.relocate(feet);
                    } else {
                        p.player.relocate(feet);
                        if matches!(cmd, Some(Command::Dismount)) {
                            Life::refresh_deck(&mut p.player, &layer.life.entities);
                        }
                    }
                    // Earlier bursts hit the old body. Later actions must
                    // test the destination, including a same-tick respawn.
                    impulses.retain(|(target, _)| *target != id);
                    bodies[index] = p.player.body();
                }
                if actor.vitals.health > 0
                    && let Some(travel) = outcome
                        .travel
                        .or_else(|| actor.journey.contact(&mut layer.world, p.player.feet))
                {
                    // A Nether crossing needs an available return gate. Keep
                    // the source session intact until all layers have stepped.
                    let gate = !travel.return_home && travel.dest != Dimension::End;
                    if matches!(actor.mount, Some(Ride::Craft(_))) {
                        promotions.insert(dim);
                    }
                    if !gate {
                        layer
                            .life
                            .depart_world(&mut layer.world, actor, p.player.feet);
                    }
                    transfers.push((
                        id,
                        dim,
                        travel,
                        gate,
                        outcome.travel.is_some() && matches!(cmd, Some(Command::Respawn)),
                    ));
                }
                if let Some(thrust) = outcome.thrust {
                    let mut contacts = 0;
                    for (peer_index, &other) in ids.iter().enumerate() {
                        if !layer.life.rules.pvp {
                            break;
                        }
                        if other == id {
                            continue;
                        }
                        let peer = self.explorers.get_mut(&other).unwrap();
                        let victim = &mut self.online.get_mut(&other).unwrap().player;
                        if thrust.hit_peer(&mut layer.life, &mut layer.world, peer, victim) {
                            contacts += 1;
                            bodies[peer_index] = victim.body();
                        }
                    }
                    thrust.finish(
                        self.explorers.get_mut(&id).unwrap(),
                        layer.life.time,
                        contacts,
                        &mut self.online.get_mut(&id).unwrap().player,
                    );
                }
                if layer.life.blasts().len() > before_blasts {
                    for impulse in outcome.impulses {
                        impulses.push((id, impulse));
                    }
                    for (&other, body) in ids.iter().zip(&bodies) {
                        let peer = self.explorers.get_mut(&other).unwrap();
                        if other != id && peer.journey.dimension == dim {
                            let seated = matches!(peer.mount, Some(Ride::Craft(_)));
                            for impulse in layer.life.action_damage(
                                &mut layer.world,
                                peer,
                                body.feet,
                                before_blasts,
                            ) {
                                impulses.push((other, impulse));
                            }
                            if seated && peer.mount.is_none() {
                                promotions.insert(dim);
                            }
                        }
                    }
                }
            }
            // Send every impulse to physics at the same point in the tick,
            // including peers whose turn preceded the triggering action.
            for (id, impulse) in impulses {
                if self.explorers[&id].vitals.health > 0 {
                    impulse.apply(&mut self.online.get_mut(&id).unwrap().player);
                }
            }
            layer.life.finish_sleep_tick(
                &mut layer.world,
                self.explorers
                    .iter_mut()
                    .filter_map(|(id, a)| ids.contains(id).then_some(a)),
            );
            for id in ids {
                let actor = self.explorers.get_mut(id).expect("connected explorer");
                let connected = self.online.get_mut(id).unwrap();
                if let Some(feet) = actor.take_wake_position() {
                    connected.relocate(feet);
                }
                let player = &mut connected.player;
                // A queued action can use an older slot. Reconcile the displayed
                // hand after restoring the latest input and spending contact wear.
                actor.sync_weapon(layer.life.time, player.slot);
                // A peer may have broken this seat after the rider's own turn.
                let seated = matches!(actor.mount, Some(Ride::Craft(_)));
                layer.life.validate_ride(actor);
                if seated && actor.mount.is_none() {
                    player.recover_ejection(&mut layer.world);
                    actor.reset_fall();
                }
                // A later driver's departure can promote an earlier
                // passenger. Publish the final seat for both viewpoints.
                Self::align_rider(&layer.life, actor, player);
                // A later player can seal a lid or remove another player's
                // station in this tick. Close that view before sending frames.
                layer
                    .life
                    .validate_station(&mut layer.world, actor, player.feet);
                let dead = actor.vitals.health == 0;
                if connected.mount != actor.mount || connected.dead != dead {
                    connected.mount = actor.mount;
                    connected.dead = dead;
                    connected.reset_inputs();
                }
            }
            let cells = layer.life.take_changes();
            for &[x, _, z] in &cells {
                change(Change {
                    dimension: dim,
                    chunk: ChunkPos::at(x, z),
                });
                layer.revision += 1;
                layer.revisions.insert(ChunkPos::at(x, z), layer.revision);
            }
            if let Some((visible, effects)) = &mut local
                && *visible == dim
            {
                effects.changed_cells = cells;
            }
            if self.tick.is_multiple_of(20) && streamed != Some(dim) {
                let centers: Vec<_> = self
                    .online
                    .iter()
                    .filter(|(id, _)| ids.contains(*id))
                    .map(|(_, p)| center(&p.player))
                    .collect();
                let stale: Vec<_> = layer
                    .world
                    .loaded_positions()
                    .filter(|p| !centers.iter().any(|&c| nearby(*p, c)))
                    .collect();
                for p in stale {
                    layer.world.unload(p);
                }
            }
            charges.extend(layer.life.wind_passages(&layer.world));
            for group in layer.life.walking_guests(&layer.world) {
                walkers.push((dim, group, None));
            }
        }
        // Finish every departure before installing any creatures. Opposing
        // travelers can use both ends of the same link on this tick.
        let mut arrivals = Vec::new();
        let mut guests = Vec::new();
        for (id, source, mut travel, gate, respawn) in transfers {
            // Check each transfer in turn. The previous player may just
            // have spent the last charge in this shared destination.
            self.explorers.get_mut(&id).unwrap().resolve_anchor(
                &mut travel,
                self.layers
                    .get_mut(&Dimension::Nether)
                    .map(|layer| &mut layer.world),
            );
            let (frogs, guests_here) = if gate {
                let residents = members
                    .get(&travel.dest)
                    .into_iter()
                    .flatten()
                    .map(|peer| self.online[peer].player.feet);
                let dest = self.layers.get_mut(&travel.dest).unwrap();
                let actor = self.explorers.get_mut(&id).unwrap();
                if !dest.life.ensure_gate(&mut dest.world, travel, residents) {
                    // Keep the contact cooldown so standing still doesn't
                    // repeat an exhausted search every tick.
                    actor.journey.dimension = source;
                    continue;
                }
                let old = self.layers.get_mut(&source).unwrap();
                old.life
                    .depart_world(&mut old.world, actor, self.online[&id].player.feet);
                (
                    old.life.take_gate_frogs(&mut old.world, actor, travel),
                    old.life.gate_guests(&mut old.world, actor, travel),
                )
            } else {
                (None, None)
            };
            members.get_mut(&source).unwrap().remove(&id);
            members.entry(travel.dest).or_default().insert(id);
            let homes = self
                .layers
                .get_mut(&source)
                .unwrap()
                .life
                .take_homes(&self.explorers[&id]);
            let layer = self.layers.get_mut(&travel.dest).unwrap();
            layer.life.bring_homes(homes);
            let p = self.online.get_mut(&id).unwrap();
            let actor = self.explorers.get_mut(&id).unwrap();
            if respawn {
                p.player = Player::in_world(&layer.world);
            }
            p.relocate(layer.life.arrive(&mut layer.world, actor, travel));
            if let Some((visible, effects)) = &mut local
                && *visible == travel.dest
            {
                effects.arrival = true;
            }
            if let Some(frogs) = frogs {
                arrivals.push((travel.dest, frogs, p.player.feet));
            }
            if let Some(group) = guests_here {
                guests.push((source, group, Some(p.player.feet)));
            }
            let center = center(&p.player);
            for dx in -1..=1 {
                for dz in -1..=1 {
                    layer.revision += 1;
                    change(Change {
                        dimension: travel.dest,
                        chunk: ChunkPos {
                            x: center.x + dx,
                            z: center.z + dz,
                        },
                    });
                    layer.revisions.insert(
                        ChunkPos {
                            x: center.x + dx,
                            z: center.z + dz,
                        },
                        layer.revision,
                    );
                }
            }
        }
        // A gate can still fail after contact. Wait for all decisions so a
        // promoted rider always reads the fleet in their final dimension.
        for dim in promotions {
            self.sync_promotions(dim);
        }
        for (dest, frogs, feet) in arrivals {
            self.layers
                .get_mut(&dest)
                .unwrap()
                .life
                .bring_gate_frogs(frogs, feet);
        }
        // A confirmed departure has priority over an unaccompanied walk
        // through the same gate. A parked layer may have no players.
        for (source, group, feet) in guests.into_iter().chain(walkers) {
            let dest = group.destination();
            let players: Vec<_> = members
                .get(&dest)
                .into_iter()
                .flatten()
                .map(|id| self.online[id].player.feet)
                .collect();
            let mut old = std::mem::take(&mut self.layers.get_mut(&source).unwrap().life);
            let layer = self.layers.get_mut(&dest).unwrap();
            if let Some(feet) = feet {
                group.arrive(&mut old, &mut layer.life, &mut layer.world, feet, &players);
            } else {
                group.arrive_loaded(&mut old, &mut layer.life, &mut layer.world, &players);
            }
            self.layers.get_mut(&source).unwrap().life = old;
        }
        // All realms have stepped. Each arriving shot advances next tick.
        for shot in charges {
            let layer = self.layers.get_mut(&shot.destination()).unwrap();
            shot.arrive_loaded(&mut layer.life, &layer.world);
        }
        // The first tame in a local slot also reaches parked dimensions.
        if solo && self.explorers[&session::OWNER].owner != 0 {
            self.bind_local_owner(self.explorers[&session::OWNER].owner);
        }
        // Finish the tick for every connected player before publishing any
        // frames, even when the event occurred on another dimension's turn.
        for layer in self.layers.values_mut() {
            if layer.life.has_pending_progress() {
                for id in self.online.keys() {
                    layer
                        .life
                        .deliver_progress(self.explorers.get_mut(id).unwrap());
                }
                layer.life.discard_offline_awards();
            }
        }
        for id in self.online.keys() {
            self.explorers
                .get_mut(id)
                .unwrap()
                .finish_inventory_changes();
        }
    }
}
