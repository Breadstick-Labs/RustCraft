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
                (
                    dim,
                    Layer::new(
                        World::with_generator(seed, dim.generator_for(home)),
                        Life::default(),
                    ),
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
            streamed,
            |change| tick.changes.push(change),
            |action| tick.actions.push(action),
        );
        tick.tick = self.tick;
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

    fn drive(
        &mut self,
        streamed: Option<Dimension>,
        mut change: impl FnMut(Change),
        mut action: impl FnMut(ActionResult),
    ) {
        self.locations.take();
        self.tick = self.tick.wrapping_add(1);
        let mut transfers = Vec::new();
        let mut members = BTreeMap::<Dimension, std::collections::BTreeSet<Id>>::new();
        let mut walls_supported = true;
        let mut quarry_supported = true;
        for id in self.online.keys() {
            quarry_supported &= self.explorers[id]
                .item_set
                .allows(rustcraft_survival::Stack::one(161));
            walls_supported &= self.explorers[id]
                .item_set
                .allows(rustcraft_survival::Stack::one(150));
            members
                .entry(self.explorers[id].journey.dimension)
                .or_default()
                .insert(*id);
        }
        for (&dim, layer) in &mut self.layers {
            let Some(ids) = members.get(&dim) else {
                continue;
            };
            let mut terrain = layer.world.prepare_columns(
                ids.iter()
                    .filter(|id| Input::can_stride(&self.explorers[*id]))
                    .map(|id| center(&self.online[id].player)),
            );
            for (&id, p) in self.online.iter_mut().filter(|(id, _)| ids.contains(*id)) {
                let inbox = p.inbox.get_mut().expect("player inbox");
                p.input = inbox.pending.sample();
                // Expire held controls, but keep simulating gravity between requests.
                if self.tick.saturating_sub(inbox.input_at) > 5 {
                    p.input = p.input.released();
                    if self.explorers[&id].interaction.eating() {
                        p.input.command = Some(Command::EndMeal);
                    }
                }
                let actor = self.explorers.get_mut(&id).expect("connected explorer");
                if let Some(steps) = p.input.player_strides(&mut terrain, &mut p.player, actor) {
                    // Match the solo controller's rounding and save boundaries.
                    for step in steps {
                        step.apply(actor);
                    }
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
                    layer.life.control_horse(
                        actor,
                        &p.player,
                        live.then_some((p.input.movement.map(f32::from), p.input.jump)),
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
            let positions = layer.life.tick_players(
                &mut layer.world,
                ids.iter()
                    .map(|id| (&self.explorers[id], &self.online[id].player)),
            );
            for (&id, p) in self.online.iter_mut().filter(|(id, _)| ids.contains(*id)) {
                p.player.apply_push(&layer.world);
                let actor = self.explorers.entry(id).or_default();
                let inbox = p.inbox.get_mut().expect("player inbox");
                let wake = std::mem::take(&mut inbox.wake_requested);
                let moving = matches!(actor.station, Station::Closed)
                    && (p.input.movement != [0, 0]
                        || (p.input.jump || wake) && actor.interaction.resting());
                layer
                    .life
                    .tick_avatar(&mut layer.world, actor, &mut p.player, moving);
                let target = rustcraft_survival::placement::target(
                    &mut layer.world,
                    &p.player,
                    actor.pack.items.belt[p.player.slot],
                );
                let hit = target.map(|t| t.hit);
                let edit = p.input.edit.take();
                let mine = matches!((edit,hit),(Some(Edit::Mine(req)),Some((cell,_))) if req==cell);
                let place =
                    matches!((edit,target),(Some(Edit::Place(req)),Some(t)) if req==t.destination);
                let can_place = target.is_some_and(|t| {
                    positions.iter().all(|feet| {
                        let mut other = p.player;
                        other.feet = *feet;
                        t.clear_of(&other)
                    })
                });
                // Check membership again at the authoritative tick. A command
                // can be queued just before an older client joins. Keep Use
                // available for stations and animals while preventing new
                // geometry which an admitted reader could not decode.
                let blocked = actor.pack.items.belt[p.player.slot].and_then(|s| match s.id {
                    id if !walls_supported
                        && rustcraft_voxel::Block::from_launch_id(id)
                            .is_some_and(rustcraft_voxel::Block::is_wall) =>
                    {
                        Some("Wall")
                    }
                    178 if !quarry_supported => Some("Blackstone button"),
                    206 if !quarry_supported => Some("Wooden button"),
                    _ => None,
                });
                if blocked.is_some()
                    && can_place
                    && (place || matches!(p.input.command, Some(Command::Use | Command::RepeatUse)))
                {
                    p.placement_warning = blocked;
                }
                let aim = Aim {
                    feet: p.player.feet,
                    direction: p.player.forward().to_array(),
                    slot: p.player.slot,
                    hit,
                    can_place: can_place && blocked.is_none(),
                };
                let cmd = p.input.command.take().or(place.then_some(Command::Use));
                let (mine, cmd) = if actor.item_set != rustcraft_survival::ItemSet::Current {
                    legacy::action(&layer.life, actor, &layer.world, &aim, mine, cmd)
                } else {
                    (mine, cmd)
                };
                let before_blasts = layer.life.blasts().len();
                let outcome = if p.logic_access {
                    layer
                        .life
                        .operator_action(&mut layer.world, actor, aim, mine, cmd, &p.player)
                } else {
                    layer
                        .life
                        .act_from(&mut layer.world, actor, aim, mine, cmd, Some(&p.player))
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
                if let Some(pos) = outcome.changed {
                    if outcome.field_action.is_none()
                        && matches!(cmd, Some(Command::Use | Command::RepeatUse))
                        && target.is_some_and(|t| t.destination == pos)
                        && !actor.interaction.sounded_use(layer.life.time)
                    {
                        let block = layer.world.get(pos[0], pos[1], pos[2]);
                        if block != rustcraft_voxel::Block::Air {
                            p.placement = Some((layer.life.time, block.state_id()));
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
                if let Some(feet) = outcome.teleport {
                    if matches!(cmd, Some(Command::Respawn)) {
                        p.player = Player::in_world(&layer.world);
                        p.relocate(feet);
                    } else {
                        p.player.relocate(feet);
                    }
                }
                if actor.vitals.health > 0
                    && let Some(travel) = outcome
                        .travel
                        .or_else(|| actor.journey.contact(&mut layer.world, p.player.feet))
                {
                    // A Nether crossing needs an available return gate. Keep
                    // the source session intact until all layers have stepped.
                    let gate = !travel.return_home && travel.dest != Dimension::End;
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
                if layer.life.blasts().len() > before_blasts {
                    for (&other, &feet) in ids.iter().zip(&positions) {
                        let peer = self.explorers.get_mut(&other).unwrap();
                        if other != id && peer.journey.dimension == dim {
                            layer
                                .life
                                .action_damage(&mut layer.world, peer, feet, before_blasts);
                        }
                    }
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
                let player = &mut self.online.get_mut(id).unwrap().player;
                if let Some(feet) = actor.take_wake_position() {
                    player.relocate(feet);
                }
                layer.life.validate_ride(actor);
                // A later player can seal a lid or remove another player's
                // station in this tick. Close that view before sending frames.
                layer
                    .life
                    .validate_station(&mut layer.world, actor, player.feet);
            }
            for [x, _, z] in layer.life.take_changes() {
                change(Change {
                    dimension: dim,
                    chunk: ChunkPos::at(x, z),
                });
                layer.revision += 1;
                layer.revisions.insert(ChunkPos::at(x, z), layer.revision);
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
        }
        // Finish every departure before installing any frogs. Opposing
        // travelers can use both ends of the same link on this tick.
        let mut arrivals = Vec::new();
        for (id, source, mut travel, gate, respawn) in transfers {
            // Check each transfer in turn. The previous player may just
            // have spent the last charge in this shared destination.
            self.explorers.get_mut(&id).unwrap().resolve_anchor(
                &mut travel,
                self.layers
                    .get_mut(&Dimension::Nether)
                    .map(|layer| &mut layer.world),
            );
            let frogs = if gate {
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
                old.life.take_gate_frogs(&mut old.world, actor, travel)
            } else {
                None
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
            if let Some(frogs) = frogs {
                arrivals.push((travel.dest, frogs, p.player.feet));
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
        for (dest, frogs, feet) in arrivals {
            self.layers
                .get_mut(&dest)
                .unwrap()
                .life
                .bring_gate_frogs(frogs, feet);
        }
    }
}
