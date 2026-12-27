//! Bound the additional scene to nearby, visible entities. Timers, player
//! identifiers and target histories remain private to the authority.
use super::*;
use crate::alchemy::{BREATH, SPECTRAL};
use rustcraft_voxel::player::MAX_HORIZONTAL_LAUNCH;
use std::collections::BTreeSet;

// The snapshot has a fixed budget. Simulation and persistence keep every cloud.
const MAX_CLOUDS: usize = 128;
const RANGE: f32 = 64. * 64.;
pub(super) const FLASHES: usize = 96;
pub(super) const FADE: u64 = 8;

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
pub struct Status {
    pub invisible: bool,
    pub glowing: bool,
    pub effect: Option<Effect>,
}

impl Status {
    pub fn read(effects: &[Dose]) -> Self {
        let mut style = Self::default();
        for dose in active_effects(effects) {
            style.invisible |= dose.effect == Effect::Invisibility;
            style.glowing |= dose.effect == Effect::Glowing;
            style.effect.get_or_insert(dose.effect);
        }
        style
    }
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub struct Mist {
    pub at: Point,
    pub radius: f32,
    pub source: Stack,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct ElixirView {
    pub frost: u8,
    /// Countdown ticks for this viewer only. No source or target identifiers.
    pub darkness: u16,
    pub blindness: u16,
    pub mining_fatigue: u16,
    pub launch: Option<[f32; 3]>,
    pub shots: Vec<(u64, Stack)>,
    pub clouds: Vec<Mist>,
    pub splashes: Vec<(u64, Point, Stack)>,
    pub creatures: Vec<(u64, Status)>,
    pub peers: Vec<Status>,
    /// Active Bad Omen level (I–V) and remaining ticks, for this viewer only.
    #[serde(default)]
    pub bad_omen: Option<(u8, u32)>,
    /// Trial Omen can coexist with another bottle. Both exceed u16 ticks.
    #[serde(default)]
    pub trial_omen: u32,
}

impl ElixirView {
    /// World effects supplement the belt's personal food and potion labels.
    /// Round up so a live effect never shows 0:00 on its last tick.
    pub fn timers(&self) -> impl Iterator<Item = String> {
        let (level, bad) = self.bad_omen.unwrap_or_default();
        let name = match level {
            2 => "Bad Omen II",
            3 => "Bad Omen III",
            4 => "Bad Omen IV",
            5 => "Bad Omen V",
            _ => "Bad Omen",
        };
        [
            ("Blindness", u32::from(self.blindness)),
            ("Darkness", u32::from(self.darkness)),
            ("Mining fatigue III", u32::from(self.mining_fatigue)),
            (name, bad),
            ("Trial Omen", self.trial_omen),
        ]
        .into_iter()
        .filter(|&(_, ticks)| ticks > 0)
        .map(|(label, ticks)| {
            let seconds = ticks.div_ceil(20);
            format!("{label} {}:{:02}", seconds / 60, seconds % 60)
        })
    }

    pub fn projectile(&self, id: u64) -> Option<Stack> {
        self.shots
            .binary_search_by_key(&id, |s| s.0)
            .ok()
            .map(|i| self.shots[i].1)
    }

    pub fn creature(&self, id: u64) -> Status {
        self.creatures
            .binary_search_by_key(&id, |s| s.0)
            .ok()
            .map_or(Status::default(), |i| self.creatures[i].1)
    }

    pub fn valid(&self, entities: &[crate::life::ActorView], peer_count: usize, tick: u64) -> bool {
        if self.frost > 140
            || self.darkness > 260
            || self.blindness > 400
            || self.mining_fatigue > 6000
            || self
                .bad_omen
                .is_some_and(|bad| !matches!(bad, (1..=5, 1..=120_000)))
            || self.trial_omen > 90_000
            || self.launch.is_some_and(|[x, y, z]| {
                !(x.abs() <= MAX_HORIZONTAL_LAUNCH
                    && y.abs() <= 35.
                    && z.abs() <= MAX_HORIZONTAL_LAUNCH)
            })
            || entities.len() > Life::VIEW_LIMIT
            || self.shots.len() + self.creatures.len() > entities.len()
            || self.peers.len() != peer_count
            || self.clouds.len() > MAX_CLOUDS
            || self.splashes.len() > FLASHES
            || self.shots.windows(2).any(|w| w[0].0 >= w[1].0)
            || self.creatures.windows(2).any(|w| w[0].0 >= w[1].0)
        {
            return false;
        }
        if self.clouds.iter().any(|cloud| {
            !cloud.at.into_iter().all(f32::is_finite)
                || !(0.5..=7.).contains(&cloud.radius)
                || !matches!(
                    cloud.source.id,
                    BREATH | crate::alchemy::LINGERING | SPECTRAL
                )
                || !payload(cloud.source)
        }) || self.splashes.iter().any(|&(time, p, s)| {
            time > tick
                || tick - time >= FADE
                || !p.into_iter().all(f32::is_finite)
                || !payload(s)
                || !matches!(s.id, 373 | crate::alchemy::LINGERING | BREATH)
        }) {
            return false;
        }
        let mut found = BTreeSet::new();
        for e in entities {
            let valid = match e.body {
                Body::Shot {
                    kind: ShotKind::DragonFireball,
                    ..
                } => self.projectile(e.id) == Some(Stack::one(BREATH)),
                Body::Shot {
                    kind: ShotKind::Potion,
                    ..
                } => self.projectile(e.id).is_some_and(|s| {
                    matches!(
                        crate::alchemy::Formula::read(s),
                        Some((_, crate::alchemy::Delivery::Splash))
                    )
                }),
                Body::Thrown { item, .. } if let Some(source) = self.projectile(e.id) => {
                    crate::alchemy::projectile_body(source) == Some(item)
                }
                Body::Creature(_) | Body::Young(_) | Body::SaddledPig | Body::ChargedCreeper
                    if self.creature(e.id) != Status::default() =>
                {
                    true
                }
                _ => continue,
            };
            if !valid || e.id == 0 || !found.insert(e.id) || !e.at.into_iter().all(f32::is_finite) {
                return false;
            }
        }
        found.len() == self.shots.len() + self.creatures.len()
    }
}

impl Life {
    /// A shorter meal must not hide or extend a spell on the same viewer.
    pub fn viewer_blindness(&self, viewer: &Explorer) -> u16 {
        let meal = active_effects(&viewer.gear.effects)
            .find(|d| d.effect == Effect::Blindness)
            .map_or(0, |d| d.ticks);
        self.blindness(viewer.owner).max(meal)
    }

    /// The same owner-only projection drives local play and host snapshots.
    pub fn viewer_effects(&self, viewer: &Explorer) -> ElixirView {
        let (bad_omen, trial_omen) = self.relics.omen_timers(viewer.owner, self.time);
        ElixirView {
            frost: viewer.gear.frost(),
            darkness: self.darkness(viewer.owner),
            blindness: self.viewer_blindness(viewer),
            mining_fatigue: self.mining_fatigue(viewer.owner),
            bad_omen,
            trial_omen,
            ..Default::default()
        }
    }

    pub fn elixir_view<'a>(
        &self,
        feet: Point,
        entities: &[crate::life::ActorView],
        viewer: &Explorer,
        peers: impl IntoIterator<Item = &'a Explorer>,
    ) -> ElixirView {
        let mut view = self.viewer_effects(viewer);
        view.peers
            .extend(peers.into_iter().map(|a| Status::read(&a.gear.effects)));
        let state = &self.alchemy;
        if !state.payloads.is_empty() || !state.affected.is_empty() {
            for e in entities.iter().take(Self::VIEW_LIMIT) {
                match e.body {
                    Body::Thrown { .. }
                    | Body::Shot {
                        kind: ShotKind::Potion | ShotKind::DragonFireball,
                        ..
                    } => {
                        if let Some(&s) = state.payloads.get(&e.id) {
                            view.shots.push((e.id, s));
                        }
                    }
                    Body::Creature(_)
                    | Body::Young(_)
                    | Body::SaddledPig
                    | Body::ChargedCreeper => {
                        if let Some(doses) = state.affected.get(&e.id) {
                            let status = Status::read(doses);
                            if status != Status::default() {
                                view.creatures.push((e.id, status));
                            }
                        }
                    }
                    _ => {}
                }
            }
            view.shots.sort_unstable_by_key(|s| s.0);
            view.creatures.sort_unstable_by_key(|s| s.0);
        }
        // Follow the bounded entity selection used in the same frame. A
        // distant effect must not hide a new cloud at the player's feet.
        let priority = |c: &Mist| dist(c.at, feet).to_bits();
        for c in state
            .clouds
            .iter()
            .filter(|c| c.visible() && dist(c.at, feet) < RANGE)
        {
            view.clouds.push(Mist {
                at: c.at,
                radius: c.radius(),
                source: c.source,
            });
            if view.clouds.len() == MAX_CLOUDS * 2 {
                view.clouds.select_nth_unstable_by_key(MAX_CLOUDS, priority);
                view.clouds.truncate(MAX_CLOUDS);
            }
        }
        if view.clouds.len() > MAX_CLOUDS {
            view.clouds.select_nth_unstable_by_key(MAX_CLOUDS, priority);
            view.clouds.truncate(MAX_CLOUDS);
        }
        view.splashes
            .extend(state.flashes.iter().copied().filter(|&(time, at, _)| {
                self.time.saturating_sub(time) < FADE && dist(at, feet) < RANGE
            }));
        view
    }
}
