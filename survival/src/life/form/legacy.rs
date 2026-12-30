//! One-way reader for the pre-1.6 appearance byte. None of the temporary
//! decorations from old client snapshots are valid storage declarations.
use super::*;
use crate::life::{ActorKey, Entity, MobKit, Point};
use crate::migration::present;

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Saved {
    id: u64,
    at: Point,
    body: Body,
    health: u16,
    #[serde(default)]
    kit: MobKit,
    #[serde(default, deserialize_with = "present")]
    form: Option<Form>,
    #[serde(default, deserialize_with = "present")]
    fleece: Option<u8>,
    #[serde(default)]
    birth: Option<ActorKey>,
    #[serde(default, deserialize_with = "present")]
    carried_hp: Option<u16>,
    #[serde(default, deserialize_with = "present")]
    fleet_at_drop: Option<u64>,
    age: u32,
}

impl<'de> Deserialize<'de> for Entity {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        use serde::de::Error;
        let Saved {
            id,
            at,
            body,
            health,
            kit,
            form,
            fleece,
            birth,
            carried_hp,
            fleet_at_drop,
            age,
        } = Saved::deserialize(d)?;
        if fleet_at_drop.is_some() && !matches!(body, Body::Drop(_)) {
            return Err(D::Error::custom("fleet order on a non-item entity"));
        }
        let form = match (form, fleece) {
            (Some(_), Some(_)) => return Err(D::Error::custom("ambiguous creature form")),
            (Some(form), None) => form,
            (None, old) => Form::historical(body, old.unwrap_or_default())
                .ok_or_else(|| D::Error::custom("unrecognized historical creature form"))?,
        };
        let actor = Actor {
            id,
            at,
            body,
            health,
            kit,
            form,
        };
        if !actor.valid_form() {
            return Err(D::Error::custom("form does not match saved creature"));
        }
        Ok(Entity {
            actor,
            birth,
            carried_hp,
            fleet_at_drop,
            age,
        })
    }
}

impl Form {
    fn historical(body: Body, mark: u8) -> Option<Self> {
        use Creature::*;
        let kind = match body {
            Body::Creature(k) | Body::Young(k) => k,
            Body::Thrown { item: 344, .. } => return Some(Self::Egg { color: mark }),
            Body::Thrown { item: 262, .. } | Body::Missile { arrow: true, .. } => {
                return Some(Self::Arrow { fire_ticks: mark });
            }
            Body::Shot {
                kind: ShotKind::Fangs,
                ..
            } => return Some(Self::Fangs { yaw: mark }),
            _ => return (mark == 0).then_some(Self::Natural),
        };
        let has = |bit| mark & bit != 0;
        let young = matches!(body, Body::Young(_));
        Some(match kind {
            Sheep if mark < 32 => Self::Wool {
                dye: mark & 15,
                shorn: has(16),
            },
            Horse => Self::Horse(horses::Coat::from_code(mark)?),
            Cat | Chicken | Cow | Pig | Wolf | Goat => {
                if has(16) {
                    return None;
                }
                Self::breed(kind, mark & 15, mark >> 5)
            }
            Villager if mark != 0 => {
                let outfit = villagers::Outfit::from_code(mark, false);
                if outfit.code() != mark & 127 {
                    return None;
                }
                Self::Villager {
                    outfit,
                    exhausted: has(128),
                }
            }
            Zombie | Drowned | Husk | Frostbite if mark == 128 => Self::Transforming,
            Zombie if mark != 0 => {
                let outfit = villagers::Outfit::from_code(mark, young);
                if outfit.code() != mark {
                    return None;
                }
                Self::Infected(outfit)
            }
            Bat if mark == 1 => Self::Hanging,
            Hoglin | Skeleton | Piglin | PiglinBrute if mark == 1 => Self::Transforming,
            Bogged | SnowGolem if mark == 1 => Self::Sheared,
            Pillager | Vindicator if mark == 1 => Self::Captain,
            Shulker => {
                let shell = ShulkerShell::decode(mark);
                if shell.encode() != mark {
                    return None;
                }
                Self::Shulker(shell)
            }
            SulfurCube if (16..=28).contains(&mark) => {
                Self::Sulfur(Swallowed::ALL[usize::from(mark - 16)])
            }
            IronGolem if mark == 16 => Self::Constructed,
            CopperGolem if mark & !19 == 0 => Self::Copper {
                stage: mark & 3,
                carrying: has(16),
            },
            GlowSquid => Self::GlowSquid {
                dark_ticks: mark & 127,
                ink: has(128),
            },
            Salmon => Self::Salmon(*Size::ALL.get(mark as usize)?),
            Pufferfish => Self::Puffer(*Puff::ALL.get(mark as usize)?),
            TropicalFish => Self::Tropical { colors: mark },
            Enderman if mark != 0 => Self::CarriedBlock { slot: mark },
            Creaking if mark < 8 => Self::Creaking {
                rooted: has(1),
                still: has(2),
                awake: has(4),
            },
            Creature::Armadillo if mark < 128 => Self::Armadillo(super::Armadillo {
                roll: [Roll::Open, Roll::Closing, Roll::Closed, Roll::Opening][(mark & 3) as usize],
                peeking: has(4),
                brushed: has(8),
                shed: has(16),
                fed: has(32),
                deflected: has(64),
            }),
            Creature::Dolphin if mark & !47 == 0 => Self::Dolphin(super::Dolphin {
                wet: has(1),
                breaching: has(2),
                playing: has(4),
                guiding: has(8),
                fed: has(32),
            }),
            Creature::Bee if mark < 16 => Self::Bee(super::Bee {
                nectar: has(1),
                angry: has(2),
                spent: has(4),
                foraging: has(8),
            }),
            Wither if mark != 0 => Self::Wither { spawn_ticks: mark },
            Slime | MagmaCube if mark != 0 => Self::Cube {
                units: match mark {
                    1 => 1,
                    2 => 2,
                    3 => 4,
                    6 if kind == Slime => 3,
                    _ => return None,
                },
            },
            _ if mark == 0 => Self::Natural,
            _ if !kind.coats().is_empty() => Self::breed(kind, mark, 0),
            _ => return None,
        })
    }
}

impl crate::life::Life {
    pub(crate) fn prepare_wool(&mut self, legacy: bool) -> std::io::Result<()> {
        if self.environment.legacy_shorn.is_empty() {
            return Ok(());
        }
        if !legacy {
            return Err(std::io::Error::other(
                "Unexpected legacy shearing marks in a current world",
            ));
        }
        let mut shorn = std::mem::take(&mut self.environment.legacy_shorn);
        for resident in &mut self.entities {
            if !shorn.remove(&resident.id) {
                continue;
            }
            if !matches!(
                resident.body,
                Body::Creature(Creature::Sheep) | Body::Young(Creature::Sheep)
            ) {
                return Err(std::io::Error::other(
                    "Shearing mark on a different species",
                ));
            }
            resident.set_shorn(true);
        }
        // The old periodic sweep retired marks for missing animals, including
        // residents that had just died. A future handle was never valid.
        if shorn.iter().any(|&id| id == 0 || id > self.next_id) {
            return Err(std::io::Error::other("Shearing mark on an unissued handle"));
        }
        Ok(())
    }
}

#[test]
fn every_voice_byte_is_preserved_or_refused_without_repainting() {
    use Creature::*;
    use serde_json::{from_value, json};
    // Counts belong to the historical writer. A newly added coat or
    // voice must not change the meaning of an unmarked checkpoint.
    for (kind, coats, voices) in [
        (Cat, 11, 2),
        (Chicken, 3, 2),
        (Cow, 3, 2),
        (Pig, 3, 3),
        (Wolf, 9, 7),
        (Goat, 4, 2),
    ] {
        for mark in 0..=u8::MAX {
            let old = json!({
                "id":42, "age":0, "at":[1,2,3], "health":7,
                "body": Body::Creature(kind), "fleece": mark,
            });
            let result = from_value::<Entity>(old);
            if mark & 31 < coats && mark >> 5 < voices {
                let actor = result.unwrap();
                assert_eq!(actor.form.coat(), mark & 31);
                assert_eq!(actor.form.voice(), mark >> 5);
                let current = json!(actor);
                assert!(current.get("fleece").is_none());
                assert_eq!(from_value::<Entity>(current).unwrap().form, actor.form);
            } else {
                assert!(result.is_err(), "{kind:?} {mark}");
            }
        }
    }
}
