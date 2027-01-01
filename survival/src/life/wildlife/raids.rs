//! Village events belong to the dimension. Effects follow individual players.
use super::*;
use horde::{claimed_sites, in_village, section};
mod bells;
pub(in crate::life) use bells::Bells;
mod clock;
mod landmarks;
mod reinforcements;
pub(super) use reinforcements::Duty;
mod sites;
mod view;
mod wave;

const PREPARE: u16 = 300;
const SETTLE: u8 = 40;
const FINISH: u16 = 600;
const TIMEOUT: u16 = 48_000;

impl crate::life::Actor {
    /// A banner indicates rank. Event membership belongs to the host.
    pub fn raid_captain(&self) -> bool {
        matches!(
            self.body,
            Body::Creature(Creature::Vindicator | Creature::Pillager)
        ) && self.form == Form::Captain
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(try_from = "Vec<Raid>")]
pub(in crate::life) struct Raids(Vec<Raid>);

impl TryFrom<Vec<Raid>> for Raids {
    type Error = &'static str;
    fn try_from(raids: Vec<Raid>) -> Result<Self, Self::Error> {
        let mut centers = BTreeSet::new();
        if raids.iter().any(|event| !centers.insert(event.center)) {
            return Err("duplicate raid center");
        }
        let mut seen = BTreeSet::new();
        if raids
            .iter()
            .flat_map(|event| &event.members)
            .any(|&id| !seen.insert(id))
        {
            return Err("raider belongs to multiple events");
        }
        Ok(Self(raids))
    }
}

pub(super) fn valid_center([x, y, z]: Cell) -> bool {
    // A player in a section adjacent to a claim can be outside build height.
    let bounds = rustcraft_voxel::Generator::Tall;
    (bounds.min_y() - 16..bounds.max_y() + 16).contains(&y)
        && x.unsigned_abs() < 16_000_000
        && z.unsigned_abs() < 16_000_000
}

#[derive(Clone, Copy, Debug, Default, Eq, PartialEq, Serialize, Deserialize)]
enum Outcome {
    #[default]
    Ongoing,
    Victory,
    Defeat,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(remote = "Self")]
struct Raid {
    center: Cell,
    level: u8,
    groups: u8,
    cooldown: u16,
    #[serde(default)]
    active_ticks: u16,
    #[serde(default)]
    wave: u8,
    #[serde(default)]
    site: Option<Cell>,
    #[serde(default, deserialize_with = "members")]
    members: BTreeSet<u64>,
    // Only existing local actors can hold a preparation countdown.
    #[serde(
        default,
        skip_serializing_if = "BTreeSet::is_empty",
        deserialize_with = "members"
    )]
    volunteers: BTreeSet<u64>,
    #[serde(
        default,
        skip_serializing_if = "BTreeSet::is_empty",
        deserialize_with = "contributors"
    )]
    contributors: BTreeSet<u64>,
    #[serde(default)]
    total_health: u32,
    #[serde(default)]
    settling: u8,
    #[serde(default)]
    outcome: Outcome,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    final_progress: Option<u16>,
    #[serde(default)]
    celebration: u16,
    // Confirmed unedited homes and bells can outlive the loaded terrain.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    landmarks: Vec<(Cell, u16)>,
    // Recomputed by the clock before recruitment and movement each turn.
    #[serde(skip)]
    waiting_for_resident: bool,
}

fn members<'de, D: serde::Deserializer<'de>>(d: D) -> Result<BTreeSet<u64>, D::Error> {
    let ids = Vec::<u64>::deserialize(d)?;
    let mut group = BTreeSet::new();
    if ids.len() > 256 || ids.into_iter().any(|id| id == 0 || !group.insert(id)) {
        return Err(serde::de::Error::custom("invalid raid roster"));
    }
    Ok(group)
}

// Owner zero is valid in local games. Entity IDs start at one.
fn contributors<'de, D: serde::Deserializer<'de>>(d: D) -> Result<BTreeSet<u64>, D::Error> {
    let owners = Vec::<u64>::deserialize(d)?;
    let mut group = BTreeSet::new();
    if owners.len() > 256 || owners.into_iter().any(|id| !group.insert(id)) {
        return Err(serde::de::Error::custom("invalid raid contributors"));
    }
    Ok(group)
}

impl Raid {
    fn waves(&self) -> u8 {
        self.groups + u8::from(self.level > 1)
    }
}

impl Serialize for Raid {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        Self::serialize(self, s)
    }
}

impl<'de> Deserialize<'de> for Raid {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let raid = Self::deserialize(d)?;
        if !valid_center(raid.center)
            || !raid.valid_landmarks()
            || !(1..=5).contains(&raid.level)
            || !matches!(raid.groups, 3 | 5 | 7)
            || raid.cooldown > PREPARE
            || raid.active_ticks >= TIMEOUT
            || raid.wave > raid.waves()
            || raid.wave == raid.waves() && raid.cooldown > 0
            || raid.wave == 0 && raid.cooldown == 0
            || raid
                .site
                .is_some_and(|p| raid.cooldown == 0 || !raid.valid_site(p))
            || !raid.volunteers.is_subset(&raid.members)
            || raid.cooldown > 0 && raid.members != raid.volunteers
            || !raid.members.is_empty() && raid.total_health == 0
            || raid.settling > SETTLE
            || raid.wave != raid.waves() && raid.settling != 0
            || raid.celebration >= FINISH
            || raid.outcome == Outcome::Ongoing && raid.celebration != 0
            || raid.outcome != Outcome::Ongoing && !raid.contributors.is_empty()
            || raid.outcome != Outcome::Defeat && raid.final_progress.is_some()
            || raid.outcome == Outcome::Defeat && raid.wave == 0
            || raid.outcome == Outcome::Victory
                && (raid.wave != raid.waves()
                    || !raid.members.is_empty()
                    || raid.settling != SETTLE)
        {
            return Err(serde::de::Error::custom("invalid raid progress"));
        }
        Ok(raid)
    }
}

pub(super) fn distance_sq(a: Cell, b: Cell) -> u64 {
    a.into_iter().zip(b).fold(0, |sum, (x, y)| {
        sum.saturating_add(u64::from(x.abs_diff(y)).pow(2))
    })
}

pub(super) struct Village {
    sites: BTreeSet<Cell>,
    sections: BTreeSet<Cell>,
    landmarks: Vec<(Cell, u16)>,
}

impl Village {
    pub(super) fn survey(l: &Life, w: &World) -> Self {
        let sites = claimed_sites(l, w);
        let sections = sites.iter().copied().map(section).collect();
        let landmarks = sites
            .iter()
            .filter_map(|&p| {
                let block = w.loaded_block(p)?;
                (landmarks::meeting_place(block) && w.edited_block(p).is_none())
                    .then_some((p, block.state_id()))
            })
            .collect();
        Self {
            sites,
            sections,
            landmarks,
        }
    }

    pub(super) fn contains(&self, p: Cell) -> bool {
        in_village(&self.sections, p)
    }

    // Count each occupied position once, even a bell shared by many villagers.
    fn center(&self, entry: Cell) -> Cell {
        let mut sum = [0_i64; 3];
        let mut n = 0;
        for &site in &self.sites {
            if distance_sq(site, entry) <= 64 * 64 {
                for (a, x) in sum.iter_mut().zip(site) {
                    *a += i64::from(x);
                }
                n += 1;
            }
        }
        if n > 0 {
            sum.map(|x| x.div_euclid(n) as i32)
        } else {
            entry
        }
    }
}

impl Raids {
    pub(in crate::life) fn assign_solo_owner(&mut self, owner: u64) {
        for raid in &mut self.0 {
            if raid.contributors.remove(&0) {
                raid.contributors.insert(owner);
            }
        }
    }

    pub(in crate::life) fn check_records(
        &self,
        ids: crate::life::identity::Issued,
    ) -> std::io::Result<()> {
        for raid in &self.0 {
            ids.set(&raid.members)?;
        }
        Ok(())
    }

    pub(in crate::life) fn empty(&self) -> bool {
        self.0.is_empty()
    }

    pub(super) fn members(&self) -> impl Iterator<Item = u64> {
        self.0.iter().flat_map(|r| r.members.iter().copied())
    }

    pub(in crate::life) fn contains(&self, id: u64) -> bool {
        self.0.iter().any(|r| r.members.contains(&id))
    }

    /// The player must land the lethal blow on a current member.
    /// An earlier hit may earn loot without contributing to victory.
    pub(in crate::life) fn killed(&mut self, victim: &Entity, owner: u64) {
        if victim.health == 0
            && wave::raider(victim)
            && let Some(event) = self
                .0
                .iter_mut()
                .find(|r| r.outcome == Outcome::Ongoing && r.members.contains(&victim.id))
            && event.contributors.len() < 256
        {
            event.contributors.insert(owner);
        }
    }

    fn nearby(&self, p: Cell) -> Option<usize> {
        self.nearest(p, |_| true)
    }

    fn nearest(&self, p: Cell, include: impl Fn(&Raid) -> bool) -> Option<usize> {
        self.0
            .iter()
            .enumerate()
            .map(|(i, r)| (distance_sq(r.center, p), i))
            .filter(|&(distance, i)| distance < 96 * 96 && include(&self.0[i]))
            .min()
            .map(|(_, i)| i)
    }

    // Captain loot checks the death site, even for a passing patrol or a
    // finished raid that is still in its celebration period.
    pub(in crate::life) fn covers(&self, p: Cell) -> bool {
        self.nearby(p).is_some()
    }

    pub(super) fn accepts(&self, p: Cell) -> bool {
        self.nearby(p)
            .is_none_or(|i| self.0[i].outcome == Outcome::Ongoing && self.0[i].level < 5)
    }

    pub(super) fn admit(
        &mut self,
        difficulty: Difficulty,
        village: &Village,
        entry: Cell,
        level: u8,
    ) {
        let groups = match difficulty {
            Difficulty::Peaceful => return,
            Difficulty::Easy => 3,
            Difficulty::Normal => 5,
            Difficulty::Hard => 7,
        };
        let center = village.center(entry);
        if !valid_center(center) {
            return;
        }
        if let Some(i) = self.nearby(center) {
            let raid = &mut self.0[i];
            if raid.outcome == Outcome::Ongoing {
                raid.level = (raid.level + level).min(5);
                if raid.wave < raid.waves() {
                    raid.settling = 0;
                }
            }
        } else {
            let mut raid = Raid {
                center,
                level,
                groups,
                cooldown: PREPARE,
                ..Raid::default()
            };
            raid.remember(village);
            self.0.push(raid);
        }
    }
}

#[cfg(test)]
mod tests;

#[cfg(test)]
mod locations {
    use super::*;

    #[test]
    fn only_occupied_positions_within_sixty_four_count_and_negative_centers_floor() {
        let village = Village {
            sites: [-1, 0, 64, 65].map(|x| [x, 116, 0]).into(),
            sections: BTreeSet::new(),
            landmarks: Vec::new(),
        };
        assert_eq!(village.center([0, 116, 0]), [21, 116, 0]);
        assert_eq!(village.center([-1, 116, 0]), [-1, 116, 0]);
    }

    #[test]
    fn nearby_omens_extend_without_restarting_or_changing_the_original_group_count() {
        let village = Village {
            sites: BTreeSet::new(),
            sections: BTreeSet::new(),
            landmarks: Vec::new(),
        };
        let mut raids = Raids::default();
        raids.admit(Difficulty::Easy, &village, [0, 116, 0], 1);
        raids.0[0].cooldown = 150;
        raids.admit(Difficulty::Hard, &village, [95, 116, 0], 2);
        assert_eq!(raids.0.len(), 1);
        assert_eq!(
            (raids.0[0].level, raids.0[0].groups, raids.0[0].cooldown),
            (3, 3, 150)
        );
        raids.admit(Difficulty::Hard, &village, [96, 116, 0], 4);
        assert_eq!(raids.0.len(), 2);
        assert_eq!((raids.0[1].level, raids.0[1].groups), (4, 7));
        raids.admit(Difficulty::Normal, &village, [95, 116, 0], 3);
        assert_eq!((raids.0[0].level, raids.0[1].level), (3, 5));
    }
}
