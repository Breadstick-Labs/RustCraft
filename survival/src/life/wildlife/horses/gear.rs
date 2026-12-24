use super::*;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u16)]
pub enum Armor {
    Leather = 512,
    Copper = 513,
    Iron = 417,
    Golden = 418,
    Diamond = 419,
    Netherite = 514,
}

impl Armor {
    pub const ALL: [Self; 6] = [
        Self::Leather,
        Self::Copper,
        Self::Iron,
        Self::Golden,
        Self::Diamond,
        Self::Netherite,
    ];

    pub fn from_item(id: u16) -> Option<Self> {
        Self::ALL.into_iter().find(|&kind| kind as u16 == id)
    }

    pub fn points(self) -> u8 {
        match self {
            Self::Leather => 3,
            Self::Copper => 4,
            Self::Iron => 5,
            Self::Golden => 7,
            Self::Diamond => 11,
            Self::Netherite => 19,
        }
    }

    pub fn toughness(self) -> u8 {
        match self {
            Self::Diamond => 2,
            Self::Netherite => 3,
            _ => 0,
        }
    }

    pub fn knockback_scale(self) -> f32 {
        if self == Self::Netherite { 0.9 } else { 1. }
    }

    pub(super) fn damage(self, amount: u8) -> f32 {
        let d = f32::from(amount);
        let a = f32::from(self.points());
        let protection = (a - 4. * d / (8. + f32::from(self.toughness()))).clamp(a / 5., 20.);
        d * (1. - protection / 25.)
    }

    /// Plain leather has metadata zero. Offset the RGB value by one so
    /// black remains distinct from the uncolored material.
    pub fn tint(stack: Stack) -> Option<[u8; 3]> {
        if stack.id != Self::Leather as u16 || !(1..=0x100_0000).contains(&stack.meta) {
            return None;
        }
        let [_, r, g, b] = ((stack.meta - 1) as u32).to_be_bytes();
        Some([r, g, b])
    }

    /// Each occupied crafting slot supplies one pigment. A previous tint
    /// contributes once, independently of the number of past applications.
    pub fn dye(stack: Stack, pigments: &[[u8; 3]]) -> Option<Stack> {
        if stack.id != Self::Leather as u16
            || TackSlot::accepts(stack) != Some(TackSlot::Armor)
            || !(1..=8).contains(&pigments.len())
        {
            return None;
        }
        let mut sum = [0u32; 3];
        let mut brightness = 0u32;
        let mut count = 0;
        for color in pigments.iter().copied().chain(Self::tint(stack)) {
            count += 1;
            brightness += u32::from(*color.iter().max().unwrap());
            for (s, c) in sum.iter_mut().zip(color) {
                *s += u32::from(c);
            }
        }
        let denominator = count * (*sum.iter().max().unwrap()).max(1);
        let [r, g, b] = sum.map(|s| ((s * brightness + denominator / 2) / denominator) as u8);
        Some(Stack {
            meta: 1 + u64::from(u32::from_be_bytes([0, r, g, b])),
            ..stack
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TackSlot {
    Saddle,
    Armor,
}

impl TackSlot {
    /// Decorative cloth occupies the body slot without granting armor.
    pub fn can_decorate(kind: Creature) -> bool {
        matches!(kind, Creature::Llama | Creature::TraderLlama)
    }

    pub fn accepts_for(kind: Creature, stack: Stack) -> Option<Self> {
        if Self::can_decorate(kind) {
            return carpet_color(stack).map(|_| Self::Armor);
        }
        Self::accepts(stack).filter(|slot| slot.allowed(kind))
    }

    // The payload alone is sufficient to validate a stored slot. A live
    // exchange must additionally check the actual kind via accepts_for.
    pub(super) fn payload(stack: Stack) -> Option<Self> {
        Self::accepts(stack).or_else(|| carpet_color(stack).map(|_| Self::Armor))
    }

    pub fn allowed(self, kind: Creature) -> bool {
        match self {
            Self::Saddle => {
                kind.horse_mount() && !matches!(kind, Creature::Llama | Creature::TraderLlama)
            }
            Self::Armor => matches!(kind, Creature::Horse | Creature::ZombieHorse),
        }
    }

    pub fn accepts(stack: Stack) -> Option<Self> {
        if stack.count != 1 {
            return None;
        }
        if stack.id == 329 {
            return (stack.meta == 0).then_some(Self::Saddle);
        }
        let material = Armor::from_item(stack.id)?;
        (stack.meta == 0 || (material == Armor::Leather && stack.meta <= 0x100_0000))
            .then_some(Self::Armor)
    }
}

fn carpet_color(stack: Stack) -> Option<u8> {
    (stack.id == 171 && stack.count == 1 && stack.meta < 16).then_some(stack.meta as u8)
}

#[derive(Debug, Default, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Tack {
    pub saddle: Option<Stack>,
    pub armor: Option<Stack>,
}

impl Tack {
    pub fn carpet(self) -> Option<u8> {
        carpet_color(self.armor?)
    }

    pub(super) fn fits(self, kind: Creature) -> bool {
        [TackSlot::Saddle, TackSlot::Armor].into_iter().all(|slot| {
            self.get(slot)
                .is_none_or(|stack| TackSlot::accepts_for(kind, stack) == Some(slot))
        })
    }

    pub fn valid(self) -> bool {
        [TackSlot::Saddle, TackSlot::Armor].into_iter().all(|slot| {
            self.get(slot)
                .is_none_or(|stack| TackSlot::payload(stack) == Some(slot))
        })
    }

    pub fn get(self, slot: TackSlot) -> Option<Stack> {
        match slot {
            TackSlot::Saddle => self.saddle,
            TackSlot::Armor => self.armor,
        }
    }

    pub fn material(self) -> Option<Armor> {
        Armor::from_item(self.armor?.id)
    }

    /// Exchange exactly what was displayed. A second player taking or
    /// changing the equipment invalidates the click without moving the cursor.
    pub(in crate::life) fn exchange(
        &mut self,
        slot: TackSlot,
        seen: Option<Stack>,
        cursor: &mut Option<Stack>,
    ) -> bool {
        if self.get(slot) != seen
            || *cursor == seen
            || cursor.is_some_and(|s| TackSlot::payload(s) != Some(slot))
        {
            return false;
        }
        let target = match slot {
            TackSlot::Saddle => &mut self.saddle,
            TackSlot::Armor => &mut self.armor,
        };
        std::mem::swap(target, cursor);
        true
    }
}
