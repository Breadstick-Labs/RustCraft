//! Personal milestones sampled by the simulation. Keep a journey across
//! checkpoints, but derive nearby sites from the world's saved generator.
use super::{Explorer, Goal};
use crate::{
    alchemy::{Dose, Effect},
    life::{Descent, Life, Point, World, cell},
};
use rustcraft_voxel::{
    ChunkPos, Generator,
    climate::Habitat,
    player::{Player, PlayerBody, powder_support},
    structures::{Kind, Site, sites_in},
};
use serde::{Deserialize, Serialize};

use crate::progress::checklists::{NETHER, SURFACE};

#[derive(Clone, Debug)]
struct Sites {
    key: (Generator, u64, ChunkPos),
    nearby: Vec<Site>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub(in crate::life) struct JourneyMarks {
    #[serde(skip)]
    pub(super) steps: Option<super::vibration::Footsteps>,
    #[serde(skip)]
    pub(super) recovered: Option<crate::progress::Completed>,
    #[serde(skip)]
    pub(super) slots: Option<Box<super::inventory::Holdings>>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) menu_equipment: Option<Box<super::inventory::MenuEquipment>>,
    #[serde(default)]
    pub(super) attacker: Option<super::combat::Attacker>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub(super) last_block: Option<u64>,
    #[serde(default)]
    pub(super) pending_xp: u32,
    #[serde(default)]
    location_phase: u8,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    effects: Option<Box<EffectSample>>,
    // Unlike last_position, this sample must survive a save at the apex.
    // The first descent consumes it. Fall protection lasts until touchdown.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    wind_sample: Option<f32>,
    levitation: Option<f32>,
    lava: Option<(u64, Point)>,
    #[serde(skip)]
    sites: Option<Sites>,
}

/// Only needed while all potion effects overlap. A normal countdown is not
/// an effect change, even if an operator just revoked one of the challenges.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
struct EffectSample {
    doses: Vec<Dose>,
    timers: [u16; 9],
    village: [(u8, u32); 4],
}

impl EffectSample {
    fn changed(&mut self, doses: &[Dose], timers: [u16; 9], village: [(u8, u32); 4]) -> bool {
        let edited = |now: u32, old: u32| now > old || (now == 0 && old != 0);
        let changed = doses.len() != self.doses.len()
            || doses.iter().zip(&self.doses).any(|(now, old)| {
                now.effect != old.effect
                    || now.amplifier != old.amplifier
                    || edited(now.ticks.into(), old.ticks.into())
            })
            || timers
                .into_iter()
                .zip(self.timers)
                .any(|(now, old)| edited(now.into(), old.into()))
            || village
                .into_iter()
                .zip(self.village)
                .any(|(now, old)| now.0 != old.0 || edited(now.1, old.1));
        self.doses.clear();
        self.doses.extend_from_slice(doses);
        self.timers = timers;
        self.village = village;
        changed
    }
}

impl JourneyMarks {
    pub(in crate::life) fn restart_location_clock(&mut self, ticks: u64) {
        // Play time is cumulative. The new body gets its first sample 20 ticks
        // after respawn. Portals and saves keep the current body's schedule.
        self.location_phase = (ticks % 20) as u8;
    }

    pub(in crate::life) fn interrupt(&mut self, levitating: bool) {
        // Changing seats cancels a ride and resets fall damage. An active
        // Levitation effect still measures from its original height.
        if !levitating {
            self.levitation = None;
        }
        self.lava = None;
        self.wind_sample = None;
        self.steps = None;
    }

    fn structure(&mut self, world: &World, pos: [i32; 3]) -> Option<Goal> {
        let key = (
            world.generator(),
            world.seed(),
            ChunkPos::at(pos[0], pos[2]),
        );
        if self.sites.as_ref().is_some_and(|s| s.key != key) {
            self.sites = None;
        }
        let sites = self.sites.get_or_insert_with(|| Sites {
            key,
            nearby: sites_in(key.0, key.1, key.2),
        });
        sites.nearby.iter().find_map(|site| {
            if !site.contains(pos) {
                return None;
            }
            Some(match site.kind {
                Kind::Stronghold => Goal::Stronghold,
                Kind::TrialChambers => Goal::TrialChambers,
                Kind::NetherFortress => Goal::Fortress,
                Kind::BastionRemnant => Goal::Bastion,
                Kind::EndCity => Goal::EndCity,
                _ => return None,
            })
        })
    }
}

impl Explorer {
    /// A newer blast replaces the cause of the next descent. Only a
    /// portable charge sets a new height for landing damage.
    pub(in crate::life) fn launched(&mut self, charge_height: Option<f32>) {
        self.marks.wind_sample = charge_height;
        if charge_height.is_some() {
            self.wind_height = charge_height;
        }
    }

    pub(in crate::life) fn wind_ascent(&mut self, airborne_y: Option<f32>) {
        if let Some(previous) = self.marks.wind_sample.take()
            && let Some(y) = airborne_y
            && let Some(launch) = self.wind_height
        {
            if y >= previous - 0.001 {
                self.marks.wind_sample = Some(y);
            } else if y - launch >= 7. {
                self.achieve(Goal::WindJump);
            }
        }
    }

    /// Entering water can reset the physics peak during the final movement
    /// sweep. Include the last stored peak when checking the landing.
    pub(in crate::life) fn finished_fall(&mut self, peak: f32, end: f32) {
        let start = self.last_height.unwrap_or(peak).max(peak);
        if self.vitals.health > 0
            && !self.flying
            && self.mount.is_none()
            && start >= 319.
            && end <= -59.
            && start - end >= 379.
        {
            self.achieve(Goal::HighFall);
        }
    }

    fn visit(&mut self, habitat: Habitat) {
        for (goal, list) in [(Goal::OverworldTour, SURFACE), (Goal::NetherTour, NETHER)] {
            if !self.journal.has(goal)
                && let Some(index) = list.iter().position(|&h| h == habitat)
            {
                self.criterion(goal, index as u8);
                break;
            }
        }
    }

    fn ride_lava(&mut self, mount: Option<u64>, feet: Point) {
        match (mount, self.marks.lava) {
            (None, _) => self.marks.lava = None,
            (Some(id), Some((last, start))) if id == last => {
                if (feet[0] - start[0]).hypot(feet[2] - start[2]) >= 50. {
                    self.achieve(Goal::StriderLava);
                }
            }
            (Some(id), _) => self.marks.lava = Some((id, feet)),
        }
    }
}

impl Life {
    pub(in crate::life) fn explore(
        &self,
        w: &World,
        a: &mut Explorer,
        feet: Point,
        motion: Descent,
        player: Option<&Player>,
    ) {
        if a.vitals.health == 0 {
            return;
        }
        // Sliding follows the world's 20-tick pulse. Entering the gateway
        // is a contact event even while its teleport is cooling down.
        if motion.honey_slide && self.time.is_multiple_of(20) {
            a.achieve(Goal::HoneySlide);
        }
        if w.generator().is_end()
            && (motion.gateway
                || PlayerBody::at(feet, player.map_or_else(|| a.prone(), Player::prone))
                    .touches_gateway(w))
        {
            a.achieve(Goal::Gateway);
        }
        if a.gear.active(Effect::Levitation).is_some() {
            let start = *a.marks.levitation.get_or_insert(feet[1]);
            if (feet[1] - start).abs() >= 50. {
                a.achieve(Goal::Levitate);
            }
        } else {
            a.marks.levitation = None;
        }
        let strider = if w.generator().is_overworld() {
            self.lava_strider(w, a)
        } else {
            None
        };
        a.ride_lava(strider, feet);

        // Location criteria use the player's clock, not a shared world pulse.
        if a.journal.ticks % 20 == u64::from(a.marks.location_phase % 20) {
            let [x, y, z] = cell(feet);
            a.visit(w.habitat(x, y, z));
            if let Some(goal) = a.marks.structure(w, [x, y, z]) {
                a.achieve(goal);
            }
            if a.gear.armor[3].is_some_and(|s| s.id == 301 && s.valid())
                && a.mount.is_none()
                && !a.flying
                && player.is_none_or(|p| p.grounded() && !p.sneaking)
                && powder_support(w, feet)
            {
                a.achieve(Goal::PowderWalk);
            }
        }
    }

    pub(in crate::life) fn effect_goals(&self, a: &mut Explorer) {
        use Effect::*;
        const BREWED: &[Effect] = &[
            FireResistance,
            Freezing,
            Infested,
            Invisibility,
            JumpBoost,
            NightVision,
            Oozing,
            Poison,
            Regeneration,
            Resistance,
            SlowFalling,
            Slowness,
            Speed,
            Strength,
            WaterBreathing,
            Weakness,
            Weaving,
            WindCharged,
        ];
        if a.vitals.health == 0 || a.gear.effects.len() + usize::from(a.poison > 0) < BREWED.len() {
            a.marks.effects = None;
            return;
        }

        // Require the actual simultaneous effects. Conduit Power confers
        // several abilities without granting their individual status effects.
        let present = |effect| {
            (effect == Poison && a.poison > 0)
                || a.gear
                    .effects
                    .iter()
                    .any(|d| d.effect == effect && d.ticks > 0)
        };
        if !BREWED.iter().copied().all(present) {
            a.marks.effects = None;
            return;
        }
        let owner = a.owner;
        let blindness = self.blindness(owner);
        let absorption = a.gear.absorption_ticks();
        let darkness = self.darkness(owner);
        let fatigue = self.mining_fatigue(owner);
        let breath = self.shell_breath.get(&owner).map_or(0, |end| {
            end.saturating_sub(self.time).min(u64::from(u16::MAX)) as u16
        });
        let rose = self.flowers.players.remaining(owner, self.time);
        let strike = self.flowers.struck_players.remaining(owner, self.time);
        let skull = self.flowers.skull_players.remaining(owner, self.time);
        let village = self.relics.village_effects(owner, self.time);
        let sample = a.marks.effects.get_or_insert_with(Default::default);
        if !sample.changed(
            &a.gear.effects,
            [
                a.poison, blindness, absorption, darkness, fatigue, breath, rose, strike, skull,
            ],
            village,
        ) {
            return;
        }
        let complete = [
            ConduitPower,
            DolphinsGrace,
            Glowing,
            Haste,
            Hunger,
            Levitation,
            Nausea,
        ]
        .into_iter()
        .all(present)
            && (present(Wither) || rose > 0 || strike > 0 || skull > 0)
            && (present(Blindness) || blindness > 0)
            && absorption > 0
            && darkness > 0
            && fatigue > 0
            && breath > 0
            && village.iter().all(|&(_, ticks)| ticks > 0);
        a.achieve(Goal::AllPotions);
        if complete {
            a.achieve(Goal::AllEffects);
        }
    }
}

#[cfg(test)]
mod tests;
