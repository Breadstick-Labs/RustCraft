//! Per-species view codes. Existing sheep dyes, horse tack, job, fish,
//! bee and shell encodings stay in their domain modules.
use super::Creature;

impl Creature {
    /// Ordered as saved. The first value also applies to unmarked older saves.
    pub fn coats(self) -> &'static [&'static str] {
        use Creature::*;
        match self {
            Pig | Cow | Chicken | Frog => &["Temperate", "Warm", "Cold"],
            Mooshroom => &["Red", "Brown"],
            Fox => &["Red", "Snow"],
            Wolf => &[
                "Pale", "Ashen", "Black", "Chestnut", "Rusty", "Snowy", "Spotted", "Striped",
                "Woods",
            ],
            Axolotl => &["Leucistic", "Wild", "Gold", "Cyan", "Blue"],
            Cat => &[
                "Tabby",
                "Black",
                "BritishShorthair",
                "Calico",
                "Jellie",
                "Persian",
                "Ragdoll",
                "Red",
                "Siamese",
                "Tuxedo",
                "White",
            ],
            CopperGolem => &["Unoxidized", "Exposed", "Weathered", "Oxidized"],
            Goat => &["Both", "Left", "Right", "Hornless"],
            IronGolem => &["Uncracked", "Low", "Medium", "High"],
            Llama | TraderLlama => &["Creamy", "White", "Brown", "Gray"],
            Panda => &[
                "Default",
                "Lazy",
                "Worried",
                "Playful",
                "Brown",
                "Weak",
                "Aggressive",
            ],
            Parrot => &["Red", "Blue", "Green", "Cyan", "Gray"],
            Rabbit => &[
                "Brown",
                "White",
                "Black",
                "WhiteSplotched",
                "Gold",
                "Salt",
                "Toast",
                "Killer",
            ],
            ZombieNautilus => &["Regular", "Coral"],
            Pillager | Vindicator => &["Regular", "Captain"],
            SnowGolem | Bogged => &["Normal", "Sheared"],
            Slime => &["Large", "SemiLarge", "Medium"],
            MagmaCube => &["Big", "Medium"],
            _ => &[],
        }
    }

    pub fn voices(self) -> &'static [&'static str] {
        use Creature::*;
        match self {
            Cat => &["Classic", "Royal"],
            Chicken => &["Classic", "Picky"],
            Cow => &["Classic", "Moody"],
            Pig => &["Classic", "Big", "Mini"],
            Goat => &["Normal", "Screaming"],
            Wolf => &["Classic", "Angry", "Big", "Cute", "Grumpy", "Puglin", "Sad"],
            _ => &[],
        }
    }

    pub fn bondable(self) -> bool {
        use Creature::*;
        matches!(
            self,
            Cat | Donkey
                | Fox
                | Llama
                | Mule
                | Nautilus
                | Ocelot
                | Parrot
                | SkeletonHorse
                | TraderLlama
                | Wolf
                | ZombieHorse
                | ZombieNautilus
        )
    }

    /// Dependent pets can inherit trust. A foal still has to grow before
    /// an adult mount can be tamed or equipped.
    pub fn bondable_at(self, young: bool) -> bool {
        self.bondable()
            && (!young || matches!(self, Self::Cat | Self::Wolf | Self::Fox | Self::Ocelot))
    }

    pub fn coats_at(self, young: bool) -> &'static [&'static str] {
        if young
            && matches!(
                self,
                Self::Frog | Self::Slime | Self::MagmaCube | Self::Pillager | Self::Vindicator
            )
        {
            &[]
        } else {
            self.coats()
        }
    }

    /// Keep cosmetic choices out of the mesh cache when only the voice differs.
    /// A visible collar does not grant ownership or access to a mount.
    pub fn appearance(self, code: u8, young: bool) -> u8 {
        if self == Self::SulfurCube {
            return if !young && self.swallowed(code).is_some() {
                code & 31
            } else {
                0
            };
        }
        let coat = code & 15;
        let skin = if usize::from(coat) < self.coats_at(young).len() {
            coat
        } else {
            0
        };
        skin | if self.bondable_at(young) || self == Self::CopperGolem && !young {
            code & 16
        } else {
            0
        }
    }

    pub fn voice(self, code: u8) -> u8 {
        let voice = code >> 5;
        if usize::from(voice) < self.voices().len() {
            voice
        } else {
            0
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn bond_and_voice_never_select_a_different_skin() {
        for &k in Creature::ALL {
            assert!(k.voices().len() <= 8 && k.coats().len() <= 16);
            for small in [false, true] {
                for code in 0..=u8::MAX {
                    let base = k.appearance(code, small);
                    if k == Creature::SulfurCube {
                        let swallowed = !small && k.swallowed(code).is_some();
                        assert_eq!(base, if swallowed { code & 31 } else { 0 });
                        continue;
                    }
                    assert_eq!(k.appearance(code & 15, small), base & 15);
                    assert_eq!(k.appearance(base, small), base);
                    assert_eq!(
                        base & 16 != 0,
                        (if small {
                            matches!(
                                k,
                                Creature::Cat | Creature::Wolf | Creature::Fox | Creature::Ocelot
                            )
                        } else {
                            k.bondable() || k == Creature::CopperGolem
                        }) && code & 16 != 0,
                        "{k:?} young={small} code={code}"
                    );
                    assert_eq!(k.voice(code & !31), k.voice(code));
                }
            }
        }
    }
}
