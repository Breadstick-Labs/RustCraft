//! Server and solo mining share progress, tool wear and drop rules.
use super::{
    Aim, Block, Body, Cell, Creature, Explorer, Life, Outcome, Stack, World, at, cell, center,
};
use crate::{enchant::Enchantments, harvest, wear_tool};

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
        selected: Cell,
        held: Option<Stack>,
        out: &mut Outcome,
    ) {
        let tool_id = held.map_or(0, |stack| stack.id);
        // Progress follows the face under the cursor. Door removal still
        // starts at the lower half, where the hinge state lives.
        let position = if at(world, selected).is_upper_door() {
            [selected[0], selected[1] - 1, selected[2]]
        } else {
            selected
        };
        let mined_block = at(world, position).furnace_state(false);
        let block = mined_block.launch_id();
        let eye = cell([aim.feet[0], aim.feet[1] + 1.62, aim.feet[2]]);
        let underwater = matches!(at(world, eye), Block::Water | Block::FlowingWater)
            && actor.gear.armor_enchantment(6) == 0;
        let Some(yield_info) = harvest(block, tool_id, underwater, true) else {
            actor.reset_mining();
            return;
        };
        let elapsed = actor
            .mining
            .filter(|(last_target, material, tool, _)| {
                *last_target == selected && *material == mined_block && *tool == tool_id
            })
            .map_or(1, |(_, _, _, previous)| previous.saturating_add(1));
        actor.mining = Some((selected, mined_block, tool_id, elapsed));
        let efficiency = held.map_or(0, |stack| stack.spells().level(32));
        let ticks = yield_info
            .ticks
            .div_ceil(1 + u16::from(efficiency).pow(2))
            .max(1);
        actor.progress = f32::from(elapsed) / f32::from(ticks);
        if elapsed < ticks {
            return;
        }
        actor.reset_mining();
        let mature = self.environment.mature(position);
        if !self.change(world, position, Block::Air) {
            return;
        }
        *actor.journal.mined.entry(block).or_default() += 1;
        if block == 97 {
            self.entity(center(position), Body::Creature(Creature::Silverfish), 8);
        }
        if block == 59 && mature {
            self.drop_stack(center(position), Stack::one(296));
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
        let spells = held.map_or(Default::default(), Stack::spells);

        if let Some(stack) = self.mined_drop(
            world.seed(),
            position,
            mined_block,
            mature,
            spells,
            yield_info.drop,
        ) {
            self.drop_stack(center(position), stack);
        }
        if crate::environment::mix(self.time).is_multiple_of(1 + u64::from(spells.level(34))) {
            wear_tool(&mut actor.pack.items.belt[aim.slot], 1);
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
