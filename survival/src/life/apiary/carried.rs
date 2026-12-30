//! A portable inhabited home cannot be stacked, split, rebuilt from a
//! palette index or placed twice. Empty hives carry just their honey level.
use super::*;

use crate::PayloadId;

impl Stack {
    pub(crate) fn carried_hive(id: u16, level: u8, count: usize, ticket: u64) -> Self {
        Self {
            id,
            meta: u64::from(level) | (count as u64) << 3 | ticket << 5,
            count: 1,
        }
    }
}

impl Parcel {
    fn item(&self, ticket: u64) -> Stack {
        Stack::carried_hive(self.home.id, self.level, self.home.residents.len(), ticket)
    }
}

impl Apiary {
    // Keep the origin in the ticket, not the destination. Outward and
    // return crossings preserve identity even if both layers issued #1.
    pub(super) fn seal(&mut self, dim: Dimension, home: Home, level: u8) -> Stack {
        if home.residents.is_empty() {
            return Stack::carried_hive(home.id, level, 0, 0);
        }
        debug_assert!(self.issued < MAX_ISSUED);
        let ticket = PayloadId::issue(&mut self.issued, dim)
            .expect("checked the smaller apiary limit before harvest")
            .raw();
        let parcel = Parcel { home, level };
        let item = parcel.item(ticket);
        self.packed.insert(ticket, parcel);
        item
    }
}

fn ticket(s: Stack) -> Option<u64> {
    s.hive_bees()?;
    let crate::Components::Hive { ticket, .. } = s.components()? else {
        return None;
    };
    ticket.map(crate::PayloadId::raw)
}

pub(in crate::life) fn possessions(actor: &Explorer) -> impl Iterator<Item = Stack> + '_ {
    let pack = &actor.pack;
    pack.items
        .belt
        .iter()
        .chain(&pack.items.bag)
        .chain(&pack.grid.slots)
        .chain(&actor.gear.armor)
        .chain(std::iter::once(&actor.gear.offhand))
        .chain(actor.ender_slots())
        .flatten()
        .copied()
        .chain(pack.cursor)
}

#[must_use = "restore the portable homes in the destination life"]
pub struct MovingHomes {
    effects: MovingEffects,
    cargo: MovingCargo,
}

#[must_use = "restore the items and all nested contents together"]
pub(in crate::life) struct MovingCargo {
    homes: Vec<(u64, Parcel)>,
    books: Vec<(u64, village::Volume)>,
    tags: Vec<(u64, String)>,
    pond: Vec<(u64, village::PackedPond)>,
    boxes: Vec<(u64, crate::environment::Chest)>,
    bundles: BTreeMap<u64, Vec<Stack>>,
}

// Clocks may differ between layers. Move the owner and source tick
// together with effects only after the trip has been accepted.
struct MovingEffects {
    owner: u64,
    from: u64,
    omens: wildlife::CarriedOmens,
    curses: Option<afflictions::Curses>,
}

impl Life {
    /// Called after a successful gate check and before publishing the
    /// arrival, never on a denied trip or an ordinary disconnection.
    pub fn take_homes(&mut self, actor: &Explorer) -> MovingHomes {
        MovingHomes {
            effects: MovingEffects {
                owner: actor.owner,
                from: self.time,
                omens: self.relics.take_omens(actor.owner),
                curses: self.afflictions.take(actor.owner),
            },
            cargo: self.take_cargo(|| possessions(actor)),
        }
    }

    /// A carried container, its own contents and the records backing each
    /// stack are a single unit for players and scavengers alike.
    pub(in crate::life) fn take_cargo<I: Iterator<Item = Stack>>(
        &mut self,
        items: impl Fn() -> I,
    ) -> MovingCargo {
        let mut homes = Vec::new();
        let mut boxes = Vec::new();
        if !self.shulkers.packed.is_empty() {
            for item in items() {
                if let Some(contents) = self.shulkers.take(item) {
                    boxes.push((item.meta, contents));
                }
            }
        }
        let outer = || {
            items().chain(
                boxes
                    .iter()
                    .flat_map(|(_, slots)| slots.iter().flatten().copied()),
            )
        };
        let bundles = self.bundles.take_nested(outer());
        let portable = || outer().chain(bundles.values().flatten().copied());
        if !self.apiary.packed.is_empty() {
            for item in portable() {
                if let Some(id) = ticket(item)
                    && self.exact_home(item)
                    && let Some(home) = self.apiary.packed.remove(&id)
                {
                    homes.push((id, home));
                }
            }
        }
        let books = self.library.take(portable());
        let tags = self.library.take_tags(portable());
        let pond = self.library.move_pond(portable());
        MovingCargo {
            tags,
            pond,
            homes,
            boxes,
            bundles,
            books,
        }
    }

    pub fn bring_homes(&mut self, homes: MovingHomes) {
        let MovingEffects {
            owner,
            from,
            omens,
            curses,
        } = homes.effects;
        self.relics.bring_omens(owner, omens, from, self.time);
        self.afflictions.bring(owner, curses, from, self.time);
        self.bring_cargo(homes.cargo);
    }

    pub(in crate::life) fn bring_cargo(&mut self, cargo: MovingCargo) {
        self.bundles.bring(cargo.bundles);
        self.library.bring(cargo.books);
        self.library.bring_tags(cargo.tags);
        self.library.bring_pond(cargo.pond);
        for (id, slots) in cargo.boxes {
            self.shulkers.packed.entry(id).or_insert(slots);
        }
        for (id, home) in cargo.homes {
            // Save admission and the issuing dimension prevent collisions.
            self.apiary.packed.entry(id).or_insert(home);
        }
    }

    pub(in crate::life) fn exact_home(&self, item: Stack) -> bool {
        if item.is_bundle() {
            return self.bundles.accepts(item);
        }
        if item.is_shulker_box() {
            return self.shulkers.accepts(item);
        }
        if item.is_named_pond() {
            return self.library.pond(item).is_some();
        }
        item.hive_bees().is_none()
            || item.valid()
                && ticket(item).is_none_or(|id| {
                    self.apiary
                        .packed
                        .get(&id)
                        .is_some_and(|parcel| parcel.item(id) == item)
                })
    }

    /// Call after changing the voxel, before releasing the hand.
    pub(in crate::life) fn unpack_home(&mut self, p: Cell, item: Stack) {
        if let Some(contents) = self.shulkers.take(item) {
            self.environment.chests.insert(p, contents);
        }
        if item.hive_bees().is_none() {
            return;
        }
        let home = if let Some(id) = ticket(item) {
            self.apiary
                .packed
                .remove(&id)
                .expect("checked occupied home")
                .home
        } else {
            Home::empty(item.id)
        };
        self.apiary.homes.insert(p, home);
    }

    /// Restore custody after the survival action, before Creative could
    /// replace a spent payload with its original hand snapshot.
    pub(in crate::life) fn retired_home(&self, item: Stack) -> bool {
        !self.bundles.accepts(item)
            || !self.shulkers.accepts(item)
            || item.is_named_pond() && self.library.pond(item).is_none()
            || ticket(item).is_some_and(|id| !self.apiary.packed.contains_key(&id))
    }

    /// Creative replacement and a despawn are genuine deletions.
    pub(in crate::life) fn discard_home(&mut self, item: Stack) {
        if let Some(contents) = self.shulkers.take(item) {
            for stack in contents.into_iter().flatten() {
                self.discard_home(stack);
            }
        }
        // Every nested bundle consumes at least four more units than its children.
        if let Some(contents) = self.bundles.take(item) {
            for stack in contents {
                self.discard_home(stack);
            }
        }
        self.apiary.discard(item);
        self.library.discard(item);
    }

    pub(in crate::life) fn physical_stacks(&self) -> impl Iterator<Item = Stack> + '_ {
        let loose = self.entities.iter().filter_map(|e| match e.body {
            Body::Drop(s) => Some(s),
            _ => None,
        });
        let stations = self
            .furnaces
            .iter()
            .flat_map(|(_, f)| [f.input, f.fuel, f.output])
            .flatten()
            .chain(self.brewing.iter().flat_map(|(_, s)| s.contents()));
        let stored = self
            .environment
            .chests
            .values()
            .flatten()
            .flatten()
            .copied()
            .chain(self.shulkers.packed.values().flatten().flatten().copied())
            .chain(self.bundles.stacks())
            .chain(self.furnishings.frames.values().filter_map(|f| f.item))
            .chain(self.hoppers.stacks())
            .chain(
                self.automation
                    .values()
                    .flat_map(|d| d.slots.iter().flatten().copied()),
            )
            .chain(self.earthen.stacks())
            .chain(
                self.furnishings
                    .shelves
                    .values()
                    .flat_map(|s| s.slots)
                    .flatten(),
            )
            .chain(self.environment.detached.iter().map(|&(_, item)| item));
        let raw = self
            .machines
            .stored_stacks()
            .chain(self.fleet.stored_stacks())
            .map(|(id, meta, count)| Stack { id, meta, count });
        loose
            .chain(stations)
            .chain(stored)
            .chain(raw)
            .chain(self.allay_stacks())
            .chain(self.families.panda_meals.values().filter_map(|m| m.food()))
            .chain(self.displays.values().flat_map(|state| state.stacks()))
            .chain(
                self.families
                    .fox_chew
                    .keys()
                    .filter_map(|id| self.families.carried.get(id).copied()),
            )
            .chain(
                self.horses
                    .values()
                    .flat_map(|h| h.cargo.iter().flatten().copied()),
            )
            .chain(self.recovery.acquired_stacks())
            .chain(self.copper_cargo.values().copied())
    }

    /// Check all dimensions together at the save boundary. Looking only
    /// at one would mistake an offline traveller's home for an orphan.
    pub fn check_custody<'a>(
        mut layers: impl Iterator<Item = (Dimension, &'a Self)> + Clone,
        players: impl Iterator<Item = &'a Explorer> + Clone,
    ) -> std::io::Result<()> {
        let mut riders = Self::check_actors(layers.clone())?;
        // Check before writing a new checkpoint, including the raw tuples
        // held in vehicles and magazines. A legacy bottle remains inert.
        let inventory = players.clone().flat_map(possessions);
        let world = layers.clone().flat_map(|(_, life)| life.physical_stacks());
        if let Some(bad) = inventory
            .chain(world)
            .find(|s| !s.valid() && !s.opaque_legacy_bottle())
        {
            return Err(std::io::Error::other(format!(
                "Invalid stack for item {}. Check its variant and quantity before saving.",
                bad.id
            )));
        }
        if players.clone().any(|actor| !actor.gear.valid_equipment()) {
            return Err(std::io::Error::other("Invalid equipped item or slot"));
        }
        if !layers
            .clone()
            .all(|(dimension, life)| life.distinct_seats(dimension, players.clone(), &mut riders))
        {
            return Err(std::io::Error::other("Duplicate vehicle seat claim"));
        }
        if !layers.clone().all(|(_, life)| life.valid_tridents()) {
            return Err(std::io::Error::other("Invalid thrown trident"));
        }
        let mut pending = BTreeMap::new();
        for (dimension, life) in layers.clone() {
            for owner in life.relics.pending_raid_owners() {
                if pending.insert(owner, dimension).is_some() {
                    return Err(std::io::Error::other("Duplicate raid omen"));
                }
            }
        }
        if players.clone().any(|p| {
            pending
                .get(&p.owner)
                .is_some_and(|&dim| dim != p.journey.dimension)
        }) {
            return Err(std::io::Error::other("Raid omen left in another dimension"));
        }
        if !Self::valid_books(layers.clone(), players.clone()) {
            return Err(std::io::Error::other("Invalid book custody"));
        }
        if !Self::valid_apiaries(layers.clone(), players) {
            // Only repeat individual checks on the error path.
            if layers.any(|(_, life)| !life.valid_patients() || !life.valid_scavengers()) {
                return Err(std::io::Error::other("Invalid mob equipment record"));
            }
            return Err(std::io::Error::other(
                "Invalid bee home custody or shulker box inventory or bundle contents",
            ));
        }
        Ok(())
    }

    pub(crate) fn valid_apiaries<'a>(
        layers: impl IntoIterator<Item = (Dimension, &'a Self)>,
        players: impl IntoIterator<Item = &'a Explorer>,
    ) -> bool {
        let mut boxes = crate::life::shulkers::Audit::default();
        let mut bundles = crate::life::bundles::Audit::default();
        let mut issued = BTreeMap::new();
        let mut holders = BTreeSet::new();
        let mut expected = BTreeMap::new();
        for (dimension, life) in layers {
            let apiary = &life.apiary;
            if !life.valid_allays()
                || !life.valid_patients()
                || !life.valid_scavengers()
                || !life.valid_barters()
                || !life.valid_trader_drinks()
                || !life.valid_copper_cargo()
                || !life.valid_fox_mouths()
                || !life.valid_panda_meals()
                || !life.furnishings.valid_decorations()
                || !life.valid_wolf_armor()
                || !life.valid_shoulders()
                || !boxes.layer(dimension, life)
                || !bundles.layer(dimension, &life.bundles)
                || apiary.issued > MAX_ISSUED
                || !life
                    .environment
                    .grown_nests
                    .iter()
                    .chain(&life.environment.burned_homes)
                    .copied()
                    .all(in_bounds)
                || issued.insert(dimension, apiary.issued).is_some()
                || !apiary.homes.iter().all(|(&p, h)| in_bounds(p) && h.valid())
            {
                return false;
            }
            let mut bees = BTreeSet::new();
            for e in &life.entities {
                if e.bee()
                    && (e.id == 0
                        || e.id > life.next_id
                        || !bees.insert(e.id)
                        || !apiary.flight.get(&e.id).is_some_and(|f| f.valid(e)))
                {
                    return false;
                }
            }
            if bees.len() != apiary.flight.len() || !life.valid_attackers() {
                return false;
            }
            for (&id, parcel) in &apiary.packed {
                if PayloadId::read(id).is_none_or(|ticket| ticket.serial() > MAX_ISSUED)
                    || !parcel.home.valid()
                    || parcel.home.residents.is_empty()
                    || parcel.level > 5
                    || expected.insert(id, (dimension, parcel.item(id))).is_some()
                {
                    return false;
                }
            }
            if !life.physical_stacks().all(|s| {
                boxes.holder(dimension, s)
                    && bundles.holder(dimension, s)
                    && custody(&mut holders, &expected, dimension, s)
            }) {
                return false;
            }
        }
        if expected.keys().any(|&id| {
            PayloadId::read(id).is_none_or(|ticket| {
                issued
                    .get(&ticket.origin())
                    .is_none_or(|&serial| serial < ticket.serial())
            })
        }) {
            return false;
        }
        for actor in players {
            if !possessions(actor).all(|s| {
                boxes.holder(actor.journey.dimension, s)
                    && bundles.holder(actor.journey.dimension, s)
                    && custody(&mut holders, &expected, actor.journey.dimension, s)
            }) {
                return false;
            }
        }
        boxes.complete() && bundles.complete() && expected.len() == holders.len()
    }
}

fn custody(
    seen: &mut BTreeSet<u64>,
    expected: &BTreeMap<u64, (Dimension, Stack)>,
    dim: Dimension,
    s: Stack,
) -> bool {
    if s.hive_bees().is_none() {
        return true;
    }
    s.valid() && ticket(s).is_none_or(|id| expected.get(&id) == Some(&(dim, s)) && seen.insert(id))
}

impl Apiary {
    pub(in crate::life) fn discard(&mut self, item: Stack) {
        if let Some(id) = ticket(item)
            && self.packed.get(&id).is_some_and(|p| p.item(id) == item)
        {
            self.packed.remove(&id);
        }
    }
}
