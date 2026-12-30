//! A hopper cart stores its five wells in the same save record as other
//! carts. Empty wells are explicit so a viewer keeps the same slot numbers.
use super::{Fleet, Machines, Vehicle, VehicleKind, World};
use serde::{Deserialize, Deserializer, Serialize, Serializer, de::Error};
use std::collections::HashSet;

type Raw = (u16, u64, u8);
pub(super) const EMPTY: Raw = (0, 0, 0);
pub(super) const CHEST_CART_SLOTS: usize = 27;

impl VehicleKind {
    pub fn hopper(self) -> bool {
        matches!(self, Self::HopperCart { .. })
    }

    pub fn has_storage(self) -> bool {
        self.fixed_slots()
    }
}

// Steering precedes the next simulation tick. Save one stroke per seat,
// never an input vector, and keep the two-field binary layout unchanged.
#[derive(Serialize, Deserialize)]
#[serde(rename = "Fleet")]
struct SavedFleet<T> {
    next: u64,
    crafts: T,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    rowing: Vec<u64>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    passengers: Vec<(u64, u64, u64)>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    aloft: Vec<u64>,
}

impl Serialize for Fleet {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut rowing = Vec::new();
        if serializer.is_human_readable() {
            for v in &self.crafts {
                if v.view.kind.boat()
                    && v.push != [0.; 2]
                    && let Some(ticket) = v.rider
                {
                    rowing.push(ticket);
                }
            }
        }
        let passengers: Vec<_> = self
            .crafts
            .iter()
            .filter_map(|v| v.passenger.map(|(ticket, time)| (v.view.id, ticket, time)))
            .collect();
        let aloft: Vec<_> = self
            .crafts
            .iter()
            .filter(|v| v.aloft)
            .map(|v| v.view.id)
            .collect();
        if !serializer.is_human_readable() && (!passengers.is_empty() || !aloft.is_empty()) {
            return Err(serde::ser::Error::custom(
                "second seats and suspended boats require a world checkpoint",
            ));
        }
        SavedFleet {
            aloft,
            passengers,
            next: self.next,
            crafts: &self.crafts,
            rowing,
        }
        .serialize(serializer)
    }
}

impl<'de> Deserialize<'de> for Fleet {
    fn deserialize<D: Deserializer<'de>>(de: D) -> Result<Self, D::Error> {
        #[derive(Deserialize)]
        struct Saved {
            next: u64,
            crafts: Vec<Vehicle>,
        }
        let SavedFleet {
            next,
            mut crafts,
            aloft,
            passengers,
            rowing,
        } = if de.is_human_readable() {
            SavedFleet::deserialize(de)?
        } else {
            let Saved { next, crafts } = Saved::deserialize(de)?;
            SavedFleet {
                next,
                crafts,
                rowing: Vec::new(),
                passengers: Vec::new(),
                aloft: Vec::new(),
            }
        };
        let mut pending: HashSet<_> = rowing.iter().copied().collect();
        if pending.len() != rowing.len() {
            return Err(D::Error::custom("duplicate rowing seat"));
        }
        let mut flying: HashSet<_> = aloft.iter().copied().collect();
        if flying.len() != aloft.len() {
            return Err(D::Error::custom("duplicate suspended boat"));
        }
        let mut ids = HashSet::new();
        for v in &mut crafts {
            let kind = v.view.kind;
            v.aloft = kind.boat() && flying.remove(&v.view.id);
            if v.view.id == 0
                || v.view.id > next
                || !ids.insert(v.view.id)
                || !v
                    .view
                    .at
                    .into_iter()
                    .chain(v.dir)
                    .chain([v.speed, v.view.yaw])
                    .all(f32::is_finite)
                || v.rider.is_some_and(|r| {
                    !matches!(
                        kind,
                        VehicleKind::Cart
                            | VehicleKind::Boat
                            | VehicleKind::WoodBoat(_)
                            | VehicleKind::ChestBoat(_)
                    ) || r <= v.view.id
                        || r > next
                        || !ids.insert(r)
                })
            {
                return Err(D::Error::custom("invalid vehicle or seat identity"));
            }
            if kind == VehicleKind::CommandCart && (v.fuel != 0 || !v.cargo.is_empty()) {
                return Err(D::Error::custom("invalid command cart"));
            }
            if let VehicleKind::SpawnerCart { egg } = kind
                && (!v.cargo.is_empty() || v.fuel > 799 || egg.is_none() && v.fuel != 0)
            {
                return Err(D::Error::custom("invalid spawner cart"));
            }
            if kind == VehicleKind::TntCart && (v.fuel > 80 || !v.cargo.is_empty()) {
                return Err(D::Error::custom("invalid explosive cart"));
            }
            if matches!(kind,VehicleKind::WoodBoat(i) if !(632..=641).contains(&i))
                || matches!(kind,VehicleKind::ChestBoat(i) if !(621..=631).contains(&i))
            {
                return Err(D::Error::custom("invalid boat"));
            }
            // Old chest carts store only occupied slots. Keep the checkpoint
            // intact until a writer needs one of the implicit empty slots.
            let wrong_size = match kind {
                VehicleKind::ChestCart => v.cargo.len() > CHEST_CART_SLOTS,
                VehicleKind::ChestBoat(_) => v.cargo.len() != CHEST_CART_SLOTS,
                _ => v.cargo.len() != 5,
            };
            if kind.fixed_slots()
                && (wrong_size
                    || v.fuel != 0
                    || v.cargo
                        .iter()
                        .any(|s| *s != EMPTY && (s.0 == 0 || s.2 == 0)))
            {
                return Err(D::Error::custom("invalid vehicle storage"));
            }
            if kind.boat() && v.rider.is_some_and(|ticket| pending.remove(&ticket)) {
                if v.dir == [0.; 2] || v.dir[0].hypot(v.dir[1]) > 1. + 2. * f32::EPSILON {
                    return Err(D::Error::custom("invalid rowing direction"));
                }
                v.push = v.dir;
            }
        }
        for (id, ticket, time) in passengers {
            let v = crafts
                .iter_mut()
                .find(|v| v.view.id == id)
                .ok_or_else(|| D::Error::custom("unknown passenger vehicle"))?;
            if v.view.kind.seat_count() != 2
                || v.rider.is_none()
                || v.passenger.is_some()
                || ticket <= id
                || ticket > next
                || !ids.insert(ticket)
            {
                return Err(D::Error::custom("invalid passenger ticket"));
            }
            v.passenger = Some((ticket, time));
        }
        if !flying.is_empty() {
            return Err(D::Error::custom("unknown suspended boat"));
        }
        if !pending.is_empty() {
            return Err(D::Error::custom("invalid rowing seat"));
        }
        Ok(Self { next, crafts })
    }
}

impl Fleet {
    /// Command output takes priority over inventory fullness on the same detector.
    pub fn detected_command(&self, at: [i32; 3], w: &World, machines: &Machines) -> Option<u64> {
        let rail = w.loaded_block(at).or_else(|| w.edited_block(at))?;
        self.views()
            .find(|v| {
                v.kind == VehicleKind::CommandCart && machines.detects_cart(w, at, rail, v.at)
            })
            .map(|v| v.id)
    }

    /// Slot capacity and stored stacks for a cart on a detector rail.
    pub fn cart_contents(
        &self,
        at: [i32; 3],
        w: &World,
        machines: &Machines,
    ) -> Option<(usize, &[Raw])> {
        let rail = w.loaded_block(at).or_else(|| w.edited_block(at))?;
        self.crafts.iter().find_map(|v| {
            let slots = match v.view.kind {
                VehicleKind::ChestCart => CHEST_CART_SLOTS,
                VehicleKind::HopperCart { .. } => 5,
                _ => return None,
            };
            machines
                .detects_cart(w, at, rail, v.view.at)
                .then_some((slots, v.cargo.as_slice()))
        })
    }

    /// Only the authoritative vehicle owns these slots. An empty well is
    /// (0, 0, 0) and never appears in stored_stacks, spills or migrations.
    pub fn hopper_cargo(&self, id: u64) -> Option<&[Raw; 5]> {
        let v = self
            .crafts
            .iter()
            .find(|v| v.view.id == id && v.view.kind.hopper())?;
        v.cargo.as_slice().try_into().ok()
    }

    pub fn hopper_cargo_mut(&mut self, id: u64) -> Option<&mut [Raw; 5]> {
        let v = self
            .crafts
            .iter_mut()
            .find(|v| v.view.id == id && v.view.kind.hopper())?;
        v.cargo.as_mut_slice().try_into().ok()
    }

    pub fn vehicle_chest_slots(&self, id: u64) -> Option<std::borrow::Cow<'_, [Raw]>> {
        let v = self.crafts.iter().find(|v| {
            v.view.id == id
                && matches!(
                    v.view.kind,
                    VehicleKind::ChestBoat(_) | VehicleKind::ChestCart
                )
        })?;
        let mut slots = std::borrow::Cow::Borrowed(v.cargo.as_slice());
        if slots.len() < CHEST_CART_SLOTS {
            slots.to_mut().resize(CHEST_CART_SLOTS, EMPTY);
        }
        Some(slots)
    }
    pub fn window_slot(&mut self, id: u64, i: usize) -> Option<&mut Raw> {
        self.crafts
            .iter_mut()
            .find(|v| v.view.id == id && v.view.kind.fixed_slots())?
            .storage_mut()
            .get_mut(i)
    }
    pub fn valid_hopper_cargo(&self, mut valid: impl FnMut(u16, u64, u8) -> bool) -> bool {
        self.crafts
            .iter()
            .filter(|v| v.view.kind.hopper() || matches!(v.view.kind, VehicleKind::ChestBoat(_)))
            .all(|v| {
                v.cargo
                    .iter()
                    .all(|&(id, meta, n)| (id, meta, n) == EMPTY || valid(id, meta, n))
            })
    }
}

impl Vehicle {
    pub(super) fn storage_mut(&mut self) -> &mut [Raw] {
        if self.view.kind == VehicleKind::ChestCart {
            self.cargo.resize(CHEST_CART_SLOTS, EMPTY);
        }
        &mut self.cargo
    }
}

pub(super) fn take(
    cargo: &mut [Raw],
    mut accepts: impl FnMut(u16, u64) -> bool,
) -> Option<(u16, u64)> {
    for slot in cargo {
        let (id, meta, n) = *slot;
        if n != 0 && accepts(id, meta) {
            *slot = if n == 1 { EMPTY } else { (id, meta, n - 1) };
            return Some((id, meta));
        }
    }
    None
}
