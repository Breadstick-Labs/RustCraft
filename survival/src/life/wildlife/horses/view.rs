//! Visible state for solo and multiplayer. Riders are indexes
//! in this frame only. Owners, temper, genetics and future rolls stay private.
use super::{Coat, Tack};
use crate::life::{
    Body, Cell, Creature, Entity, Explorer, Jockey, Life, Point, Ride, cell,
    wildlife::{Countdown, Goal},
};
use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct HorseView {
    pub cages: Vec<Cell>,
    pub animals: Vec<Appearance>,
    /// Non-horse pairs with both IDs visible in this frame.
    pub jockeys: Vec<Jockey>,
    /// Additional players in seat order, grouped by mount ID. Like Appearance::rider,
    /// zero means the observer and positive indexes refer to peers.
    pub rear: Vec<(u64, u8)>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Appearance {
    pub id: u64,
    pub tame: bool,
    pub tack: Tack,
    /// Other observers see the attached chest. Only an open station gets the items.
    pub cargo_slots: u8,
    pub max_health: u16,
    pub charge: u8,
    pub grazing: bool,
    pub airborne: bool,
    // Zero denotes the viewer. Peers are numbered from one.
    pub rider: Option<u8>,
    /// Entity ID of a mounted skeleton, only when both are in this frame.
    pub jockey: Option<u64>,
}

fn visible_mount(e: &Entity) -> Option<Creature> {
    match e.body {
        Body::Creature(k) | Body::Young(k) if k.horse_mount() => Some(k),
        Body::Creature(k) if k.tack_mount() && (!k.nautilus() || e.bonded()) => Some(k),
        _ => None,
    }
}

impl HorseView {
    pub fn animal(&self, id: u64) -> Option<&Appearance> {
        self.animals
            .binary_search_by_key(&id, |m| m.id)
            .ok()
            .map(|i| &self.animals[i])
    }

    pub fn passenger(&self, id: u64) -> Option<u8> {
        self.passengers(id).next()
    }

    pub fn passengers(&self, id: u64) -> impl Iterator<Item = u8> + '_ {
        let first = self.rear.partition_point(|&(mount, _)| mount < id);
        self.rear[first..]
            .iter()
            .take_while(move |&&(mount, _)| mount == id)
            .map(|&(_, peer)| peer)
    }

    pub fn valid(&self, entities: &[Entity], viewer: &Explorer, peers: usize) -> bool {
        if self.cages.len() > Life::VIEW_LIMIT
            || self.animals.len() > Life::VIEW_LIMIT
            || self.rear.len() > 3 * self.animals.len()
            || self.rear.windows(2).any(|w| w[0].0 > w[1].0)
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
        let mut passengers = 0;
        for e in entities {
            let Some(kind) = visible_mount(e) else {
                continue;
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
                || (kind == Creature::Strider
                    && (m.charge != 0 || m.rider.is_some() && m.tack.saddle.is_none()))
                || (kind == Creature::HappyGhast && m.rider.is_some() && m.tack.harness().is_none())
                || ((kind.nautilus() || matches!(kind, Creature::Strider | Creature::HappyGhast))
                    && (!m.tame || m.grazing || m.airborne || m.jockey.is_some()))
                || m.jockey.is_some_and(|id| {
                    m.rider.is_some()
                        || !m.tame
                        || m.grazing
                        || m.tack != Tack::default()
                        || !mounted.insert(id)
                        || !super::storm::linked(e, id, entities)
                })
                || (kind.camel() && (!m.tame || m.jockey.is_some() || m.grazing))
                || (!kind.camel() && !(15..=30).contains(&m.max_health))
                || (!kind.inherits_horse_traits() && m.max_health != kind.max_hp())
                || !m.tack.fits(kind)
                || (m.cargo_slots != 0 && (!m.tame || !kind.supports_pack(m.cargo_slots)))
                || e.health > m.max_health
                || m.charge > 10
                || !m.tack.valid()
                || !m.tame && m.tack != Tack::default()
                || young && (m.tame || m.rider.is_some())
                || m.charge > 0 && m.tack.saddle.is_none()
                || (kind == Creature::SkeletonHorse && !m.tame && m.rider.is_some())
                || m.rider.is_some_and(|i| {
                    usize::from(i) > peers
                        || !riders.insert(i)
                        // Jockey::valid checks driven mounts itself. A Strider
                        // may carry a human while riding its own parent.
                        || !matches!(kind, Creature::CamelHusk | Creature::Strider)
                            && !mounted.insert(e.id)
                })
            {
                return false;
            }
            if m.rider == Some(0) {
                aboard = Some(e.id);
            }
            let capacity = if kind == Creature::HappyGhast {
                3
            } else {
                usize::from(kind.camel())
            };
            for (slot, index) in self.passengers(e.id).enumerate() {
                if slot >= capacity
                    || m.rider.is_none()
                    || usize::from(index) > peers
                    || !riders.insert(index)
                {
                    return false;
                }
                passengers += 1;
                if index == 0 {
                    aboard = Some(e.id);
                }
            }
        }
        let mount = if let Some(Ride::Horse(id)) = viewer.mount {
            Some(id)
        } else {
            None
        };
        aboard == mount
            && passengers == self.rear.len()
            && horses.len() == self.animals.len()
            && Jockey::valid(&self.jockeys, entities, &mut mounted, |id| {
                self.animal(id).is_some_and(|m| m.rider.is_some())
            })
            && self.jockeys.iter().all(|j| {
                self.passenger(j.mount).is_none()
                    && (!j.requires_saddle(entities)
                        || self
                            .animal(j.mount)
                            .is_some_and(|m| m.tack.saddle.is_some()))
            })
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
        self.mount_kind(e).map(|_| e)
    }

    // Local single-body picks see the authoritative entity, whereas a
    // remote pick has just the bond marker from the visible copy.
    fn mount_kind(&self, e: &Entity) -> Option<Creature> {
        visible_mount(e).or_else(|| match e.body {
            Body::Creature(k) if k.nautilus() && self.environment.owner.contains_key(&e.id) => {
                Some(k)
            }
            _ => None,
        })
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
                .filter(|&p| super::super::spawners::in_range(p, feet))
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
            let Some(kind) = self.mount_kind(e).filter(|_| e.health > 0) else {
                continue;
            };
            if let Some(h) = self.horses.get(&e.id) {
                let index = |who| {
                    riders
                        .iter()
                        .find_map(|&(id, owner, n)| (id == e.id && Some(owner) == who).then_some(n))
                };
                let front = index(h.rider());
                // A distant observer can see the back passenger alone at a
                // chunk boundary. Omit that partial pair from the mount view.
                if front.is_some() {
                    for peer in h.riders().into_iter().skip(1).filter_map(index) {
                        view.rear.push((e.id, peer));
                    }
                }
                view.animals.push(Appearance {
                    id: e.id,
                    tame: h.tame(),
                    tack: h.tack,
                    cargo_slots: h.cargo.len() as u8,
                    max_health: h.traits.health,
                    charge: h.charged(),
                    grazing: kind.horse_mount()
                        && h.rider().is_none()
                        && h.jockey.is_none()
                        && self
                            .brains
                            .get(&e.id)
                            .is_some_and(|b| b.plan.goal == Goal::Forage && b.plan.reached(e.at)),
                    airborne: h.airborne(),
                    rider: front,
                    jockey: h.jockey.filter(|&id| super::storm::linked(e, id, entities)),
                });
            } else if kind != Creature::Horse {
                view.animals.push(Appearance {
                    id: e.id,
                    tame: !kind.horse_mount(),
                    tack: Tack::default(),
                    cargo_slots: 0,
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
        view.rear.sort_by_key(|&(id, _)| id);
        view.jockeys = Jockey::visible(&self.jockeys, entities, |id| {
            view.animal(id).is_some_and(|m| m.rider.is_some())
        });
        view
    }
}
