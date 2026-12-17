//! Keep fall state in JSON saves, including a save between physics steps.
//! Binary snapshots and protocol frames retain the old zero-byte layout.
use serde::{Deserialize, Deserializer, Serialize, Serializer};

pub fn serialize<S: Serializer, T: Serialize>(value: &T, s: S) -> Result<S::Ok, S::Error> {
    if s.is_human_readable() {
        value.serialize(s)
    } else {
        s.serialize_unit()
    }
}

pub fn deserialize<'de, D: Deserializer<'de>, T: Deserialize<'de> + Default>(
    d: D,
) -> Result<T, D::Error> {
    if d.is_human_readable() {
        T::deserialize(d)
    } else {
        <()>::deserialize(d).map(|_| T::default())
    }
}
