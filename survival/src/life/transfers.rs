//! Inventory gestures are atomic host actions. Only slot addresses travel
//! from the client. Read the actual stacks after checking the live station.
use super::*;
use crate::progress::Mode;

/// One bit per writable address. A sweep is one bounded, duplicate-free
/// action even when the pointer crosses a whole chest between server ticks.
#[derive(Default, Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Spread(u128);

impl Spread {
    // The high two bits select Creative gestures. Zero means a finite sweep.
    const STYLE: u128 = 3 << 126;
    pub const CREATIVE_ONE: Self = Self(1 << 126);
    pub const CREATIVE_EVEN: Self = Self(2 << 126);
    pub const CREATIVE_FILL: Self = Self(Self::STYLE);

    pub fn is_creative(self) -> bool {
        self.0 & Self::STYLE != 0
    }

    fn addresses() -> impl Iterator<Item = (u128, Slot)> {
        (0..9)
            .map(Slot::Belt)
            .chain((0..27).map(Slot::Bag))
            .chain((0..9).map(Slot::Grid))
            .chain((0..54).map(Slot::Chest))
            .chain((0..4).map(Slot::Armor))
            .chain((0..4).map(Slot::Brew))
            .chain([Slot::SmeltInput, Slot::Fuel])
            .chain([Slot::Brew(4)]) // append after the two original furnace bits
            .chain([Slot::Offhand])
            .enumerate()
            .map(|(i, slot)| (1 << i, slot))
    }

    pub fn count(self) -> u8 {
        (self.0 & !Self::STYLE).count_ones() as u8
    }

    fn fits(slot: Slot, held: Stack, dest: Option<Stack>) -> bool {
        held.valid()
            && accepts(slot, held)
            && dest.is_none_or(|s| {
                s.can_merge(held) && capacity(slot, held).is_some_and(|limit| s.count < limit)
            })
    }

    /// Use the same limit and portion for the drag preview and the host.
    /// With a Creative template even a single item can paint every target.
    pub fn placement(self, slot: Slot, held: Stack, dest: Option<Stack>) -> Option<Stack> {
        if !Self::fits(slot, held, dest) || self.is_creative() && !held.creative_copyable() {
            return None;
        }
        let limit = capacity(slot, held)?;
        let amount = match Self(self.0 & Self::STYLE) {
            Self::CREATIVE_EVEN => (held.count / self.count().max(1)).max(1),
            Self::CREATIVE_FILL => limit,
            _ => 1,
        };
        let count = dest
            .map_or(0, |s| s.count)
            .saturating_add(amount)
            .min(limit);
        Some(Stack { count, ..held })
    }

    /// Cap finite previews in pointer order, before sending the set to the host.
    pub fn visit(&mut self, slot: Slot, held: Stack, dest: Option<Stack>) -> bool {
        let available = if self.is_creative() {
            held.creative_copyable()
        } else {
            self.count() < held.count
        };
        if available
            && Self::fits(slot, held, dest)
            && let Some((bit, _)) = Self::addresses().find(|&(_, s)| s == slot)
            && self.0 & bit == 0
        {
            self.0 |= bit;
            return true;
        }
        false
    }
}

fn capacity(slot: Slot, stack: Stack) -> Option<u8> {
    Some(if slot.single_item(stack) {
        1
    } else {
        stack.stack_limit()?
    })
}

impl Explorer {
    /// Item policy for an already resolved address, shared by drag previews
    /// and live transfers. The host separately resolves container bounds,
    /// disabled cells, shulker nesting and ownership against the world.
    pub fn accepts_slot_item(&self, slot: Slot, stack: Stack) -> bool {
        match (&self.station, slot) {
            (Station::Workshop(_, kind), Slot::Grid(i)) => {
                kind.accepts(i, stack, self.pack.grid.slots[0])
            }
            _ => self.station.fits_input(slot, stack) && accepts(slot, stack),
        }
    }
}

fn shared(slot: Slot) -> bool {
    matches!(slot, Slot::Chest(_) | Slot::SmeltInput | Slot::Fuel)
}

enum Output {
    Cursor,
    Slot(Slot),
}

// Only the belt and offhand are visible alongside the Creative catalog. A late
// transfer from the table must not move items into an invisible grid.
pub(super) fn on_palette(cmd: Command) -> bool {
    match cmd {
        Command::Click(s, _) | Command::QuickMove(s) | Command::SwapBelt(s, _) => {
            matches!(s, Slot::Belt(_) | Slot::Offhand)
        }
        Command::MoveStack(from, to) => {
            matches!(from, Slot::Belt(_) | Slot::Offhand)
                && matches!(to, Slot::Belt(_) | Slot::Offhand)
        }
        Command::TakeOutput(_) => false,
        Command::Spread(targets) => {
            let visible = Spread::addresses()
                .filter(|(_, slot)| matches!(slot, Slot::Belt(_) | Slot::Offhand))
                .fold(Spread::STYLE, |mask, (bit, _)| mask | bit);
            targets.is_creative() && targets.0 & !visible == 0
        }
        _ => true,
    }
}

pub(super) fn accepts(slot: Slot, stack: Stack) -> bool {
    match slot {
        // Legacy pack slots may contain a stack that could not be read
        // back as equipment. This also guards the reverse side of a swap.
        Slot::Offhand => stack.valid(),
        Slot::Armor(i) => stack.armor_slot() == Some(i),
        Slot::Brew(0..=2) => crate::alchemy::holder(stack),
        Slot::Brew(3) => crate::alchemy::ingredient(stack),
        Slot::Brew(4) => crate::alchemy::powder(stack),
        Slot::Brew(_) => false,
        Slot::Fuel => stack.fuel_ticks() > 0 || stack.id == 325 && stack.valid(),
        Slot::CraftResult | Slot::SmeltResult => false,
        _ => true,
    }
}

impl Life {
    pub(super) fn transfer_action(
        &mut self,
        world: &World,
        actor: &mut Explorer,
        feet: Point,
        cmd: Command,
    ) -> bool {
        use crate::stonecutting::Target;
        let paper_target = match cmd {
            Command::TakeOutput(Slot::CraftResult) => Some(Target::Cursor),
            Command::Click(Slot::CraftResult, _) | Command::QuickMove(Slot::CraftResult) => {
                Some(Target::Inventory)
            }
            Command::MoveStack(Slot::CraftResult, to) => Some(Target::Slot(to)),
            Command::SwapBelt(Slot::CraftResult, i) => Some(Target::Slot(Slot::Belt(i))),
            _ => None,
        };
        if let Some(to) = paper_target
            && (self.try_book_copy(world, actor, to) || self.try_extend_map(world, actor, to))
        {
            return true;
        }
        // Reuse the same guarded, live addresses for either direction of
        // a bundle click. Station input filters still own specialized slots.
        if let Command::Click(slot, right) | Command::PackClick { slot, right, .. } = cmd
            && !matches!(actor.station, Station::Closed | Station::Sign(_))
            && actor.vitals.health != 0
            && actor.journey.ending != crate::encounter::Ending::Reading
            && (matches!(
                slot,
                Slot::Belt(_) | Slot::Bag(_) | Slot::Chest(_) | Slot::Offhand
            ) || matches!(slot, Slot::Grid(_))
                && matches!(actor.station, Station::Pack | Station::Table(_)))
            && let Some(before) = self.slot_value(actor, slot)
            && Pack::bundle_gesture(actor.pack.cursor, before, right)
        {
            let mut dest = before;
            self.bundles.click(
                crate::travel::Dimension::of(world),
                &mut actor.pack.cursor,
                &mut dest,
                right,
            );
            if before != dest {
                self.set_slot(actor, slot, dest);
                if shared(slot) {
                    actor.journal.withdrawn(before, dest);
                }
            }
            return true;
        }
        let cmd = match cmd {
            // The sender can request a Creative gesture, never grant it.
            Command::Spread(targets) if targets.is_creative() && actor.mode != Mode::Creative => {
                return true;
            }
            Command::CatalogSlot {
                slot,
                expected,
                index,
            } => {
                if actor.mode == Mode::Creative
                    && actor.station == Station::Pack
                    && matches!(slot, Slot::Belt(_) | Slot::Offhand)
                    && let Some(dest) = self.slot(actor, slot)
                    && *dest == expected
                {
                    let next = match index {
                        None => None,
                        Some(index) => {
                            let Some(stack) = crate::creative::stack(usize::from(index)) else {
                                return true;
                            };
                            Some(stack)
                        }
                    };
                    if let Some(old) = std::mem::replace(dest, next) {
                        self.discard_home(old);
                    }
                }
                return true;
            }
            other => other,
        };
        if !matches!(
            cmd,
            Command::Cut(_)
                | Command::Finish(_)
                | Command::Spread(_)
                | Command::QuickMove(_)
                | Command::MoveStack(..)
                | Command::SwapBelt(..)
                | Command::TakeOutput(_)
                | Command::CreativePick(..)
                | Command::CreativeAssign(..)
        ) {
            return false;
        }
        if actor.vitals.health == 0 || actor.journey.ending == crate::encounter::Ending::Reading {
            return true;
        }
        let previous = match actor.station {
            Station::Closed | Station::Sign(_) => return true,
            Station::Furnace(p) => self.forge(p).input,
            _ => None,
        };
        match cmd {
            Command::CreativeAssign(index, slot)
                if actor.mode == Mode::Creative && matches!(actor.station, Station::Pack) =>
            {
                if let Some(stack) = crate::creative::stack(index as usize)
                    && let Some(place) = actor.pack.items.belt.get_mut(usize::from(slot))
                    && let Some(old) = place.replace(stack)
                {
                    self.discard_home(old);
                }
            }
            Command::CreativePick(index, secondary)
                if actor.mode == Mode::Creative && matches!(actor.station, Station::Pack) =>
            {
                if let Some(stack) = crate::creative::stack(index as usize) {
                    let cursor = &mut actor.pack.cursor;
                    *cursor = match *cursor {
                        None => Some(Stack { count: 1, ..stack }),
                        Some(held) if held.matches(stack) => {
                            let count = if secondary {
                                held.count.saturating_sub(1)
                            } else {
                                held.count.saturating_add(1).min(stack.count)
                            };
                            (count > 0).then_some(Stack { count, ..held })
                        }
                        // Return a replaced stack to the Creative catalog.
                        Some(old) => {
                            self.discard_home(old);
                            None
                        }
                    };
                }
            }
            Command::Spread(targets) => {
                // Recheck live contents. Another player may have filled or
                // replaced a destination since the gesture began.
                let mut cursor = actor.pack.cursor;
                for (bit, slot) in Spread::addresses() {
                    let Some(held) = cursor else { break };
                    if targets.0 & bit != 0
                        && !(held.is_shulker_box() && self.shulker_slot(actor, slot))
                        && let Some(dest) = self.slot_value(actor, slot)
                        && let Some(next) = targets.placement(slot, held, dest)
                        && actor.accepts_slot_item(slot, next)
                        && next.valid_for_transfer()
                    {
                        self.set_slot(actor, slot, Some(next));
                        if !targets.is_creative() {
                            cursor = (held.count > 1).then_some(Stack {
                                count: held.count - 1,
                                ..held
                            });
                        }
                    }
                }
                actor.pack.cursor = cursor;
            }
            Command::Finish(request) => {
                self.finish(world, actor, request);
            }
            Command::Cut(cut) => {
                actor.cut_stone(cut);
            }
            Command::QuickMove(slot) => self.quick_move(world, actor, slot),
            Command::MoveStack(from, to) => self.move_stack(actor, from, to, false),
            // A number key can equip one bucket while the rest stay on
            // the belt. Return any displaced fuel to its owner.
            Command::SwapBelt(Slot::Fuel, index)
                if let Station::Furnace(p) = actor.station
                    && let Some(hand) = actor.pack.items.belt.get_mut(usize::from(index))
                    && hand.is_some_and(|s| s.id == 325 && s.count > 1 && s.valid()) =>
            {
                let fuel = &mut self.forge(p).fuel;
                if fuel.is_none_or(|s| s.valid_for_transfer() && s.id != 325) {
                    consume(hand);
                    if let Some(old) = fuel.replace(Stack::one(325)) {
                        let remaining = actor.pack.items.insert(old);
                        actor.journal.withdrawn(Some(old), remaining);
                        if let Some(left) = remaining {
                            self.drop_stack(feet, left);
                        }
                    }
                }
            }
            Command::SwapBelt(from, index) => self.move_stack(actor, from, Slot::Belt(index), true),
            Command::TakeOutput(slot) => self.output(actor, slot, Output::Cursor),
            _ => {}
        }
        match actor.station {
            Station::Furnace(p) => self.forge(p).input_changed(previous),
            Station::Brew(p) => actor.brew_edited(self.stand(p)),
            _ => {}
        }
        true
    }

    /// Shared inventories use the same physical addresses. Cart
    /// slots are converted only while this synchronous edit is in flight.
    pub(super) fn shared_slot<R>(
        &mut self,
        station: &Station,
        personal: bool,
        ender: &mut [Option<Stack>; 27],
        i: u8,
        edit: impl FnOnce(&mut Option<Stack>) -> R,
    ) -> Option<R> {
        match *station {
            Station::Chest(_) if personal => ender.get_mut(i as usize).map(edit),
            Station::Chest(p) => self.storage_slot(p, i).map(edit),
            Station::Horse(id) => self
                .horses
                .get_mut(&id)?
                .cargo
                .get_mut(i as usize)
                .map(edit),
            Station::Hopper(p) => self.hoppers.slot(p, i).map(edit),
            Station::Crafter(p, _) | Station::Dropper(p) => {
                self.automation.get_mut(&p)?.slot(i).map(edit)
            }
            Station::HopperCart(id) | Station::ChestCart(id) => self.edit_cart_slot(id, i, edit),
            _ => None,
        }
    }

    fn slot_value(&mut self, actor: &mut Explorer, address: Slot) -> Option<Option<Stack>> {
        if let Slot::Chest(i) = address {
            self.shared_slot(&actor.station, actor.personal, &mut actor.ender, i, |s| *s)
        } else {
            self.slot(actor, address).copied()
        }
    }

    // Called only after slot_value succeeded in this same gesture.
    fn set_slot(&mut self, actor: &mut Explorer, address: Slot, stack: Option<Stack>) {
        if let Slot::Chest(i) = address {
            self.shared_slot(&actor.station, actor.personal, &mut actor.ender, i, |s| {
                *s = stack
            })
            .unwrap()
        } else {
            *self.slot(actor, address).unwrap() = stack
        }
    }

    fn slot<'a>(
        &'a mut self,
        actor: &'a mut Explorer,
        address: Slot,
    ) -> Option<&'a mut Option<Stack>> {
        match (&actor.station, address) {
            (_, Slot::Belt(i)) => actor.pack.items.belt.get_mut(i as usize),
            (_, Slot::Bag(i)) => actor.pack.items.bag.get_mut(i as usize),
            (Station::Pack, Slot::Armor(i)) => actor.gear.armor.get_mut(i as usize),
            (Station::Pack, Slot::Offhand) => Some(&mut actor.gear.offhand),
            (Station::Cartography(..), Slot::Grid(i @ 0..=1))
            | (Station::Loom(_), Slot::Grid(i @ 0..=2)) => {
                Some(&mut actor.pack.grid.slots[i as usize])
            }
            (Station::Workshop(_, kind), Slot::Grid(i)) if i < kind.inputs() => {
                actor.pack.grid.slots.get_mut(i as usize)
            }
            (Station::Stonecutter(_) | Station::Beacon(_), Slot::Grid(0)) => {
                Some(&mut actor.pack.grid.slots[0])
            }
            (Station::Pack, Slot::Grid(i @ (0 | 1 | 3 | 4)))
            | (Station::Table(_), Slot::Grid(i)) => actor.pack.grid.slots.get_mut(i as usize),
            (Station::Furnace(p), Slot::Fuel) => Some(&mut self.forge(*p).fuel),
            (Station::Furnace(p), Slot::SmeltInput) => Some(&mut self.forge(*p).input),
            (Station::Brew(p), Slot::Brew(i)) => self.stand(*p).slot(i),
            _ => None,
        }
    }

    fn move_stack(&mut self, actor: &mut Explorer, from: Slot, to: Slot, swap: bool) {
        if from == to {
            return;
        }
        if matches!(from, Slot::CraftResult | Slot::SmeltResult) {
            self.output(actor, from, Output::Slot(to));
            return;
        }
        let Some(mut source) = self.slot_value(actor, from) else {
            return;
        };
        let Some(mut target) = self.slot_value(actor, to) else {
            return;
        };
        if source.is_some_and(Stack::is_shulker_box) && self.shulker_slot(actor, to)
            || target.is_some_and(Stack::is_shulker_box) && self.shulker_slot(actor, from)
            || source.is_some_and(|s| !actor.accepts_slot_item(to, s))
            || target.is_some_and(|s| !actor.accepts_slot_item(from, s))
        {
            return;
        }
        // Check both ends when swapping a stack with a single-item slot.
        if swap && source.is_some_and(|s| to.single_item(s) && s.count > 1)
            || target.is_some_and(|s| {
                from.single_item(s)
                    && s.count > 1
                    && (swap || source.is_none_or(|held| !held.matches(s)))
            })
        {
            return;
        }
        let original = (source, target);
        if swap {
            // Number keys bypass deposit(), so validate both live stacks here.
            if !Pack::valid_pair(source, target) {
                return;
            }
            std::mem::swap(&mut source, &mut target);
        } else if source.is_none() || !Pack::deposit(to, &mut source, &mut target, false) {
            return;
        }
        self.set_slot(actor, to, target);
        // Either direction can withdraw during a swap. Moving between
        // two shared slots or sorting private slots never counts.
        if shared(from) && matches!(to, Slot::Belt(_) | Slot::Bag(_)) {
            actor.journal.withdrawn(original.0, source);
        } else if shared(to) && matches!(from, Slot::Belt(_) | Slot::Bag(_)) {
            actor.journal.withdrawn(original.1, target);
        }
        // Both slots were resolved on this tick. No other player can change
        // the station during this command.
        self.set_slot(actor, from, source);
    }

    fn output(&mut self, actor: &mut Explorer, slot: Slot, destination: Output) {
        let pack = &mut actor.pack;
        // Results are one-way. A drag or number key may fill an empty or
        // matching slot, but may never swap an item into the output.
        match (slot, &actor.station) {
            (Slot::CraftResult, Station::Pack | Station::Table(_)) => {
                let table = matches!(actor.station, Station::Table(_));
                let slot = match destination {
                    Output::Cursor => None,
                    Output::Slot(slot) => Some(slot),
                };
                if let Some(out) = pack.take_result(table, slot) {
                    actor.journal.crafted(out.id, out.count);
                }
            }
            (Slot::SmeltResult, Station::Furnace(p)) => {
                let dest = match destination {
                    Output::Cursor => &mut pack.cursor,
                    Output::Slot(Slot::Belt(i)) if usize::from(i) < pack.items.belt.len() => {
                        &mut pack.items.belt[i as usize]
                    }
                    Output::Slot(Slot::Bag(i)) if usize::from(i) < pack.items.bag.len() => {
                        &mut pack.items.bag[i as usize]
                    }
                    Output::Slot(_) => return,
                };
                let furnace = self.forge(*p);
                let Some(stack) = furnace.output else { return };
                if dest.is_none_or(|s| s.matches(stack))
                    && Pack::transfer(&mut furnace.output, dest, false)
                {
                    let left = furnace.output;
                    self.claim_smelted(actor, *p, stack, left);
                }
            }
            _ => {}
        }
    }

    fn collect_all(&mut self, actor: &mut Explorer, slot: Slot) {
        let pack = &mut actor.pack;
        match (slot, &actor.station) {
            (Slot::CraftResult, Station::Pack | Station::Table(_)) => {
                let table = matches!(actor.station, Station::Table(_));
                // Stop on full inventory or when the recipe changes.
                let Some(first) = pack.grid.result(table) else {
                    return;
                };
                if !first.valid_for_transfer() {
                    return;
                }
                for _ in 0..64 {
                    if pack.grid.result(table) != Some(first)
                        || pack.grid.collect(table, &mut pack.items).is_none()
                    {
                        break;
                    }
                    actor.journal.crafted(first.id, first.count);
                }
            }
            (Slot::SmeltResult, Station::Furnace(p)) => {
                self.collect_smelted(actor, *p);
            }
            _ => {}
        }
    }

    fn quick_move(&mut self, w: &World, actor: &mut Explorer, from: Slot) {
        if matches!(from, Slot::CraftResult | Slot::SmeltResult) {
            self.collect_all(actor, from);
            return;
        }
        if actor.mode == Mode::Creative
            && matches!(actor.station, Station::Pack)
            && matches!(from, Slot::Belt(_) | Slot::Offhand)
        {
            // The catalog has no backpack row. Return this stack to it.
            if let Some(place) = self.slot(actor, from)
                && let Some(old) = place.take()
            {
                self.discard_home(old);
            }
            return;
        }
        let Some(Some(stack)) = self.slot_value(actor, from) else {
            return;
        };
        if !stack.valid_for_transfer()
            || (matches!(
                actor.station,
                Station::ChestCart(_) | Station::HopperCart(_) | Station::Horse(_)
            ) && !stack.valid())
        {
            return;
        }
        let mut carried = Some(stack);
        if !matches!(from, Slot::Belt(_) | Slot::Bag(_)) {
            carried = actor.pack.items.insert(stack);
            if shared(from) {
                actor.journal.withdrawn(Some(stack), carried);
            }
        } else {
            let mut targets = Vec::new();
            let armor_slot = stack
                .armor_slot()
                .filter(|&slot| actor.gear.armor[usize::from(slot)].is_none());
            match actor.station {
                Station::Beacon(_) | Station::Loom(_) | Station::Cartography(..) => {
                    targets.extend(actor.station.input_slot(stack))
                }
                Station::Workshop(_, kind) => targets.extend(
                    (0..kind.inputs())
                        .filter(|&i| kind.accepts(i, stack, actor.pack.grid.slots[0]))
                        .map(Slot::Grid),
                ),
                Station::Stonecutter(_) if crate::stonecutting::choices(stack).next().is_some() => {
                    targets.push(crate::stonecutting::INPUT)
                }
                Station::Crafter(..) | Station::Dropper(_) => {
                    targets.extend((0..9).map(Slot::Chest))
                }
                Station::Chest(_) => targets.extend((0..54).map(Slot::Chest)),
                Station::Horse(id) if self.horses.get(&id).is_some_and(|h| !h.cargo.is_empty()) => {
                    targets.extend((0..self.horses[&id].cargo.len() as u8).map(Slot::Chest))
                }
                Station::HopperCart(id) | Station::ChestCart(id)
                    if self.fleet.vehicle_chest_slots(id).is_some() =>
                {
                    targets.extend((0..27).map(Slot::Chest))
                }
                Station::Hopper(_) | Station::HopperCart(_) | Station::ChestCart(_) => {
                    targets.extend((0..5).map(Slot::Chest))
                }
                Station::Pack if armor_slot.is_some() => {
                    targets.extend(armor_slot.map(Slot::Armor));
                }
                Station::Furnace(p)
                    if w.edited_block(p)
                        .and_then(|b| Furnace::result_at(b, stack))
                        .is_some() =>
                {
                    targets.push(Slot::SmeltInput)
                }
                Station::Furnace(_) if stack.fuel_ticks() > 0 => targets.push(Slot::Fuel),
                Station::Brew(_) if accepts(Slot::Brew(0), stack) => {
                    targets.extend((0..3).map(Slot::Brew))
                }
                Station::Brew(p) if accepts(Slot::Brew(4), stack) => {
                    // Blaze powder is also a reagent. Only fall back when
                    // none fits as fuel, never split one transfer across roles.
                    let full = self
                        .stand(p)
                        .fuel
                        .powder
                        .is_some_and(|s| !s.can_merge(stack));
                    targets.push(if full && accepts(Slot::Brew(3), stack) {
                        Slot::Brew(3)
                    } else {
                        Slot::Brew(4)
                    });
                }
                Station::Brew(_) if accepts(Slot::Brew(3), stack) => targets.push(Slot::Brew(3)),
                Station::Brew(_) => return,
                _ if matches!(from, Slot::Bag(_)) => targets.extend((0..9).map(Slot::Belt)),
                _ => targets.extend((0..27).map(Slot::Bag)),
            }
            // Merge first, even when an earlier slot is empty. Never swap a
            // different stack into the source during a quick move.
            for empty in [false, true] {
                for &to in &targets {
                    if carried.is_none() {
                        break;
                    }
                    if let Some(mut target) = self.slot_value(actor, to)
                        && !(stack.is_shulker_box() && self.shulker_slot(actor, to))
                        && target.is_none() == empty
                        && target.is_none_or(|s| s.matches(stack))
                    {
                        Pack::deposit(to, &mut carried, &mut target, false);
                        self.set_slot(actor, to, target);
                    }
                }
            }
        }
        self.set_slot(actor, from, carried);
    }
}
