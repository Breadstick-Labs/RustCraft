//! A personal grid and a quoted output. The host recomputes the entire quote
//! from its own input stacks before transferring an item or spending levels.
use crate::{
    Stack,
    life::{Cell, Command, Explorer, Station},
    progress::Mode,
    stonecutting::Target,
};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Kind {
    Anvil,
    Grindstone,
    Smithing,
}

impl Kind {
    pub fn from_id(id: u16) -> Option<Self> {
        match id {
            4296..=4298 => Some(Self::Anvil),
            4299 => Some(Self::Grindstone),
            4300 => Some(Self::Smithing),
            _ => None,
        }
    }

    pub fn title(self) -> &'static str {
        match self {
            Self::Anvil => "Anvil",
            Self::Grindstone => "Grindstone",
            Self::Smithing => "Smithing Table",
        }
    }

    pub fn inputs(self) -> u8 {
        if self == Self::Smithing { 3 } else { 2 }
    }

    pub(crate) fn accepts(self, index: u8, stack: Stack, template: Option<Stack>) -> bool {
        let equipment = stack.id == 403 || stack.durability().is_some();
        match self {
            Self::Anvil => index == 1 || (index == 0 && (equipment || stack.id == 421)),
            Self::Grindstone => index < 2 && equipment,
            Self::Smithing => match index {
                0 => stack.id == 662 || crate::trim::is_template(stack.id),
                1 => match template.map(|s| s.id) {
                    Some(662) => upgrade(stack.id).is_some(),
                    Some(id) if crate::trim::is_template(id) => stack.trimmable(),
                    _ => upgrade(stack.id).is_some() || stack.trimmable(),
                },
                2 if template.is_some_and(|s| s.id == 662) => stack.id == 644,
                2 => crate::trim::Trim::ingredient(stack).is_some(),
                _ => false,
            },
        }
    }
}

fn upgrade(id: u16) -> Option<u16> {
    Some(match id {
        276 => 663,
        278 => 664,
        277 => 665,
        279 => 666,
        293 => 667,
        310..=313 => id - 310 + 668,
        419 => 514,
        529 => 530,
        538 => 539,
        _ => return None,
    })
}

fn repairs(id: u16, material: Stack) -> bool {
    match id {
        256..=258 | 267 | 292 | 302..=309 | 536 => material == Stack::one(265),
        268..=271 | 290 | 533 | crate::life::combat::SHIELD => material.id == 5,
        272..=275 | 291 | 534 => {
            matches!((material.id, material.meta), (4, 0) | (167, 1) | (174, 3))
        }
        276..=279 | 293 | 310..=313 | 538 => material == Stack::one(264),
        283..=286 | 294 | 314..=317 | 537 => material == Stack::one(266),
        535 | 722 | 725..=728 | 761..=764 => material == Stack::one(605),
        298..=301 => material == Stack::one(334),
        crate::alchemy::SHELL => material == Stack::one(crate::alchemy::SCUTE),
        539 | 663..=671 => material == Stack::one(644),
        678 => material == Stack::one(crate::alchemy::BREEZE_ROD),
        703 => material == Stack::one(702),
        842 => material == Stack::one(587),
        _ => false,
    }
}

// Tag the prior-work count in two inaccessible spell slots. Armor never
// rolls Sharpness/Smite, other gear never rolls Protection/Fire Protection.
// Level 7 is impossible. Keep the original 13 wear bits and save layout.
impl Stack {
    fn work_shift(self) -> u8 {
        if self.id == 703 {
            38
        } else if matches!(self.id,298..=317 | crate::alchemy::SHELL | 668..=671 | 725..=728) {
            34
        } else {
            13
        }
    }

    pub(crate) fn work_tag(self) -> u64 {
        if self.shield_bits() != 0 {
            let prior = (self.meta >> 11) & 7;
            return if prior == 0 {
                0
            } else {
                (7 | prior << 3) << 13
            };
        }
        let shift = self.work_shift();
        let bits = self.meta >> shift & 63;
        if bits & 7 == 7 && bits > 7 && (self.id == 403 || self.durability().is_some()) {
            bits << shift
        } else {
            0
        }
    }

    pub(crate) fn previous_work(self) -> u8 {
        (self.work_tag() >> (self.work_shift() + 3)) as u8
    }

    pub(crate) fn record_work(&mut self, previous: u8) {
        if self.shield_bits() != 0 {
            self.meta = (self.meta & !(7 << 11)) | (u64::from((previous + 1).min(7)) << 11);
            return;
        }
        let shift = self.work_shift();
        let tag = 7 | (u64::from((previous + 1).min(7)) << 3);
        self.meta = (self.meta & !(63u64 << shift)) | tag << shift;
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Offer {
    pub result: Stack,
    pub levels: u8,
    pub affordable: bool,
    pub(crate) station: Cell,
    pub(crate) kind: Kind,
    inputs: [Option<Stack>; 3],
    pub(crate) used: [u8; 3],
    pub(crate) power: u32,
}

impl Offer {
    pub fn command(self, to: Target) -> Command {
        Command::Workshop(self, to)
    }
}

impl Explorer {
    pub fn workshop(&self) -> Option<Offer> {
        let Station::Workshop(station, kind) = self.station else {
            return None;
        };
        let inputs: [Option<Stack>; 3] = self.pack.grid.slots[..3].try_into().ok()?;
        if inputs
            .iter()
            .enumerate()
            .any(|(i, s)| s.is_some_and(|s| !s.valid() || !kind.accepts(i as u8, s, inputs[0])))
        {
            return None;
        }
        let [first, second, third] = inputs;
        let mut used = inputs.map(|s| u8::from(s.is_some()));
        let mut levels = 0u8;
        let mut power = 0;
        let mut result = first.or(second)?;
        if let (Some(a), Some(b)) = (first, second)
            && a.id == crate::life::combat::SHIELD
            && b.id == a.id
        {
            result = a.repair_face(b)?;
        }
        match kind {
            Kind::Smithing => {
                result = second?;
                match first?.id {
                    662 if third?.id == 644 => result.id = upgrade(result.id)?,
                    template => result = result.with_trim(template, third?)?,
                }
            }
            Kind::Grindstone if result.id == 403 => {
                if first.is_some() && second.is_some() {
                    return None;
                }
                power = result.spells().grinding_power();
                result = Stack::one(340);
            }
            Kind::Grindstone => {
                let durability = result.durability()?;
                for stack in inputs.into_iter().flatten() {
                    power += stack.spells().grinding_power();
                }
                let damage = if let (Some(a), Some(b)) = (first, second) {
                    if a.id != b.id {
                        return None;
                    }
                    a.damage()
                        .saturating_sub(b.durability()?.remaining + durability.total / 20)
                } else {
                    if power == 0 {
                        return None;
                    }
                    result.damage()
                };
                result.reset_enchantments(damage);
            }
            Kind::Anvil => {
                let a = first?;
                let b = second?;

                let mut work = a.previous_work();
                let penalty = |n| (1u8 << n) - 1;
                levels = penalty(work);
                if b.id == 403 {
                    let (spells, cost) = a.spells().merge_book(b.spells().book_for(a))?;
                    if spells == a.spells() {
                        return None;
                    }
                    levels = levels
                        .saturating_add(penalty(b.previous_work()))
                        .saturating_add(cost);
                    work = work.max(b.previous_work());
                    result.enchant(spells);
                    // An unsupported combination cannot consume either input.
                    if result.spells() != spells {
                        return None;
                    }
                } else if repairs(a.id, Stack { count: 1, ..b }) {
                    let total = a.durability()?.total;
                    let unit = total / 4;
                    if unit == 0 || a.damage() == 0 {
                        return None;
                    }
                    used[1] = a.damage().div_ceil(unit).min(b.count.into()) as u8;
                    result.repair(unit * u16::from(used[1]));
                    levels = levels.saturating_add(used[1]);
                } else if a.id == b.id {
                    let total = a.durability()?.total;
                    let damage = a
                        .damage()
                        .saturating_sub(b.durability()?.remaining + total * 12 / 100);
                    let (spells, cost) = a.spells().merge(b.spells())?;
                    if damage == a.damage() && spells == a.spells() {
                        return None;
                    }
                    levels = levels
                        .saturating_add(penalty(b.previous_work()))
                        .saturating_add(cost);
                    if damage < a.damage() {
                        levels = levels.saturating_add(2)
                    }
                    work = work.max(b.previous_work());
                    result.reset_enchantments(damage);
                    result.enchant(spells);
                } else {
                    return None;
                }
                result.record_work(work);
            }
        }
        let affordable =
            self.mode == Mode::Creative || (levels < 40 && self.gear.levels >= levels.into());
        result.valid().then_some(Offer {
            station,
            kind,
            inputs,
            result,
            used,
            levels,
            affordable,
            power,
        })
    }
}
