//! Server and solo mining share progress, tool wear and drop rules.
use super::{Aim, Block, Cell, Explorer, Life, Outcome, Player, Stack, World, at, center};
use crate::{
    enchant::Enchantments,
    equipment::spend_tool_points,
    mining::{Digging, HarvestRoll, digging_with},
};

mod portal;

#[derive(Debug, Clone, Copy)]
pub(super) struct Mining {
    pub cell: Cell,
    owner: Cell,
    material: Block,
    slot: usize,
    // A pickup can add to the stack while the same hand keeps digging.
    tool: Option<(u16, u64)>,
    work: u32,
    fraction: u32,
}

struct Swing {
    rate: Digging,
    spells: Enchantments,
    step: u32,
    thousandths: u32,
    threshold: u32,
}

impl Explorer {
    pub(super) fn reset_mining(&mut self) {
        self.mining = None;
        self.progress = 0.;
    }

    /// Host ticks remaining before another held swing can advance.
    pub fn mining_delay(&self) -> u8 {
        self.break_delay
    }

    fn underwater_penalty(&self, world: &mut World, eye: super::Point) -> bool {
        let affinity = self.gear.armor[0].is_some_and(|s| {
            crate::equipment(s.id).armor_slot() == Some(0) && s.spells().level(6) != 0
        });
        !affinity && world.medium(eye).is_water()
    }

    fn digging_swing(
        &self,
        block: Block,
        held: Option<Stack>,
        underwater: bool,
        grounded: bool,
        fatigue: bool,
    ) -> Option<Swing> {
        let profile = crate::equipment(held.map_or(0, |s| s.id));
        let spells = held
            .filter(|_| profile.block_cost != 0)
            .map_or(Default::default(), Stack::active_spells);
        let rate = digging_with(block, profile, spells.level(32), underwater, grounded)?;
        // Fifths preserve partial swings across Haste changes. Keep thousandths
        // of those units so even slow tools make progress under fatigue.
        let haste = self
            .gear
            .active(crate::alchemy::Effect::Haste)
            .map_or(0, |n| u32::from(n.min(1)) + 1);
        let step = rate.per_tick * (5 + haste);
        let threshold = rate.threshold() * 5;
        let thousandths = step * if fatigue && threshold > 0 { 27 } else { 1000 };
        Some(Swing {
            rate,
            spells,
            step,
            thousandths,
            threshold,
        })
    }

    /// Visual work per tick for a previously validated ray. Only the host
    /// resolves paired cells, instant destruction and operator permissions.
    pub fn mining_increment(
        &self,
        world: &mut World,
        player: &Player,
        cell: Cell,
        grounded: bool,
        fatigue: bool,
    ) -> Option<f32> {
        let held = *self.pack.items.belt.get(player.slot)?;
        let face = world.loaded_block(cell)?;
        if self.mode == crate::progress::Mode::Creative
            || self.charging_spear(player.slot)
            || held.is_some_and(|s| !s.valid() || super::combat::spear::profile(s.id).is_some())
            || face.launch_id() == 4390
            || face.is_piston_head()
            || face.is_upper_door()
            || face.is_hall_fixture()
            || Block::is_logic_item(face.launch_id())
        {
            return None;
        }
        let swing = self.digging_swing(
            face.furnace_state(false),
            held,
            self.underwater_penalty(world, player.eye().to_array()),
            grounded,
            fatigue,
        )?;
        if swing.threshold == 0 || swing.thousandths / 1000 >= swing.threshold {
            return None;
        }
        Some(swing.thousandths as f32 / 1000. / swing.threshold as f32)
    }
}

impl crate::environment::Environment {
    pub(super) fn step_on_ore(&mut self, world: &mut World, time: u64, feet: super::Point) {
        let [x, y, z] = super::cell([feet[0], feet[1] - 0.06, feet[2]]);
        if (feet[1] - (y + 1) as f32).abs() <= 0.06
            && let Some(lit) = world.get(x, y, z).light_redstone_ore()
        {
            self.set(world, time, [x, y, z], lit);
        }
    }
}

impl Life {
    // An extended piston and an intact door have one owner, even when
    // the removed part is the head or upper half.
    fn removal_target(
        &self,
        world: &mut World,
        selected: Cell,
        face: Block,
    ) -> Option<(Cell, Block)> {
        if face.is_piston_head()
            && let Some(base) = self.machines.piston_owner(world, selected)
        {
            return Some((base, at(world, base)));
        }
        if face.is_upper_door() {
            let (below, expected) = face.door_partner(selected)?;
            return (at(world, below) == expected).then_some((below, expected));
        }
        Some((selected, face.furnace_state(false)))
    }

    fn remove_block(
        &mut self,
        world: &mut World,
        position: Cell,
        material: Block,
        replacement: Block,
        aim: Aim,
        harvest: (&mut Explorer, bool),
    ) -> bool {
        let replacement = if material.is_waterlogged() {
            Block::Water
        } else {
            replacement
        };
        // Removing a heart severs the link immediately. Capture only its live
        // protector and credit the miner after the block change succeeds.
        let protector = material.heart().and_then(|_| {
            self.entities
                .iter()
                .find(|e| {
                    e.health > 0
                        && matches!(e.body, super::Body::Creature(super::Creature::Creaking))
                        && self.brains.get(&e.id).and_then(|brain| brain.heart()) == Some(position)
                })
                .cloned()
        });
        let removed = if material.bee_home() {
            self.remove_home(world, position, material, harvest.0, harvest.1)
        } else {
            self.change(world, position, replacement)
        };
        if !removed {
            return false;
        }
        if let Some(e) = protector {
            harvest.0.defeated(world, &e);
            harvest.0.journal.kills = harvest.0.journal.kills.saturating_add(1);
        }
        self.finish_removal(world, position, material, Some((aim, harvest.0)));
        true
    }

    fn finish_removal(
        &mut self,
        world: &mut World,
        position: Cell,
        material: Block,
        player: Option<(Aim, &Explorer)>,
    ) {
        if material.launch_id() == 248
            && let Some((aim, actor)) = player
            && actor.pack.items.belt[aim.slot].is_some_and(|s| s.id == 359)
        {
            self.machines.shear_tripwire(position);
            // Shears send a distinct event before the break. A sensor
            // tuned to six can hear the cut despite filtering destruction.
            self.machines
                .vibrate_from(world, position, self.time, 6, Some(actor.owner));
        } else {
            let direction = player.map_or([0.; 3], |(aim, _)| aim.direction);
            self.machines.edit(world, position, direction, [0, -1, 0]);
        }
        self.torches.remove(&position);
        if !matches!(material.launch_id(), 35 | 171) {
            self.machines.vibrate_from(
                world,
                position,
                self.time,
                12,
                player.map(|(_, actor)| actor.owner),
            );
        }
        // A loaded or generated pair can be missing its machine registration.
        if let Some((other, expected)) = material.door_partner(position)
            && at(world, other) == expected
        {
            self.environment.set(world, self.time, other, Block::Air);
        }
    }

    pub(super) fn mine(
        &mut self,
        world: &mut World,
        actor: &mut Explorer,
        aim: Aim,
        player: Option<&rustcraft_voxel::player::Player>,
        held: Option<Stack>,
        out: &mut Outcome,
    ) {
        let Some((selected, _)) = aim.hit else {
            actor.reset_mining();
            return;
        };
        let tool_id = held.map_or(0, |stack| stack.id);
        // Progress follows the face under the cursor. Door removal still
        // starts at the lower half, where the hinge state lives.
        let face = at(world, selected);
        let Some((position, mined_block)) = self.removal_target(world, selected, face) else {
            actor.reset_mining();
            return;
        };
        let creative = actor.mode == crate::progress::Mode::Creative;
        if Block::is_logic_item(mined_block.launch_id()) && !actor.logic_access
            || mined_block.is_hall_fixture()
            || mined_block.launch_id() == 4390
                && !held.is_some_and(|s| s.id == 4390 && s.valid_for_transfer())
        {
            actor.reset_mining();
            return;
        }
        if creative {
            use crate::EquipmentKind::{Mace, Sword, Trident};
            actor.reset_mining();
            if matches!(crate::equipment(tool_id).kind, Sword | Mace | Trident) {
                return;
            }
            if mined_block != Block::Air
                && self.remove_block(
                    world,
                    position,
                    mined_block,
                    Block::Air,
                    aim,
                    (actor, false),
                )
            {
                out.changed = Some(position);
                out.mined = Some((position, mined_block));
                if mined_block == Block::Ice {
                    out.field_action = Some(super::FieldAction::BreakIce(position));
                }
                actor.break_delay = 5;
            }
            return;
        }
        let block = mined_block.launch_id();
        let grounded = player.is_none_or(|p| p.grounded());
        let eye = player.map_or([aim.feet[0], aim.feet[1] + 1.62, aim.feet[2]], |p| {
            p.eye().to_array()
        });
        let Some(Swing {
            rate,
            spells,
            step,
            thousandths,
            threshold,
        }) = actor.digging_swing(
            mined_block,
            held,
            actor.underwater_penalty(world, eye),
            grounded,
            self.mining_fatigue(actor.owner) > 0,
        )
        else {
            actor.reset_mining();
            return;
        };
        let material = if face.is_piston_head() {
            mined_block
        } else {
            face
        };
        let start = Mining {
            cell: selected,
            owner: position,
            material,
            slot: aim.slot,
            tool: held.map(|stack| (stack.id, stack.meta)),
            work: 0,
            fraction: 0,
        };
        let mining = actor.mining.get_or_insert(start);
        if mining.cell != selected
            || mining.owner != position
            || (mining.material != material
                && mining.material.mining_state() != material.mining_state())
            || mining.slot != aim.slot
            || mining.tool != start.tool
        {
            *mining = start;
        }
        let scaled = thousandths + mining.fraction;
        mining.fraction = scaled % 1000;
        mining.work += scaled / 1000;
        if mining.work < threshold {
            actor.progress = mining.work as f32 / threshold as f32;
            if let Some(lit) = mined_block.light_redstone_ore() {
                self.environment.set(world, self.time, position, lit);
            }
            return;
        }
        let instant = mining.work == step;
        let starting_material = mining.material.furnace_state(false).launch_id();
        actor.reset_mining();
        let age = self.environment.crop_age(position, mined_block);
        let packed = mined_block.is_shulker_box() && self.shulker_filled(position);
        let replacement = if let Some((count @ 2..=4, stage)) = mined_block.turtle_eggs() {
            Block::turtle_egg(count - 1, stage)
        } else if (mined_block == Block::Ice || mined_block.frosted_age().is_some())
            && spells.level(33) == 0
            && !world.generator().is_nether()
            && {
                let [x, y, z] = position;
                let below = world.get(x, y - 1, z);
                below.is_solid() || below.is_fluid()
            }
        {
            Block::Water
        } else {
            Block::Air
        };
        let pot = self.pot_at(world, position, mined_block);
        let portable = rate
            .drop
            .map(|s| self.furnishings.mounted(world, position, s));
        if !self.remove_block(
            world,
            position,
            mined_block,
            replacement,
            aim,
            (actor, spells.level(33) > 0),
        ) {
            return;
        }
        if mined_block == Block::UnstableTnt {
            self.machines.prime_removed_tnt(world, position, self.time);
        }
        if super::interactions::guarded_storage(block)
            || matches!(
                mined_block,
                Block::GoldBlock
                    | Block::RawGoldBlock
                    | Block::GildedBlackstone
                    | Block::GoldOre
                    | Block::NetherGoldOre
                    | Block::DeepslateGoldOre
            )
        {
            self.anger_piglins(world, actor, aim.feet, player, false);
        }
        if mined_block == Block::Ice {
            out.field_action = Some(super::FieldAction::BreakIce(position));
        }
        // The action decrements before checking. Only a multi-tick break
        // leaves five intervening ticks on a continuous hold.
        actor.break_delay = if instant { 0 } else { 6 };
        let count = actor.journal.mined.entry(starting_material).or_default();
        *count = count.saturating_add(1);
        let silk = spells.level(33) > 0;
        if !silk && mined_block.infested_host().is_some() {
            self.release_silverfish(position);
        }
        let roll = HarvestRoll::new(world.seed(), self.time, position);
        if let Some(stack) = crate::mining::extra_drop(mined_block, age, roll) {
            self.drop_stack(center(position), stack);
        }
        if mined_block.is_leaves() && tool_id != 359 && !silk {
            for stack in crate::environment::harvest_leaves(
                world.seed(),
                self.time,
                position,
                mined_block,
                spells.level(35),
            ) {
                self.drop_stack(center(position), stack);
            }
        }
        out.changed = Some(position);
        out.mined = Some((position, mined_block));
        if rate.harvestable && !packed && !mined_block.bee_home() {
            if let Some(stack) = roll.product(mined_block, age, spells, portable) {
                if let Some(pot) = pot {
                    self.drop_pot(position, pot, stack.id == 336);
                } else {
                    self.drop_stack(center(position), stack);
                }
            }
            self.encounter.drop_experience(
                roll.experience(mined_block, silk),
                center(position),
                self.time,
            );
        }
        if rate.wear > 0 {
            spend_tool_points(&mut actor.pack.items.belt[aim.slot], rate.wear, self.time);
        }
        actor.vitals.exhaust(0.005);
    }

    /// Non-player destruction uses the block's ordinary loot without a
    /// mining tool check. Callers handle container contents and paired cells.
    pub(super) fn collect_block_drops(
        &self,
        seed: u64,
        p: Cell,
        block: Block,
        mut add: impl FnMut(Stack),
    ) {
        if block.is_leaves() {
            for stack in crate::environment::leaf_drops(seed, self.time, p, block) {
                add(stack);
            }
            return;
        }
        let age = self.environment.crop_age(p, block);
        let roll = HarvestRoll::new(seed, self.time, p);
        if let Some(stack) = crate::mining::extra_drop(block, age, roll) {
            add(stack);
        }
        let base = crate::mining::blast_drop(block);
        if let Some(stack) = roll.product(block, age, Default::default(), base) {
            add(stack);
        }
    }

    /// A piston breaks fragile materials at the source, but loose stacks
    /// emerge in front of it. Never edit a second device at the drop site.
    pub(super) fn displaced_harvest(&mut self, w: &mut World, p: Cell, block: Block, d: Cell) {
        let age = self.environment.crop_age(p, block);
        self.environment.piston_displaced(w, self.time, p, block);
        if let Some((other, expected)) = block.meadow_partner(p)
            && at(w, other) == expected
        {
            self.environment.set(w, self.time, other, Block::Air);
        }
        self.torches.remove(&p);
        if block.is_fluid() || block.chorus_age().is_some() {
            return;
        }
        let dest = rustcraft_voxel::machines::Machines::drop_outlet(w, p, d).unwrap_or(p);
        if let Some(pot) = self.pot_item(p, block) {
            self.reconcile_cell(w, p);
            self.drop_pot(dest, pot, block.pot_cracked());
            return;
        }
        if block.is_shulker_box() {
            let filled = self.shulker_filled(p);
            self.detach_shulker(p, Block::Air, dest);
            self.reconcile_station(p, Block::Air);
            if !filled {
                self.drop_stack(center(dest), Stack::one(block.launch_id()));
            }
            return;
        }
        if block.is_leaves() {
            for stack in crate::environment::leaf_drops(w.seed(), self.time, p, block) {
                self.drop_stack(center(dest), stack);
            }
            return;
        }
        let roll = HarvestRoll::new(w.seed(), self.time, p);
        if let Some(stack) = crate::mining::extra_drop(block, age, roll) {
            self.drop_stack(center(dest), stack);
        }
        let base = match block.launch_id() {
            // Displacement recovers these even when a bare hand cannot.
            30 => Some(Stack::one(287)),
            70 => Some(Stack::one(70)),
            _ => crate::mining::harvest_state(block, 0, false, true).and_then(|h| h.drop),
        };
        if let Some(stack) = roll.product(block, age, Default::default(), base) {
            let stack = self.furnishings.unmount(p, stack);
            self.drop_stack(center(dest), stack);
            if block == Block::Cactus {
                self.pickups.deflect_cactus(w, self.next_id, dest);
            }
        }
    }
}
