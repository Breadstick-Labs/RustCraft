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
    Layer,
    Rules,
    Environment,
    Sharing,
    Guests,
    Roster,
    Pairs(&'static Self),
    Pair(&'static Self),
    Explorer,
    Player,
    Journal,
    Journey,
    Gear,
    Furnishings,
    Record(&'static Value),
    // A nonempty payload can be guarded by [tag, record, ...]. Its typed
    // decoder checks the tag and the relation to the remaining elements.
    Guarded(&'static Value),
    Actors,
    Containers(&'static str),
    Container(&'static str),
    Actor,
    Other,
}

impl At {
    fn template(self) -> Option<&'static Value> {
        match self {
            Self::Layer => Some(&LIFE),
            Self::Rules => Some(&LIFE["rules"]),
            Self::Environment => Some(&LIFE["environment"]),
            Self::Explorer => Some(&EXPLORER),
            Self::Player => Some(&PLAYER),
            Self::Journal => Some(&EXPLORER["journal"]),
            Self::Journey => Some(&EXPLORER["journey"]),
            Self::Gear => Some(&EXPLORER["gear"]),
            Self::Furnishings => Some(&LIFE["furnishings"]),
            Self::Record(row) | Self::Guarded(row) => Some(row),
            _ => None,
        }
    }

    fn member(self, name: &str) -> Self {
        use At::*;
        match (self, name) {
            (Root, "info" | "slot") => Slot,
            (Root, "sharing") => Sharing,
            (Sharing, "guests") => Guests,
            (Guests, "records") => Roster,
            (Root, "explorers") => Pairs(&Explorer),
            (Root, "players") => Pairs(&Player),
            (Root | Slot, "life") | (Parked, _) => Layer,
            (Layer, "rules") => Rules,
            (Layer, "environment") => Environment,
            (Root | Slot, "other_life") => Parked,
            (Root | Slot, "explorer") => Explorer,
            (Root | Slot, "player") => Player,
            (Explorer, "journal") => Journal,
            (Explorer, "journey") => Journey,
            (Explorer, "gear") => Gear,
            (Layer, "furnishings") => Furnishings,
            (Layer, "entities") => Actors,
            (Layer, "lodged_arrows") => Containers("arrow"),
            (Record(_), "shoulders") => Containers("bird"),
            (Container(key), _) if key == name => Actor,
            (Layer, key @ ("alchemy" | "machines" | "fleet")) => {
                LIFE.get(key).map_or(Other, Guarded)
            }
            _ => self
                .template()
                .and_then(|record| record.get(name))
                .map_or(Other, Record),
        }
    }

    fn element(self, index: usize) -> Self {
        match self {
            Self::Roster => Self::Slot,
            Self::Actors => Self::Actor,
            Self::Containers(key) => Self::Container(key),
            Self::Pairs(row) => Self::Pair(row),
            Self::Pair(row) if index == 1 => *row,
            Self::Guarded(row) if index == 1 => Self::Record(row),
            _ => Self::Other,
        }
    }
}

#[derive(Deserialize)]
#[serde(transparent)]
struct Key<'a>(#[serde(borrow)] Cow<'a, str>);

// A schema marker can follow all of the layers. Keep only the first
// missing field from each writing convention until we see the whole root.
#[derive(Default)]
struct Missing {
    common: Cell<Option<&'static str>>,
    before_forms: Cell<Option<&'static str>>,
    named_forms: Cell<Option<&'static str>>,
    since_v4: Cell<Option<&'static str>>,
}

impl Missing {
    fn require(
        slot: &Cell<Option<&'static str>>,
        names: &HashSet<Cow<'_, str>>,
        key: &'static str,
    ) {
        if slot.get().is_none() && !names.contains(key) {
            slot.set(Some(key));
        }
    }

    fn observe(&self, at: At, names: &HashSet<Cow<'_, str>>) {
        if let Some(Value::Object(fields)) = at.template() {
            for key in fields.keys() {
                // Versions 2–3 predate the expanded journal. Early writers
                // also predate recipe lessons, rocket flight and furniture.
                // Version 4 is the first that guarantees all these fields.
                let missing = match (at, key.as_str()) {
                    // Early v4 journals also predate the chat switch. In
                    // every version its absence means announcements are on.
                    (At::Rules, "show_advancement_messages") => continue,
                    // The original v2 and v3 writers emitted neither switch.
                    // A checkpoint with only half the pair is still damaged.
                    (At::Rules, "water_source_conversion" | "lava_source_conversion")
                        if !names.contains("water_source_conversion")
                            && !names.contains("lava_source_conversion") =>
                    {
                        &self.since_v4
                    }
                    (At::Explorer, "marks" | "rocket_boost")
                    | (At::Journey, "nether_origin" | "last_death")
                    | (At::Gear, "lapis_required")
                    | (At::Furnishings, "cushions" | "frames")
                    | (
                        At::Journal,
                        "learned" | "additional" | "checklists" | "legacy_crafts" | "adjustments",
                    ) => &self.since_v4,
                    _ => &self.common,
                };
                Self::require(missing, names, key);
            }
        }
        match at {
            At::Actor => {
                Self::require(&self.common, names, "kit");
                Self::require(&self.before_forms, names, "fleece");
                Self::require(&self.named_forms, names, "form");
            }
            At::Layer => {
                Self::require(&self.before_forms, names, "charged_creepers");
                Self::require(&self.before_forms, names, "creeper_fuses");
            }
            At::Environment => {
                Self::require(&self.before_forms, names, "shorn");
            }
            _ => {}
        }
    }

    fn field(&self, version: u32) -> Option<&'static str> {
        match version {
            2 => self.common.get().or(self.before_forms.get()),
            3 => self.common.get().or(self.named_forms.get()),
            4 => self
                .common
                .get()
                .or(self.named_forms.get())
                .or(self.since_v4.get()),
            _ => None,
        }
    }
}

#[derive(Clone, Copy)]
struct Scan<'a> {
    at: At,
    missing: &'a Missing,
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
        let mut version = 0;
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
                version = map.next_value::<super::Schema>()?.data_version;
            } else {
                map.next_value_seed(Self { at, ..self })?;
            }
        }
        self.missing.observe(self.at, &names);
        if let Some(key) = self.missing.field(version) {
            return Err(A::Error::custom(format!(
                "Missing saved field {key}. Restore a complete backup."
            )));
        }
        Ok(())
    }

    fn visit_seq<A: SeqAccess<'de>>(self, mut seq: A) -> Result<(), A::Error> {
        if matches!(self.at, At::Actor | At::Container(_))
            || (!matches!(self.at, At::Guarded(_))
                && self.at.template().is_some_and(Value::is_object))
        {
            self.missing
                .common
                .set(Some("names in a positional record"));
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
        missing: &Missing::default(),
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
    fn older_journals_are_valid_in_every_container_but_current_fields_are_required() {
        // IndexedDB explorer captured at 95498b4c after opening the pack.
        // Keep the actual old shape independent of today's serialization.
        let legacy: Value = serde_json::from_str(include_str!("fixtures/journal-v3.json")).unwrap();
        let current = &*EXPLORER;
        let checkpoint = |version: u32, e: &Value| {
            json!({
                "explorer":e, "info":{"explorer":e}, "slot":{"explorer":e},
                "sharing":{"guests":{"records":[{"explorer":e}]}},
                "explorers":[[123,e]],
                "schema":{"data_version":version,"registry":super::super::REGISTRY}
            })
        };
        let version = super::super::CURRENT;
        let verify = |root: &Value| check(&serde_json::to_vec(root).unwrap());
        for old in [2, 3] {
            let mut root = checkpoint(old, &legacy);
            verify(&root).unwrap();
            root["info"]["explorer"]["journal"]
                .as_object_mut()
                .unwrap()
                .remove("earned");
            assert!(verify(&root).unwrap_err().to_string().contains("earned"));
        }
        let root = checkpoint(version, current);
        verify(&root).unwrap();
        for path in [
            "/explorer",
            "/info/explorer",
            "/slot/explorer",
            "/sharing/guests/records/0/explorer",
            "/explorers/0/1",
        ] {
            for (parent, key) in [
                ("", "marks"),
                ("/journey", "nether_origin"),
                ("/journal", "additional"),
                ("/journal", "checklists"),
                ("/journal", "legacy_crafts"),
                ("/journal", "adjustments"),
                ("/marks", "pending_xp"),
            ] {
                let mut broken = root.clone();
                broken
                    .pointer_mut(&format!("{path}{parent}"))
                    .unwrap()
                    .as_object_mut()
                    .unwrap()
                    .remove(key)
                    .unwrap();
                let error = verify(&broken).unwrap_err();
                assert!(error.to_string().contains(key), "{path} {key} {error}");
            }
        }
    }

    #[test]
    fn earlier_rule_sets_load_in_active_and_parked_layers_without_hiding_damage() {
        let verify = |r: &Value| check(&serde_json::to_vec(r).unwrap());
        for version in [2, 3, 4] {
            let mut life = LIFE.clone();
            if version == 2 {
                life["charged_creepers"] = json!([]);
                life["creeper_fuses"] = json!({});
                life["environment"]["shorn"] = json!([]);
            }
            let rules = life["rules"].as_object_mut().unwrap();
            rules.remove("show_advancement_messages").unwrap();
            let mut root = json!({
                "info":{"life":life}, "slot":{"other_life":{"Nether":life}},
                "life":life, "other_life":{"End":life},
                "schema":{"data_version":version,"registry":super::super::REGISTRY}
            });
            verify(&root).unwrap();
            for path in [
                "/life",
                "/info/life",
                "/slot/other_life/Nether",
                "/other_life/End",
            ] {
                let mut old = root.clone();
                let rules = format!("{path}/rules");
                for key in ["water_source_conversion", "lava_source_conversion"] {
                    old.pointer_mut(&rules)
                        .unwrap()
                        .as_object_mut()
                        .unwrap()
                        .remove(key)
                        .unwrap();
                    if version == 4 || key == "water_source_conversion" {
                        assert!(verify(&old).is_err(), "v{version} {rules} {key}");
                    } else {
                        verify(&old).unwrap();
                    }
                }
                let layer: Life =
                    serde_json::from_value(root.pointer(path).unwrap().clone()).unwrap();
                assert!(layer.rules.show_advancement_messages);
                let mut damaged = root.clone();
                damaged
                    .pointer_mut(&rules)
                    .unwrap()
                    .as_object_mut()
                    .unwrap()
                    .remove("pvp")
                    .unwrap();
                assert!(verify(&damaged).unwrap_err().to_string().contains("pvp"));
            }
            root["life"]["rules"]["show_advancement_messages"] = json!(false);
            verify(&root).unwrap();
            let muted: Life = serde_json::from_value(root["life"].clone()).unwrap();
            assert!(!muted.rules.show_advancement_messages);
        }
    }

    #[test]
    fn early_worlds_also_predate_recipe_lessons_and_furniture() {
        // Compare the original v2 and v3 writers at 15538dc2 and 05dd0b4a.
        let fields = [
            ("/explorer", "rocket_boost"),
            ("/explorer/journal", "learned"),
            ("/explorer/journey", "last_death"),
            ("/explorer/gear", "lapis_required"),
            ("/life/furnishings", "cushions"),
            ("/life/furnishings", "frames"),
        ];
        let mut root = json!({
            "explorer": &*EXPLORER, "life": &*LIFE,
            "schema":{"data_version":super::super::CURRENT,"registry":super::super::REGISTRY}
        });
        let verify = |r: &Value| check(&serde_json::to_vec(r).unwrap());
        for (path, key) in fields {
            let mut broken = root.clone();
            broken
                .pointer_mut(path)
                .unwrap()
                .as_object_mut()
                .unwrap()
                .remove(key)
                .unwrap();
            assert!(verify(&broken).unwrap_err().to_string().contains(key));
        }
        root["explorer"] = serde_json::from_str(include_str!("fixtures/journal-v3.json")).unwrap();
        for (path, key) in fields {
            root.pointer_mut(path)
                .unwrap()
                .as_object_mut()
                .unwrap()
                .remove(key)
                .unwrap();
        }
        root["schema"]["data_version"] = json!(3);
        verify(&root).unwrap();
        let explorer: crate::life::Explorer =
            serde_json::from_value(root["explorer"].clone()).unwrap();
        assert_eq!(explorer.journal.learned_recipes(), 0);
        assert_eq!(explorer.rocket_boost, 0);
        root["schema"]["data_version"] = json!(2);
        root["life"]["charged_creepers"] = json!([]);
        root["life"]["creeper_fuses"] = json!({});
        root["life"]["environment"]["shorn"] = json!([]);
        verify(&root).unwrap();
    }

    #[test]
    fn every_actor_storage_path_uses_the_format_of_its_checkpoint() {
        for version in [2, 3, 4] {
            let mut life = LIFE.clone();
            let mut resident = json!({"kit": 0});
            let field = if version == 2 {
                life["charged_creepers"] = json!([]);
                life["creeper_fuses"] = json!({});
                life["environment"]["shorn"] = json!([]);
                resident["fleece"] = json!(0);
                "fleece"
            } else {
                resident["form"] = json!("Natural");
                "form"
            };
            life["entities"] = json!([resident]);
            life["families"]["shoulders"] = json!([{"bird":resident}]);
            life["lodged_arrows"] = json!([{"arrow":resident}]);
            let schema = json!({"data_version":version, "registry":super::super::REGISTRY});
            let world = json!({"life":life, "other_life":{"Nether":life}, "schema":schema});
            let verify = |w: &Value| check(&serde_json::to_vec(w).unwrap());
            verify(&world).unwrap();
            for layer in ["/life", "/other_life/Nether"] {
                for path in [
                    "entities/0",
                    "families/shoulders/0/bird",
                    "lodged_arrows/0/arrow",
                ] {
                    for key in ["kit", field] {
                        let mut broken = world.clone();
                        broken
                            .pointer_mut(&format!("{layer}/{path}"))
                            .unwrap()
                            .as_object_mut()
                            .unwrap()
                            .remove(key)
                            .unwrap();
                        let error = verify(&broken).unwrap_err();
                        assert!(error.to_string().contains(key), "{error}");
                    }
                }
                if version == 2 {
                    for (path, key) in [
                        ("", "charged_creepers"),
                        ("", "creeper_fuses"),
                        ("/environment", "shorn"),
                    ] {
                        let mut broken = world.clone();
                        broken
                            .pointer_mut(&format!("{layer}{path}"))
                            .unwrap()
                            .as_object_mut()
                            .unwrap()
                            .remove(key)
                            .unwrap();
                        let error = verify(&broken).unwrap_err();
                        assert!(error.to_string().contains(key), "{error}");
                    }
                }
            }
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
