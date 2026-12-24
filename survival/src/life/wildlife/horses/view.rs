//! Visible state for solo and multiplayer. Riders are indexes
//! in this frame only. Owners, temper, genetics and future rolls stay private.
use super::{Coat, Tack};
use crate::life::{
    Body, Cell, Creature, Entity, Explorer, Life, Point, Ride, cell, center, dist,
    wildlife::{Countdown, Goal},
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct HorseView {
    pub cages: Vec<Cell>,
    pub animals: Vec<Appearance>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Appearance {
    pub id: u64,
    pub tame: bool,
    pub tack: Tack,
    pub max_health: u16,
    pub charge: u8,
    pub grazing: bool,
    pub airborne: bool,
    // Zero denotes the viewer. Peers are numbered from one.
    pub rider: Option<u8>,
    /// Entity ID of a mounted skeleton, only when both are in this frame.
    pub jockey: Option<u64>,
}

impl HorseView {
    pub fn animal(&self, id: u64) -> Option<&Appearance> {
        self.animals
            .binary_search_by_key(&id, |m| m.id)
            .ok()
            .map(|i| &self.animals[i])
    }

    pub fn valid(&self, entities: &[Entity], viewer: &Explorer, peers: usize) -> bool {
        if self.cages.len() > Life::VIEW_LIMIT
            || self.animals.len() > Life::VIEW_LIMIT
            || entities.len() > Life::VIEW_LIMIT
            || self.cages.windows(2).any(|p| p[0] >= p[1])
            || self.cages.iter().any(|p| !crate::life::saved_cell(p[1]))
            || self.animals.windows(2).any(|p| p[0].id >= p[1].id)
        {
            return false;
        }
        let mut riders = BTreeSet::new();
        let mut mounted = BTreeSet::new();
        let mut horses = BTreeSet::new();
        let mut aboard = None;
        for e in entities {
            let kind = match e.body {
                Body::Creature(k) | Body::Young(k) if k.horse_mount() => k,
                _ => continue,
            };
            if kind == Creature::Horse && Coat::from_code(e.fleece).is_none() {
                return false;
            }
            if e.health == 0 {
                continue;
            }
            let Some(m) = self.animal(e.id) else {
                return false;
            };
            let young = matches!(e.body, Body::Young(_));
            if !horses.insert(e.id)
                || m.jockey.is_some_and(|id| {
                    m.rider.is_some()
                        || !m.tame
                        || m.grazing
                        || m.tack != Tack::default()
                        || !mounted.insert(id)
                        || !super::storm::linked(e, id, entities)
                })
                || !(15..=30).contains(&m.max_health)
                || (kind != Creature::Horse && m.max_health != kind.max_hp())
                || !m.tack.fits(kind)
                || e.health > m.max_health
                || m.charge > 10
                || !m.tack.valid()
                || !m.tame && m.tack != Tack::default()
                || young && (m.tame || m.rider.is_some())
                || m.charge > 0 && m.tack.saddle.is_none()
                || (kind == Creature::SkeletonHorse && !m.tame && m.rider.is_some())
                || m.rider
                    .is_some_and(|i| usize::from(i) > peers || !riders.insert(i))
            {
                return false;
            }
            if m.rider == Some(0) {
                aboard = Some(e.id);
            }
        }
        let mount = if let Some(Ride::Horse(id)) = viewer.mount {
            Some(id)
        } else {
            None
        };
        aboard == mount && horses.len() == self.animals.len()
    }
}

impl Life {
    pub fn horse_target(
        &self,
        world: &mut rustcraft_voxel::World,
        player: &rustcraft_voxel::player::Player,
        hit: Option<Cell>,
    ) -> Option<&Entity> {
        let i = self.nearest_animal(
            world,
            player.feet,
            player.eye().to_array(),
            player.forward().to_array(),
            hit,
        )?;
        let e = &self.entities[i];
        matches!(
            e.body,
            Body::Creature(k) | Body::Young(k) if k.horse_mount()
        )
        .then_some(e)
    }

    pub fn horse_tack(&self, id: u64) -> Option<Tack> {
        self.horses.get(&id).map(|m| m.tack)
    }

    pub fn horse_view<'a>(
        &self,
        feet: Point,
        entities: &[Entity],
        viewer: &'a Explorer,
        peers: impl IntoIterator<Item = &'a Explorer>,
    ) -> HorseView {
        let mut view = HorseView::default();
        let x = cell(feet)[0];
        view.cages.extend(
            self.spawner_ticks
                .range(
                    [x.saturating_sub(17), i32::MIN, i32::MIN]
                        ..=[x.saturating_add(17), i32::MAX, i32::MAX],
                )
                .filter_map(|(&p, count)| matches!(count, Countdown::Horse { .. }).then_some(p))
                .filter(|&p| dist(center(p), feet) < 16. * 16.)
                .take(Self::VIEW_LIMIT),
        );
        let riders = std::iter::once(viewer)
            .chain(peers)
            .enumerate()
            .filter_map(|(n, a)| {
                if let Some(Ride::Horse(id)) = a.mount {
                    Some((id, a.owner, u8::try_from(n).ok()?))
                } else {
                    None
                }
            })
            .collect::<Vec<_>>();
        for e in entities.iter().take(Self::VIEW_LIMIT) {
            let kind = match e.body {
                Body::Creature(k) | Body::Young(k) if k.horse_mount() && e.health > 0 => k,
                _ => continue,
            };
            if let Some(h) = self.horses.get(&e.id) {
                view.animals.push(Appearance {
                    id: e.id,
                    tame: h.tamer.is_some(),
                    tack: h.tack,
                    max_health: h.traits.health,
                    charge: h.charged(),
                    grazing: h.rider().is_none()
                        && h.jockey.is_none()
                        && self
                            .brains
                            .get(&e.id)
                            .is_some_and(|b| b.plan.goal == Goal::Forage && b.plan.reached(e.at)),
                    airborne: h.airborne(),
                    rider: riders.iter().find_map(|&(id, owner, n)| {
                        (id == e.id && Some(owner) == h.rider()).then_some(n)
                    }),
                    jockey: h.jockey.filter(|&id| super::storm::linked(e, id, entities)),
                });
            } else if kind != Creature::Horse {
                view.animals.push(Appearance {
                    id: e.id,
                    tame: false,
                    tack: Tack::default(),
                    max_health: kind.max_hp(),
                    charge: 0,
                    grazing: false,
                    airborne: false,
                    rider: None,
                    jockey: None,
                });
            }
        }
        view.animals.sort_unstable_by_key(|m| m.id);
        view
    }
}
