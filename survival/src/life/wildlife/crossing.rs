//! Nether guests can use a loaded link or follow a player to a new gate.
//! Keep the creature and all its possessions in the source until it fits.
use super::*;
use crate::travel::{Dimension, Travel};
use frog_gates::{GateState, departure_field};
use terrain::TerrainRead::Loaded;

const RETURN_DELAY: u16 = 300;

pub struct GateGuests {
    source: Dimension,
    dest: Dimension,
    from: Cell,
    ids: Vec<u64>,
}

// Walking permits a dip in water and contact with some damaging plants.
// Pick dry land for the whole arrival, including wide bodies at the frame.
fn clear_body(world: &World, mob: Mob) -> bool {
    let contact = rustcraft_voxel::player::body_contact(mob.at, mob.radius(), mob.height(), |p| {
        world.loaded_block(p).unwrap_or(Block::Stone)
    });
    !contact.water
        && !contact.lava
        && !contact.fire
        && !contact.soul_fire
        && !contact.wither_rose
        && !contact.web
        && contact.campfire_damage == 0
        && contact.powder_snow.is_none()
        && contact.sweet_berry_age.is_none()
}

/// Only outstanding obligations belong to the traveler. Targets, navigation,
/// door positions and the outside clock all belong to the old world.
#[derive(Default)]
pub(in crate::life) struct GateIntent {
    barter: Option<barter::Exchange>,
    nest_wait: Option<u8>,
}

impl GateIntent {
    pub(in crate::life) fn take(source: &mut Life, id: u64) -> Self {
        source
            .brains
            .remove(&id)
            .map_or_else(Self::default, |brain| Self {
                barter: brain.barter,
                nest_wait: brain.nest_wait,
            })
    }

    pub(in crate::life) fn resume(self, dest: &mut Life, guest: &Entity) {
        dest.brains.remove(&guest.id);
        if (self.barter.is_some() || self.nest_wait.is_some())
            && let Some(mob) = Mob::snapshot(guest, &dest.environment, dest.night(), dest.time)
        {
            let mut brain = Brain::new(mob, dest.time);
            brain.barter = self.barter;
            brain.nest_wait = self.nest_wait;
            dest.brains.insert(guest.id, brain);
        }
    }
}

fn traveler(kind: Creature, young: bool) -> bool {
    use Creature::{Hoglin, Piglin, PiglinBrute, Pigman, Zoglin};
    matches!(kind, Hoglin | Piglin | Pigman | Zoglin) || kind == PiglinBrute && !young
}

impl Life {
    // Only simulated creatures advance their return timer. Check the final
    // position, even if a tusked mob converted or was pushed this tick.
    pub(super) fn guest_steps(&mut self, w: &World, mobs: &[(usize, Mob)]) {
        self.gate_contacts.clear();
        for &(index, mob) in mobs {
            if !traveler(mob.kind, mob.young) {
                continue;
            }
            // Explosions and hive entries can move or remove a resident after
            // the perception snapshot. Never charge a different resident.
            let Some(e) = self
                .entities
                .get(index)
                .filter(|e| e.id == mob.id)
                .or_else(|| self.entities.iter().find(|e| e.id == mob.id))
            else {
                continue;
            };
            if e.health == 0 {
                continue;
            }
            let Some(block) = w.loaded_block(cell(e.at)) else {
                continue;
            };
            let touching = block == Block::NetherPortal;
            if let Some(delay) = self.gate_delay.get_mut(&mob.id) {
                if touching {
                    *delay = RETURN_DELAY;
                } else {
                    *delay = (*delay).min(RETURN_DELAY).saturating_sub(1);
                    if *delay == 0 {
                        self.gate_delay.remove(&mob.id);
                    }
                }
            } else if touching {
                self.gate_contacts.push(mob.id);
            }
        }
    }

    fn free_guest(&self, e: &Entity) -> bool {
        let eligible = match e.body {
            Body::Creature(kind) => traveler(kind, false),
            Body::Young(kind) => traveler(kind, true),
            _ => false,
        };
        eligible
            && e.health > 0
            && !self.gate_delay.contains_key(&e.id)
            && !self.vehicle_passenger(e.id)
            && !self.saddles.contains_key(&e.id)
            && !self.pigman_riders.get(&e.id).is_some_and(|&(_, last)| {
                self.time
                    .checked_sub(last)
                    .is_some_and(|elapsed| elapsed <= 5)
            })
            && !self.in_jockey_pair(e.id)
            && !self
                .leads
                .iter()
                .any(|link| link.holds(e.id) || link.resident_holder() == Some(e.id))
    }

    /// Resolve after movement and player edits. Leave ownership in this
    /// realm until all player transfers and landing checks have succeeded.
    pub fn walking_guests(&mut self, w: &World) -> Vec<GateGuests> {
        let dest = match Dimension::of(w) {
            Dimension::Overworld => Dimension::Nether,
            Dimension::Nether => Dimension::Overworld,
            Dimension::End => return Vec::new(),
        };
        let mut groups = Vec::<GateGuests>::new();
        for id in std::mem::take(&mut self.gate_contacts) {
            let Some(e) = self.entities.iter().find(|e| e.id == id) else {
                continue;
            };
            let from = cell(e.at);
            if !self.free_guest(e) || rustcraft_voxel::portals::loaded_field_at(w, from).is_none() {
                continue;
            }
            if let Some(group) = groups.iter_mut().find(|group| group.from == from) {
                group.ids.push(id);
            } else {
                groups.push(GateGuests {
                    source: Dimension::of(w),
                    dest,
                    from,
                    ids: vec![id],
                });
            }
        }
        groups
    }

    /// Record IDs before any arrival. Players may enter the same field
    /// together or cross in opposite directions during the same tick.
    pub fn gate_guests(
        &self,
        w: &mut World,
        actor: &Explorer,
        travel: Travel,
    ) -> Option<GateGuests> {
        let field = departure_field(w, actor, travel)?;
        let ids: Vec<_> = self
            .entities
            .iter()
            .filter(|e| field.contains(&cell(e.at)) && self.free_guest(e))
            .map(|e| e.id)
            .collect();
        (!ids.is_empty()).then_some(GateGuests {
            source: Dimension::of(w),
            dest: travel.dest,
            from: travel.from,
            ids,
        })
    }

    fn guest_landing(
        &self,
        world: &mut World,
        field: &[Cell; 6],
        players: &[Point],
        mut mob: Mob,
    ) -> Option<Point> {
        // The two strips either side of the frame are one block deep.
        // Wider bodies need the midpoint between the two interior cells.
        let along = if field[1][0] == field[0][0] { 2 } else { 0 };
        let mut at = center(field[0]);
        at[1] = field[0][1] as f32;
        for side in [1., -1.] {
            for offset in [0., 1., 0.5] {
                mob.at = at;
                mob.at[along] += offset;
                mob.at[2 - along] += side;
                let floor = cell(above(mob.at, -0.01));
                if world.loaded_block(floor).is_some_and(terrain::spawn_floor)
                    && terrain::fits_read(world, mob, mob.at, Loaded)
                    && clear_body(world, mob)
                    && self.room_for(mob)
                    && self.clear_of_travelers(world, mob, players)
                {
                    return Some(mob.at);
                }
            }
        }
        None
    }
}

impl GateGuests {
    pub fn destination(&self) -> Dimension {
        self.dest
    }

    /// Use the same destination search radius and scaling as a player, but
    /// never activate terrain on behalf of an unaccompanied creature.
    pub fn arrive_loaded(
        self,
        source: &mut Life,
        dest: &mut Life,
        world: &mut World,
        players: &[Point],
    ) {
        if Dimension::of(world) == self.dest
            && let Some(field) = dest.loaded_partner(world, self.from)
        {
            self.install(source, dest, world, field, players);
        }
    }

    /// Consume immediately after all players and frogs finish the handoff.
    /// An occupied or broken landing leaves the guest in the old dimension.
    pub fn arrive(
        self,
        source: &mut Life,
        dest: &mut Life,
        world: &mut World,
        feet: Point,
        players: &[Point],
    ) {
        if Dimension::of(world) != self.dest {
            return;
        }
        let Some(field) = rustcraft_voxel::portals::active_field(world, cell(feet)) else {
            return;
        };
        self.install(source, dest, world, field, players);
    }

    fn install(
        self,
        source: &mut Life,
        dest: &mut Life,
        world: &mut World,
        field: [Cell; 6],
        players: &[Point],
    ) {
        for id in self.ids {
            let Some(index) = source.entities.iter().position(|e| e.id == id) else {
                continue;
            };
            if !source.free_guest(&source.entities[index]) {
                continue;
            }
            let Some(mob) = Mob::snapshot(
                &source.entities[index],
                &source.environment,
                source.night(),
                source.time,
            ) else {
                continue;
            };
            let Some(at) = dest.guest_landing(world, &field, players, mob) else {
                continue;
            };
            let Some(next) = dest.next_handle() else {
                break;
            };
            let new = next.max(id);
            if new == u64::MAX || dest.entities.iter().any(|e| e.id == new) {
                continue;
            }
            let mut guest = source.entities.remove(index);
            guest.relocate(self.source, new);
            guest.at = at;
            if guest.form == Form::Transforming {
                guest.set_transforming(false);
            }
            dest.gate_delay.insert(new, RETURN_DELAY);
            dest.next_id = new;

            source.forget_attacker(id);
            source.environment.angry.remove(&id);
            source.pigman_riders.remove(&id);
            source.horde.cross(id, &mut dest.horde, new);
            dest.alchemy.clear_powder(new);
            dest.alchemy.armor_wounds.remove(&new);
            if let Some(wound) = source.alchemy.armor_wounds.remove(&id) {
                dest.alchemy.armor_wounds.insert(new, wound);
            }
            GateState::take(source, id).resume(dest, &guest);
            dest.entities.push(guest);
            if let Some(wear) = source.helmet_wear.remove(&id) {
                dest.helmet_wear.insert(new, wear);
            }
            if source.sentries.residents.remove(&id) {
                dest.sentries.residents.insert(new);
            }
            source.transfer_gear(id, dest, new);
        }
    }
}
