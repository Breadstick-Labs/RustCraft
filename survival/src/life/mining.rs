//! Server and solo mining share progress, tool wear and drop rules.
use super::{Aim, Block, Body, Cell, Creature, Explorer, Life, Outcome, Stack, World, at, center};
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
        if !self.change(world, position, Block::Air) {
            return;
        }
        // Five intervening ticks before a held click can damage the next
        // block on tick six. A fresh press is always responsive.
        actor.break_delay = 6;
        *actor.journal.mined.entry(block).or_default() += 1;
        if block == 97 {
            self.entity(center(position), Body::Creature(Creature::Silverfish), 8);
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
        let silk_touch = spells.level(33) > 0;
        let fortune = spells.level(35);
        let mut harvest = base;
        if let Some(stack) = &mut harvest
            && (stack.id == block || (block == 43 && stack.id == 44))
        {
            stack.meta = u64::from(mined_block.variant());
        }
        if block == 43
            && let Some(stack) = &mut harvest
        {
            stack.count = 2;
        }
        if block == 13 && !silk_touch {
            let chance = 10 - 3 * u64::from(fortune.min(3));
            let roll = crate::environment::mix(
                seed ^ self.time
                    ^ (position[0] as u64).rotate_left(21)
                    ^ (position[1] as u64).rotate_left(42)
                    ^ position[2] as u64,
            );
            if roll.is_multiple_of(chance) {
                harvest = Some(Stack::one(318));
            }
        }
        if block == 115 && mature {
            harvest = Some(Stack {
                id: 372,
                count: 2 + (crate::environment::mix(self.time) % 3) as u8,
                meta: 0,
            });
        }
        if silk_touch
            && matches!(
                block,
                1 | 2 | 16 | 18 | 20 | 21 | 47 | 56 | 73 | 79 | 89 | 110
            )
        {
            harvest = Some(Stack {
                meta: u64::from(mined_block.variant()),
                ..Stack::one(block)
            });
        }
        if let Some(stack) = harvest.as_mut()
            && fortune > 0
            && matches!(block, 16 | 21 | 56 | 73 | 89 | 115)
        {
            stack.count = stack.count.saturating_add(
                (crate::environment::mix(self.time) % (1 + u64::from(fortune))) as u8,
            );
        }
        harvest
    }
}
