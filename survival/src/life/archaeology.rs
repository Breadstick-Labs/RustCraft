//! Dig progress belongs to the cell, never to a player or a portable stack.
//! Only the host needs the sub-stage clock. Clients get poses via terrain.
use super::{
    ActionSound, Aim, Block, Cell, Explorer, Life, Outcome, Stack, World, at, center, dist,
};
use crate::{
    environment::{Environment, mix},
    progress::Mode,
};
use serde::{Deserialize, Serialize};

const COMPLETE: u8 = 96;
const PAUSE: u64 = 40;
const STEP: u64 = 4;

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub(super) struct Excavation {
    state: u16,
    face: Cell,
    ticks: u8,
    last: u64,
    // The loot is revealed once, even if all visible dust later settles.
    #[serde(default)]
    revealed: bool,
}

fn stage(ticks: u8) -> u8 {
    match ticks {
        0..=5 => 0,
        6..=25 => 1,
        26..=55 => 2,
        _ => 3,
    }
}

fn normal(d: Cell) -> bool {
    d.into_iter()
        .map(|v| u64::from(v.unsigned_abs()))
        .sum::<u64>()
        == 1
}

impl Excavation {
    // The terrain is authoritative, including the loot source. A stale
    // checkpoint must never restore a prize to a replacement block.
    fn matches(self, block: Block) -> bool {
        self.state == block.state_id()
            && self.ticks < COMPLETE
            && normal(self.face)
            && block.with_dust(stage(self.ticks), self.face) == Some(block)
    }
}

// Common trail finds. Fourteen items have two tickets and the rest one.
// Preserve the dye, glass and wood selectors on the physical payout.
fn trail_find(roll: u64) -> Stack {
    const DOUBLE: [(u16, u64); 14] = [
        (388, 0),
        (296, 0),
        (290, 0),
        (82, 0),
        (336, 0),
        (351, 11),
        (351, 4),
        (351, 12),
        (721, 0),
        (351, 14),
        (4215, 0),
        (4214, 0),
        (4211, 0),
        (4213, 0),
    ];
    const SINGLE: [(u16, u64); 17] = [
        (160, 2),
        (160, 6),
        (160, 11),
        (160, 3),
        (160, 14),
        (160, 4),
        (160, 10),
        (600, 1),
        (600, 0),
        (371, 0),
        (263, 0),
        (295, 0),
        (684, 0),
        (32, 0),
        (249, 0),
        (287, 0),
        (420, 0),
    ];
    let tickets = 2 * DOUBLE.len();
    let i = (roll % (tickets + SINGLE.len()) as u64) as usize;
    let (id, meta) = if i < tickets {
        DOUBLE[i / 2]
    } else {
        SINGLE[i - tickets]
    };
    Stack { id, meta, count: 1 }
}

/// One stable roll per generated block. The display and payout use the same
/// stack, regardless of who resumes the dig or when its clock resets.
pub fn brush_loot(seed: u64, [x, y, z]: Cell, block: Block) -> Option<Stack> {
    let roll = mix(seed ^ (x as u64).rotate_left(21) ^ (y as u64).rotate_left(42) ^ z as u64);
    if block.is_rare_trail_gravel() {
        use crate::trim;
        // Seven pottery designs, four smithing patterns and one record.
        let rare = [
            731,
            732,
            734,
            736,
            737,
            738,
            742,
            trim::WAYFINDER,
            trim::RAISER,
            trim::SHAPER,
            trim::HOST,
            2278,
        ];
        return Some(Stack::one(rare[(roll % 12) as usize]));
    }
    if block.is_trail_gravel() {
        return Some(trail_find(roll));
    }
    if block.is_pyramid_sand() {
        return Some(Stack::one(
            [730, 739, 740, 743, 264, 46, 289, 388][(roll & 7) as usize],
        ));
    }
    if !block.is_well_sand() && !block.is_warm_ruin_sand() && !block.is_cold_ruin_gravel() {
        return None;
    }
    if block.is_warm_ruin_sand() || block.is_cold_ruin_gravel() {
        // Fifteen tickets, one item. Coal through gold nuggets have two each.
        const WARM_RUIN: [u16; 15] = [
            263, 263, 388, 388, 296, 296, 290, 290, 371, 371, 693, 694, 4375, 695, 258,
        ];
        const COLD_RUIN: [u16; 15] = [
            263, 263, 388, 388, 296, 296, 290, 290, 371, 371, 696, 697, 698, 699, 258,
        ];
        let tickets = if block.is_cold_ruin_gravel() {
            &COLD_RUIN
        } else {
            &WARM_RUIN
        };
        let ticket = (roll % tickets.len() as u64) as usize;
        return Some(Stack::one(tickets[ticket]));
    }
    let id = [680, 680, 681, 681, 336, 388, 280, 682][(roll & 7) as usize];
    Some(if id == 682 {
        Stack::loot_stew(roll >> 3)
    } else {
        Stack::one(id)
    })
}

impl Life {
    pub(super) fn brush(&mut self, w: &mut World, a: &mut Explorer, aim: Aim) -> Outcome {
        let mut out = Outcome::default();
        let Some(hand) = a.held(aim.slot) else {
            return out;
        };
        let Some((p, adjacent)) = aim.hit else {
            return out;
        };
        if !hand.valid()
            || !w.contains_y(p[1])
            || !(0.0..=36.0).contains(&dist(aim.feet, center(p)))
        {
            return out;
        }
        let face = std::array::from_fn(|i| adjacent[i].saturating_sub(p[i]));
        let block = at(w, p);
        let Some(host) = block.brush_host() else {
            return out;
        };
        if !normal(face) || Environment::unsupported_loose(w, p, block) {
            return out;
        }
        a.placing = Some((a.acting, aim.slot, hand.id, hand.meta));
        let mut progress = self
            .excavations
            .get(&p)
            .copied()
            .filter(|e| e.matches(block))
            .unwrap_or(Excavation {
                state: block.state_id(),
                face: block.brush_face().unwrap_or(face),
                ticks: [0, 6, 26, 56][block.dusted().unwrap() as usize],
                last: self.time.wrapping_sub(1),
                revealed: false,
            });
        // Shared target, one contribution per world tick even if two
        // players hold Use simultaneously or a client duplicates a press.
        if progress.last == self.time {
            return out;
        }
        if progress.ticks == 0 {
            progress.face = face;
        }
        progress.last = self.time;
        progress.ticks += 1;
        let done = progress.ticks == COMPLETE;
        let next = if done {
            host
        } else {
            block
                .with_dust(stage(progress.ticks), progress.face)
                .unwrap()
        };
        if next != block {
            if !self.change(w, p, next) {
                return out;
            }
            out.changed = Some(p);
            progress.state = next.state_id();
        }
        if progress.ticks % 10 == 6 {
            a.interaction.last_sound = Some((self.time, ActionSound::Brush));
            // This stroke exposes the prize. Later strokes can be made by
            // someone else, and only the last one actually ejects it.
            if progress.ticks == 6 && !progress.revealed && brush_loot(w.seed(), p, block).is_some()
            {
                progress.revealed = true;
                a.criterion(crate::progress::Goal::SalvageSherd, 0);
            }
        }
        if done {
            a.placing = None;
            if let Some(stack) = brush_loot(w.seed(), p, block) {
                let outlet = std::array::from_fn(|i| p[i].saturating_add(progress.face[i]));
                self.drop_stack(center(outlet), stack);
            }
            if a.mode != Mode::Creative {
                crate::equipment::use_tool(a.held_mut(aim.slot), self.time);
                a.journal.use_item(hand.id);
            }
        } else {
            self.excavations.insert(p, progress);
        }
        out
    }

    pub(super) fn decay_excavations(&mut self, w: &mut World) {
        self.excavations.retain(|&p, e| {
            if e.ticks == 0 {
                return e.revealed;
            }
            let idle = self.time.wrapping_sub(e.last);
            if idle < PAUSE || !(idle - PAUSE).is_multiple_of(STEP) {
                return true;
            }
            // Every visible stage is an edit. A stale save entry must
            // not generate a column simply to inspect a missing target.
            let Some(block) = w.edited_block(p) else {
                return false;
            };
            if !e.matches(block) {
                return false;
            }
            // A partially brushed block from an older save may already
            // display its prize without the new flag.
            e.revealed |= block.brush_face().is_some();
            e.ticks = match stage(e.ticks) {
                3 => 55,
                2 => 25,
                _ => 0,
            };
            let next = block.with_dust(stage(e.ticks), e.face).unwrap();
            if block != next && !self.environment.set(w, self.time, p, next) {
                return false;
            }
            e.state = next.state_id();
            e.ticks != 0 || e.revealed
        });
    }
}
