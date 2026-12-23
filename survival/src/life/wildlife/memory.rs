//! The first wildlife saves contained just a numeric map of creature IDs.
//! A retired guard still owns its spawn point. Protect that record, and
//! animal progress unknown to earlier builds, even with no actors in view.
use super::{Brain, sentries::Sentries};
use serde::{
    Deserialize, Deserializer, Serialize, Serializer,
    de::{Error, MapAccess, SeqAccess, Visitor, value::MapAccessDeserializer},
};
use std::{
    collections::BTreeMap,
    ops::{Deref, DerefMut},
};

type Actors = BTreeMap<u64, Brain>;
const TAG: &str = "wildlife_v1";

#[derive(Clone, Debug, Default)]
pub(in crate::life) struct Brains {
    by_id: Actors,
    pub(in crate::life) sentries: Sentries,
}

impl Deref for Brains {
    type Target = Actors;

    fn deref(&self) -> &Actors {
        &self.by_id
    }
}

impl DerefMut for Brains {
    fn deref_mut(&mut self) -> &mut Actors {
        &mut self.by_id
    }
}

impl Brains {
    fn extended(&self) -> bool {
        !self.sentries.empty()
            || self
                .values()
                .any(|b| b.digging.is_some() || b.nest_wait.is_some())
    }
}

impl Serialize for Brains {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        if serializer.is_human_readable() && !self.extended() {
            self.by_id.serialize(serializer)
        } else {
            (TAG, &self.by_id, &self.sentries).serialize(serializer)
        }
    }
}

impl<'de> Deserialize<'de> for Brains {
    fn deserialize<D: Deserializer<'de>>(de: D) -> Result<Self, D::Error> {
        if !de.is_human_readable() {
            let (tag, by_id, sentries) = <(String, Actors, Sentries)>::deserialize(de)?;
            if tag != TAG {
                return Err(D::Error::custom("unknown wildlife tag"));
            }
            return Ok(Self { by_id, sentries });
        }
        struct Read;
        impl<'de> Visitor<'de> for Read {
            type Value = Brains;

            fn expecting(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
                f.write_str("creature map or tagged wildlife record")
            }

            fn visit_map<A: MapAccess<'de>>(self, map: A) -> Result<Brains, A::Error> {
                let state = Brains {
                    by_id: Actors::deserialize(MapAccessDeserializer::new(map))?,
                    ..Default::default()
                };
                if state.extended() {
                    return Err(A::Error::custom("missing wildlife tag"));
                }
                Ok(state)
            }

            fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<Brains, A::Error> {
                if seq.next_element::<String>()?.as_deref() != Some(TAG) {
                    return Err(A::Error::custom("unknown wildlife tag"));
                }
                let state = Brains {
                    by_id: seq
                        .next_element()?
                        .ok_or_else(|| A::Error::custom("missing creature map"))?,
                    sentries: seq
                        .next_element()?
                        .ok_or_else(|| A::Error::custom("missing sentry record"))?,
                };
                if seq.next_element::<serde::de::IgnoredAny>()?.is_some() || !state.extended() {
                    return Err(A::Error::custom("invalid wildlife record"));
                }
                Ok(state)
            }
        }
        de.deserialize_any(Read)
    }
}

#[cfg(test)]
mod tests {
    use super::super::{Creature, Mob};
    use super::*;
    use serde_json::{from_value, json, to_value};

    #[test]
    fn only_new_wildlife_progress_needs_a_new_reader() {
        let mut state = Brains::default();
        assert_eq!(to_value(&state).unwrap(), json!({}));
        state.insert(
            17,
            Brain::new(Mob::unowned(Creature::Turtle, [1.; 3], false), 21),
        );
        let old = serde_json::to_vec(&state.by_id).unwrap();
        assert_eq!(old, serde_json::to_vec(&state).unwrap());
        let mut state: Brains = serde_json::from_slice(&old).unwrap();
        state.get_mut(&17).unwrap().nest_wait = Some(6);
        let tagged = to_value(&state).unwrap();
        assert_eq!(tagged[0], TAG);
        assert!(from_value::<Actors>(tagged.clone()).is_err());
        assert_eq!(
            from_value::<Brains>(tagged.clone()).unwrap()[&17].nest_wait,
            Some(6)
        );
        let empty = to_value(Sentries::default()).unwrap();
        for bad in [
            tagged[1].clone(),
            json!([TAG, tagged[1]]),
            json!([TAG, {}, empty]),
            json!(["wildlife_v2", tagged[1], empty]),
            json!([TAG, tagged[1], empty, null]),
        ] {
            assert!(from_value::<Brains>(bad).is_err());
        }
    }
}
