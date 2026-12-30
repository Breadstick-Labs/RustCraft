//! Fixed displays use the same reach, collision and identity checks as residents.
//! Only the authority changes the pose, including when the player is remote.
use super::*;
use form::DisplayPose;
use rustcraft_voxel::machines::PressureBody;

use std::collections::BTreeMap;

const MAIN: usize = 4;
const OFF: usize = 5;

/// The resident owns the real pieces, including their wear and payloads.
/// Do not use MobKit here. A hand can display any single portable item.
#[derive(Debug, Clone, Copy, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub(in crate::life) struct DisplayState {
    slots: [Option<Stack>; 6],
    #[serde(default)]
    falling: u8,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    recoil: Option<Point>,
}

/// Only painted armor and public item variants are visible. No observer gets
/// a copy of an inventory token, a map number or a captured animal.
#[derive(Debug, Clone, Copy, Default, Eq, PartialEq, Serialize, Deserialize)]
pub struct DisplayGear {
    pub armor: [u16; 4],
    hands: [Option<(u16, u16)>; 2],
}

impl DisplayGear {
    pub fn hand(self, index: usize) -> Option<Stack> {
        let (id, variant) = (*self.hands.get(index)?)?;
        // Egg codes are already public species IDs. The Creative catalogue
        // omits command-only eggs, so let Stack::valid check the full set.
        if id != 383 && variant != 0 {
            crate::creative::variant_key(id, u64::from(variant))?;
        }
        let item = crate::creative::resolve(id, variant);
        (item.valid() && !item.has_payload() && item.armor_slot().is_none()).then_some(item)
    }

    pub(in crate::life) fn valid(self) -> bool {
        self != Self::default()
            && self.armor.into_iter().enumerate().all(|(slot, word)| {
                let (id, _) = crate::trim::worn_piece(word);
                word == 0 || Stack::one(id).armor_slot() == Some(slot as u8)
            })
            && self
                .hands
                .iter()
                .enumerate()
                .all(|(i, item)| item.is_none() || self.hand(i).is_some())
    }
}

impl DisplayState {
    pub(super) fn ram(&mut self, impulse: Point) {
        self.falling = 0;
        self.recoil = Some(impulse);
    }

    fn moving(&self) -> bool {
        self.falling > 0 || self.recoil.is_some()
    }

    fn empty(&self) -> bool {
        !self.moving() && self.stacks().next().is_none()
    }

    pub(in crate::life) fn belongs_to(&self, e: &Entity) -> bool {
        // An action blast can kill a display after the wildlife step. Its
        // equipment stays with that body until the next step drops it.
        matches!(e.body, Body::Creature(k) if k.is_display() && (!self.moving() || k == Creature::ArmorStand))
    }

    fn valid(&self) -> bool {
        !self.empty()
            && self.recoil.is_none_or(|[x, y, z]| {
                self.falling == 0 && x.hypot(z) <= 1.500_001 && (-0.5..=0.4).contains(&y)
            })
            && self.slots.iter().enumerate().all(|(slot, piece)| {
                piece.is_none_or(|item| {
                    item.count == 1
                        && item.valid()
                        && item.armor_slot() == (slot < MAIN).then_some(slot as u8)
                })
            })
    }

    pub(super) fn insulated(&self) -> bool {
        self.slots[..MAIN]
            .iter()
            .flatten()
            .any(|s| matches!(s.id, 298..=301))
    }

    pub(in crate::life) fn stacks(&self) -> impl Iterator<Item = Stack> + '_ {
        self.slots.iter().flatten().copied()
    }

    pub(in crate::life) fn appearance(&self) -> DisplayGear {
        DisplayGear {
            armor: std::array::from_fn(|i| self.slots[i].map_or(0, Stack::worn_appearance)),
            hands: [MAIN, OFF].map(|i| {
                self.slots[i].map(|piece| {
                    if piece.id == 383 {
                        (
                            piece.id,
                            u16::try_from(piece.meta).expect("validated egg ID"),
                        )
                    } else {
                        crate::creative::icon(piece)
                    }
                })
            }),
        }
    }

    // Locate the clicked piece from the authoritative ray. A hand remains
    // reachable between the leggings and breastplate even in full armor.
    fn clicked(&self, aim: Aim, player: Option<&Player>, model: Mob, yaw: u8) -> Option<usize> {
        let eye = player.map_or_else(|| above(aim.feet, 1.62), |p| p.eye().to_array());
        let t = combat::contact(eye, aim.direction, model.at, model.radius(), model.height())?;
        let d: Point = std::array::from_fn(|i| eye[i] + t * aim.direction[i] - model.at[i]);
        let h = d[1] / model.height();
        let slot = if h > 0.8 {
            0
        } else if h > 0.59 {
            1
        } else if h > 0.44 {
            let (s, c) = (f32::from(yaw) * std::f32::consts::TAU / 256.).sin_cos();
            if d[0] * c + d[2] * s < -0.05 {
                OFF
            } else {
                MAIN
            }
        } else if h > 0.19 {
            2
        } else {
            3
        };
        [slot, MAIN, OFF]
            .into_iter()
            .find(|&i| self.slots[i].is_some())
    }
}

pub(in crate::life) fn restore<'de, D: serde::Deserializer<'de>>(
    d: D,
) -> Result<BTreeMap<u64, DisplayState>, D::Error> {
    let mut displays = BTreeMap::new();
    for (id, outfit) in Vec::<(u64, DisplayState)>::deserialize(d)? {
        if id == 0 || !outfit.valid() || displays.insert(id, outfit).is_some() {
            return Err(serde::de::Error::custom(
                "invalid or duplicate display equipment",
            ));
        }
    }
    Ok(displays)
}

impl Life {
    pub(in crate::life) fn place_display(
        &mut self,
        w: &mut World,
        [x, y, z]: Cell,
        kind: Creature,
        pose: DisplayPose,
        yaw: f32,
        mut players: impl Iterator<Item = Point>,
    ) -> bool {
        if !kind.is_display()
            || self.entities.len() >= 256
            || !yaw.is_finite()
            || !w.contains_y(y)
            || !w.contains_y(y + 1)
        {
            return false;
        }
        let feet = [x as f32 + 0.5, y as f32, z as f32 + 0.5];
        let mut model = Mob::unowned(kind, feet, false);
        // Face the placer. A stand uses the eight compass headings, while
        // mannequins preserve the full heading of an operator's preview.
        let heading = if kind == Creature::ArmorStand {
            ((yaw / std::f32::consts::FRAC_PI_4).round() as i32 as u8).wrapping_mul(32)
        } else {
            (yaw * 256. / std::f32::consts::TAU).round() as i32 as u8
        };
        model.form = Form::Display {
            pose,
            yaw: heading.wrapping_add(128),
        };
        let clear = |w: &mut World, m| self.spawn_room(w, m) && self.clear_of_travelers(w, m, &[]);
        if !clear(w, model) {
            return false;
        }
        if kind == Creature::ArmorStand {
            // Lower a newly placed stand onto partial support. A longer
            // drop is resolved by the normal falling pass on later ticks.
            if let Some((surface, _)) = terrain::surface_contact_read(
                w,
                feet,
                model.radius(),
                feet[1] - 2.,
                feet[1],
                terrain::TerrainRead::Loaded,
            ) && surface != feet[1]
            {
                model.at[1] = surface;
                if !clear(w, model) {
                    return false;
                }
            }
        } else if terrain::floor_here(w, model) != Some(feet[1]) {
            return false;
        }
        let span = PressureBody::Creature {
            radius: model.radius(),
            height: model.height() + (feet[1] - model.at[1]),
        };
        if players.any(|p| span.overlaps(model.at, PressureBody::Player, p)) {
            return false;
        }
        self.entity(model.at, Body::Creature(kind), kind.max_hp());
        self.entities.last_mut().unwrap().form = model.form;
        true
    }

    pub(in crate::life) fn use_display(
        &mut self,
        w: &mut World,
        a: &mut Explorer,
        aim: Aim,
        index: usize,
        player: Option<&Player>,
    ) -> bool {
        let e = &self.entities[index];
        let Body::Creature(kind) = e.body else {
            return false;
        };
        if !kind.is_display() {
            return false;
        }
        if e.health == 0 {
            return true;
        }
        let (old, yaw) = match e.form {
            Form::Display { pose, yaw } => (pose, yaw),
            _ => (DisplayPose::Standing, 0),
        };
        let mut model = Mob::unowned(kind, e.at, false);
        model.form = e.form;
        let crouch = player.is_some_and(|p| p.sneaking);
        let hand = a.held_mut(aim.slot);
        if let Some(held) = *hand {
            let slot = held
                .armor_slot()
                .map_or(if crouch { OFF } else { MAIN }, usize::from);
            let Some((piece, rest)) = held.split(1) else {
                return true;
            };
            let state = self.displays.entry(e.id).or_default();
            if rest.is_some() && state.slots[slot].is_some() {
                // Never overwrite one equipped stack or scatter the remainder.
                return true;
            }
            // A real exchange, even in Creative. In particular an occupied
            // hive or a packed box must have exactly one owner after Use.
            *hand = state.slots[slot].replace(piece).or(rest);
            a.journal.use_item(piece.id);
        } else if !crouch
            && let Some(state) = self.displays.get_mut(&e.id)
            && let Some(slot) = state.clicked(aim, player, model, yaw)
        {
            *hand = state.slots[slot].take();
            if state.empty() {
                self.displays.remove(&e.id);
            }
        } else {
            let pose = DisplayPose::ALL[(old as usize + 1) % DisplayPose::ALL.len()];
            model.form = Form::Display { pose, yaw };
            // A low ceiling can block a return to full height.
            if !terrain::fits(w, model, model.at) {
                return true;
            }
            self.entities[index].form = model.form;
        }
        self.machines
            .vibrate_from(w, cell(model.at), self.time, 6, Some(a.owner));
        true
    }

    pub(in crate::life) fn stand_on_surface(
        &mut self,
        w: &mut World,
        a: &mut Explorer,
        aim: Aim,
        player: Option<&Player>,
    ) {
        let Some((hit, site)) = aim.hit else { return };
        let side = site[1] == hit[1]
            && hit[0]
                .abs_diff(site[0])
                .saturating_add(hit[2].abs_diff(site[2]))
                == 1;
        if !aim.can_place
            || !w.contains_y(hit[1])
            || dist(center(hit), aim.feet) > 36.
            || !side && site != [hit[0], hit[1] + 1, hit[2]]
        {
            return;
        }
        let Some(clicked) = w.loaded_block(hit).filter(|b| *b != Block::Air) else {
            return;
        };
        let site = if crate::placement::replaceable(clicked) {
            hit
        } else {
            site
        };
        let yaw = player.map_or_else(|| aim.direction[0].atan2(-aim.direction[2]), |p| p.yaw);
        if self.place_display(
            w,
            site,
            Creature::ArmorStand,
            DisplayPose::Standing,
            yaw,
            std::iter::once(aim.feet),
        ) {
            consume(a.held_mut(aim.slot));
            a.journal.use_item(816);
            self.machines
                .vibrate_from(w, site, self.time, 14, Some(a.owner));
        }
    }

    pub(super) fn dress_display(&mut self, id: u64, slot: usize, piece: Stack) -> bool {
        let target = &mut self.displays.entry(id).or_default().slots[slot];
        if target.is_some() {
            return false;
        }
        *target = Some(piece);
        true
    }

    // An isolated tap rocks the stand. Within five ticks another breaks it.
    // The ordinary hit record stores a zero-damage tap across a save.
    pub(in crate::life) fn tap_age(&self, id: u64) -> Option<usize> {
        let &(then, 0) = self.creature_recovery.get(&id)? else {
            return None;
        };
        self.time
            .checked_sub(then)
            .filter(|&age| age <= 5)
            .map(|age| age as usize)
    }

    pub(in crate::life) fn strike_stand(&mut self, w: &mut World, i: usize, a: &Explorer) {
        let e = &self.entities[i];
        let creative = a.mode == crate::progress::Mode::Creative;
        if !creative && self.tap_age(e.id).is_none() {
            self.creature_recovery.insert(e.id, (self.time, 0));
            self.machines
                .vibrate_from(w, cell(e.at), self.time, 7, Some(a.owner));
            return;
        }
        let stand = self.entities.swap_remove(i);
        if !creative {
            self.drop_stack(stand.at, Stack::one(816));
        }
        self.finish_creature(w, stand, 0);
    }
}

/// Return the burn pulse and the number of individual fire contacts.
/// The clock is sampled before a flame renews it. A stand in lava stays
/// alight, but takes no burn pulses until it leaves.
pub(super) fn fire_tick(
    w: &mut World,
    env: &mut crate::environment::Environment,
    burning: &mut BTreeMap<u64, u64>,
    displays: &BTreeMap<u64, DisplayState>,
    mob: Mob,
    now: u64,
    griefing: bool,
) -> (bool, u8) {
    use rustcraft_voxel::player::{body_cells, body_contact};
    let read = |p| w.loaded_block(p).unwrap_or(Block::Air);
    let touch = body_contact(mob.at, mob.radius(), mob.height(), read);
    let campfire = touch.campfire_damage > 0
        && !displays
            .get(&mob.id)
            .and_then(|d| d.slots[3])
            .is_some_and(|boots| boots.frost_walker_boots() > 0);
    let until = burning.get(&mob.id).copied().unwrap_or(0);
    if until <= now && !touch.fire && !touch.lava && !campfire {
        return (false, 0);
    }
    // An ignition on turn N first counts down on N + 1, including
    // that turn in the remaining duration.
    let left = until.saturating_sub(now);
    let pulse = !touch.water && !touch.lava && left % 20 == 19;
    let mut duration = if touch.water { 0 } else { left };
    let mut contacts = 0;
    if touch.fire {
        duration = duration.max(160);
        contacts = body_cells(mob.at, mob.radius(), mob.height())
            .filter(|&p| read(p).is_fire())
            .count() as u8;
    }
    if campfire {
        if duration == 0 {
            duration = 100;
        } else {
            contacts += 1;
        }
    }
    if touch.lava {
        duration = duration.max(300);
    }
    if (!griefing && touch.powder_snow.is_some()) || mob.quench(w, env, now, Some(touch)) {
        burning.remove(&mob.id);
    } else if duration > left {
        burning.insert(mob.id, now.saturating_add(duration));
    }
    (pulse, contacts)
}

/// Only a stand falls if its support is mined. Sample the entire downward
/// sweep so a fast fall cannot pass through a thin top or a slab.
pub(super) fn settle(
    w: &mut World,
    displays: &mut BTreeMap<u64, DisplayState>,
    mob: &mut Mob,
    e: &mut Entity,
) {
    // A ram can leave the base across a chunk boundary. A missing column
    // would look like a missing floor to the sweep, even over solid support.
    if !mob.loaded_footprint(w, e.at) {
        return;
    }
    if let Some(state) = displays.get_mut(&e.id)
        && navigation::advance_recoil(&mut state.recoil, w, e, *mob, terrain::TerrainRead::Loaded)
    {
        mob.at = e.at;
        if state.empty() {
            displays.remove(&e.id);
        }
        return;
    }
    let y = e.at[1];
    let t = displays
        .get(&e.id)
        .map_or(0, |state| state.falling)
        .saturating_add(1);
    let step = 3.92 * (1. - 0.98_f32.powi(i32::from(t)));
    let bottom = y - step;
    let top = terrain::surface_contact_read(
        w,
        e.at,
        mob.radius(),
        bottom,
        y,
        terrain::TerrainRead::Loaded,
    );
    if let Some((surface, _)) = top {
        e.at[1] = surface;
        if let Some(state) = displays.get_mut(&e.id) {
            state.falling = 0;
            if state.empty() {
                displays.remove(&e.id);
            }
        }
    } else {
        e.at[1] = bottom;
        displays.entry(e.id).or_default().falling = t;
    }
    mob.at = e.at;
}

#[test]
fn each_portable_catalogue_variant_can_be_projected_without_inventory_data() {
    for &(_, (id, variant)) in crate::creative::VARIANTS {
        let item = crate::creative::resolve(id, variant);
        if !item.valid() {
            continue;
        }
        let slot = item.armor_slot().map_or(MAIN, usize::from);
        let mut outfit = DisplayState::default();
        outfit.slots[slot] = Some(item);
        let gear = outfit.appearance();
        assert!(outfit.valid() && gear.valid(), "{item:?} {gear:?}");
        if slot == MAIN {
            let visible = gear.hand(0).unwrap();
            assert_eq!(visible.id, item.id);
            assert!(!visible.has_payload());
            assert_eq!(visible.variant_key(), item.variant_key());
        } else {
            assert_eq!(gear.armor[slot], item.worn_appearance());
        }
    }
}
