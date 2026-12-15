//! Server and solo mining share progress, tool wear and drop rules.
use super::{Aim, Block, Cell, Creature, Explorer, Life, Outcome, Stack, World, at, center};
use crate::{contact_wear, enchant::Enchantments, mining::digging, wear_tool};

#[derive(Debug, Clone, Copy)]
pub(super) struct Mining {
    pub cell: Cell,
    material: Block,
    slot: usize,
    tool: Option<Stack>,
    work: u32,
}

impl Explorer {
    pub(super) fn reset_mining(&mut self) {
        self.mining = None;
        self.progress = 0.;
    }
}

impl Life {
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
        let position = if at(world, selected).is_upper_door() {
            [selected[0], selected[1] - 1, selected[2]]
        } else {
            selected
        };
        let creative = actor.mode == crate::progress::Mode::Creative;
        let mined_block = at(world, position).furnace_state(false);
        if mined_block.is_hall_fixture() {
            actor.reset_mining();
            return;
        }
        if creative {
            actor.reset_mining();
            if mined_block != Block::Air && self.change(world, position, Block::Air) {
                self.machines
                    .edit(world, position, aim.direction, [0, -1, 0]);
                self.torches.remove(&position);
                out.changed = Some(position);
                actor.break_delay = 5;
            }
            return;
        }
        let block = mined_block.launch_id();
        let grounded = player.is_none_or(|p| p.grounded());
        let eye = player.map_or([aim.feet[0], aim.feet[1] + 1.62, aim.feet[2]], |p| {
            p.eye().to_array()
        });
        let underwater = world.medium(eye).is_water() && actor.gear.armor_enchantment(6) == 0;
        let spells = held.map_or(Default::default(), Stack::spells);
        let Some(rate) = digging(block, tool_id, spells.level(32), underwater, grounded) else {
            actor.reset_mining();
            return;
        };
        let start = Mining {
            cell: selected,
            material: mined_block,
            slot: aim.slot,
            tool: held,
            work: 0,
        };
        let mining = actor.mining.get_or_insert(start);
        if mining.cell != selected
            || mining.material != mined_block
            || mining.slot != aim.slot
            || mining.tool != held
        {
            *mining = start;
        }
        mining.work += rate.per_tick;
        if mining.work < rate.required {
            actor.progress = mining.work as f32 / rate.required as f32;
            return;
        }
        actor.reset_mining();
        let mature = self.environment.mature(position, mined_block);
        let replacement = if mined_block == Block::Ice
            && spells.level(33) == 0
            && world.generator() != rustcraft_voxel::Generator::Nether
            && {
                let [x, y, z] = position;
                let below = world.get(x, y - 1, z);
                below.is_solid() || below.is_fluid()
            } {
            Block::Water
        } else {
            Block::Air
        };
        if !self.change(world, position, replacement) {
            return;
        }
        // Five intervening ticks before a held click can damage the next
        // block on tick six. A fresh press is always responsive.
        actor.break_delay = 6;
        *actor.journal.mined.entry(block).or_default() += 1;
        if block == 97 {
            self.spawn_creature(center(position), Creature::Silverfish);
        }
        if block == 59 && mature {
            self.drop_stack(center(position), Stack::one(296));
        }
        if block == 18 && tool_id != 359 && spells.level(33) == 0 {
            for stack in
                crate::environment::leaf_drops(world.seed(), self.time, position, mined_block)
            {
                self.drop_stack(center(position), stack);
            }
        }
        out.changed = Some(position);
        self.machines
            .edit(world, position, aim.direction, [0, -1, 0]);
        self.torches.remove(&position);
        if block == 117
            && let Some(index) = self.brewing.iter().position(|(q, _)| *q == position)
        {
            let stand = self.brewing.swap_remove(index).1;
            for stack in stand
                .bottles
                .into_iter()
                .chain([stand.ingredient])
                .flatten()
            {
                self.drop_stack(center(position), stack);
            }
        }
        if rate.harvestable
            && let Some(stack) = self.mined_drop(
                world.seed(),
                position,
                mined_block,
                mature,
                spells,
                rate.drop,
            )
        {
            self.drop_stack(center(position), stack);
        }
        let wear = contact_wear(tool_id, true);
        if wear > 0
            && rate.required > 0
            && (tool_id != 359 || matches!(block, 18 | 30 | 31 | 35 | 106))
            && crate::environment::mix(self.time).is_multiple_of(1 + u64::from(spells.level(34)))
        {
            wear_tool(&mut actor.pack.items.belt[aim.slot], wear);
        }
        actor.vitals.exhaust(0.025);
    }

    /// A piston breaks fragile materials at the source, but loose stacks
    /// emerge in front of it. Never edit a second device at the drop site.
    pub(super) fn displaced_harvest(&mut self, w: &mut World, p: Cell, block: Block, d: Cell) {
        let mature = self.environment.mature(p, block);
        self.environment.piston_displaced(w, self.time, p, block);
        self.torches.remove(&p);
        if block.is_fluid() {
            return;
        }
        let outlet = std::array::from_fn(|i| p[i] + d[i]);
        let dest = if at(w, outlet).is_solid() { p } else { outlet };
        if block.launch_id() == 18 {
            for stack in crate::environment::leaf_drops(w.seed(), self.time, p, block) {
                self.drop_stack(center(dest), stack);
            }
            return;
        }
        if block == Block::Wheat {
            self.drop_stack(center(dest), Stack::one(296));
        }
        let base = match block.launch_id() {
            // Displacement recovers these even when a bare hand cannot.
            30 => Some(Stack::one(287)),
            70 => Some(Stack::one(70)),
            id => crate::mining::harvest(id, 0, false, true).and_then(|h| h.drop),
        };
        if let Some(stack) = self.mined_drop(w.seed(), p, block, mature, Default::default(), base) {
            self.drop_stack(center(dest), stack);
            if block == Block::Cactus {
                self.pickups.deflect_cactus(w, self.next_id, dest);
            }
        }
    }

    fn mined_drop(
        &self,
        seed: u64,
        position: Cell,
        mined_block: Block,
        mature: bool,
        spells: Enchantments,
        base: Option<Stack>,
    ) -> Option<Stack> {
        let block = mined_block.launch_id();
        let silk = spells.level(33) > 0;
        if silk
            && matches!(
                block,
                1 | 2 | 16 | 18 | 20 | 21 | 47 | 56 | 73 | 74 | 79 | 80 | 82 | 89 | 102 | 103 | 110
            )
        {
            // Return the portable form, including leaf species but never
            // the temporary glow of an active ore.
            return crate::placement::pick(mined_block);
        }

        let mut stack = base?;
        if stack.id == block || (block == 43 && stack.id == 44) {
            stack.meta = u64::from(mined_block.variant());
        }
        // Tie the yield to this edit. Other miners and saving mid-swing
        // must not change which roll this player receives.
        let fortune = u64::from(spells.level(35).min(3));
        let roll = crate::environment::mix(
            seed ^ self.time
                ^ (position[0] as u64).rotate_left(21)
                ^ (position[1] as u64).rotate_left(42)
                ^ position[2] as u64,
        );
        let bonus = crate::environment::mix(roll);
        match block {
            13 if !silk && roll.is_multiple_of(10 - 3 * fortune) => return Some(Stack::one(318)),
            16 | 21 | 56 => {
                if block == 21 {
                    stack.count += (roll % 6) as u8;
                }
                stack.count *= (bonus % (2 + fortune)).max(1) as u8;
            }
            73 | 74 => stack.count += (roll % (2 + fortune)) as u8,
            89 | 103 => {
                let (spread, cap) = if block == 89 { (3, 4) } else { (5, 9) };
                stack.count =
                    (stack.count + (roll % spread + bonus % (1 + fortune)) as u8).min(cap);
            }
            115 if mature => stack.count = 2 + (roll % 3 + bonus % (1 + fortune)) as u8,
            _ => {}
        }
        Some(stack)
    }
}
