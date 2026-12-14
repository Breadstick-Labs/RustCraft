//! Inventory, workstation and block interactions. Recheck the block and distance
//! on every click, since another player can remove a station while it is open.
use super::{
    Aim, Block, Body, Cell, Creature, DAY, Explorer, Furnace, HEIGHT, Life, Outcome, Pack, Point,
    Slot, Stack, Station, World, at, center, consume, dist,
};

pub(super) const STATION_REACH_SQUARED: f32 = 6.0 * 6.0;

impl Life {
    pub fn furnace_at(&self, position: Cell) -> Option<&Furnace> {
        self.furnaces
            .iter()
            .find(|entry| entry.0 == position)
            .map(|v| &v.1)
    }

    pub(super) fn spill_furnace(&mut self, position: Cell) {
        if let Some(index) = self.furnaces.iter().position(|v| v.0 == position) {
            let furnace = self.furnaces.swap_remove(index).1;
            for stack in [furnace.input, furnace.fuel, furnace.output]
                .into_iter()
                .flatten()
            {
                self.drop_stack(center(position), stack);
            }
        }
    }

    pub(super) fn forge(&mut self, position: Cell) -> &mut Furnace {
        let index = self
            .furnaces
            .iter()
            .position(|v| v.0 == position)
            .unwrap_or_else(|| {
                self.furnaces.push((position, Furnace::default()));
                self.furnaces.len() - 1
            });
        &mut self.furnaces[index].1
    }

    pub(super) fn click_station(
        &mut self,
        world: &mut World,
        actor: &mut Explorer,
        feet: Point,
        slot: Slot,
        right: bool,
    ) {
        match actor.station {
            Station::Closed => {}
            Station::Chest(position)
                if dist(feet, center(position)) <= STATION_REACH_SQUARED
                    && at(world, position) == Block::Chest =>
            {
                if let Slot::Chest(index) = slot {
                    if let Some(dest) = self.storage_slot(position, index) {
                        Pack::transfer(&mut actor.pack.cursor, dest, right);
                    }
                } else if matches!(slot, Slot::Belt(_) | Slot::Bag(_)) {
                    actor.pack.click(slot, right, false, None);
                }
            }
            Station::Pack => {
                actor
                    .pack
                    .craft_click(slot, right, false, &mut actor.journal);
            }
            Station::Table(position)
                if dist(feet, center(position)) <= STATION_REACH_SQUARED
                    && at(world, position).launch_id() == 58 =>
            {
                actor
                    .pack
                    .craft_click(slot, right, true, &mut actor.journal);
            }
            Station::Furnace(position)
                if dist(feet, center(position)) <= STATION_REACH_SQUARED
                    && at(world, position).is_furnace() =>
            {
                if matches!(slot, Slot::Fuel)
                    && actor
                        .pack
                        .cursor
                        .is_some_and(|s| !super::transfers::accepts(slot, s))
                {
                    return;
                }
                let furnace = self.forge(position);
                let previous = furnace.output;
                if actor.pack.click(slot, right, false, Some(furnace))
                    && matches!(slot, Slot::SmeltResult)
                    && let Some(output) = previous
                {
                    actor.journal.smelted(output.id);
                }
            }
            _ => self.close(actor, feet),
        }
    }

    /// Pets and interactable blocks get the first chance to handle a click.
    /// A handled click does not also eat food or continue mining.
    pub(super) fn use_target(
        &mut self,
        world: &mut World,
        actor: &mut Explorer,
        aim: Aim,
        held: Option<Stack>,
        out: &mut Outcome,
    ) -> bool {
        let item_id = held.map_or(0, |stack| stack.id);
        if let Some((target, _)) = aim.hit
            && (self.use_counter(world, actor, aim, target)
                || self.use_hall(world, actor, aim, target, out))
        {
            return true;
        }
        if self.pet_use(actor, aim, item_id) {
            return true;
        }
        if let Some((target, position)) = aim.hit {
            if self.farm_use(world, actor, aim, (target, position), item_id, out) {
                return true;
            }
            match at(world, target).launch_id() {
                54 => {
                    if self.open_storage(world, target) {
                        actor.station = Station::Chest(target);
                    }
                    return true;
                }
                58 => {
                    actor.station = Station::Table(target);
                    return true;
                }
                61 | 62 => {
                    actor.station = Station::Furnace(target);
                    self.forge(target);
                    return true;
                }
                26 => {
                    if self.night()
                        && !self.entities.iter().any(|e| {
                            matches!(e.body, Body::Creature(Creature::Zombie))
                                && dist(e.at, center(target)) < 64.
                        })
                    {
                        actor.bed = Some(
                            at(world, target)
                                .bed_partner(target)
                                .filter(|(_, mate)| mate.is_bed_head())
                                .map_or(target, |(head, _)| head),
                        );
                        self.set_world_time(
                            self.world_time()
                                .saturating_sub(self.world_time() % DAY)
                                .saturating_add(DAY),
                        );
                    }
                    return true;
                }
                _ => {}
            }

            if let Some(stack) = held
                && let Some(placed) = self.place_stack(world, aim, (target, position), stack)
            {
                consume(&mut actor.pack.items.belt[aim.slot]);
                out.changed = Some(placed);
                return true;
            }
        }
        false
    }

    fn place_stack(
        &mut self,
        world: &mut World,
        aim: Aim,
        (target, position): (Cell, Cell),
        held: Stack,
    ) -> Option<Cell> {
        if held.id == 44
            && aim.can_place
            && position[1] == target[1] + 1
            && position[0] == target[0]
            && position[2] == target[2]
            && at(world, target) == Block::from_item(44, held.meta).unwrap_or(Block::Slab)
            && let Some(double) = Block::from_item(43, held.meta)
            && self.change(world, target, double)
        {
            return Some(target);
        }
        if let Some((block, support)) = crate::placement::block(held).and_then(|block| {
            crate::placement::prepare(world, block, (target, position), aim.direction)
        }) && aim.can_place
            && crate::placement::replaceable(at(world, position))
            && (block != Block::Chest || Self::can_pair(world, position))
            && (!matches!(block.launch_id(), 64 | 71)
                || (position[1] + 1 < HEIGHT as i32
                    && at(world, [position[0], position[1] + 1, position[2]]) == Block::Air))
            && self.change(world, position, block)
        {
            // A bed occupies both cells, but the caller consumes only one item.
            if let Some((head, pillow)) = block.bed_partner(position) {
                self.change(world, head, pillow);
            }
            if block == Block::Pumpkin {
                self.construct_golem(world, position);
            }
            self.machines.edit(world, position, aim.direction, support);
            if block.launch_id() == 50 {
                self.torches.insert(position);
            }
            return Some(position);
        }

        None
    }
}
