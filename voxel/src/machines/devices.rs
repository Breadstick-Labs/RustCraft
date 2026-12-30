use super::*;
#[path = "slime.rs"]
mod slime;

impl Machines {
    /// Update an existing switch after a property edit. Rebuilding the node
    /// would lose a button's release deadline or an unsampled player input.
    pub fn edit_control(&mut self, w: &World, p: Cell, old: Block, time: u64) {
        let Some(b) = w.loaded_block(p).filter(|b| b.control_turn().is_some()) else {
            return;
        };
        let support = b.support().unwrap();
        if self.nodes.get(&p).is_some_and(|node| node.id != tag(b)) {
            self.remove_node(p);
        }
        let fresh = !self.nodes.contains_key(&p);
        let node = self.nodes.entry(p).or_insert_with(|| Node::new(b));
        let previous = std::mem::replace(&mut node.attachment, support);
        if fresh || old.control_powered() != b.control_powered() {
            node.manual = b.control_powered();
            node.signal = 15 * u8::from(node.manual);
            let old_release = node.pending.take();
            let release =
                (node.id == 77 && node.manual).then(|| time.saturating_add(b.button_ticks()));
            node.pending = release.map(|due| (due, 0));
            if let Some((due, _)) = old_release {
                self.cancel_deadline(p, due);
            }
            if let Some(due) = release {
                self.due.entry(due).or_default().insert(p);
            }
        }
        if previous != support {
            self.wake(offset(p, previous, 1));
        }
        self.register_generated_loads(w, p);
        self.wake(p);
    }

    /// The survival layer confirms that a recipe actually matched. Keep the
    /// six-tick display separate from the four-tick redstone deadline.
    pub fn automation_feedback(&mut self, w: &mut World, p: Cell, time: u64, success: bool) {
        let b = read(w, p);
        let Some(pose) = b.automation() else { return };
        self.emit(
            time,
            p,
            if success {
                DeviceSound::Dispense
            } else {
                DeviceSound::Empty
            },
        );
        if b.launch_id() == 4378
            && success
            && let Some(node) = self.nodes.get_mut(&p)
        {
            let due = time.saturating_add(6);
            let pending = node.pending;
            if let Some(old) = node.crafting_until.replace(due)
                && pending.is_none_or(|(d, _)| d != old)
            {
                self.cancel_deadline(p, old);
            }
            self.due.entry(due).or_default().insert(p);
            self.write(
                w,
                p,
                b.automation_pose(pose.front, pose.top, pose.triggered, true),
            );
        }
    }

    /// Only switches need a circuit node. A long track or parallel line
    /// does not become a row of redstone receivers.
    pub(super) fn lay_rail(&mut self, w: &mut World, p: Cell, b: Block) {
        use crate::vehicles::RailPath;
        for (q, new) in RailPath::join(w, p, b) {
            self.write(w, q, new);
            self.wake(q);
        }
        for q in std::iter::once(p).chain(
            NEIGHBORS
                .into_iter()
                .filter(|d| d[1] == 0)
                .map(|d| offset(p, d, 1)),
        ) {
            let block = read(w, q);
            if block.launch_id() != 66 || block.rail_shape().is_none() {
                continue;
            }
            let path = RailPath::at(q, block, |r| read(w, r));
            if path.switch(block, false).is_some() {
                self.nodes.entry(q).or_insert_with(|| Node::new(block));
                self.receivers.insert(q);
            }
        }
    }

    pub(super) fn transition(&mut self, w: &mut World, p: Cell, id: u16, on: bool, time: u64) {
        let toggle = |high, low| if on { high } else { low };
        let b = match id {
            4288 => {
                let (turn, mount, powered) = read(w, p).bell_state().unwrap();
                if on && !powered {
                    self.effects.push(Effect::Ring { at: p });
                }
                Block::bell(turn, mount, on)
            }
            4290 => {
                let (turn, book, _) = read(w, p).lectern_state().unwrap();
                Block::lectern(turn, book, on)
            }
            4320..=4326 => {
                let block = read(w, p);
                let head = block.head().unwrap();
                block.head_pose(head.rotation, head.wall, on).unwrap()
            }
            4163 => {
                let mut bulb = read(w, p).copper_bulb().unwrap();
                if on && !bulb.powered {
                    bulb.lit = !bulb.lit;
                    self.emit(time, p, DeviceSound::CopperBulb(bulb.lit));
                }
                bulb.powered = on;
                bulb.block().unwrap()
            }
            221 => read(w, p).rod_power(on),
            55 => Block::wire_state(read(w, p).is_wire_dot(), on),
            123 => Block::tideglass(self.signal(p)),
            69 | 77 => read(w, p).button_power(on),
            70 if read(w, p).launch_id() == 179 => toggle(
                Block::DownPolishedBlackstonePressurePlate,
                Block::PolishedBlackstonePressurePlate,
            ),
            70 => toggle(Block::DownStonePlate, Block::StonePlate),
            72 => read(w, p).plate_power(self.signal(p)),
            27 | 28 | 211 => read(w, p).rail_power(on),
            76 => {
                let torch = toggle(Block::RedstoneTorch, Block::UnlitRedstoneTorch);
                read(w, p)
                    .support()
                    .and_then(|face| torch.attached(face))
                    .unwrap_or(torch)
            }
            4277 => toggle(Block::LitRedstoneLamp, Block::RedstoneLamp),
            // A power edge must not convert a saved undirected repeater.
            93 => read(w, p)
                .repeater_output_face()
                .map_or(toggle(Block::PoweredRepeater, Block::Repeater), |output| {
                    Block::repeater(output, on)
                }),
            64 | 71 | 96 | 107 | 228 | 229 | 4275 => {
                self.door(w, p, on, true, time);
                return;
            }
            25 if on => {
                self.effects.push(Effect::Note {
                    at: p,
                    pitch: self.note_pitch(p),
                });
                return;
            }
            46 if on => {
                self.prime(w, p, time);
                return;
            }
            23 if on => {
                let n = self.nodes.get_mut(&p).unwrap();
                if let Some(slot) = n.magazine.first_mut() {
                    self.effects.push(Effect::Dispense {
                        at: offset(p, n.facing, 1),
                        item: slot.0,
                        meta: slot.1,
                        direction: n.facing,
                    });
                    if slot.0 == SPAWN_EGG && n.facing != [0; 3] {
                        // Only the host can check difficulty and room for a body.
                        n.egg_ready = true;
                    } else {
                        slot.2 -= 1;
                        if slot.2 == 0 {
                            n.magazine.remove(0);
                        }
                    }
                    self.emit(time, p, DeviceSound::Dispense);
                } else {
                    self.emit(time, p, DeviceSound::Empty);
                }
                return;
            }
            _ => return,
        };
        let click = match id {
            69 => Some(DeviceSound::Lever(on)),
            70 => Some(DeviceSound::StonePlate(on)),
            72 if (read(w, p).plate_signal().unwrap_or(0) > 0) != on => {
                Some(DeviceSound::plate(b, on))
            }
            77 => Some(DeviceSound::button(b, on)),
            _ => None,
        };
        if let Some(sound) = click
            && read(w, p) != b
        {
            self.emit(time, p, sound);
            self.vibrate(
                w,
                p,
                time,
                if on { 10 } else { 9 },
                id == 69 || (id == 77 && on),
            );
        }
        self.write(w, p, b);
    }

    pub(super) fn door(
        &mut self,
        w: &mut World,
        p: Cell,
        open: bool,
        from_signal: bool,
        time: u64,
    ) {
        let base = read(w, p);
        let pair = base.door_partner(p);
        if base.is_upper_door() || pair.is_some_and(|(top, expected)| read(w, top) != expected) {
            return;
        }
        let swung = if base.launch_id() == 4275 {
            Block::iron_hatch(
                base.rotation(),
                base.is_upper_hatch(),
                open,
                open,
                base.is_waterlogged(),
            )
        } else {
            base.door_state(false, open)
        };
        // A player or wind may swing a powered leaf shut. A power-only
        // transition still updates both cells, without another hinge sound.
        let next = if from_signal && let Some(mut pose) = swung.copper_fixture() {
            pose.powered = open;
            pose.block().unwrap()
        } else {
            swung
        };
        if swung != base && (base.launch_id() != 4275 || base.is_open_trapdoor() != open) {
            self.vibrate(w, p, time, if open { 10 } else { 9 }, !from_signal);
            let sound = DeviceSound::fixture(base, open);
            self.emit(time, p, sound);
        }
        self.write(w, p, next);
        if let Some((top, expected)) = next.door_partner(p) {
            self.write(w, top, expected);
            if let Some(n) = self.nodes.get_mut(&p) {
                n.door_top = Some(expected.state_id());
            }
        }
    }

    fn displaced(b: Block) -> bool {
        b.is_fluid()
            || b.is_fire()
            || matches!(b.launch_id(), 4288 | 4390 | 4391)
            || b.is_shulker_box()
            || b.is_straw_bed()
            || b.is_meadow()
            || b.spike_profile().is_some()
            || b.scaffolding().is_some()
            || matches!(b.launch_id(), 4235..=4239 | 4253..=4255 | 4367..=4371 | 4374 | 4376 | 4385 | 4387)
            || b.is_aquatic_plant()
            || matches!(b.launch_id(), 4301 | 4302 | 4304 | 4305 | 4306 | 4308)
            || b.copper_statue().is_some()
            || b.is_head()
            || b.launch_id() == 4328
            || b.launch_id() == 4334
            || b.brush_host().is_some()
            || b.lantern_hanging().is_some()
            || b.candle().is_some()
            || matches!(b.launch_id(), 215 | 217) && b.variant() < 5
            || matches!(b.circuit_id(),
                6 | 18 | 30..=32 | 37..=40 | 50 | 55 | 59 | 64 | 65 | 69..=72
                | 75..=78 | 81 | 83 | 86 | 91..=94 | 4284 | 103..=106 | 111 | 115 | 122 | 124 | 158 | 180 | 228 | 186..=201 | 203 | 247..=250 | 4256 | 4273 | 4274)
    }

    fn movable(&self, p: Cell, b: Block) -> bool {
        !Self::displaced(b)
            && !self
                .nodes
                .get(&p)
                .is_some_and(|v| matches!(v.id, 29 | 33) && v.signal != 0)
            && b.launch_id() != 4389
            && !b.is_hall_fixture()
            && !Block::is_logic_item(b.launch_id())
            && !b.sculk_listener()
            && !b.is_chest()
            && !b.is_furnace()
            && !b.is_campfire()
            && !b.is_barrel()
            && !b.is_banner()
            && !matches!(
                b.launch_id(),
                23 | 26 | 34 | 52 | 61
                    ..=63 | 68 | 90 | 117 | 120 | 210 | 212 | 213 | 236 | 237 | 4248 | 4285 | 4290 | 4296..=4299 | 4307 | 4318 | 4319 | 4327 | 4354..=4366 | 4377 | 4378 | 4380..=4384
            )
            && !matches!(
                b,
                Block::Obsidian
                    | Block::CryingObsidian
                    | Block::ReinforcedDeepslate
                    | Block::Bedrock
                    | Block::NoteBlock
                    | Block::Jukebox
                    | Block::EnchantingTable
                    | Block::EndPortal
                    | Block::MovingPiston
            )
    }

    // Reserve space only for possible piston harvests. Chance drops such
    // as leaves still need an exit. Shears and Silk Touch are unavailable.
    fn needs_outlet(block: Block) -> bool {
        use crate::GardenDrop;
        use Block::*;
        if let Some(material) = block.garden() {
            return match material.drop {
                GardenDrop::Clip | GardenDrop::ClipOrSilk => block.is_leaves(),
                GardenDrop::Berries => block.berries(),
                _ => block.moss_fringe_mask() == 0,
            };
        }
        match Block::from_launch_id(block.launch_id()).unwrap_or(block) {
            Sapling => !matches!(block.hanging_propagule(), Some(0..=3)),
            Cake => block.cake_candle().is_some(),
            SweetBerryBush => matches!(block.sweet_berry_age(), Some(2..=3)),
            SnowLayer | Vines | BuddingAmethyst | LargeAmethystBud | MediumAmethystBud
            | SmallAmethystBud | GlowLichen | Seagrass | TallSeagrass | ChorusFlower
            | SculkVein | Frogspawn | TurtleEgg | BrittleIce | Light | StructureVoid => false,
            _ => {
                block != NetherSprouts
                    && !block.is_fluid()
                    && !block.is_fire()
                    && !block.dry_grass()
                    && block.coral().is_none()
                    && block.brush_host().is_none()
            }
        }
    }

    pub(super) fn displaced_partner(p: Cell, block: Block) -> Option<(Cell, Block)> {
        block
            .door_partner(p)
            .or_else(|| block.bed_partner(p))
            .or_else(|| block.meadow_partner(p))
    }

    pub(super) fn release_pair(&mut self, w: &mut World, p: Cell, block: Block) {
        if let Some((other, expected)) = Self::displaced_partner(p, block)
            && w.contains_y(other[1])
            && read(w, other) == expected
        {
            self.remove_node(other);
            self.write(w, other, Block::Air);
            self.wake(other);
        }
    }

    fn displace_part(&mut self, w: &mut World, at: Cell, block: Block, direction: Cell) {
        self.release_pair(w, at, block);
        self.remove_node(at);
        if Self::needs_outlet(block) {
            self.pending_drops.insert((at, direction));
        }
        self.effects.push(Effect::PistonDisplaced {
            at,
            site_pot: block.launch_id() == 4328 && w.edited_block(at).is_none(),
            block,
            direction,
        });
    }

    fn shift(&mut self, w: &mut World, from: Cell, to: Cell, time: u64) {
        let b = read(w, from);
        // A piston head or another block can fill the gap in the same
        // stroke. Release attachments while the old face is identifiable.
        if b.is_solid() {
            let mut beside_sign = false;
            for d in NEIGHBORS {
                let at = offset(from, d, 1);
                if at == to {
                    // A fragile part in the path has already been displaced.
                    continue;
                }
                let block = read(w, at);
                beside_sign |= block.is_sign();
                // The anchor and a dead fan can both move, or a second
                // support can refill this cell. Check after the whole stroke.
                if let Some(coral) = block.coral() {
                    if coral
                        .support()
                        .is_some_and(|face| offset(at, face, 1) == from)
                    {
                        self.effects.push(Effect::RecheckCoral(at));
                    }
                    continue;
                }
                let face = block.support().or_else(|| self.control_face(at, block));
                if face.is_some_and(|face| offset(at, face, 1) == from) {
                    let banner = w.site_banner(at);
                    self.release_pair(w, at, block);
                    self.write(
                        w,
                        at,
                        if block.is_waterlogged() {
                            Block::Water
                        } else {
                            Block::Air
                        },
                    );
                    self.edit(w, at, [0.; 3], [0, -1, 0]);
                    self.effects.push(Effect::Unmounted { at, block, banner });
                }
            }
            if beside_sign {
                self.effects.push(Effect::SignSupportMoved { at: from });
            }
        }
        // A piston moves the solid without the trapped water. The gap
        // can fill during this same stroke, so announce the lost supply.
        if b.is_waterlogged() {
            self.effects.push(Effect::PistonDisplaced {
                at: from,
                site_pot: false,
                block: Block::Water,
                direction: std::array::from_fn(|i| to[i] - from[i]),
            });
        }
        self.write(w, to, b.with_waterlogged(false));
        if b.mushroom_pores().is_some() {
            // Recheck the new contacts only after the whole stroke finishes.
            self.lost_supports.insert(to);
        }
        self.write(w, from, Block::Air);
        self.remove_node(to);
        if let Some(eyes) = b.observer_face() {
            self.remove_node(from);
            let resting = Block::observer(eyes, false);
            self.write(w, to, resting);
            let mut node = Node::new(resting);
            node.watched = Some(self.watched_state(w, offset(to, eyes, 1)));
            self.nodes.insert(to, node);
            if b.sensor_power() == 0 {
                self.arm(to, time + 2, 15);
            }
        } else if let Some(mut node) = self.nodes.remove(&from) {
            node.detector_rise = None;
            if let Some((t, _)) = node.pending {
                self.cancel_deadline(from, t);
                self.due.entry(t).or_default().insert(to);
            }
            self.nodes.insert(to, node);
        }
        self.wake(from);
        self.wake(to);
    }

    fn remember_sticky_push(&mut self, w: &mut World, base: Cell, time: u64) {
        let node = self.nodes.get_mut(&base).unwrap();
        if node.id == 29 {
            let moved = read(w, offset(base, node.facing, 2));
            node.pushed = Some(Box::new(StickyPush {
                tick: time,
                state: moved.mining_state().state_id(),
            }));
        }
    }

    pub(super) fn piston(
        &mut self,
        w: &mut World,
        p: Cell,
        on: bool,
        time: u64,
        push: &mut push::Contact<'_>,
    ) -> bool {
        let d = self.nodes[&p].facing;
        let head = offset(p, d, 1);
        // An empty or blocked extension owns no payload. Only a successful
        // move below can start a new settling interval.
        let pushed = self.nodes.get_mut(&p).unwrap().pushed.take();
        if on {
            let mut n = 0;
            let displaced = loop {
                let q = offset(head, d, n);
                if !w.contains_y(q[1]) {
                    return false;
                }
                let block = read(w, q);
                if block == Block::Air || Self::displaced(block) {
                    break (block != Block::Air).then_some((q, block));
                }
                if matches!(block, Block::SlimeBlock | Block::HoneyBlock) {
                    if !self.move_assembly(w, p, true, time, push) {
                        return false;
                    }
                    self.remember_sticky_push(w, p, time);
                    self.write(w, head, Block::piston_head(d));
                    self.vibrate(w, p, time, 10, false);
                    self.emit(time, p, DeviceSound::Piston(true));
                    self.wake(head);
                    return true;
                }
                if n == 12 || !self.movable(q, block) {
                    return false;
                }
                n += 1;
            };
            let stroke = Stroke::extension(head, d, n);
            let sealed = displaced
                .is_some_and(|(at, block)| Self::needs_outlet(block) && !stroke.has_outlet(w, at));
            if sealed || !self.push_stroke(w, stroke, push) {
                // Actors may walk away or a distant outlet may clear without
                // notifying the base. Retry next tick, including across a save.
                self.due
                    .entry(time.saturating_add(1))
                    .or_default()
                    .insert(p);
                return false;
            }
            if let Some((at, block)) = displaced {
                self.displace_part(w, at, block, d);
            }
            for i in (0..n).rev() {
                let from = offset(head, d, i);
                self.shift(w, from, offset(from, d, 1), time);
            }
            if n > 0 {
                self.remember_sticky_push(w, p, time);
            }
            self.write(w, head, Block::piston_head(d));
            self.vibrate(w, p, time, 10, false);
            self.emit(time, p, DeviceSound::Piston(true));
        } else if read(w, head).fits_piston(d) {
            self.write(w, head, Block::Air);
            self.vibrate(w, p, time, 9, false);
            self.emit(time, p, DeviceSound::Piston(false));
            if self.nodes[&p].id == 29 {
                let from = offset(head, d, 1);
                // Glazed terracotta can be pushed, but its smooth surface
                // never sticks to the retracting head.
                let block = read(w, from);
                // Block events run before motion lands. For two ticks
                // after the push a falling edge leaves the payload in
                // front. A later edge can pull it back normally.
                let settling = pushed.is_some_and(|m| {
                    time.wrapping_sub(m.tick) <= 2 && m.state == block.mining_state().state_id()
                });
                if !settling && block.launch_id() != 235 && self.movable(from, block) {
                    if matches!(block, Block::SlimeBlock | Block::HoneyBlock) {
                        // A blocked pull leaves the assembly in place. The
                        // piston itself can always retract its head.
                        self.move_assembly(w, p, false, time, push);
                    } else if block.launch_id() == 171 && d == [0, 1, 0] {
                        // A downward pull releases the carpet as an item.
                        self.write(w, from, Block::Air);
                        self.effects.push(Effect::Unmounted {
                            at: from,
                            block,
                            banner: None,
                        });
                    } else if self.push_stroke(w, Stroke::pull(head, d), push) {
                        self.shift(w, from, head, time);
                    }
                }
            }
        }
        self.wake(head);
        true
    }
    pub fn prime(&mut self, w: &mut World, p: Cell, time: u64) -> bool {
        self.prime_from(w, p, time, None)
    }

    pub fn prime_from(&mut self, w: &mut World, p: Cell, time: u64, player: Option<u64>) -> bool {
        if !read(w, p).is_tnt() {
            return false;
        }
        self.write(w, p, Block::Air);
        self.arm_tnt(w, p, time, player);
        true
    }

    /// Begin a normal fuse after the caller has removed the block. Mining
    /// must first run its own edit and support cleanup for unstable TNT.
    pub fn prime_removed_tnt(&mut self, w: &mut World, p: Cell, time: u64) {
        self.arm_tnt(w, p, time, None);
    }

    fn arm_tnt(&mut self, w: &mut World, p: Cell, time: u64, player: Option<u64>) {
        self.remove_node(p);
        self.vibrate(w, p, time, 10, false);
        self.start_fuse(p, time, player);
        self.wake(p);
    }

    /// A dispensed charge is an entity. A circuit or container already
    /// occupying the outlet must retain its node until the explosion.
    pub fn dispense_tnt(&mut self, w: &mut World, p: Cell, time: u64) {
        self.start_fuse(p, time, None);
        self.vibrate(w, p, time, 14, false);
    }

    fn start_fuse(&mut self, p: Cell, time: u64, player: Option<u64>) {
        self.fuses
            .entry(time.saturating_add(80))
            .or_default()
            .push_back(Fuse::new(p, player));
    }

    /// A first tame can bind a solo player to a permanent ID mid-fuse.
    pub fn assign_solo_fuses(&mut self, owner: u64) {
        for fuse in self.fuses.values_mut().flatten() {
            if let Fuse::Lit {
                player: player @ 0, ..
            } = fuse
            {
                *player = owner;
            }
        }
    }
}

#[test]
fn passage_blocks_resist_pistons() {
    let machines = Machines::default();
    for &b in Block::ALL
        .iter()
        .filter(|b| matches!(b.launch_id(), 120 | 4382..=4384))
    {
        assert!(!machines.movable([0; 3], b));
    }
}
