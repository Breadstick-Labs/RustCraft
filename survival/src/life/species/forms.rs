//! Per-species view codes. Existing sheep dyes, horse tack, job, fish,
//! bee and shell encodings stay in their domain modules.
use super::Creature;

impl Creature {
    /// Ordered as saved. The first value also applies to unmarked older saves.
    pub fn coats(self) -> &'static [&'static str] {
        use Creature::*;
        match self {
            k if k.is_display() => &super::super::form::DisplayPose::NAMES,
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
            && (!young
                || matches!(
                    self,
                    Self::Cat | Self::Wolf | Self::Fox | Self::Ocelot | Self::Nautilus
                ))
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
}

#[test]
fn each_named_voice_can_be_chosen_without_repainting_the_animal() {
    use crate::life::Form;
    for &kind in Creature::ALL {
        for voice in 0..kind.voices().len() as u8 {
            for coat in 0..kind.coats().len() as u8 {
                let chosen = Form::breed(kind, coat, voice);
                assert_eq!((chosen.coat(), chosen.voice()), (coat, voice), "{kind:?}");
            }
        }
    }
}
