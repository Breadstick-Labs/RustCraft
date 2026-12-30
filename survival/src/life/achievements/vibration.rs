//! A nearby listener must receive an event that sneaking can suppress.
//! Inspect the event without queuing a signal or changing sensor cooldown.
use super::{Explorer, Goal, Life};
use crate::life::{ActionSound, Activity, Body, Cell, Creature, Point, cell};
use rustcraft_voxel::{World, player::Player};

#[cfg(test)]
mod tests;

// Join, respawn and relocation start a new stride.
#[derive(Clone, Debug)]
pub(super) struct Footsteps {
    grounded: bool,
    distance: f32,
    next: f32,
}

impl Explorer {
    /// Did crouching suppress a motion event? A flat crouch emits no step in
    /// the first place. A landing is tested before the supporting block can
    /// dampen it. Swims and climbs follow the distance travelled.
    pub(in crate::life) fn quiet_motion(&mut self, w: &mut World, player: Option<&Player>) -> bool {
        let Some(p) = player.filter(|_| {
            self.mount.is_none()
                && self.vitals.health > 0
                && !self.interaction.resting()
                && !self.journal.has(Goal::AvoidVibration)
        }) else {
            self.marks.steps = None;
            return false;
        };
        let grounded = p.grounded();
        let Some(steps) = &mut self.marks.steps else {
            self.marks.steps = Some(Footsteps {
                grounded,
                distance: 0.,
                next: 1.,
            });
            return false;
        };
        let was_grounded = std::mem::replace(&mut steps.grounded, grounded);
        let Some(from) = self.last_position else {
            return false;
        };
        if from == p.feet && steps.distance <= steps.next {
            return false;
        }
        let [x, y, z] = p.feet;
        let dy = y - from[1];
        let wet = || {
            w.loaded_block(cell(p.feet))
                .is_some_and(|b| b.water_material().is_water())
        };
        if p.sneaking && grounded {
            return dy < 0. && (!was_grounded || dy < -1e-6) && !wet();
        }
        if self.flying {
            return false;
        }
        let [cx, _, cz] = cell(p.feet);
        let below = (f64::from(y) - 1e-5).floor() as i32;
        let Some(block) = w.loaded_block([cx, below, cz]) else {
            return false;
        };
        let climbing = matches!(block.launch_id(), 65 | 106 | 199)
            || block.nether_vine() != 0
            || block.scaffolding().is_some();
        let dx = f64::from(x - from[0]);
        let dz = f64::from(z - from[2]);
        let vertical = if climbing { f64::from(dy) } else { 0. };
        let distance = (dx * dx + vertical * vertical + dz * dz).sqrt();
        steps.distance += (distance * f64::from(0.6f32)) as f32;
        if steps.distance <= steps.next
            || (!grounded && !climbing && !wet())
            || (block.is_air()
                && !(grounded && rustcraft_voxel::player::support(w, p.feet).is_some()))
        {
            return false;
        }
        // Count normal strides too. Already emitted steps cannot be used
        // again by crouching while stationary.
        steps.next = steps.distance.floor() + 1.;
        p.sneaking
    }
}

// An attempted Use can fail (full hunger or an empty bow). Watch for
// actual changes, including a shot that skipped the use pose entirely.
pub(in crate::life) struct QuietUse {
    eating: Option<u64>,
    weapon: Option<u64>,
    brushing: bool,
    horn: Option<u64>,
    bundle_end: u64,
    rescue: Option<u64>,
    entity: u64,
}

impl Life {
    pub(in crate::life) fn watch_use(
        &self,
        a: &Explorer,
        player: Option<&Player>,
    ) -> Option<QuietUse> {
        (player.is_some_and(|p| p.sneaking)
            && a.vitals.health > 0
            && !a.journal.has(Goal::AvoidVibration))
        .then(|| self.quiet_use(a))
    }

    fn quiet_use(&self, a: &Explorer) -> QuietUse {
        QuietUse {
            eating: match a.interaction.activity {
                Activity::Eating { started, .. } => Some(started),
                _ => None,
            },
            // A spear charges silently, even for a standing player.
            weapon: a
                .weapon
                .filter(|u| crate::equipment(u.item).kind != crate::EquipmentKind::Spear)
                .map(|u| u.since),
            brushing: matches!(a.placing, Some((_, _, 679, _))),
            horn: match a.interaction.last_sound {
                Some((tick, ActionSound::GoatHorn(_))) => Some(tick),
                _ => None,
            },
            bundle_end: a.bundle_toss.end,
            rescue: a.interaction.rescue,
            entity: self.next_id,
        }
    }

    pub(in crate::life) fn check_use(
        &self,
        w: &World,
        a: &mut Explorer,
        feet: Point,
        before: Option<QuietUse>,
    ) {
        let Some(before) = before else { return };
        let now = self.quiet_use(a);
        if now.eating != before.eating
            || now.weapon != before.weapon
            || now.brushing != before.brushing
            || now.bundle_end != before.bundle_end
            || (now.horn.is_some() && now.horn != before.horn)
            || (now.rescue.is_some() && now.rescue != before.rescue)
        {
            self.avoided_vibration(w, a, cell(feet));
        }
        // A projectile originates at its launch point. The player can
        // stand outside the listener radius and still shoot inside it.
        if now.entity != before.entity
            && (self.throwers.get(&now.entity) == Some(&a.owner)
                || self
                    .arrow_flights
                    .get(&now.entity)
                    .and_then(|f| f.wind_owner())
                    == Some(a.owner))
            && let Some(shot) = self.entities.iter().rev().find(|e| e.id == now.entity)
        {
            self.avoided_vibration(w, a, cell(shot.at));
        }
    }

    pub(in crate::life) fn avoided_vibration(&self, w: &World, actor: &mut Explorer, source: Cell) {
        if actor.journal.has(Goal::AvoidVibration) {
            return;
        }
        if self.machines.listens_for_player(w, source)
            || self.entities.iter().any(|e| {
                if e.health == 0 || !matches!(e.body, Body::Creature(Creature::Warden)) {
                    return false;
                }
                let mut eye = e.at;
                eye[1] += Creature::Warden.species().dimensions(false)[2];
                let listener = cell(eye);
                (0..3)
                    .map(|i| source[i].abs_diff(listener[i]).min(17).pow(2))
                    .sum::<u32>()
                    <= 256
            })
        {
            actor.achieve(Goal::AvoidVibration);
        }
    }
}
