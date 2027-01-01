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

    pub fn nautilus(id: u16) -> Option<Self> {
        match id {
            526 => Some(Self::Copper),
            527 => Some(Self::Iron),
            528 => Some(Self::Golden),
            529 => Some(Self::Diamond),
            530 => Some(Self::Netherite),
            _ => None,
        }
    }

    /// Both sets share defenses, but their items fit different bodies.
    pub fn of(id: u16) -> Option<Self> {
        Self::from_item(id).or_else(|| Self::nautilus(id))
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
        if !(1..=8).contains(&pigments.len()) {
            return None;
        }
        let previous = match stack.id {
            298..=301 => stack.leather_tint(),
            703 => stack.wolf_tint(),
            id if id == Self::Leather as u16 => Self::tint(stack),
            _ => return None,
        };
        let mut sum = [0u32; 3];
        let mut brightness = 0u32;
        let mut count = 0;
        for color in pigments.iter().copied().chain(previous) {
            count += 1;
            brightness += u32::from(*color.iter().max().unwrap());
            for (s, c) in sum.iter_mut().zip(color) {
                *s += u32::from(c);
            }
        }
        let denominator = count * (*sum.iter().max().unwrap()).max(1);
        stack.with_armor_tint(sum.map(|s| ((s * brightness + denominator / 2) / denominator) as u8))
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
        if kind == Creature::HappyGhast {
            return harness_color(stack).map(|_| Self::Armor);
        }
        if Self::can_decorate(kind) {
            return carpet_color(stack).map(|_| Self::Armor);
        }
        Self::accepts(stack).filter(|slot| {
            slot.allowed(kind)
                && (*slot != Self::Armor || kind.nautilus() == Armor::nautilus(stack.id).is_some())
        })
    }

    // The payload alone is sufficient to validate a stored slot. A live
    // exchange must additionally check the actual kind via accepts_for.
    pub(in crate::life::wildlife) fn payload(stack: Stack) -> Option<Self> {
        Self::accepts(stack).or_else(|| {
            carpet_color(stack)
                .or_else(|| harness_color(stack))
                .map(|_| Self::Armor)
        })
    }

    pub fn allowed(self, kind: Creature) -> bool {
        match self {
            Self::Saddle => {
                kind.tack_mount()
                    && !matches!(
                        kind,
                        Creature::Llama | Creature::TraderLlama | Creature::HappyGhast
                    )
            }
            Self::Armor => {
                kind.nautilus() || matches!(kind, Creature::Horse | Creature::ZombieHorse)
            }
        }
    }

    pub fn accepts(stack: Stack) -> Option<Self> {
        if stack.count != 1 {
            return None;
        }
        if stack.id == 329 {
            return (stack.meta == 0).then_some(Self::Saddle);
        }
        let material = Armor::of(stack.id)?;
        (stack.meta == 0 || (material == Armor::Leather && stack.meta <= 0x100_0000))
            .then_some(Self::Armor)
    }
}

fn harness_color(stack: Stack) -> Option<u8> {
    (stack.id == 708 && stack.count == 1 && stack.meta < 16).then_some(stack.meta as u8)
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
    pub fn harness(self) -> Option<u8> {
        harness_color(self.armor?)
    }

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

    pub(in crate::life) fn knockback_scale(self) -> f32 {
        if self
            .armor
            .is_some_and(|s| Armor::nautilus(s.id) == Some(Armor::Netherite))
        {
            // The shell itself already reduces impulses to 70%.
            0.6 / 0.7
        } else {
            self.material().map_or(1., Armor::knockback_scale)
        }
    }

    pub fn material(self) -> Option<Armor> {
        Armor::of(self.armor?.id)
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

#[cfg(test)]
mod ocean {
    use super::*;

    #[test]
    fn nautilus_plates_use_distinct_nonstackable_items_in_the_body_slot() {
        let pieces = crate::creative::search("Nautilus Armor").collect::<Vec<_>>();
        assert_eq!(pieces.len(), 5);
        for (id, name, material) in [
            (526, "Copper", Armor::Copper),
            (527, "Iron", Armor::Iron),
            (528, "Golden", Armor::Golden),
            (529, "Diamond", Armor::Diamond),
            (530, "Netherite", Armor::Netherite),
        ] {
            let stack = Stack::one(id);
            let item = crate::item(id).unwrap();
            assert_eq!((item.limit, item.wear, item.fuel), (1, 0, 0));
            assert_eq!(item.name, format!("{name} Nautilus Armor"));
            assert!(pieces.iter().any(|(_, s, _)| *s == stack));
            assert!(stack.valid());
            assert!(stack.valid_for_transfer());
            assert!(stack.requires_block_palette());
            assert_eq!(
                Tack {
                    saddle: None,
                    armor: Some(stack)
                }
                .material(),
                Some(material)
            );
            for kind in [Creature::Nautilus, Creature::ZombieNautilus] {
                assert_eq!(TackSlot::accepts_for(kind, stack), Some(TackSlot::Armor));
                assert_eq!(
                    TackSlot::accepts_for(kind, Stack::one(329)),
                    Some(TackSlot::Saddle)
                );
                assert_eq!(
                    TackSlot::accepts_for(kind, Stack::one(material as u16)),
                    None
                );
                for forged in [
                    Stack { count: 2, ..stack },
                    Stack { meta: 1, ..stack },
                    Stack {
                        meta: u64::MAX,
                        ..stack
                    },
                ] {
                    assert!(!forged.valid());
                    assert!(!forged.valid_for_transfer());
                    let mut bag = crate::Inventory::default();
                    assert_eq!(bag.insert(forged), Some(forged));
                    assert_eq!(bag, crate::Inventory::default());
                    assert_eq!(TackSlot::accepts_for(kind, forged), None);
                }
            }
            for other in [
                Creature::Horse,
                Creature::ZombieHorse,
                Creature::Llama,
                Creature::Pig,
            ] {
                assert_eq!(TackSlot::accepts_for(other, stack), None);
            }
        }
    }
}
