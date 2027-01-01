//! Every dimension has its own atlas. The low 16 bits remain the sheet
//! number. Zero is blank and older nonzero numbers have no dimension tag.
use super::{Explorer, Life, Point, Stack, Station, World, cell, consume};
use crate::{
    Slot,
    stations::{Finish, preview},
    stonecutting::Target,
    travel::Dimension,
};

const MAP: u16 = 358;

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
        for stack in inventory
            .belt
            .iter_mut()
            .chain(&mut inventory.bag)
            .chain([&mut actor.gear.offhand])
            .flatten()
        {
            if stack.id == MAP
                && let Ok(id) = u16::try_from(stack.meta)
                && self.atlas.contains(id)
            {
                stack.meta |= tag(Dimension::of(world));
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
        let Some(stack) = actor.pack.items.belt[slot]
            .as_mut()
            .filter(|s| s.id == MAP)
            .or_else(|| actor.gear.offhand.as_mut().filter(|s| s.id == MAP))
        else {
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
            let [x, _, z] = cell(feet);
            actor.chart = self.atlas.survey(world, &mut sheet, [x, z]);
            if !actor.chart.is_empty() {
                stack.meta = tag(dimension) | u64::from(sheet);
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
        let mut copies = 1;
        let result = match actor.station {
            Station::Loom(p) if p == station => preview(input, pattern)?,
            Station::Cartography(p, _) if p == station && pattern == 0 => {
                let dimension = Dimension::of(world);
                let sheet = local_map(input[0], dimension)?;
                if !self.atlas.contains(sheet) {
                    return None;
                }
                let id = match input[1].id {
                    MAP => {
                        copies = 2;
                        sheet
                    }
                    339 | 102 => {
                        fork = Some((sheet, input[1].id == 102));
                        self.atlas.next_sheet()?
                    }
                    _ => return None,
                };
                Stack::chart(id, dimension)
            }
            _ => return None,
        };
        let mut pack = actor.pack.clone();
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
                    stack.count += held.count;
                }
                if !stack.valid() {
                    return None;
                }
                *dest = Some(stack);
            }
        }
        // The original map item limit is one. Reserve a second destination
        // before taking the blank, even when the first copy fits the cursor.
        if copies == 2 && pack.items.insert(result).is_some() {
            return None;
        }
        if let Some((sheet, lock)) = fork {
            self.atlas.fork(sheet, lock)?;
        }
        consume(&mut pack.grid.slots[0]);
        consume(&mut pack.grid.slots[1]);
        actor.pack = pack;
        actor.journal.crafted(result.id, copies);
        Some(())
    }
}
