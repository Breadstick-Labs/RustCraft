//! Every dimension has its own atlas. The low 16 bits remain the sheet
//! number. Zero is blank and older nonzero numbers have no dimension tag.
use super::{Explorer, Hand, Life, Point, Stack, Station, World, cell, consume};
use crate::{
    Slot,
    stations::{Finish, weave},
    stonecutting::Target,
    travel::Dimension,
};

mod expedition;
#[cfg(test)]
mod grid;

const MAP: u16 = 358;

impl Explorer {
    /// The owner's navigation display gives a selected instrument priority
    /// over one in the offhand. Other players receive only public appearances.
    pub fn navigation_stack(&self, slot: usize) -> Option<Stack> {
        self.navigation_hand(slot).map(|(_, stack)| stack)
    }

    fn navigation_hand(&self, slot: usize) -> Option<(Hand, Stack)> {
        let main = *self.pack.items.belt.get(slot)?;
        [(Hand::Main, main), (Hand::Off, self.gear.offhand)]
            .into_iter()
            .filter_map(|(hand, stack)| stack.map(|s| (hand, s)))
            .find(|(_, s)| matches!(s.id, 345 | 347 | MAP | 692 | 819..=835) && s.valid())
    }
}

fn tag(dimension: Dimension) -> u64 {
    match dimension {
        Dimension::Overworld => 1 << 16,
        Dimension::Nether => 2 << 16,
        Dimension::End => 3 << 16,
    }
}

impl Stack {
    pub(crate) fn chart(sheet: u16, dimension: Dimension) -> Self {
        Self {
            meta: tag(dimension) | u64::from(sheet),
            ..Self::one(MAP)
        }
    }

    pub fn map_dimension(self) -> Option<Dimension> {
        if self.id != MAP || self.meta as u16 == 0 {
            return None;
        }
        match self.meta >> 16 {
            1 => Some(Dimension::Overworld),
            2 => Some(Dimension::Nether),
            3 => Some(Dimension::End),
            _ => None,
        }
    }
}

impl Life {
    /// The journey may already point to the destination. Bind old inventory
    /// sheets to the departing world while its atlas is still available.
    pub fn depart_world(&mut self, world: &mut World, actor: &mut Explorer, feet: Point) {
        actor.depart_combat(self.time);
        self.leave_bed(world, actor);
        self.depart_in(world, actor, feet);
        let inventory = &mut actor.pack.items;
        let carried = inventory
            .belt
            .iter_mut()
            .chain(&mut inventory.bag)
            .chain([&mut actor.gear.offhand])
            .chain(&mut actor.ender)
            .flatten();
        self.bind_departing_maps(Dimension::of(world), carried);
    }

    /// Players and scavengers can carry an unopened sheet inside a container.
    /// Bind only the departing cargo while the source atlas is available.
    pub(super) fn bind_departing_maps<'a>(
        &mut self,
        source: Dimension,
        carried: impl Iterator<Item = &'a mut Stack>,
    ) {
        let origin = tag(source);
        let bind = |stack: &mut Stack| {
            if stack.id == MAP
                && let Ok(id) = u16::try_from(stack.meta)
                && self.atlas.contains(id)
            {
                stack.meta |= origin;
            }
        };
        let mut bind_carried = |stack: &mut Stack| {
            if stack.is_bundle() {
                self.bundles.bind_maps(*stack, bind);
            } else {
                bind(stack);
            }
        };
        for stack in carried {
            if stack.is_shulker_box()
                && let Some(slots) = self.shulkers.packed.get_mut(&stack.meta)
            {
                slots.iter_mut().flatten().for_each(&mut bind_carried);
            } else {
                bind_carried(stack);
            }
        }
    }

    pub(super) fn survey_map(
        &mut self,
        world: &World,
        actor: &mut Explorer,
        slot: usize,
        feet: Point,
    ) {
        // Do not bind or survey a map behind a selected compass or clock.
        let held = actor.navigation_hand(slot);
        if let Some((_, marked)) = held.filter(|(_, s)| s.explorer_target().is_some())
            && world.generator().is_overworld()
        {
            // A marked map carries the destination, never an atlas number.
            let key = (Dimension::Overworld, (1 << 63) | marked.meta);
            if self.time.is_multiple_of(10) || actor.chart_key != Some(key) {
                let [x, _, z] = cell(feet);
                actor.chart = rustcraft_voxel::maps::local_window(world, [x, z]);
                actor.chart_key = Some(key);
            }
            return;
        }
        let Some((hand, mut stack)) = held.filter(|(_, s)| s.id == MAP) else {
            actor.chart.clear();
            actor.chart_key = None;
            return;
        };
        let dimension = Dimension::of(world);
        if !self.time.is_multiple_of(10) && actor.chart_key == Some((dimension, stack.meta)) {
            return;
        }
        let mut sheet = stack.meta as u16;
        if stack.meta == 0
            || stack.map_dimension() == Some(dimension)
            || (stack.meta <= u64::from(u16::MAX) && self.atlas.contains(sheet))
        {
            // Opening a blank creates one sheet. Before growing the atlas,
            // reserve the selected hand and find room for every unused blank.
            // Existing copies share their sheet and stay together.
            let mut reserved = None;
            if stack.meta == 0 && stack.count > 1 {
                actor.chart.clear();
                actor.chart_key = None;
                let Some(next) = self.atlas.next_sheet() else {
                    return;
                };
                let mut items = actor.pack.items.clone();
                // Keep an empty selected slot clear, too. Otherwise a
                // leftover blank becomes the foreground map on the next tick.
                let empty_main = items.belt[slot].is_none();
                if hand == Hand::Main || empty_main {
                    items.belt[slot] = Some(Stack::chart(next, dimension));
                }
                let unused = Stack {
                    count: stack.count - 1,
                    ..stack
                };
                if items.insert(unused).is_some() {
                    return;
                }
                if empty_main {
                    items.belt[slot] = None;
                }
                stack.count = 1;
                reserved = Some(items);
            }
            let [x, _, z] = cell(feet);
            actor.chart = self.atlas.survey(world, &mut sheet, [x, z]);
            if !actor.chart.is_empty() {
                if let Some(items) = reserved {
                    actor.pack.items = items;
                }
                stack.meta = tag(dimension) | u64::from(sheet);
                *actor.stack_in_mut(hand, slot) = Some(stack);
            }
        } else {
            actor.chart.clear();
        }
        actor.chart_key = Some((dimension, stack.meta));
    }
}

fn local_map(stack: Stack, dimension: Dimension) -> Option<u16> {
    let sheet = stack.meta as u16;
    (stack.id == MAP
        && stack.valid()
        && sheet != 0
        && (stack.meta <= u64::from(u16::MAX) || stack.map_dimension() == Some(dimension)))
    .then_some(sheet)
}

impl Life {
    /// Map use changes the shared sheet, never the banner or map stack.
    /// A denied use still consumes the press before trying another hand.
    pub(super) fn mark_banner(
        &mut self,
        world: &World,
        actor: &mut Explorer,
        aim: super::Aim,
        target: super::Cell,
    ) -> bool {
        let Some(stack) = actor.held(aim.slot).filter(|s| s.id == MAP && s.meta != 0) else {
            return false;
        };
        if actor.can_interact()
            && !self.arrivals.contains_key(&actor.owner)
            && super::dist(aim.feet, super::center(target))
                <= super::interactions::STATION_REACH_SQUARED
            && let Some(id) = local_map(stack, Dimension::of(world))
            && self.atlas.toggle_banner(world, id, target)
        {
            actor.journal.use_item(MAP);
            actor.chart_key = None;
            self.survey_map(world, actor, aim.slot, aim.feet);
        }
        true
    }

    pub(super) fn refresh_chart(&self, world: &World, actor: &mut Explorer) {
        let Station::Cartography(_, info) = &mut actor.station else {
            return;
        };
        actor.chart_key = None;
        let sheet = actor.pack.grid.slots[0]
            .and_then(|s| local_map(s, Dimension::of(world)))
            .and_then(|id| self.atlas.preview(id));
        if let Some((level, locked, chart)) = sheet {
            *info = Some((level, locked));
            actor.chart = chart;
        } else {
            *info = None;
            actor.chart.clear();
        }
    }

    pub(super) fn map_to_extend(
        &self,
        grid: &[Option<Stack>; 9],
        dimension: Dimension,
    ) -> Option<Stack> {
        let source = grid[4]?;
        let sheet = local_map(source, dimension)?;
        for (index, slot) in grid.iter().enumerate() {
            if index != 4 && !slot.is_some_and(|s| s.id == 339 && s.valid()) {
                return None;
            }
        }
        self.atlas
            .can_zoom(sheet)
            .then_some(Stack { count: 1, ..source })
    }

    /// Only the pulse that consumes the paper can allocate a sheet.
    /// A full output container ejects the result like any other craft.
    pub(super) fn enlarge_in_crafter(
        &mut self,
        world: &World,
        grid: &[Option<Stack>; 9],
    ) -> Option<Stack> {
        let dimension = Dimension::of(world);
        let source = self.map_to_extend(grid, dimension)?;
        let sheet = self.atlas.fork(source.meta as u16, false)?;
        Some(Stack::chart(sheet, dimension))
    }

    pub(super) fn try_extend_map(
        &mut self,
        world: &World,
        actor: &mut Explorer,
        to: Target,
    ) -> bool {
        if !matches!(actor.station, Station::Table(_)) {
            return false;
        }
        let dimension = Dimension::of(world);
        let Some(source) = self.map_to_extend(&actor.pack.grid.slots, dimension) else {
            return false;
        };
        if actor.vitals.health == 0 || actor.journey.ending == crate::encounter::Ending::Reading {
            return true;
        }
        let Some(next) = self.atlas.next_sheet() else {
            return true;
        };
        let mut pack = actor.pack.clone();
        if place_result(&mut pack, to, Stack::chart(next, dimension)).is_none()
            || self.atlas.fork(source.meta as u16, false).is_none()
        {
            return true;
        }
        for slot in &mut pack.grid.slots {
            consume(slot);
        }
        actor.pack = pack;
        actor.journal.record_output(MAP, 1);
        true
    }

    /// Reach and window ownership are checked before every inventory
    /// command. A rejected result must never allocate a map or lose dye.
    pub(super) fn finish(
        &mut self,
        world: &World,
        actor: &mut Explorer,
        request: Finish,
    ) -> Option<()> {
        let Finish {
            station,
            input,
            pattern,
            target,
        } = request;
        if actor.pack.grid.slots[..2] != input.map(Some)
            || input
                .iter()
                .enumerate()
                .any(|(i, &s)| actor.station.input_slot(s) != Some(Slot::Grid(i as u8)))
        {
            return None;
        }
        let mut fork = None;
        let result = match actor.station {
            Station::Loom(p) if p == station => weave(input, pattern, actor.pack.grid.slots[2])?,
            Station::Cartography(p, _)
                if p == station && pattern == 0 && input[0].marked_route() =>
            {
                // Consume one marked route and one blank, even if the source
                // is a stack. Keep both copies together until delivery fits.
                if input[1].id != MAP {
                    return None;
                }
                Stack {
                    count: 2,
                    ..input[0]
                }
            }
            Station::Cartography(p, _) if p == station && pattern == 0 => {
                let dimension = Dimension::of(world);
                let sheet = local_map(input[0], dimension)?;
                if !self.atlas.contains(sheet) {
                    return None;
                }
                let id = match input[1].id {
                    MAP => sheet,
                    339 | 102 => {
                        fork = Some((sheet, input[1].id == 102));
                        self.atlas.next_sheet()?
                    }
                    _ => return None,
                };
                Stack {
                    count: if input[1].id == MAP { 2 } else { 1 },
                    ..Stack::chart(id, dimension)
                }
            }
            _ => return None,
        };
        let mut pack = actor.pack.clone();
        place_result(&mut pack, target, result)?;
        if let Some((sheet, lock)) = fork {
            self.atlas.fork(sheet, lock)?;
        }
        consume(&mut pack.grid.slots[0]);
        consume(&mut pack.grid.slots[1]);
        actor.pack = pack;
        actor.journal.record_output(result.id, result.count);
        Some(())
    }
}

/// Deliver to a candidate pack. The host commits this copy only after
/// the entire output fits and any sheet allocation succeeds.
fn place_result(pack: &mut crate::Pack, target: Target, result: Stack) -> Option<()> {
    match target {
        Target::Inventory => {
            if pack.items.insert(result).is_some() {
                return None;
            }
        }
        _ => {
            let dest = match target {
                Target::Cursor => &mut pack.cursor,
                Target::Slot(Slot::Belt(i)) => pack.items.belt.get_mut(usize::from(i))?,
                Target::Slot(Slot::Bag(i)) => pack.items.bag.get_mut(usize::from(i))?,
                _ => return None,
            };
            let mut stack = result;
            if let Some(held) = *dest {
                if !held.valid() || !held.matches(result) {
                    return None;
                }
                stack.count = stack.count.checked_add(held.count)?;
            }
            if !stack.valid() {
                return None;
            }
            *dest = Some(stack);
        }
    }
    Some(())
}
