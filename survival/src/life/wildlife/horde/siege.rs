use super::*;
use rustcraft_voxel::{ChunkPos, climate::Habitat};

const MIDNIGHT: u64 = 18_000;

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(remote = "Self")]
pub(super) struct Siege {
    day: u64,
    camp: Option<[i32; 2]>,
    remaining: u8,
    wait: u8,
}

impl Serialize for Siege {
    fn serialize<S: serde::Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        Self::serialize(self, s)
    }
}

impl<'de> Deserialize<'de> for Siege {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let wave = Self::deserialize(d)?;
        // Selecting a camp always spends the first attempt in that same tick.
        // Before selection, the roll can only be pending or already spent.
        match (wave.camp, wave.remaining, wave.wait) {
            (None, 0 | 20, 0) | (Some(_), 0..=19, 0..=2) => Ok(wave),
            _ => Err(serde::de::Error::custom("invalid village siege progress")),
        }
    }
}

pub(in crate::life::wildlife) fn section(p: Cell) -> Cell {
    p.map(|v| v.div_euclid(16))
}

pub(in crate::life::wildlife) fn in_village(claims: &BTreeSet<Cell>, p: Cell) -> bool {
    within(claims, p, 1)
}

pub(in crate::life::wildlife) fn near_village(l: &Life, w: &World, p: Cell) -> bool {
    within(&claims(l, w), p, 2)
}

fn within(claims: &BTreeSet<Cell>, p: Cell, radius: u32) -> bool {
    let here = section(p);
    claims.iter().any(|there| {
        here.into_iter()
            .zip(there)
            .all(|(a, &b)| a.abs_diff(b) <= radius)
    })
}

// Share the search between neighbors. A dense village only needs one pass
// over each loaded horizontal slice at the residents' feet or one above/below.
fn meeting_sites(
    w: &World,
    pos: ChunkPos,
    y: i32,
    pending: Option<&BTreeMap<Cell, Block>>,
) -> Vec<(Cell, bool)> {
    let mut sites = Vec::new();
    let col = w.loaded(pos);
    if col.is_none()
        && pending.is_none_or(|sites| sites.is_empty() && w.column_edit_count(pos) == 0)
    {
        return sites;
    }
    for dz in 0..16 {
        for dx in 0..16 {
            let p = [pos.x * 16 + dx as i32, y, pos.z * 16 + dz as i32];
            // Bound cold lookups to this same slice, even in edited worlds.
            let b = if let Some(col) = col {
                col.get_signed(dx, y, dz)
            } else if let Some(b) = w.edited_block(p).or_else(|| pending?.get(&p).copied()) {
                b.effective()
            } else {
                continue;
            };
            if b.bell_state().is_some() {
                sites.push((p, true));
            } else if b.launch_id() == 26
                && let Some(head) = villagers::bed_site(w, p, b, pending)
            {
                sites.push((head, false));
            }
        }
    }
    sites
}

// Match the local housing census. Night rest targets are transient and are
// forgotten on reload or during a panic. A resident can still have a home.
fn claims(l: &Life, w: &World) -> BTreeSet<Cell> {
    claimed_sites(l, w).into_iter().map(section).collect()
}

pub(in crate::life::wildlife) fn claimed_sites(l: &Life, w: &World) -> BTreeSet<Cell> {
    resident_sites(l, w, None)
}

// A resident, either half of a bed or the entire home may still be loading.
// Only a raid already in progress may wait on this incomplete evidence.
pub(in crate::life::wildlife) fn dormant_claims(
    l: &Life,
    w: &World,
    remembered: &BTreeMap<Cell, Block>,
) -> BTreeSet<Cell> {
    resident_sites(l, w, Some(remembered))
        .into_iter()
        .map(section)
        .collect()
}

fn resident_sites(l: &Life, w: &World, pending: Option<&BTreeMap<Cell, Block>>) -> BTreeSet<Cell> {
    let mut sites = BTreeSet::new();
    let mut slices = BTreeMap::new();
    let mut beds = BTreeSet::new();
    for e in l.entities.iter().filter(|e| e.health > 0) {
        let Some(resident) = e.villager() else {
            continue;
        };
        let [x, y, z] = cell(e.at);
        if !w.contains_y(y) || (pending.is_none() && w.loaded_block([x, y, z]).is_none()) {
            continue;
        }
        if let Some(post) = l.careers.get(&e.id).and_then(|c| {
            c.claimed_post(w, resident.profession).or_else(|| {
                pending?;
                c.pending_post(w, resident.profession)
            })
        }) {
            sites.insert(post);
        }
        let mut home = None;
        let mut bell = None;
        // A visible foot can be one block farther than the claimed head.
        let radius = if pending.is_some() { 9 } else { 8 };
        let lo = ChunkPos::at(x.saturating_sub(radius), z.saturating_sub(radius));
        let hi = ChunkPos::at(x.saturating_add(radius), z.saturating_add(radius));
        for cx in lo.x..=hi.x {
            for cz in lo.z..=hi.z {
                let pos = ChunkPos { x: cx, z: cz };
                for dy in [0, -1, 1] {
                    let sites = slices
                        .entry((pos, y + dy))
                        .or_insert_with(|| meeting_sites(w, pos, y + dy, pending));
                    for &(p, is_bell) in sites.iter() {
                        let d = x.abs_diff(p[0]).pow(2) + z.abs_diff(p[2]).pow(2);
                        if d > 64 || (!is_bell && beds.contains(&p)) {
                            continue;
                        }
                        let key = (d, dy.abs(), p);
                        let target = if is_bell { &mut bell } else { &mut home };
                        if target.is_none_or(|old| key < old) {
                            *target = Some(key);
                        }
                    }
                }
            }
        }
        if let Some((_, _, p)) = home {
            beds.insert(p);
            sites.insert(p);
        }
        if let Some((_, _, p)) = bell {
            sites.insert(p);
        }
    }
    sites
}

// The top non-air block, including a roof, determines the site. Restrict
// the light solve to a fully loaded ring even on a cold cache.
fn surface(w: &mut World, sites: &BTreeSet<Cell>, x: i32, z: i32) -> Option<Point> {
    let pos = ChunkPos::at(x, z);
    let col = w.loaded(pos)?;
    let top = col.min_y() + col.occupied_height() as i32;
    let floor = (col.min_y()..top).rev().find(|&y| {
        col.get_signed(x.rem_euclid(16) as usize, y, z.rem_euclid(16) as usize)
            .effective()
            != Block::Air
    })?;
    let y = floor + 1;
    if y + 1 >= w.max_y()
        || !in_village(sites, [x, y, z])
        || !terrain::spawn_floor(w.loaded_block([x, floor, z])?)
    {
        return None;
    }
    for x in pos.x - 1..=pos.x + 1 {
        for z in pos.z - 1..=pos.z + 1 {
            w.loaded(ChunkPos { x, z })?;
        }
    }
    (w.light_at([x, y, z], 0) == 0).then_some([x as f32 + 0.5, y as f32, z as f32 + 0.5])
}

fn find_site(
    w: &mut World,
    sites: &BTreeSet<Cell>,
    [x, z]: [i32; 2],
    sky: u8,
    seed: u64,
) -> Option<Point> {
    (0..10).find_map(|n| {
        let draw = mix(seed ^ n);
        // Surface sky is unobstructed. Test raw sky against 0..31, then
        // the effective night light against a separate 0..7 roll.
        if (draw >> 8) & 31 < 15 || (draw >> 13) & 7 < u64::from(sky) {
            return None;
        }
        let x = x.checked_add((draw & 15) as i32 - 8)?;
        let z = z.checked_add(((draw >> 4) & 15) as i32 - 8)?;
        surface(w, sites, x, z)
    })
}

fn choose_camp(
    w: &mut World,
    sites: &BTreeSet<Cell>,
    [x, _, z]: Cell,
    sky: u8,
    seed: u64,
) -> Option<[i32; 2]> {
    (0..10).find_map(|n| {
        let draw = mix(seed ^ n);
        let angle = (draw >> 40) as f64 * (std::f64::consts::TAU / 16_777_216.);
        let camp = [
            x.checked_add((32. * angle.cos()).floor() as i32)?,
            z.checked_add((32. * angle.sin()).floor() as i32)?,
        ];
        find_site(w, sites, camp, sky, draw).map(|_| camp)
    })
}

// The first four increments of outdoor light at dawn. Once sky reaches 8,
// even the highest darkness roll fails on an exposed surface.
fn surface_light(time: u64, weather: crate::environment::Weather) -> u8 {
    use crate::environment::Weather::*;
    let dawn = match weather {
        Clear => [22_331, 22_494, 22_658, 22_822],
        Rain => [22_331, 22_569, 22_807, 23_046],
        Thunder => [22_331, 22_677, 23_024, 23_371],
    };
    4 + dawn.partition_point(|&t| t <= time) as u8
}

fn night_roll(seed: u64, day: u64) -> u64 {
    mix(seed ^ day.rotate_left(17) ^ 0x51e9_ea11)
}

impl Life {
    // One decision per dimension, never one per player. Retain the spent
    // roll too, so a paused midnight or reload cannot start a second wave.
    pub(in crate::life::wildlife) fn siege_step(&mut self, w: &mut World, players: &[Observer]) {
        let time = self.world_time();
        let day = time / DAY;
        let tick = time % DAY;
        if tick < MIDNIGHT || !w.generator().is_overworld() {
            self.horde.siege = None;
            return;
        }
        if self.horde.siege.as_ref().is_some_and(|s| s.day != day) {
            self.horde.siege = None;
        }
        if self.horde.siege.is_none() {
            if tick != MIDNIGHT || !night_roll(w.seed(), day).is_multiple_of(10) {
                return;
            }
            self.horde.siege = Some(Siege {
                day,
                camp: None,
                remaining: 20,
                wait: 0,
            });
        }
        let wave = self.horde.siege.as_mut().unwrap();
        if !self.rules.allows_monsters() {
            wave.remaining = 0;
        }
        if wave.remaining == 0 {
            return;
        }
        if wave.wait > 0 {
            wave.wait -= 1;
            return;
        }
        let sky = surface_light(tick, self.environment.weather);
        if wave.camp.is_none() && (sky > 7 || !players.iter().any(|p| p.active)) {
            return;
        }
        let sites = claims(self, w);
        let roll = night_roll(w.seed(), day);
        let wave = self.horde.siege.as_mut().unwrap();
        if wave.camp.is_none() {
            let Some((_, origin)) = players
                .iter()
                .filter(|p| p.active)
                .map(|p| (p.owner, cell(p.pushed_body(w).feet)))
                .filter(|&(_, [x, y, z])| {
                    in_village(&sites, [x, y, z])
                        && w.loaded_block([x, y, z]).is_some()
                        && w.habitat(x, y, z) != Habitat::MushroomFields
                })
                .min()
            else {
                return;
            };
            wave.camp = choose_camp(w, &sites, origin, sky, roll);
        }
        let Some(camp) = wave.camp else {
            // An eligible player uses up the search even if all ten camps fail.
            wave.remaining = 0;
            return;
        };
        let draw = mix(roll ^ u64::from(wave.remaining).rotate_left(37));
        wave.remaining -= 1;
        wave.wait = 2;
        // Every opportunity counts, even if the site became blocked. Event
        // arrivals bypass the natural quota, but the world must have room.
        if self.may_spawn(Creature::Zombie)
            && let Some(pos) = find_site(w, &sites, camp, sky, draw)
        {
            self.admit_natural(w, pos, Creature::Zombie, draw);
            self.try_chicken_jockey(w, draw);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::super::tests::arena;
    use super::*;
    use Creature::{Villager, Zombie};

    const HERE: Point = [0.5, 116., 0.5];

    fn village() -> (Life, World) {
        let mut w = arena();
        let mut l = Life {
            time: 1234,
            ..Default::default()
        };
        l.set_world_time(18_000);
        l.rules.spawn_animals = false;
        for x in [-24, 0, 24] {
            for z in [-24, 0, 24] {
                w.set(x + 1, 116, z, Block::Bed);
                l.spawn_creature(center([x, 116, z]), Villager);
            }
        }
        (l, w)
    }

    fn zombies(l: &Life) -> usize {
        l.entities
            .iter()
            .filter(|e| matches!(e.body, Body::Creature(Zombie) | Body::Young(Zombie)))
            .count()
    }

    #[test]
    fn saved_sieges_enforce_paid_slots_and_delay_bounds() {
        let (mut life, mut w) = village();
        life.siege_step(&mut w, &[Observer::at(HERE)]);
        let wave = life.horde.siege.as_ref().unwrap();
        assert_eq!((wave.remaining, wave.wait), (19, 2));
        let camp = wave.camp;
        assert!(camp.is_some());
        for (site, remaining, wait, valid) in [
            (camp, 24, 2, false),
            (camp, 20, 0, false),
            (camp, 19, 3, false),
            (camp, 0, 255, false),
            (camp, 19, 2, true),
            (camp, 1, 0, true),
            (camp, 0, 2, true),
            (None, 21, 0, false),
            (None, 19, 0, false),
            (None, 20, 1, false),
            (None, 20, 0, true),
            (None, 0, 0, true),
        ] {
            let wave = life.horde.siege.as_mut().unwrap();
            wave.camp = site;
            wave.remaining = remaining;
            wave.wait = wait;
            let save = serde_json::to_vec(&life).unwrap();
            assert_eq!(
                serde_json::from_slice::<Life>(&save).is_ok(),
                valid,
                "camp={site:?}, remaining={remaining}, wait={wait}"
            );
        }
    }

    #[test]
    fn a_midnight_siege_brings_zombies_into_an_occupied_village() {
        let (mut l, mut w) = village();
        let before = w.loaded_count();
        for _ in 0..4 {
            l.wildlife_step(&mut w, &[Observer::at(HERE)]);
            l.time += 1;
        }
        assert_eq!(zombies(&l), 2);
        assert_eq!(w.loaded_count(), before);
    }

    #[test]
    fn one_roll_halfway_through_the_night_and_twenty_spaced_attempts() {
        use super::super::tests::reload;
        let (mut l, mut w) = village();
        let player = Observer::at(HERE);
        let baseline = w.loaded_count();
        let mut trials = Life::default();
        let mut selected = 0;
        for day in 0..2048 {
            trials.set_world_time(day * DAY + MIDNIGHT);
            trials.siege_step(&mut w, &[]);
            selected += usize::from(trials.horde.siege.is_some());
        }
        assert_eq!(selected, 212);
        l.set_world_time(MIDNIGHT - 1);
        l.siege_step(&mut w, &[player]);
        assert!(l.horde.siege.is_none());
        l.time += 1;
        let mut times = Vec::new();
        for t in 0..=63 {
            if t == 10 {
                l = reload(&l);
            }
            let before = zombies(&l);
            // Players leaving after setup do not move the camp.
            l.siege_step(
                &mut w,
                if t == 0 {
                    std::slice::from_ref(&player)
                } else {
                    &[]
                },
            );
            if zombies(&l) != before {
                assert_eq!(zombies(&l), before + 1);
                times.push(t);
            }
            let wave = l.horde.siege.as_ref().unwrap();
            assert_eq!(wave.camp, Some([-18, -28]));
            assert_eq!(wave.remaining, 19u8.saturating_sub(t / 3));
            l.time += 1;
        }
        assert_eq!(
            times,
            (0u8..60)
                .step_by(3)
                .filter(|&t| t != 45)
                .collect::<Vec<_>>()
        );
        assert_eq!(l.wild_since.len(), 19);
        assert_eq!(l.horde.members.len(), 19);
        for e in &l.entities[9..] {
            assert!((e.at[0] + 18.).abs() < 8. && (e.at[2] + 28.).abs() < 8.);
            assert_eq!(e.at[1], 124.);
        }
        assert_eq!(w.loaded_count(), baseline);
    }

    #[test]
    fn eligible_arrival_can_start_late_and_disabling_spawns_ends_the_wave() {
        use super::super::tests::reload;
        let (base, mut w) = village();
        let mut player = Observer::at(HERE);
        player.active = false;
        player.vulnerable = false;
        for difficulty in [
            Difficulty::Easy,
            Difficulty::Normal,
            Difficulty::Hard,
            Difficulty::Peaceful,
        ] {
            let mut l = base.clone();
            l.rules.difficulty = difficulty;
            for _ in 0..9 {
                l.siege_step(&mut w, &[player, Observer::at([48., 116., 48.])]);
                l.time += 1;
            }
            assert_eq!(zombies(&l), 0);
            l = reload(&l);
            let mut creative = player;
            creative.active = true;
            for t in 0..65 {
                l.rules.spawn_monsters = t != 7;
                l.siege_step(&mut w, &[creative]);
                let expected = if difficulty == Difficulty::Peaceful {
                    0
                } else {
                    (t / 3 + 1).min(3)
                };
                assert_eq!(zombies(&l), expected);
                l.time += 1;
            }
        }
        for time in [MIDNIGHT + 1, DAY * 2 + MIDNIGHT] {
            let mut l = base.clone();
            l.set_world_time(time);
            l.siege_step(&mut w, &[Observer::at(HERE)]);
            assert!(l.horde.siege.is_none());
        }
        for generator in [Generator::Nether, Generator::End] {
            let mut other = World::with_generator(710, generator);
            let mut l = base.clone();
            l.siege_step(&mut other, &[Observer::at(HERE)]);
            assert!(l.horde.siege.is_none());
            assert_eq!(other.loaded_count(), 0);
        }
    }

    #[test]
    fn an_empty_or_unloaded_home_is_not_a_village() {
        let mut l = Life::default();
        let mut w = arena();
        w.set(0, 116, 0, Block::Bed);
        assert!(claims(&l, &w).is_empty());
        l.spawn_creature([1.5, 116., 1.5], Villager);
        let sites = claims(&l, &w);
        for p in [[-16, 96, -16], [31, 143, 31]] {
            assert!(in_village(&sites, p));
        }
        for p in [[-17, 116, 0], [0, 116, 32], [0, 95, 0], [0, 144, 0]] {
            assert!(!in_village(&sites, p));
        }
        w.set(0, 116, 0, Block::Air);
        assert!(claims(&l, &w).is_empty());
        w.set(0, 116, 0, Block::Bell);
        assert_eq!(claims(&l, &w), sites);
        l.entities[0].health = 0;
        assert!(claims(&l, &w).is_empty());
        l.entities[0].health = 20;
        w.unload(ChunkPos { x: 0, z: 0 });
        assert!(claims(&l, &w).is_empty());
        assert_eq!(w.loaded_count(), 63);
    }

    #[test]
    fn failed_search_consumes_the_night_without_generating_missing_light_neighbors() {
        let (mut l, mut w) = village();
        let p = Observer::at(HERE);
        let pos = ChunkPos { x: 0, z: 0 };
        let mut edge = World::new(710);
        edge.install(pos, w.loaded(pos).unwrap().clone());
        for _ in 0..65 {
            l.siege_step(&mut edge, &[p]);
        }
        assert_eq!(edge.loaded_count(), 1);
        assert_eq!(zombies(&l), 0);
        assert_eq!(l.horde.siege.as_ref().unwrap().remaining, 0);
        l.siege_step(&mut w, &[p]);
        assert_eq!(zombies(&l), 0);
        let sites = claims(&l, &w);
        assert_eq!(surface(&mut edge, &sites, 0, 0), None);
        assert_eq!(edge.loaded_count(), 1);
        w.set(0, 124, 0, Block::Glass);
        assert_eq!(surface(&mut w, &sites, 0, 0), None);
        w.set(0, 124, 0, Block::Air);
        w.set(1, 124, 0, Block::Torch);
        assert_eq!(surface(&mut w, &sites, 0, 0), None);
        w.set(1, 124, 0, Block::Air);
        assert_eq!(surface(&mut w, &sites, 0, 0), Some([0.5, 124., 0.5]));
    }

    #[test]
    fn shared_midnight_uses_one_origin_across_observer_order_and_reload() {
        use super::super::tests::{player, reload};
        let run = |reverse: bool| {
            let (mut l, mut w) = village();
            l.set_world_time(MIDNIGHT - 1);
            let (a, p) = player();
            let (mut b, mut q) = player();
            b.owner = 32;
            q.feet[0] += 13.;
            let mut peers = [(&a, &p), (&b, &q)];
            if reverse {
                peers.reverse();
            }
            let mut arrivals = Vec::new();
            for t in 0..=3 {
                if t == 2 && reverse {
                    l = reload(&l);
                }
                l.tick_players(&mut w, peers);
                arrivals.push(zombies(&l));
            }
            assert_eq!(arrivals, [1, 1, 1, 2]);
            assert_eq!(l.horde.siege.as_ref().unwrap().camp, Some([-18, -28]));
            serde_json::to_value(&l.horde).unwrap()
        };
        assert_eq!(run(false), run(true));
    }

    #[test]
    fn a_claimed_workstation_counts_only_while_matching_its_residents_job() {
        let mut l = Life::default();
        let mut w = arena();
        l.time = 7;
        l.spawn_creature(HERE, Villager);
        w.set(1, 116, 0, Block::Composter);
        assert!(claims(&l, &w).is_empty());
        l.wildlife_step(&mut w, &[Observer::at(HERE)]);
        assert!(in_village(&claims(&l, &w), cell(HERE)));
        w.set(1, 116, 0, Block::Air);
        assert!(claims(&l, &w).is_empty());
    }

    #[test]
    fn event_admission_respects_the_world_limit_but_skips_the_natural_quota() {
        let (mut l, mut w) = village();
        let p = Observer::at(HERE);
        while l.entities.len() < 256 {
            l.spawn_creature(HERE, Zombie);
        }
        l.siege_step(&mut w, &[p]);
        assert_eq!(l.entities.len(), 256);
        assert_eq!(l.horde.siege.as_ref().unwrap().remaining, 19);
        l.entities.pop();
        for _ in 0..3 {
            l.siege_step(&mut w, &[p]);
        }
        assert_eq!(l.entities.len(), 256);
        let mut old = serde_json::to_value(&l.horde).unwrap();
        old.as_object_mut().unwrap().remove("siege");
        let prior: Horde = serde_json::from_value(old).unwrap();
        assert!(prior.siege.is_none());
        assert_eq!(prior.members.len(), 1);
    }

    #[test]
    fn only_darker_weather_can_extend_the_outdoor_spawn_window() {
        use crate::environment::Weather::*;
        for (weather, limit) in [(Clear, 22822), (Rain, 23046), (Thunder, 23371)] {
            assert_eq!(surface_light(MIDNIGHT, weather), 4);
            assert_eq!(surface_light(limit - 1, weather), 7);
            assert_eq!(surface_light(limit, weather), 8);
        }
    }

    #[test]
    fn mushroom_fields_veto_an_otherwise_eligible_player() {
        let mut w = World::new(710);
        let (x, z) = (-5504, -2240);
        w.install(
            ChunkPos::at(x, z),
            rustcraft_voxel::Column::empty_for(w.generator()),
        );
        w.set(x, 115, z, Block::Stone);
        w.set(x, 116, z, Block::Bell);
        assert_eq!(w.habitat(x, 116, z), Habitat::MushroomFields);
        let mut l = Life::default();
        l.spawn_creature(center([x + 1, 116, z]), Villager);
        l.set_world_time(MIDNIGHT);
        let point = [x, 116, z];
        assert!(in_village(&claims(&l, &w), point));
        l.siege_step(&mut w, &[Observer::at(center(point))]);
        assert_eq!(l.horde.siege.as_ref().unwrap().remaining, 20);
        assert_eq!(w.loaded_count(), 1);
    }

    #[test]
    fn unloading_the_camp_spends_a_slot_even_while_the_clock_is_frozen() {
        use super::super::tests::reload;
        let (mut l, mut w) = village();
        let p = Observer::at(HERE);
        let mut unloaded = World::new(710);
        l.siege_step(&mut w, &[p]);
        for _ in 0..3 {
            l.siege_step(&mut unloaded, &[p]);
        }
        assert_eq!(unloaded.loaded_count(), 0);
        assert_eq!(zombies(&l), 1);
        assert_eq!(l.horde.siege.as_ref().unwrap().remaining, 18);
        l = reload(&l);
        for _ in 0..60 {
            l.siege_step(&mut w, &[p]);
        }
        assert_eq!(zombies(&l), 18);
        assert_eq!(l.horde.siege.as_ref().unwrap().remaining, 0);
        l = reload(&l);
        l.siege_step(&mut w, &[p]);
        assert_eq!(zombies(&l), 18);
        l.set_world_time(DAY);
        l.siege_step(&mut w, &[p]);
        assert!(l.horde.siege.is_none());
    }
}
