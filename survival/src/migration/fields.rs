//! Inspect the input while object members are still distinct. Do not build
//! a second copy of a portable world's terrain or convert IDs through f64.
use crate::life::{Explorer, Life};
use rustcraft_voxel::player::Player;
use serde::{
    Deserialize,
    de::{DeserializeSeed, Deserializer, Error, MapAccess, SeqAccess, Visitor},
};
use serde_json::Value;
use std::{borrow::Cow, cell::Cell, collections::HashSet, fmt, io, sync::LazyLock};

// These writers omit optional collections when empty. The fields emitted
// even for an empty record (including explicit nulls) are required for a
// current checkpoint. Earlier schemas keep their own field rules, so adding
// a required field with the next schema never invalidates an older world.
static EXPLORER: LazyLock<Value> =
    LazyLock::new(|| serde_json::to_value(Explorer::default()).expect("empty explorer"));
static LIFE: LazyLock<Value> =
    LazyLock::new(|| serde_json::to_value(Life::default()).expect("empty layer"));
static PLAYER: LazyLock<Value> = LazyLock::new(|| {
    serde_json::to_value(Player::from_pose([0.; 3], 0., 0., 0)).expect("empty player")
});

#[derive(Clone, Copy)]
enum At {
    Root,
    Slot,
    Parked,
    Sharing,
    Guests,
    Roster,
    Pairs(&'static Value),
    Pair(&'static Value),
    Record(&'static Value),
    // A nonempty payload can be guarded by [tag, record, ...]. Its typed
    // decoder checks the tag and the relation to the remaining elements.
    Guarded(&'static Value),
    Other,
}

impl At {
    fn member(self, name: &str) -> Self {
        use At::*;
        match (self, name) {
            (Root, "info" | "slot") => Slot,
            (Root, "sharing") => Sharing,
            (Sharing, "guests") => Guests,
            (Guests, "records") => Roster,
            (Root, "explorers") => Pairs(&EXPLORER),
            (Root, "players") => Pairs(&PLAYER),
            (Root | Slot, "life") | (Parked, _) => Record(&LIFE),
            (Root | Slot, "other_life") => Parked,
            (Root | Slot, "explorer") => Record(&EXPLORER),
            (Root | Slot, "player") => Record(&PLAYER),
            (Record(template), key @ ("alchemy" | "machines" | "fleet")) => {
                template.get(key).map_or(Other, Guarded)
            }
            (Record(template) | Guarded(template), key) => template.get(key).map_or(Other, Record),
            _ => Other,
        }
    }

    fn element(self, index: usize) -> Self {
        match self {
            Self::Roster => Self::Slot,
            Self::Pairs(row) => Self::Pair(row),
            Self::Pair(row) | Self::Guarded(row) if index == 1 => Self::Record(row),
            _ => Self::Other,
        }
    }
}

#[derive(Deserialize)]
#[serde(transparent)]
struct Key<'a>(#[serde(borrow)] Cow<'a, str>);

#[derive(Clone, Copy)]
struct Scan<'a> {
    at: At,
    missing: &'a Cell<Option<&'static str>>,
}

impl<'de> DeserializeSeed<'de> for Scan<'_> {
    type Value = ();

    fn deserialize<D: Deserializer<'de>>(self, d: D) -> Result<(), D::Error> {
        d.deserialize_any(self)
    }
}

impl<'de> Visitor<'de> for Scan<'_> {
    type Value = ();

    fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str("an unambiguous save record")
    }

    fn visit_map<A: MapAccess<'de>>(self, mut map: A) -> Result<(), A::Error> {
        let mut names = HashSet::new();
        let mut current = false;
        while let Some(Key(name)) = map.next_key::<Key>()? {
            let marker = matches!(self.at, At::Root) && name == "schema";
            let at = self.at.member(&name);
            if !names.insert(name) {
                return Err(A::Error::custom(
                    "Duplicate saved field. Restore a complete backup.",
                ));
            }
            if marker {
                // Schema itself requires unique fields and unique dimensions.
                current = map.next_value::<super::Schema>()?.data_version == super::CURRENT;
            } else {
                map.next_value_seed(Self { at, ..self })?;
            }
        }
        if let At::Record(Value::Object(fields)) | At::Guarded(Value::Object(fields)) = self.at
            && self.missing.get().is_none()
            && let Some(key) = fields.keys().find(|key| !names.contains(key.as_str()))
        {
            self.missing.set(Some(key));
        }
        // The marker may be the last member. Never depend on JSON ordering.
        if current && let Some(key) = self.missing.get() {
            return Err(A::Error::custom(format!(
                "Missing saved field {key}. Restore a complete backup."
            )));
        }
        Ok(())
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<(), A::Error> {
        if matches!(self.at, At::Record(Value::Object(_))) {
            self.missing.set(Some("names in a positional record"));
        }
        let mut index = 0;
        while seq
            .next_element_seed(Self {
                at: self.at.element(index),
                ..self
            })?
            .is_some()
        {
            index += 1;
        }
        Ok(())
    }

    fn visit_bool<E>(self, _: bool) -> Result<(), E> {
        Ok(())
    }
    fn visit_i64<E>(self, _: i64) -> Result<(), E> {
        Ok(())
    }
    fn visit_u64<E>(self, _: u64) -> Result<(), E> {
        Ok(())
    }
    fn visit_f64<E>(self, _: f64) -> Result<(), E> {
        Ok(())
    }
    fn visit_str<E>(self, _: &str) -> Result<(), E> {
        Ok(())
    }
    fn visit_unit<E>(self) -> Result<(), E> {
        Ok(())
    }
}

pub(super) fn check(bytes: &[u8]) -> io::Result<()> {
    Scan {
        at: At::Root,
        missing: &Cell::new(None),
    }
    .deserialize(&mut serde_json::Deserializer::from_slice(bytes))?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn duplicate_members_are_rejected_before_json_normalization() {
        for bytes in [
            r#"{"names":{"1":"first","\u0031":"second"}}"#,
            r#"{"records":[{"tag":{"id":1,"id":2}}]}"#,
            r#"{"owners":{"18446744073709551615":true,"18446744073709551615":false}}"#,
        ] {
            let error = check(bytes.as_bytes()).unwrap_err();
            assert!(error.to_string().contains("Duplicate saved field"));
        }
        check(br#"{"a":{"1":1},"b":{"1":2},"n":18446744073709551615}"#).unwrap();
    }

    #[test]
    fn profile_fields_are_required_in_every_versioned_container_including_parked_and_offline() {
        let player = &*PLAYER;
        let explorer = &*EXPLORER;
        let life = &*LIFE;
        let mut root = json!({
            "info":{"life":life, "explorer":explorer, "player":player},
            "slot":{"life":life, "other_life":{"Nether":life}, "explorer":explorer},
            "sharing":{"guests":{"records":[{"player":player,"explorer":explorer}]}},
            "life":life, "other_life":{"End":life}, "explorers":[[42,explorer]], "players":[[42,player]],
            "schema":{"data_version":super::super::CURRENT,"registry":super::super::REGISTRY}
        });
        check(&serde_json::to_vec(&root).unwrap()).unwrap();
        for (path, key) in [
            ("/info/explorer", "ender"),
            ("/info/player", "descent"),
            ("/slot/explorer/gear", "offhand"),
            ("/slot/life/environment", "chests"),
            ("/slot/other_life/Nether", "fleet"),
            ("/sharing/guests/records/0/explorer", "gear"),
            ("/sharing/guests/records/0/player", "velocity"),
            ("/explorers/0/1", "bed"),
            ("/players/0/1", "grounded"),
            ("/other_life/End", "machines"),
            ("/life", "environment"),
        ] {
            let object = root.pointer_mut(path).unwrap().as_object_mut().unwrap();
            let value = object.remove(key).unwrap();
            let bytes = serde_json::to_vec(&root).unwrap();
            let error = check(&bytes).unwrap_err();
            assert!(error.to_string().contains(key), "{path} {error}");
            root.pointer_mut(path).unwrap()[key] = value;
        }
    }

    #[test]
    fn tagged_records_still_require_their_contents_and_unique_keys() {
        let mut root = json!({
            "schema":{"data_version":super::super::CURRENT, "registry":super::super::REGISTRY},
            "life": &*LIFE,
        });
        for (name, key) in [
            ("alchemy", "bottles"),
            ("machines", "nodes"),
            ("fleet", "crafts"),
        ] {
            let payload = root["life"][name].take();
            root["life"][name] = match name {
                "alchemy" => json!(["projectile_contents", payload]),
                _ => json!(["guarded_cargo", payload, [[264, 0]]]),
            };
            check(&serde_json::to_vec(&root).unwrap()).unwrap();
            let mut broken = root.clone();
            broken["life"][name][1]
                .as_object_mut()
                .unwrap()
                .remove(key)
                .unwrap();
            assert!(check(&serde_json::to_vec(&broken).unwrap()).is_err());
        }
    }
}
