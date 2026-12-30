//! Resolve both ends on the host. The selected side belongs to the target,
//! and a container block takes precedence over any cart passing through it.
use super::*;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub(super) enum Port {
    Composter(Cell),
    Free,
    Covered,
    Chest([Option<Cell>; 2]),
    Dispenser(Cell),
    Automation(Cell),
    Earthen(Cell),
    Furnace(Cell),
    Hopper(Cell),
    Jukebox(Cell),
    Stand(Cell),
    Cart(u64),
}

impl Life {
    pub(super) fn hopper_port(&mut self, w: &mut World, p: Cell, contact: &Contact) -> Port {
        self.port_except(w, p, contact, None)
    }

    pub(super) fn port_except(
        &mut self,
        w: &mut World,
        p: Cell,
        contact: &Contact,
        except: Option<u64>,
    ) -> Port {
        let Some(b) = w.loaded_block(p) else {
            return Port::Covered;
        };
        match b.launch_id() {
            4289 => Port::Composter(p),
            4327 | 4328 | 4354..=4366 => Port::Earthen(p),
            23 => Port::Dispenser(p),
            4377 | 4378 => {
                self.register_automation(p, b);
                Port::Automation(p)
            }
            54 | 239 | 241 | 4250 | 4337..=4353 => {
                self.hopper_chest(w, p).map_or(Port::Covered, Port::Chest)
            }
            _ if b.is_furnace() => {
                w.retain_furnace(p);
                Port::Furnace(p)
            }
            84 => Port::Jukebox(p),
            117 => Port::Stand(p),
            210 => Port::Hopper(p),
            _ => {
                if let Some(id) = contact.cart(p, except) {
                    Port::Cart(id)
                } else if b.is_solid()
                    && rustcraft_voxel::shape::at(b, [Block::Air; 4], true).full()
                {
                    Port::Covered
                } else {
                    Port::Free
                }
            }
        }
    }

    pub(super) fn send_one(&mut self, w: &mut World, to: Port, s: Stack, top: bool) -> bool {
        let capacity = limit(s);
        match to {
            Port::Composter(p) => top && self.fill_compost(w, p, s),
            Port::Earthen(p) => self.fill_earthen(w, p, s, None),
            Port::Free | Port::Covered => false,
            Port::Chest(cells) => cells.into_iter().flatten().any(|p| {
                if s.is_shulker_box() && self.shulkers.contains(p) {
                    return false;
                }
                self.environment
                    .chests
                    .get_mut(&p)
                    .is_some_and(|slots| slots.iter_mut().any(|dest| insert(dest, s, capacity)))
            }),
            Port::Hopper(p) => {
                let receiver = self.hoppers.cells.entry(p).or_default();
                let empty = receiver.slots.iter().all(Option::is_none);
                let moved = receiver
                    .slots
                    .iter_mut()
                    .any(|dest| insert(dest, s, capacity));
                if moved && empty {
                    receiver.cooldown = 7;
                }
                moved
            }
            Port::Automation(p) => self
                .automation
                .get_mut(&p)
                .is_some_and(|d| d.insert(s, capacity)),
            Port::Dispenser(p) => self.machines.load_dispenser(w, p, s.id, s.meta, capacity),
            Port::Cart(id) => self.fleet.store(id, s.id, s.meta, capacity),
            Port::Furnace(p) => {
                let furnace = self.forge(p);
                if top {
                    let before = furnace.input;
                    let moved = insert(&mut furnace.input, s, capacity);
                    if moved {
                        furnace.input_changed(before);
                    }
                    moved
                } else if s.id == 325 {
                    insert(&mut furnace.fuel, s, 1)
                } else {
                    s.fuel_ticks() > 0 && insert(&mut furnace.fuel, s, capacity)
                }
            }
            Port::Stand(p) => self.edit_wells(w, p, |stand| {
                if top {
                    crate::alchemy::ingredient(s) && insert(&mut stand.ingredient, s, capacity)
                } else if crate::alchemy::powder(s) {
                    insert(&mut stand.fuel.powder, s, capacity)
                } else {
                    crate::alchemy::holder(s)
                        && stand.bottles.iter_mut().any(|well| insert(well, s, 1))
                }
            }),
            Port::Jukebox(p) => {
                if crate::furnishings::Record::DISCS.contains(&s.id)
                    && s.meta == 0
                    && let std::collections::btree_map::Entry::Vacant(v) =
                        self.furnishings.records.entry(p)
                {
                    v.insert(crate::furnishings::Record {
                        disc: s.id,
                        started: self.time,
                    });
                    self.playlists.entry(p).or_default();
                    self.machines.jukebox_record_changed(w, p, self.time, true);
                    true
                } else {
                    false
                }
            }
        }
    }

    fn edit_wells(
        &mut self,
        w: &mut World,
        p: Cell,
        edit: impl FnOnce(&mut crate::alchemy::BrewingStand) -> bool,
    ) -> bool {
        let stand = self.stand(p);
        let signal = stand.signal();
        if !edit(stand) {
            return false;
        }
        stand.contents_changed();
        let occupancy = stand.occupancy();
        let changed = signal != stand.signal();
        self.refresh_stand(w, p, occupancy, changed);
        true
    }

    pub(super) fn pull_one(&mut self, w: &mut World, from: Port, slots: &mut Slots) -> bool {
        match from {
            Port::Composter(p) => {
                room(slots, BONE_MEAL)
                    && at(w, p).compost_level() == Some(8)
                    && self.change(w, p, Block::Composter)
                    && transfer(&mut Some(BONE_MEAL), slots)
            }
            Port::Earthen(p) => self
                .empty_earthen(w, p, None, |s| room(slots, s))
                .is_some_and(|s| transfer(&mut Some(s), slots)),
            Port::Free | Port::Covered => false,
            Port::Chest(cells) => cells.into_iter().flatten().any(|p| {
                self.environment
                    .chests
                    .get_mut(&p)
                    .is_some_and(|chest| chest.iter_mut().any(|s| transfer(s, slots)))
            }),
            Port::Hopper(p) => self
                .hoppers
                .cells
                .get_mut(&p)
                .is_some_and(|source| source.slots.iter_mut().any(|s| transfer(s, slots))),
            Port::Automation(p) => self
                .automation
                .get_mut(&p)
                .is_some_and(|d| d.slots.iter_mut().any(|s| transfer(s, slots))),
            Port::Dispenser(_) | Port::Cart(_) => {
                let fits = |id, meta| room(slots, Stack { id, meta, count: 1 });
                let item = match from {
                    Port::Dispenser(p) => self.machines.take_dispenser_if(p, fits),
                    Port::Cart(id) => self.fleet.take_cargo_if(id, fits),
                    _ => unreachable!(),
                };
                item.is_some_and(|(id, meta)| {
                    transfer(&mut Some(Stack { id, meta, count: 1 }), slots)
                })
            }
            Port::Furnace(p) => {
                // Machine extraction does not redeem the player's banked XP.
                let furnace = self.forge(p);
                transfer(&mut furnace.output, slots)
                    || (furnace
                        .fuel
                        .is_some_and(|s| matches!(s.id, 325 | 326) && s.meta == 0)
                        && transfer(&mut furnace.fuel, slots))
            }
            Port::Stand(p) => self.edit_wells(w, p, |stand| {
                stand.bottles.iter_mut().any(|s| transfer(s, slots))
                    || (stand.ingredient.is_some_and(|s| s.id == 374)
                        && transfer(&mut stand.ingredient, slots))
            }),
            Port::Jukebox(p) => {
                if let Some(rec) = self.furnishings.records.get(&p)
                    && !rec.playing(self.time)
                    && transfer(&mut Some(Stack::one(rec.disc)), slots)
                {
                    self.furnishings.records.remove(&p);
                    self.machines.jukebox_record_changed(w, p, self.time, false);
                    true
                } else {
                    false
                }
            }
        }
    }
}
