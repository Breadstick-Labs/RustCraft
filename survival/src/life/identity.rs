//! Handles identify entries in the current layer. An actor keeps its
//! birth key when handed to a different layer. Local births need no
//! extra record and a migration never allocates a replacement handle.
use super::{Body, Creature, Entity, Life};
use crate::travel::Dimension;
use serde::{Deserialize, Serialize};
use std::{
    collections::{BTreeMap, BTreeSet},
    io,
};

mod records;
pub(super) use records::Issued;

#[derive(Debug, Copy, Clone, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ActorKey {
    pub dimension: Dimension,
    pub serial: u64,
}

/// A vehicle ticket, a profile and an animal may all have the same number.
/// Only use handles in the index for this layer's actors.
#[derive(Debug, Copy, Clone, PartialEq, Eq, PartialOrd, Ord)]
struct Handle(u64);

impl Entity {
    pub fn identity(&self, here: Dimension) -> ActorKey {
        self.birth.unwrap_or(ActorKey {
            dimension: here,
            serial: self.id,
        })
    }

    pub(super) fn relocate(&mut self, from: Dimension, handle: u64) {
        self.birth = Some(self.identity(from));
        self.id = handle;
    }
}

fn damaged(dimension: Dimension, handle: u64, why: &str) -> io::Error {
    io::Error::new(
        io::ErrorKind::InvalidData,
        format!("{dimension:?} actor {handle}: {why}. Restore all dimensions from one checkpoint."),
    )
}

impl Life {
    // Moving blocks take transient handles from the top of the space.
    // Keep a full 32-bit candidate index separate from resident births.
    // Neither profile IDs nor cargo payloads use this namespace.
    const FRAME_HANDLES: u64 = 1 << 32;

    pub(super) fn next_handle(&self) -> Option<u64> {
        self.next_id.checked_add(1)
    }

    /// A living resident, perched bird and embedded projectile share the
    /// same handle namespace even when only one is in the active list.
    pub(super) fn saved_actors(&self) -> impl Iterator<Item = &Entity> {
        self.entities
            .iter()
            .chain(self.perched_birds())
            .chain(self.lodged_arrows.iter().map(|shot| &shot.arrow))
    }

    /// Validate the original namespaces before either publishing or
    /// admitting a world. Do not issue IDs, tick a mount or prune a target.
    pub(super) fn check_actors<'a>(
        layers: impl Iterator<Item = (Dimension, &'a Self)> + Clone,
    ) -> io::Result<BTreeSet<u64>> {
        let limits: BTreeMap<_, _> = layers
            .clone()
            .map(|(dim, life)| (dim, life.next_id))
            .collect();
        let mut keys = BTreeSet::new();
        // Actor handles and fleet tickets are local. One owner controls
        // at most one active seat across all dimensions and mount types.
        let mut riders = BTreeSet::new();
        for (dim, life) in layers {
            if life.next_id > u64::MAX - Self::FRAME_HANDLES {
                return Err(damaged(
                    dim,
                    life.next_id,
                    "actor counter enters the moving block range",
                ));
            }
            life.check_records(dim)?;
            life.check_charges()?;
            if let Some(shot) = life.lodged_arrows.iter().find(|shot| !shot.valid()) {
                return Err(damaged(dim, shot.arrow.id, "invalid lodged projectile"));
            }
            let mut actors = BTreeMap::new();
            for e in life.saved_actors() {
                let error = |message| damaged(dim, e.id, message);
                if e.id == 0 || e.id > life.next_id || actors.insert(Handle(e.id), e).is_some() {
                    return Err(error("duplicate or unissued local handle"));
                }
                if !e.valid_form()
                    || !e.at.iter().all(|v| v.is_finite())
                    || matches!(
                        e.body,
                        Body::Vehicle(..)
                            | Body::PrimedTnt(_)
                            | Body::FallingBlock { .. }
                            | Body::OminousItem { .. }
                    )
                {
                    return Err(error("invalid simulation body or position"));
                }
                if !e.fits_body() {
                    return Err(error("age or equipment incompatible with body"));
                }
                if let Body::Creature(kind) | Body::Young(kind) = e.body {
                    let mut base = e.base_health(kind, &life.environment.owner, &life.horses);
                    if let Some(hp) = e.carried_hp {
                        let maximum = if kind == Creature::Pigman {
                            e.leader_range().map(|range| *range.end())
                        } else {
                            e.early_health_limit()
                        };
                        if hp <= kind.max_hp() || maximum.is_none_or(|max| hp > max) {
                            return Err(error("invalid carried health"));
                        }
                        base = base.max(hp);
                    }
                    if !life.horde.fits_health(e, base) {
                        return Err(error("health exceeds the resident's attributes"));
                    }
                } else if e.carried_hp.is_some() {
                    return Err(error("carried health without a creature"));
                }
                let key = e.identity(dim);
                if key.serial == 0
                    || limits
                        .get(&key.dimension)
                        .is_none_or(|limit| key.serial > *limit)
                    || !keys.insert(key)
                {
                    return Err(error("duplicate or missing birth record"));
                }
            }
            for (&id, state) in &life.displays {
                if !actors.get(&Handle(id)).is_some_and(|e| state.belongs_to(e)) {
                    return Err(damaged(dim, id, "equipment without its display"));
                }
            }
            // Each living player can control only one mount. Horse seats
            // include the rear camel seat and every happy ghast passenger.
            let mut claim = |id, (owner, last), live| {
                let Some(elapsed) = life.time.checked_sub(last) else {
                    return Err(damaged(dim, id, "seat is from a future tick"));
                };
                if live && elapsed <= 5 && !riders.insert(owner) {
                    return Err(damaged(dim, id, "rider already controls another mount"));
                }
                Ok(())
            };
            for (&id, horse) in &life.horses {
                for seat in horse.rider_tickets() {
                    claim(id, seat, true)?;
                }
            }
            for (&id, seat) in &life.saddles {
                // Older trials can retire an issued pig after this tick's
                // saddle pass. Its ticket no longer reserves a rider.
                let mount = actors.get(&Handle(id));
                // A lightning conversion can still owe a saddle. The first
                // ordinary step drops it once through reconcile_saddles.
                if mount.is_some_and(|e| {
                    !matches!(e.body, Body::Creature(Creature::Pig | Creature::Pigman))
                }) {
                    return Err(damaged(dim, id, "saddle on a non-pig"));
                }
                if let Some(seat) = *seat {
                    claim(
                        id,
                        seat,
                        mount.is_some_and(|e| {
                            e.health > 0 && matches!(e.body, Body::Creature(Creature::Pig))
                        }),
                    )?;
                }
            }
            // Lightning moves the rider off the saddle onto a separate
            // ticket. Either ticket can still be awaiting its cleanup tick.
            for (&id, &seat) in &life.pigman_riders {
                let mount = actors.get(&Handle(id));
                if id == 0
                    || id > life.next_id
                    || mount.is_some_and(|e| !matches!(e.body, Body::Creature(Creature::Pigman)))
                {
                    return Err(damaged(dim, id, "invalid lightning rider ticket"));
                }
                // A departed or dead mount may still await the release pass.
                claim(id, seat, mount.is_some_and(|e| e.health > 0))?;
            }
            for (&id, &ticket) in &life.passengers {
                // A destroyed vehicle leaves a release pending. Only a
                // live seat is a claim on an actual passenger.
                if let Some(kind) = life.fleet.rider_kind(ticket)
                    && !actors
                        .get(&Handle(id))
                        .is_some_and(|e| life.valid_passenger(e, kind))
                {
                    return Err(damaged(dim, id, "passenger does not match a live seat"));
                }
            }
        }
        Ok(riders)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use Dimension::{Nether, Overworld};
    use rustcraft_voxel::Generator;

    fn two_layers(a: &Life, b: &Life) -> io::Result<()> {
        Life::check_actors([(Overworld, a), (Nether, b)].into_iter()).map(drop)
    }

    #[test]
    fn a_birth_must_fit_its_species_and_historical_roster() {
        use super::super::{ArmorMaterial, MobKit, Weapon};
        use Creature::*;
        let other = Life::default();
        let mut a = Life::default();
        a.entity([2.; 3], Body::Creature(Pig), 1);
        for kit in [
            MobKit::default().with_shell(true),
            MobKit::default().with_weapon(Weapon::Bow),
            MobKit::default().with_armor(0, ArmorMaterial::Netherite),
        ] {
            a.entities[0].kit = kit;
            assert!(two_layers(&a, &other).is_err());
        }
        a.entities[0].kit = MobKit::default();
        for kind in [LanternMoth, Creeper] {
            a.entities[0].body = Body::Young(kind);
            assert!(two_layers(&a, &other).is_err());
        }
        a.entities[0].body = Body::Young(Enderman);
        a.check_old_residents().unwrap();
        two_layers(&a, &other).unwrap();
        for kind in [Pig, Wolf, LanternMoth] {
            a.entities[0].body = Body::Creature(kind);
            a.entities[0].health = kind.max_hp();
            two_layers(&a, &other).unwrap();
            assert_eq!(a.check_old_residents().is_ok(), kind != LanternMoth);
            a.entities[0].health += 1;
            assert!(two_layers(&a, &other).is_err());
        }
        a.entities[0].body = Body::Young(Wolf);
        a.entities[0].health = 40;
        assert!(two_layers(&a, &other).is_err());
        a.environment.owner.insert(1, 33);
        two_layers(&a, &other).unwrap();
    }

    #[test]
    fn early_health_survives_two_reopens_without_raising_the_healing_limit() {
        use crate::migration::{Layers, Plan, Source};
        use Creature::*;
        use rustcraft_voxel::World;

        let away = Life::default();
        for (body, hp) in [
            (Body::Creature(Sheep), 10),
            (Body::Creature(Sheep), 9),
            (Body::Creature(Wolf), 10),
            (Body::Creature(Silverfish), 10),
            (Body::Creature(MagmaCube), 20),
            (Body::Young(Chicken), 8),
            (Body::Creature(Chicken), 8),
        ] {
            let (Body::Creature(kind) | Body::Young(kind)) = body else {
                unreachable!()
            };
            let world = World::with_generator(64, Generator::Launch);
            let nether = World::with_generator(64, Generator::Nether);
            let prepare = |source, a: &mut Life| {
                let mut empty = Life::default();
                let (home, other) = if kind == MagmaCube {
                    (&mut empty, a)
                } else {
                    (a, &mut empty)
                };
                Plan::prepare(
                    source,
                    Layers::from([(Overworld, [5; 32]), (Nether, [6; 32])]),
                    [(Overworld, &world, home), (Nether, &nether, other)],
                )
            };
            let mut a = Life::default();
            a.entity([3.; 3], body, hp);
            assert!(two_layers(&a, &away).is_err());
            let plan = prepare(Source::ServerJsonV3, &mut a).unwrap();
            for _ in 0..2 {
                a = serde_json::from_slice(&serde_json::to_vec(&a).unwrap()).unwrap();
                let again = prepare(Source::Versioned(&plan.schema), &mut a).unwrap();
                assert!(again.applied.is_empty());
                two_layers(&a, &away).unwrap();
                let e = &a.entities[0];
                assert_eq!(e.health, hp);
                assert!(e.as_view().valid_for_play());
                assert_eq!(
                    super::super::splash::vitality_cap(e, kind, &a.environment.owner, &a.horses),
                    kind.max_hp()
                );
            }
            a.entities[0].health += 1;
            assert!(two_layers(&a, &away).is_err());
            a.entities[0].health = kind.max_hp();
            a.entities[0].spend_carried_health();
            assert_eq!(a.entities[0].carried_hp, None);
            two_layers(&a, &away).unwrap();
        }
    }

    #[test]
    fn early_health_stays_with_the_animal_and_cannot_be_invented_by_a_later_writer() {
        use Creature::*;
        let away = Life::default();
        for (terrain, body, hp) in [
            (Generator::Fields, Body::Creature(Sheep), 9),
            (Generator::Launch, Body::Creature(Sheep), 11),
            (Generator::Launch, Body::Young(Sheep), 10),
            (Generator::Launch, Body::Creature(Pig), 11),
            (Generator::Launch, Body::Young(Chicken), 9),
            (Generator::Nether, Body::Creature(MagmaCube), 21),
        ] {
            let mut a = Life::default();
            a.entity([3.; 3], body, hp);
            a.prepare_old_residents(terrain, false).unwrap();
            assert!(two_layers(&a, &away).is_err());
        }
        let mut home = Life::default();
        home.entity([2.; 3], Body::Creature(Sheep), 10);
        home.prepare_old_residents(Generator::Riverbanks, false)
            .unwrap();
        assert!(home.check_old_residents().is_err());
        let mut dest = Life::default();
        dest.entity([0.; 3], Body::Creature(Pig), 10);
        let mut sheep = home.entities.pop().unwrap();
        dest.next_id = 2;
        sheep.relocate(Overworld, 2);
        dest.entities.push(sheep);
        two_layers(&home, &dest).unwrap();
        dest.entities[1].health -= 1;
        dest.entities[1].spend_carried_health();
        two_layers(&home, &dest).unwrap();
        dest.entities[1].health += 1;
        assert!(two_layers(&home, &dest).is_err());
    }

    #[test]
    fn unmarked_cubes_keep_historical_health_without_raising_the_healing_limit() {
        let other = Life::default();
        for kind in [Creature::MagmaCube, Creature::Slime] {
            let mut a = Life::default();
            a.entity([3.; 3], Body::Young(kind), 16);
            two_layers(&a, &other).unwrap();
            assert!(a.entities[0].as_view().valid_for_play());
            assert_eq!(
                super::super::splash::vitality_cap(
                    &a.entities[0],
                    kind,
                    &a.environment.owner,
                    &a.horses
                ),
                2
            );
            a.entities[0].health += 1;
            assert!(two_layers(&a, &other).is_err());
            assert!(a.entities[0].set_cube_size(1));
            two_layers(&a, &other).unwrap();
            a.entities[0].health += 1;
            assert!(two_layers(&a, &other).is_err());
            assert!(!a.entities[0].as_view().valid_for_play());
        }
    }

    #[test]
    fn pig_lightning_and_horse_seats_share_the_five_tick_rider_window() {
        use Creature::*;
        let other = Life::default();
        let mut a = Life {
            time: 73,
            ..Life::default()
        };
        a.entity([2.; 3], Body::Creature(Pig), 10);
        a.entity([4.; 3], Body::Creature(Horse), 18);
        assert!(a.horses.get_mut(&2).unwrap().board(Horse, 33, 73, false, 0));
        assert!(a.valid_horses());
        for (last, allowed) in [(67, true), (68, false), (73, false), (74, false)] {
            a.saddles.insert(1, Some((33, last)));
            assert_eq!(two_layers(&a, &other).is_ok(), allowed);
        }
        a.saddles.insert(1, Some((44, 73)));
        two_layers(&a, &other).unwrap();
        a.entities[0].body = Body::Creature(Pigman);
        a.pigman_riders.insert(1, (33, 73));
        assert!(two_layers(&a, &other).is_err());
        a.pigman_riders.insert(1, (44, 73));
        two_layers(&a, &other).unwrap();
    }

    #[test]
    fn a_newborn_cannot_inherit_an_unissued_residents_effects() {
        let away = Life::default();
        let mut home = Life::default();
        home.burning.insert(1, 210);
        assert!(two_layers(&home, &away).is_err());
        home.next_id = 1;
        two_layers(&home, &away).unwrap();
        home.burning.insert(0, 210);
        assert!(two_layers(&home, &away).is_err());
    }

    #[test]
    fn dormant_records_check_residents_but_leave_player_numbers_alone() {
        use serde_json::json;
        let away = Life::default();
        let mut home = Life {
            next_id: 2,
            ..Life::default()
        };
        home.environment.owner.insert(2, u64::MAX);
        home.throwers.insert(1, u64::MAX);
        let mut clean = json!(home);
        clean["recovery"] = json!(home.recovery);
        clean["flowers"] = json!(home.flowers);
        clean["waves"] = json!(home.waves);
        clean["sentries"] = json!(home.sentries);
        for (path, entries) in [
            ("creature_recovery", json!({"1":[78, 9],"3":[79, 8]})),
            ("throwers", json!({"3":33})),
            ("helmet_wear", json!({"3":2})),
            ("families.collars", json!({"3":9})),
            ("families.hunt_pause", json!({"3":6100})),
            ("families.feeders", json!({"3":33})),
            ("families.trust", json!({"3":[33,34]})),
            ("families.primer", json!({"3":1})),
            ("families.pairs", json!({"1":[3,2]})),
            ("families.assists", json!({"33":{"3":7}})),
            ("recovery.dizzy", json!({"3":60})),
            ("flowers.rose_players", json!({"33":[3,1]})),
            ("waves.fallen", json!({"3":77})),
            ("sentries.mansion", json!([3])),
        ] {
            let mut value = clean.clone();
            let mut slot = &mut value;
            for part in path.split('.') {
                slot = &mut slot[part];
            }
            *slot = entries;
            let mut read: Life =
                serde_json::from_value(value).unwrap_or_else(|e| panic!("{path}: {e}"));
            let error = two_layers(&read, &away).expect_err(path);
            assert!(error.to_string().contains("actor 3"), "{path}: {error}");
            read.next_id = 3;
            two_layers(&read, &away).unwrap();
        }
        home.alchemy.powder_phase.insert(3, 1);
        let mut read: Life = serde_json::from_value(json!(home)).unwrap();
        assert!(two_layers(&read, &away).is_err());
        read.next_id = 3;
        two_layers(&read, &away).unwrap();
    }

    #[test]
    fn a_departed_resident_can_leave_records_but_never_claim_a_future_birth() {
        let away = Life::default();
        let mut home = Life::default();
        home.entity([2.; 3], Body::Creature(Creature::Pigman), 85);
        home.prepare_old_residents(Generator::Fields, true).unwrap();
        assert_eq!(home.entities[0].carried_hp, Some(85));
        home.entities.clear();
        two_layers(&home, &away).unwrap();
        home.next_id = 0;
        home.entity([2.; 3], Body::Creature(Creature::Pig), 10);
        assert_eq!(home.entities[0].carried_hp, None);
        two_layers(&home, &away).unwrap();

        let mut home = Life::default();
        let mut original = Life::default();
        original.entity([2.; 3], Body::Creature(Creature::Pigman), 20);
        original.equip_raider(0, Creature::Pigman);
        assert!(!original.horde.empty());
        two_layers(&original, &away).unwrap();
        home.entity([2.; 3], Body::Creature(Creature::Pig), 10);
        home.horde = original.horde;
        assert!(two_layers(&home, &away).is_err());

        let mut home = Life::default();
        home.entity([2.; 3], Body::Creature(Creature::Wolf), 8);
        home.names.insert(1, "Turnip".into());
        home.environment.owner.insert(1, u64::MAX);
        two_layers(&home, &away).unwrap();
        for id in [0, 2, u64::MAX] {
            let mut forged = home.clone();
            forged.names.insert(id, "Future".into());
            assert!(two_layers(&forged, &away).is_err());
            forged.names.remove(&id);
            forged.environment.owner.insert(id, 7);
            assert!(two_layers(&forged, &away).is_err());
        }
    }

    #[test]
    fn a_pruned_old_gate_roll_preserves_health_but_cannot_confer_leadership() {
        let mut home = Life::default();
        let parked = Life {
            next_id: 1,
            ..Life::default()
        };
        home.entity([2.; 3], Body::Creature(Creature::Pigman), 85);
        assert!(two_layers(&home, &parked).is_err());
        home.prepare_old_residents(Generator::Fields, false)
            .unwrap();
        assert!(two_layers(&home, &parked).is_err());
        home.prepare_old_residents(Generator::Fields, true).unwrap();
        for _ in 0..2 {
            home = serde_json::from_slice(&serde_json::to_vec(&home).unwrap()).unwrap();
            two_layers(&home, &parked).unwrap();
            assert_eq!(home.entities[0].health, 85);
            assert_eq!(home.horde.cap(&home.entities[0], 20), 20);
        }
        home.entities[0].health = 86;
        assert!(two_layers(&home, &parked).is_err());
        let mut impossible = Life::default();
        impossible.entity([2.; 3], Body::Creature(Creature::Pigman), 101);
        impossible
            .prepare_old_residents(Generator::Fields, true)
            .unwrap();
        assert!(two_layers(&impossible, &parked).is_err());
    }

    #[test]
    fn a_lightning_ticket_can_outlive_its_mount_but_cannot_claim_a_different_one() {
        let mut home = Life::default();
        let away = Life::default();
        home.entity([2.; 3], Body::Creature(Creature::Pig), 10);
        for handle in [0, 1, 2] {
            home.pigman_riders = [(handle, (33, 0))].into();
            assert!(two_layers(&home, &away).is_err());
        }
        home.pigman_riders = [(1, (33, 0))].into();
        home.entities[0].body = Body::Creature(Creature::Pigman);
        two_layers(&home, &away).unwrap();
        home.entities[0].health = 0;
        two_layers(&home, &away).unwrap();
        home.entities.clear();
        two_layers(&home, &away).unwrap();
    }

    #[test]
    fn one_owner_cannot_hold_two_current_saddles_across_layers() {
        let mut home = Life::default();
        let mut away = Life::default();
        for layer in [&mut home, &mut away] {
            layer.time = 73;
            layer.entity([2.; 3], Body::Creature(Creature::Pig), 10);
            layer.saddles.insert(1, Some((33, 73)));
        }
        assert!(two_layers(&home, &away).is_err());
        away.saddles.insert(1, Some((34, 73)));
        two_layers(&home, &away).unwrap();
        away.saddles.insert(1, Some((33, 67)));
        two_layers(&home, &away).unwrap();
    }

    #[test]
    fn collisions_within_one_layer_or_one_birth_are_never_renumbered() {
        let mut a = Life::default();
        let mut b = Life::default();
        for l in [&mut a, &mut b] {
            l.entity([1.; 3], Body::Creature(Creature::Pig), 9);
        }
        two_layers(&a, &b).unwrap();
        let original = a.entities[0].identity(Overworld);
        assert_ne!(original, b.entities[0].identity(Nether));
        b.entities[0].birth = Some(original);
        assert!(two_layers(&a, &b).is_err());
        b.entities[0].birth = None;
        let next = b.next_id;
        b.entities.push(b.entities[0].clone());
        assert!(two_layers(&a, &b).is_err());
        assert_eq!(b.next_id, next);
        b.entities.pop();
        b.next_id = 0;
        assert!(two_layers(&a, &b).is_err());
        b.next_id = next;
        b.entities[0].birth = Some(ActorKey {
            dimension: Overworld,
            serial: 2,
        });
        assert!(two_layers(&a, &b).is_err());
        b.entities[0].birth = Some(ActorKey {
            dimension: Dimension::End,
            serial: 1,
        });
        assert!(two_layers(&a, &b).is_err());
    }

    #[test]
    fn large_birth_handles_round_trip_without_reusing_the_frame_namespace() {
        let mut life = Life {
            next_id: (1 << 53) + 8,
            ..Life::default()
        };
        life.entity([0.; 3], Body::Creature(Creature::Pig), 10);
        let saved = serde_json::to_vec(&life).unwrap();
        let mut read: Life = serde_json::from_slice(&saved).unwrap();
        assert_eq!(read.entities[0].identity(Overworld).serial, (1 << 53) + 9);
        let other = Life::default();
        two_layers(&read, &other).unwrap();
        for bad in [u64::MAX - 16, u64::MAX] {
            read.next_id = bad;
            assert!(two_layers(&read, &other).is_err());
        }
        assert!(read.next_handle().is_none());
    }

    #[test]
    fn names_and_ownership_cannot_attach_an_unrelated_saddle() {
        let mut a = Life::default();
        let b = Life::default();
        a.entity([2.; 3], Body::Creature(Creature::Sheep), 7);
        a.names.insert(1, "Flax".into());
        a.saddles.insert(1, None);
        assert!(two_layers(&a, &b).is_err());
        a.saddles.clear();
        for id in 2..=3 {
            a.entity([2.; 3], Body::Creature(Creature::Pig), 9);
            a.saddles.insert(id, Some((33, 0)));
        }
        assert!(two_layers(&a, &b).is_err());
        a.saddles.insert(3, None);
        two_layers(&a, &b).unwrap();
    }
}
