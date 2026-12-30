//! A single logical format shared by desktop, IndexedDB and the server.
//! A container adapter must identify its source before entering this module.
//! The independent terrain codec retains RCVOXEL 1–3 and its saved state map.
use crate::{life::Life, travel::Dimension};
use rustcraft_voxel::World;
use serde::{Deserialize, Serialize};
use std::{collections::BTreeMap, io};

mod fields;
mod records;
pub use records::{ProfileFields, read_json, validate_world};

pub type Layers = BTreeMap<Dimension, [u8; 32]>;
pub const CURRENT: u32 = 4;
const ACTORS: &str = "bind-actors-and-cages";
const JOURNAL: &str = "expand-player-journals";
const REGISTRY: &str = "rustcraft:states-v1";

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Schema {
    pub data_version: u32,
    registry: String,
    #[serde(default, deserialize_with = "dimensions")]
    layers: Layers,
}

/// Only the absence of a logical marker can identify an older envelope.
/// An explicit null, an unknown version, or a second key is not a default.
pub fn schema<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Option<Schema>, D::Error> {
    present(d)
}

// Permit omitted historical fields without turning an explicit null
// into the same default.
pub(crate) fn present<'de, D: serde::Deserializer<'de>, T: Deserialize<'de>>(
    d: D,
) -> Result<Option<T>, D::Error> {
    T::deserialize(d).map(Some)
}

/// Serde's generic map accepts a repeated key by replacing the previous
/// record. For a world that would silently discard an entire dimension.
pub fn dimensions<'de, D, V>(d: D) -> Result<BTreeMap<Dimension, V>, D::Error>
where
    D: serde::Deserializer<'de>,
    V: Deserialize<'de>,
{
    struct Unique<V>(std::marker::PhantomData<V>);
    impl<'de, V: Deserialize<'de>> serde::de::Visitor<'de> for Unique<V> {
        type Value = BTreeMap<Dimension, V>;
        fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            f.write_str("one record per dimension")
        }
        fn visit_map<A: serde::de::MapAccess<'de>>(
            self,
            mut input: A,
        ) -> Result<Self::Value, A::Error> {
            let mut records = BTreeMap::new();
            while let Some((dim, record)) = input.next_entry()? {
                if records.insert(dim, record).is_some() {
                    return Err(serde::de::Error::custom(
                        "Duplicate dimension in checkpoint",
                    ));
                }
            }
            Ok(records)
        }
    }
    d.deserialize_map(Unique(std::marker::PhantomData))
}

/// Adapters are responsible for proving the container type. An absent or
/// broken current header must never be interpreted as a historical world.
#[derive(Clone, Copy, Debug)]
pub enum Source<'a> {
    Private,
    SharedV1,
    IndexedDb,
    PortableV1,
    ServerPostcard,
    ServerJsonV3,
    Versioned(&'a Schema),
}

#[derive(Clone, Copy)]
struct Step {
    id: &'static str,
    from: u32,
    to: u32,
    apply: fn(&mut Schema, &Layers) -> io::Result<()>,
}

fn invalid(message: &'static str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}

fn preserve_layers(schema: &mut Schema, layers: &Layers) -> io::Result<()> {
    if schema.layers != *layers {
        return Err(invalid(
            "Terrain belongs to a different checkpoint. Restore the complete backup.",
        ));
    }
    Ok(())
}

const STEPS: &[Step] = &[
    Step {
        id: "name-saved-state-map",
        from: 0,
        to: 1,
        apply: |out, _| {
            out.registry = REGISTRY.into();
            Ok(())
        },
    },
    Step {
        id: "bind-visited-dimensions",
        from: 1,
        to: 2,
        apply: |out, layers| {
            if !out.layers.is_empty() {
                return Err(invalid("Unexpected dimension references in old checkpoint"));
            }
            out.layers.clone_from(layers);
            Ok(())
        },
    },
    Step {
        id: ACTORS,
        from: 2,
        to: 3,
        apply: preserve_layers,
    },
    // The profile decoder initializes the missing journal words, partial
    // lists and journey marks. Preserve the old receipts for first play,
    // including for guests who are offline during the upgrade.
    Step {
        id: JOURNAL,
        from: 3,
        to: 4,
        apply: preserve_layers,
    },
];

fn check_steps(steps: &[Step]) -> io::Result<()> {
    let mut version = 0;
    for (index, step) in steps.iter().enumerate() {
        if step.from != version || step.from.checked_add(1) != Some(step.to) {
            return Err(invalid("Missing or unordered world migration"));
        }
        if step.id.is_empty() || steps[..index].iter().any(|s| s.id == step.id) {
            return Err(invalid("Duplicate or unnamed world migration"));
        }
        version = step.to;
    }
    if version != CURRENT {
        return Err(invalid("Missing migration to the current save format"));
    }
    Ok(())
}

#[derive(Clone, Debug)]
pub struct Plan {
    pub schema: Schema,
    pub applied: Vec<&'static str>,
}

impl Plan {
    /// Pure, deterministic dry run. Call only with the dimensions actually
    /// opened and checked by the terrain reader, never with a directory scan.
    fn build(source: Source<'_>, layers: Layers) -> io::Result<Self> {
        check_steps(STEPS)?;
        if !layers.contains_key(&Dimension::Overworld) {
            return Err(invalid(
                "Missing home terrain. Restore a complete checkpoint.",
            ));
        }
        let mut schema = match source {
            Source::Versioned(value) => {
                value.validate()?;
                value.clone()
            }
            _ => Schema {
                data_version: 0,
                registry: String::new(),
                layers: Layers::new(),
            },
        };
        let mut applied = Vec::new();
        for step in &STEPS[schema.data_version as usize..] {
            (step.apply)(&mut schema, &layers)?;
            schema.data_version = step.to;
            applied.push(step.id);
        }
        if schema.layers != layers {
            return Err(invalid(
                "Terrain belongs to a different checkpoint. Restore the complete backup.",
            ));
        }
        Ok(Self { schema, applied })
    }

    /// Offline guests use the same historical egg choices as the world.
    pub fn check_profiles<'a>(
        &self,
        players: impl Iterator<Item = &'a crate::life::Explorer>,
    ) -> io::Result<()> {
        if self.applied.contains(&ACTORS) {
            Life::check_old_equipment(players)?;
        }
        Ok(())
    }

    /// Work only on an unopened candidate. A failed join discards it before
    /// any recovery, publication, ticking or initialization of new dimensions.
    pub fn prepare<'a>(
        source: Source<'_>,
        layers: Layers,
        members: impl IntoIterator<Item = (Dimension, &'a World, &'a mut Life)>,
    ) -> io::Result<Self> {
        let plan = Self::build(source, layers)?;
        let legacy = plan.applied.contains(&ACTORS);
        let mut seen = std::collections::BTreeSet::new();
        for (dimension, terrain, life) in members {
            if !plan.schema.layers.contains_key(&dimension) || !seen.insert(dimension) {
                return Err(invalid("Mismatched simulation and terrain dimensions"));
            }
            if legacy {
                let gate = matches!(dimension, Dimension::Nether | Dimension::Overworld)
                    && plan.schema.layers.contains_key(&Dimension::Nether)
                    && plan.schema.layers.contains_key(&Dimension::Overworld);
                life.prepare_old_residents(terrain.generator(), gate)?;
            }
            life.prepare_pursuits(terrain, legacy)
                .and_then(|_| life.prepare_wool(legacy))
                .and_then(|_| life.prepare_creepers(legacy))
                .and_then(|_| life.prepare_cages(terrain, legacy))
                .map_err(|err| {
                    io::Error::new(
                        io::ErrorKind::InvalidData,
                        format!("{dimension:?} checkpoint. {err}"),
                    )
                })?;
        }
        if seen.len() != plan.schema.layers.len() {
            return Err(invalid("Missing simulation for a visited dimension"));
        }
        Ok(plan)
    }
}

impl Schema {
    pub fn binds_layers(&self) -> bool {
        self.data_version >= 2
    }

    /// A cheap guard for metadata-only operations. Opening for play also
    /// validates every member and the exact set of layer identities.
    pub fn validate(&self) -> io::Result<()> {
        if !(1..=CURRENT).contains(&self.data_version) {
            return Err(invalid(
                "Unsupported save data version. Use the matching game build.",
            ));
        }
        if self.registry != REGISTRY {
            return Err(invalid(
                "Unknown saved state mapping. Use the matching game build.",
            ));
        }

        if self.binds_layers() && !self.layers.contains_key(&Dimension::Overworld) {
            return Err(invalid("Missing home terrain in checkpoint"));
        }
        Ok(())
    }

    pub fn current(layers: Layers) -> io::Result<Self> {
        if !layers.contains_key(&Dimension::Overworld) {
            return Err(invalid("Missing home terrain in checkpoint"));
        }
        Ok(Self {
            data_version: CURRENT,
            registry: REGISTRY.into(),
            layers,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn worlds_with_named_actors_can_hold_a_new_egg_on_a_player_or_the_ground() {
        use crate::life::{Body, Creature, Explorer};
        let layers = Layers::from([(Dimension::Overworld, [5; 32])]);
        let current = Schema::current(layers.clone()).unwrap();
        let old = Schema {
            data_version: 2,
            ..current.clone()
        };
        let named = Schema {
            data_version: 3,
            ..current.clone()
        };
        let world = World::new(7);
        for source in [
            Source::ServerJsonV3,
            Source::Versioned(&old),
            Source::Versioned(&named),
            Source::Versioned(&current),
        ] {
            let plan = Plan::build(source, layers.clone()).unwrap();
            for kind in [Creature::Skeleton, Creature::Pigman, Creature::LanternMoth] {
                let stack = crate::Stack::checked(383, kind.egg().unwrap().meta.into(), 1).unwrap();
                let accepted = matches!(source, Source::Versioned(s) if s.data_version >= 3)
                    || kind != Creature::LanternMoth;
                let mut player = Explorer::default();
                player.pack.cursor = Some(stack);
                assert_eq!(plan.check_profiles([&player].into_iter()).is_ok(), accepted);
                let mut life = Life::default();
                life.entity([8.; 3], Body::Drop(stack), 1);
                assert_eq!(
                    Plan::prepare(
                        source,
                        layers.clone(),
                        [(Dimension::Overworld, &world, &mut life)]
                    )
                    .is_ok(),
                    accepted
                );
            }
        }
    }

    #[test]
    fn only_one_station_or_omen_can_claim_each_position_or_owner() {
        use crate::life::Life;
        use serde_json::{Value, json, to_vec};

        let mut layer = serde_json::to_value(Life::default()).unwrap();
        let station = json!([[31,91,31],{
            "input":{"id":15,"meta":0,"count":1},
            "fuel":{"id":263,"meta":0,"count":1},
            "output":{"id":265,"meta":0,"count":1},
            "burn_left":4,"cook_ticks":3
        }]);
        layer["furnaces"] = json!([station]);
        layer["brewing"] = json!([[[4,80,7],{
            "bottles":[null,null,{"id":373,"meta":0,"count":1}],
            "ingredient":null,"remaining":0,"active_ingredient":null
        }]]);
        layer["relics"] = json!({"waves":[],"eggs":[],"claims":[],"vaults":[],"omens":{
            "9":{"trial":true,"until":30000}
        }});
        let read = |v: &Value| read_json::<Life>(&to_vec(v).unwrap());
        let converted = serde_json::to_value(read(&layer).unwrap()).unwrap();
        assert_eq!(converted["relics"]["omens"]["9"]["trial_until"], 30000);
        assert!(read(&converted).is_ok());
        let mut conflict = layer.clone();
        conflict["relics"]["omens"]["9"]["bad_until"] = json!([0, 0, 0, 0, 40000]);
        conflict["relics"]["omens"]["9"]["trial_until"] = json!(0);
        assert!(read(&conflict).is_err());
        let mut extra = layer.clone();
        extra["brewing"][0][1]["bottles"][2]["future"] = json!([264, 0, 1]);
        assert!(read(&extra).is_err());
        for (family, key) in [
            ("furnaces", "input"),
            ("furnaces", "fuel"),
            ("furnaces", "output"),
            ("brewing", "ingredient"),
            ("brewing", "active_ingredient"),
        ] {
            let mut broken = layer.clone();
            let slot = &mut broken[family][0][1];
            slot.as_object_mut().unwrap().remove(key).unwrap();
            assert!(read(&broken).is_err(), "{family} {key}");
            broken[family][0][1][key] = Value::Null;
            assert!(read(&broken).is_ok(), "{family} {key}");
        }
        layer["furnaces"] = json!([station, station]);
        assert!(read(&layer).is_err());
        layer["furnaces"][1][0] = json!([-31, 91, 31]);
        assert!(read(&layer).is_ok());
    }

    #[test]
    fn only_absent_markers_are_legacy_and_layers_cannot_repeat() {
        #[derive(Deserialize)]
        struct Header {
            #[serde(default, deserialize_with = "schema")]
            schema: Option<Schema>,
            #[serde(default, deserialize_with = "dimensions")]
            members: BTreeMap<Dimension, u8>,
        }
        let old: Header = serde_json::from_str(r#"{"members":{"End":7}}"#).unwrap();
        assert!(old.schema.is_none());
        assert_eq!(old.members[&Dimension::End], 7);
        for text in [
            r#"{"schema":null}"#,
            r#"{"schema":{}}"#,
            r#"{"members":{"End":1,"End":7}}"#,
            r#"{"members":{"Nether":1,"Overworld":2,"Nether":1}}"#,
        ] {
            assert!(serde_json::from_str::<Header>(text).is_err(), "{text}");
        }
    }
    #[test]
    fn older_worlds_reach_the_same_mapping_once() {
        let layers = Layers::from([(Dimension::Overworld, [3; 32]), (Dimension::End, [4; 32])]);
        let p = Plan::build(Source::Private, layers.clone()).unwrap();
        assert_eq!(
            p.applied,
            [
                "name-saved-state-map",
                "bind-visited-dimensions",
                ACTORS,
                JOURNAL
            ]
        );
        let mut v1 = p.schema.clone();
        v1.data_version = 1;
        v1.layers.clear();
        let from_one = Plan::build(Source::Versioned(&v1), layers.clone()).unwrap();
        assert_eq!(
            from_one.applied,
            ["bind-visited-dimensions", ACTORS, JOURNAL]
        );
        let mut v2 = p.schema.clone();
        v2.data_version = 2;
        assert_eq!(
            Plan::build(Source::Versioned(&v2), layers.clone())
                .unwrap()
                .applied,
            [ACTORS, JOURNAL]
        );
        let mut v3 = p.schema.clone();
        v3.data_version = 3;
        let from_three = Plan::build(Source::Versioned(&v3), layers.clone()).unwrap();
        assert_eq!(from_three.applied, [JOURNAL]);
        assert_eq!(from_three.schema, p.schema);
        let mut wrong = layers.clone();
        wrong.insert(Dimension::Overworld, [9; 32]);
        assert!(Plan::build(Source::Versioned(&v3), wrong).is_err());
        assert_eq!(from_one.schema, p.schema);
        assert_eq!(p.schema, Schema::current(layers.clone()).unwrap());
        assert!(
            Plan::build(Source::Versioned(&p.schema), layers.clone())
                .unwrap()
                .applied
                .is_empty()
        );
        let mut missing = layers.clone();
        missing.remove(&Dimension::End);
        assert!(Plan::build(Source::Versioned(&p.schema), missing).is_err());
        let mut changed = layers.clone();
        changed.insert(Dimension::End, [8; 32]);
        assert!(Plan::build(Source::Versioned(&p.schema), changed).is_err());
        v1.data_version = CURRENT + 1;
        assert!(Plan::build(Source::Versioned(&v1), layers.clone()).is_err());
        v1.data_version = 1;
        v1.registry.push('!');
        assert!(Plan::build(Source::Versioned(&v1), layers).is_err());
    }

    #[test]
    fn missing_duplicate_and_non_advancing_steps_are_rejected() {
        assert!(check_steps(&STEPS[1..]).is_err());
        assert!(check_steps(&STEPS[..1]).is_err());
        let mut bad = STEPS.to_vec();
        bad[1].id = bad[0].id;
        assert!(check_steps(&bad).is_err());
        let mut bad = STEPS.to_vec();
        bad[1].to = 1;
        assert!(check_steps(&bad).is_err());
    }
}
