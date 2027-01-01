//! Binary snapshots contain four fields. The selected stand's fuel
//! travels separately.
//! A guarded save prevents an older build silently discarding that fuel.
use super::*;
use serde::{Deserializer, Serializer, de::Error};

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Contents {
    bottles: [Option<Stack>; 3],
    #[serde(deserialize_with = "Option::deserialize")]
    ingredient: Option<Stack>,
    remaining: u16,
    #[serde(deserialize_with = "Option::deserialize")]
    active_ingredient: Option<u16>,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Paid {
    brewing_stand: Contents,
    fuel: BrewFuel,
}

impl BrewingStand {
    fn guarded(&self) -> bool {
        self.fuel != BrewFuel::default() || self.bottles.iter().flatten().any(|s| s.id == GLASS)
    }

    /// Pre-existing saves can hold old numeric potion metadata that
    /// current recipes cannot use. It must remain possible to take it.
    fn valid(&self) -> bool {
        self.fuel.valid()
            && self.remaining <= BREW_TICKS
            && self
                .bottles
                .iter()
                .flatten()
                .all(|&s| s.count == 1 && (s.id == 373 || holder(s)))
            && self
                .ingredient
                .is_none_or(|s| ingredient(s) || s == Stack::one(GLASS))
            && self
                .active_ingredient
                .is_none_or(|id| ingredient(Stack::one(id)))
            && (self.remaining == 0
                || (self.active_ingredient == self.ingredient.map(|s| s.id)
                    && self.brewable_bottles() > 0))
    }
}

impl Serialize for BrewingStand {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let contents = Contents {
            bottles: self.bottles,
            ingredient: self.ingredient,
            remaining: self.remaining,
            active_ingredient: self.active_ingredient,
        };
        if serializer.is_human_readable() && self.guarded() {
            Paid {
                brewing_stand: contents,
                fuel: self.fuel,
            }
            .serialize(serializer)
        } else {
            contents.serialize(serializer)
        }
    }
}

impl<'de> Deserialize<'de> for BrewingStand {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        #[serde(untagged)]
        enum Stored {
            Legacy(Contents),
            Paid(Paid),
        }
        let human = deserializer.is_human_readable();
        let (contents, fuel, tagged) = if human {
            match Stored::deserialize(deserializer)? {
                Stored::Legacy(contents) => (contents, BrewFuel::default(), false),
                Stored::Paid(paid) => (paid.brewing_stand, paid.fuel, true),
            }
        } else {
            (
                Contents::deserialize(deserializer)?,
                BrewFuel::default(),
                false,
            )
        };
        let mut stand = Self {
            bottles: contents.bottles,
            ingredient: contents.ingredient,
            remaining: contents.remaining,
            active_ingredient: contents.active_ingredient,
            fuel,
        };
        // Old saves may have paid for a recipe the live stand no longer accepts.
        // Cancel just that timer and leave the bottles, ingredient and fuel intact.
        if human
            && (1..=BREW_TICKS).contains(&stand.remaining)
            && let Some(id) = stand.active_ingredient
            && stand.ingredient.is_some_and(|s| s.id == id)
            && stand.brewable_bottles() == 0
            && stand.bottles.iter().flatten().any(|s| {
                crate::alchemy::bottle_meta(*s)
                    .and_then(|m| crate::alchemy::mix(m, id))
                    .is_some()
            })
        {
            stand.remaining = 0;
            stand.active_ingredient = None;
        }
        if !stand.valid() || (human && stand.guarded() && !tagged) {
            return Err(D::Error::custom("invalid brewing stand inventory or timer"));
        }
        Ok(stand)
    }
}
