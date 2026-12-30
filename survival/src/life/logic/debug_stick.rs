//! Select and change a single property from a verified operator's crosshair.
use super::*;
use rustcraft_voxel::shape;

/// Render trusted property names and values from the shared state table.
pub fn notice(state: u16, index: u8, changed: bool) -> String {
    let Some(block) = Block::from_state_id(state) else {
        return "No editable properties".into();
    };
    let list = block.property_edits(false);
    let Some(edit) = list.get(usize::from(index)) else {
        return "No editable properties".into();
    };
    let verb = if changed { "Set" } else { "Selected" };
    format!("{verb} {} · {}", edit.key, edit.value)
}

impl Life {
    pub(in crate::life) fn use_stick(
        &mut self,
        w: &mut World,
        actor: &mut Explorer,
        aim: Aim,
        player: &Player,
        use_item: bool,
    ) -> Option<Cell> {
        let stack = actor.held(aim.slot)?;
        if !actor.logic_access || stack.id != 837 || !stack.valid() || !actor.can_interact() {
            return None;
        }
        // Reacquire the face from the authoritative view. Reach and property
        // values cannot be supplied by the client or an inventory component.
        let p = player.target_light(w)?.cell.to_array();
        if aim.hit?.0 != p {
            return None;
        }
        let old = at(w, p);
        let edits = old.property_edits(player.sneaking);
        if edits.is_empty() {
            actor
                .interaction
                .tell(Feedback::DebugStick(old.state_id(), 0, false), self.time);
            return None;
        }
        let current = stack.debug_selection(old);
        if !use_item {
            let len = edits.len();
            let index = if player.sneaking {
                current.map_or(len - 1, |i| (i + len - 1) % len)
            } else {
                current.map_or(0, |i| (i + 1) % len)
            } as u8;
            *actor.held_mut(aim.slot) = Some(stack.with_debug_selection(old, index)?);
            actor.interaction.tell(
                Feedback::DebugStick(old.state_id(), index, false),
                self.time,
            );
            return None;
        }
        let i = current.filter(|&i| i < edits.len()).unwrap_or(0);
        let next = edits.get(i)?.next;
        if let Some(next) = next
            && next != old
            && next.debug_material() == old.debug_material()
            && self.stick_clear(w, p, old, next, player)
            && self.change(w, p, next)
        {
            if next.control_turn().is_some() {
                self.machines.edit_control(w, p, old, self.time);
            }
            actor.journal.use_item(stack.id);
            actor.interaction.tell(
                Feedback::DebugStick(next.state_id(), i as u8, true),
                self.time,
            );
            return Some(p);
        }
        actor.interaction.tell(Feedback::DebugBlocked, self.time);
        None
    }

    fn stick_clear(
        &self,
        w: &mut World,
        p: Cell,
        old: Block,
        next: Block,
        player: &Player,
    ) -> bool {
        if old.launch_id() == 120 && self.encounter.filled_frame(p)
            || !crate::environment::plant_supported(w, p, next)
        {
            return false;
        }
        let fringe = next.moss_fringe_mask();
        if fringe != 0 {
            let base = shift(p, [0, -1, 0], 1);
            if fringe & !crate::environment::Environment::moss_climbing_sides(w, base) != 0 {
                return false;
            }
        }
        let support = next.support().or_else(|| {
            next.spike_profile()
                .map(|(hanging, _)| [0, if hanging { 1 } else { -1 }, 0])
        });
        if let Some(d) = support
            && !crate::placement::supports(w, shift(p, d, 1), next, d)
        {
            return false;
        }
        if let Some((_, rustcraft_voxel::BellMount::DoubleWall, _)) = next.bell_state() {
            let opposite = next.support().unwrap().map(|n| -n);
            if !crate::placement::supports(w, shift(p, opposite, 1), next, opposite) {
                return false;
            }
        }
        if next.resin_faces() != 0 || next.lichen_faces().is_some() {
            let sides = if next.lichen_faces().is_some() {
                Block::LICHEN_FACES
            } else {
                Block::FACE_OFFSETS
            };
            let added = (next.resin_faces() | next.lichen_faces().unwrap_or(0))
                & !(old.resin_faces() | old.lichen_faces().unwrap_or(0));
            for (i, d) in sides.into_iter().enumerate() {
                if added & (1 << i) != 0 && !shape::full_face(at(w, shift(p, d, 1)), d) {
                    return false;
                }
            }
        }
        let occupants = super::super::farming::FarmOccupants {
            players: &self.growth_players,
            entities: &self.entities,
            user: Some(player.feet),
        };
        let blocked = |q, shape: &shape::Shape| self.placement_blocked(occupants, q, shape);
        !blocked(p, &shape::resolve(next, p, true, |q| at(w, q)))
            && !shape::WallGrowth::project(p, next, |q| at(w, q)).blocked(p, blocked)
    }
}
