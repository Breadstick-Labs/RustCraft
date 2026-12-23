//! Every dimension has its own atlas. The low 16 bits remain the sheet
//! number. Zero is blank and older nonzero numbers have no dimension tag.
use super::{Explorer, Life, Point, Stack, World, cell};
use crate::travel::Dimension;

const MAP: u16 = 358;

fn tag(dimension: Dimension) -> u64 {
    match dimension {
        Dimension::Overworld => 1 << 16,
        Dimension::Nether => 2 << 16,
        Dimension::End => 3 << 16,
    }
}

impl Stack {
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
        self.leave_bed(world, actor);
        self.depart(actor, feet);
        let inventory = &mut actor.pack.items;
        for stack in inventory
            .belt
            .iter_mut()
            .chain(&mut inventory.bag)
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
        let Some(stack) = actor.pack.items.belt[slot].as_mut().filter(|s| s.id == MAP) else {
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
