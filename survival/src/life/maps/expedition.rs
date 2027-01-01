//! Each field map is a durable route. Its destination survives transfer to
//! another player without retaining any private chart or remote terrain.
use super::*;
use crate::life::{Aim, Feedback};
use rustcraft_voxel::structures::{Kind, explorer_site};

const OFFSET: i32 = 16_000_000;
const BITS: u32 = 25;

impl Stack {
    pub fn explorer_landmark(self) -> Option<Kind> {
        Some(match self.id {
            820 => Kind::AbandonedCamp,
            821 => Kind::AncientCity,
            822 => Kind::Mineshaft,
            823 => Kind::BuriedTreasure,
            824 => Kind::TrialChambers,
            825 => Kind::DesertPyramid,
            826 => Kind::DesertVillage,
            827 => Kind::JunglePyramid,
            828 => Kind::OceanMonument,
            829 => Kind::Village,
            830 => Kind::SavannaVillage,
            831 => Kind::SnowyVillage,
            832 => Kind::SwampHut,
            833 => Kind::TaigaVillage,
            834 => Kind::WarmOceanRuins,
            835 => Kind::WoodlandMansion,
            _ => return None,
        })
    }

    pub(crate) fn mark_map(self, [x, z]: [i32; 2]) -> Option<Self> {
        self.explorer_landmark()?;
        if x.unsigned_abs().max(z.unsigned_abs()) >= OFFSET as u32
            || !(1..=64).contains(&self.count)
            || self.meta != 0
        {
            return None;
        }
        // Zero remains unmarked. Both fields are strictly positive, and
        // both survive exact integer round trips through browser saves.
        let encode = |axis: i32| (axis + OFFSET) as u64;
        Some(Self {
            meta: encode(x) << BITS | encode(z),
            ..self
        })
    }

    pub fn explorer_target(self) -> Option<[i32; 2]> {
        self.explorer_landmark()?;
        if self.meta >> (2 * BITS) != 0 || !(1..=64).contains(&self.count) {
            return None;
        }
        let decode = |axis: u64| {
            let pos = (axis & ((1 << BITS) - 1)) as i32 - OFFSET;
            (pos.unsigned_abs() < OFFSET as u32).then_some(pos)
        };
        Some([decode(self.meta >> BITS)?, decode(self.meta)?])
    }
}

impl Life {
    pub(in crate::life) fn mark_route(&mut self, world: &World, actor: &mut Explorer, aim: Aim) {
        let Some(stack) = actor.held(aim.slot) else {
            return;
        };
        let Some(kind) = stack.explorer_landmark() else {
            return;
        };
        if stack.meta != 0
            || !world.generator().is_overworld()
            || actor
                .last_search
                .is_some_and(|then| self.time.checked_sub(then).is_some_and(|t| t < 20))
        {
            return;
        }
        let [x, _, z] = cell(aim.feet);
        let target = explorer_site(world.generator(), world.seed(), [x, z], kind)
            .and_then(|s| stack.mark_map([s.origin[0], s.origin[2]]));
        let Some(target) = target else {
            actor.last_search = Some(self.time);
            actor.interaction.tell(Feedback::NoLandmark, self.time);
            return;
        };
        *actor.held_mut(aim.slot) = Some(target);
        actor.journal.use_item(stack.id);
        self.survey_map(world, actor, aim.slot, aim.feet);
    }
}

#[cfg(test)]
mod tests;
