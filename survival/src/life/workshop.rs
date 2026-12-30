use super::*;
use crate::{
    progress::Mode,
    stonecutting::Target,
    workshop::{Kind, Offer},
};

fn destination(a: &mut Explorer, target: Target) -> Option<&mut Option<Stack>> {
    // Workshop results transfer one item to an empty slot. Do not
    // swap into the result and do not consume anything on failure.
    let dest = match target {
        Target::Cursor => Some(&mut a.pack.cursor),
        Target::Slot(Slot::Belt(i)) => a.pack.items.belt.get_mut(i as usize),
        Target::Slot(Slot::Bag(i)) => a.pack.items.bag.get_mut(i as usize),
        Target::Inventory => a
            .pack
            .items
            .belt
            .iter_mut()
            .chain(&mut a.pack.items.bag)
            .find(|s| s.is_none()),
        _ => None,
    };
    dest.filter(|s| s.is_none())
}

impl Life {
    pub(super) fn take_tag(
        &mut self,
        w: &mut World,
        a: &mut Explorer,
        feet: Point,
        offer: TagOffer,
        target: Target,
    ) -> Outcome {
        let mut out = Outcome::default();
        if a.journey.ending == crate::encounter::Ending::Reading
            || !offer.affordable
            || a.tag_quote(offer.text) != Some(offer)
        {
            return out;
        }
        let Some(dest) = destination(a, target) else {
            return out;
        };
        let Some(result) = self.library.engrave(w, offer.input, offer.text) else {
            return out;
        };
        *dest = Some(result);
        consume(&mut a.pack.grid.slots[0]);
        let Station::Workshop(p, _) = a.station else {
            unreachable!()
        };
        self.wear_anvil(w, a, feet, p, offer.levels, &mut out);
        out
    }
    pub(super) fn take_workshop(
        &mut self,
        w: &mut World,
        a: &mut Explorer,
        feet: Point,
        offer: Offer,
        target: Target,
    ) -> Outcome {
        let mut out = Outcome::default();
        if a.journey.ending == crate::encounter::Ending::Reading
            || !offer.affordable
            || a.workshop() != Some(offer)
        {
            return out;
        }
        let Some(dest) = destination(a, target) else {
            return out;
        };
        *dest = Some(offer.result);
        if offer.kind == Kind::Smithing
            && let Some(trim) = offer.result.trim()
        {
            use crate::progress::{Goal, checklists::TRIMS};
            let template = trim.template();
            if a.pack.grid.slots[0].is_some_and(|s| s.id == template) {
                a.achieve(Goal::Trim);
                if let Some(index) = TRIMS.iter().position(|&id| id == template) {
                    a.criterion(Goal::TrimSet, index as u8);
                }
            }
        }
        for (slot, count) in a.pack.grid.slots.iter_mut().zip(offer.used) {
            for _ in 0..count {
                consume(slot)
            }
        }
        a.journal.record_output(offer.result.id, 1);
        let p = offer.station;
        if offer.power > 0 {
            let roll = self.workshop_roll(w, a);
            let half = offer.power.div_ceil(2);
            self.encounter
                .drop_experience(half + roll as u32 % half, center(p), self.time);
        }
        if offer.kind == Kind::Anvil {
            self.wear_anvil(w, a, feet, p, offer.levels, &mut out);
        }
        out
    }
    fn workshop_roll(&self, w: &World, a: &Explorer) -> u64 {
        crate::environment::mix(
            w.seed() ^ self.time.rotate_left(13) ^ a.owner ^ a.gear.nonce.rotate_left(31),
        )
    }
    fn wear_anvil(
        &mut self,
        w: &mut World,
        a: &mut Explorer,
        feet: Point,
        p: Cell,
        levels: u8,
        out: &mut Outcome,
    ) {
        if a.mode != Mode::Creative {
            let roll = self.workshop_roll(w, a);
            a.gear.spend_levels(levels);
            a.gear.nonce = a.gear.nonce.wrapping_add(1);
            if roll % 100 < 12 {
                let worn = at(w, p).worn_anvil();
                if self.change(w, p, worn) {
                    out.changed = Some(p);
                    if worn == Block::Air {
                        self.close(a, feet)
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests;
