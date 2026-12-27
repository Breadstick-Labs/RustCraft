//! Old worlds stored an untagged map. A live coating or cloud needs a
//! reader that will restore it. Stop older builds before they strip it.
use super::*;
use serde::{
    Deserializer, Serializer,
    de::{Error, MapAccess, SeqAccess, Visitor, value::MapAccessDeserializer},
};

const TAG: &str = "projectile_contents";

pub(in crate::life) fn serialize<S: Serializer>(
    state: &Alchemy,
    serializer: S,
) -> Result<S::Ok, S::Error> {
    if serializer.is_human_readable() && state.extended() {
        (TAG, state).serialize(serializer)
    } else {
        state.serialize(serializer)
    }
}

impl Alchemy {
    fn extended(&self) -> bool {
        !self.payloads.is_empty()
            || !self.clouds.is_empty()
            || !self.powder.is_empty()
            || !self.powder_phase.is_empty()
            || !self.conditions.is_empty()
            || !self.armor_wounds.is_empty()
            || !self.witch_damage.is_empty()
            || !self.last_fire.is_empty()
            || !self.reactions.is_empty()
            || !self.closed_water.is_empty()
            || !self.approaches.is_empty()
            || !self.rods.is_empty()
    }
}

pub(in crate::life) fn deserialize<'de, D: Deserializer<'de>>(de: D) -> Result<Alchemy, D::Error> {
    struct Read;
    impl<'de> Visitor<'de> for Read {
        type Value = Alchemy;
        fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
            f.write_str("alchemy or a tagged set of projectile contents")
        }
        fn visit_map<A: MapAccess<'de>>(self, map: A) -> Result<Alchemy, A::Error> {
            let state = Alchemy::deserialize(MapAccessDeserializer::new(map))?;
            if state.extended() {
                return Err(A::Error::custom("missing projectile tag"));
            }
            Ok(state)
        }
        fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Alchemy, A::Error> {
            if seq.next_element::<String>()?.as_deref() != Some(TAG) {
                return Err(A::Error::custom("unknown projectile tag"));
            }
            let state = seq
                .next_element::<Alchemy>()?
                .ok_or_else(|| A::Error::custom("missing projectile contents"))?;
            if seq.next_element::<serde::de::IgnoredAny>()?.is_some() || !state.extended() {
                return Err(A::Error::custom("invalid projectile record"));
            }
            Ok(state)
        }
    }
    let mut result = if de.is_human_readable() {
        de.deserialize_any(Read)?
    } else {
        Alchemy::deserialize(de)?
    };
    if result
        .payloads
        .iter()
        .any(|(id, &stack)| !payload(stack) || result.bottles.contains_key(id))
        || result
            .conditions
            .iter()
            .any(|(id, c)| c.cold >= 220 || c.resistance >= 5 || (!result.affected.contains_key(id) && !c.hearts.is_some_and(|h|h.apple))
            || c.hearts.is_some_and(|h| h.fraction >= armor::HP || if h.apple {
                !(1..=16).contains(&h.points) || !(1..=2400).contains(&h.ticks)
            } else {
                !(1..=8).contains(&h.points) || !(1..=100).contains(&h.ticks)
            }))
        || result.armor_wounds.iter().any(|(&id,&value)|id==0 || !(1..armor::HP).contains(&value))
        || result.witch_damage.values().any(|fraction| !(1..100).contains(fraction))
        // Prior saves counted up to 179 before resetting to 140.
        || result.powder.values().any(|ticks| !(1..180).contains(ticks))
        || result.rods.values().any(|r| !(1..=3).contains(&r.lure.max(r.luck)))
        || result.powder_phase.iter().any(|(&id,&phase)| id == 0 || phase >= 40)
        || !result.valid_reactions()
        || result.clouds.iter().any(|c| !c.valid())
    {
        return Err(D::Error::custom("invalid projectile contents"));
    }
    // A recorded obstruction wins over a conflicting idle deadline.
    // A real retry already cleared the previous latch on its first tick.
    result
        .approaches
        .retain(|id, _| !result.closed_water.contains_key(id));
    Ok(result)
}
