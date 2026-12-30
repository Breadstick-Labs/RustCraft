//! A fixed amount of work per population turn. Generation uses a stream
//! keyed by column. Periodic attempts use separate streams per category.
use super::*;

const MAX_COLUMNS: usize = 65_536;
const OBSERVERS_PER_TURN: usize = 4;

pub(super) fn support(w: &World, x: i32, z: i32, lo: i32, hi: i32, trees: bool) -> Option<Cell> {
    for y in ((w.min_y() + 1).max(lo)..=hi.min(w.max_y() - 2)).rev() {
        let floor = w.loaded_block([x, y - 1, z])?;
        if floor.is_fluid() {
            break;
        }
        let wood = matches!(floor.launch_id(), 17 | 18);
        if (trees && wood) || (floor.is_solid() && !wood) {
            return Some([x, y, z]);
        }
    }
    None
}

// The terrain sampler reports the seabed. A frozen surface can be
// well outside the short floor search, even in a fully loaded column.
fn surface_height(w: &World, x: i32, z: i32) -> i32 {
    const SEA_LEVEL: i32 = 62;
    let h = w.surface(x, z).height;
    if h < SEA_LEVEL
        && w.generator().is_overworld()
        && w.loaded_block([x, SEA_LEVEL, z]) == Some(Block::Ice)
    {
        SEA_LEVEL
    } else {
        h
    }
}

fn surface(w: &World, x: i32, z: i32) -> Option<Cell> {
    let h = surface_height(w, x, z);
    support(w, x, z, h - 4, h + 9, false)
}

// Only tree-dwelling species consult the crown, after a single species
// draw. Never carry a cave or underwater attempt up to a treetop.
pub(super) fn crown(w: &World, [x, y, z]: Cell, kind: Creature) -> Option<Cell> {
    if !matches!(kind, Creature::Parrot | Creature::Ocelot)
        || w.loaded_block([x, y - 1, z]) != Some(Block::Grass)
        || y < w.surface(x, z).height - 4
    {
        return None;
    }
    let col = w.loaded(ChunkPos::at(x, z))?;
    let high = col.min_y() + col.occupied_height() as i32;
    let perch = support(w, x, z, y + 1, high, true)?;
    let top = w.loaded_block([x, perch[1] - 1, z])?.launch_id();
    (top == 18 || kind == Creature::Parrot && top == 17).then_some(perch)
}

// Twelve horizontal attempts serve the whole area. Pick one supported
// height per land attempt, giving covered floors the same chance as roofs.
// Check light, distance, habitat and body clearance only on that draw.
pub(super) fn monster_floor(w: &World, x: i32, z: i32, roll: u64) -> Option<Cell> {
    let column = w.loaded(ChunkPos::at(x, z))?;
    let at = |y| {
        column
            .get_signed(x.rem_euclid(16) as usize, y, z.rem_euclid(16) as usize)
            .effective()
    };
    let top = (column.min_y() + column.occupied_height() as i32).min(w.max_y() - 2);
    let mut above = at(top);
    let mut chosen = None;
    let mut count = 0;
    for y in (w.min_y()..top).rev() {
        let floor = at(y);
        if floor.is_solid() && terrain::open_for_spawn(above) && terrain::spawn_floor(floor) {
            count += 1;
            // Reservoir sampling uses constant space even in a tall build.
            if count == 1 || mix(roll.wrapping_add(count)).is_multiple_of(count) {
                chosen = Some([x, y + 1, z]);
            }
        }
        above = floor;
    }
    chosen
}

fn floor_near(w: &World, x: i32, z: i32, level: i32) -> Option<Cell> {
    for i in 0..=24 {
        for y in [level - i, level + i] {
            if y > w.min_y()
                && y < w.max_y() - 1
                && w.loaded_block([x, y, z]) == Some(Block::Air)
                && w.loaded_block([x, y - 1, z]).is_some_and(|b| b.is_solid())
            {
                return Some([x, y, z]);
            }
        }
    }
    None
}

fn water(w: &World, x: i32, z: i32, level: i32, draw: u64) -> Option<Cell> {
    let bottom = if level < 50 {
        (level - 7).max(w.min_y() + 1)
    } else {
        50
    };
    (0..14)
        .map(|i| [x, bottom + (i + (draw % 14) as i32) % 14, z])
        .find(|&p| w.loaded_block(p).is_some_and(terrain::breathable_water))
}

// Vary the depth on deep-water turns as well. Surface schools retain
// their own admission band, while nautiluses can use the shelf below.
fn shelf(w: &World, x: i32, z: i32, level: i32, draw: u64) -> Option<Cell> {
    if level >= 50 && draw & (1 << 27) != 0 {
        let y = 38 + ((draw >> 30) % 21) as i32;
        if w.loaded_block([x, y, z])
            .is_some_and(terrain::breathable_water)
        {
            return Some([x, y, z]);
        }
    }
    water(w, x, z, level, draw >> 16)
}

fn lava_shore(w: &World, x: i32, z: i32, level: i32) -> Option<Cell> {
    (0..=48).flat_map(|d| [level - d, level + d]).find_map(|y| {
        (y > w.min_y()
            && y < w.max_y() - 1
            && matches!(
                w.loaded_block([x, y - 1, z]),
                Some(b) if b.is_lava()
            )
            && w.loaded_block([x, y, z]) == Some(Block::Air))
        .then_some([x, y, z])
    })
}

impl Life {
    // This is an existing settlement resident, with its own local limit,
    // independent of the livestock and hostile pools.
    pub(in crate::life::wildlife) fn village_resident(&mut self, w: &mut World, p: Cell) -> bool {
        let [x, y, z] = p;
        let kind = Creature::Villager;
        if self.rules.spawn_animals
            && w.loaded_block([x, y - 1, z]) == Some(Block::Gravel)
            && (-6..=6).any(|dx| {
                (0..4).any(|dy| {
                    w.loaded_block([x + dx, y + dy, z])
                        .is_some_and(|b| matches!(b.launch_id(), 5 | 102))
                })
            })
            && self.local_count(center(p), kind, 32.) < 3
            && let Some(pos) = self.spawn_position(w, p, kind)
        {
            self.spawn_creature(pos, kind);
            villagers::arrival(w, self.entities.last_mut().unwrap(), true);
            true
        } else {
            false
        }
    }

    fn populate_columns(&mut self, w: &mut World, area: &Area, feet: Point) {
        if self.night() || self.populated.len() >= MAX_COLUMNS {
            return;
        }
        let [px, _, pz] = cell(feet);
        let origin = ChunkPos::at(px, pz);
        for dx in -4..=4 {
            for dz in -4..=4 {
                let key = [origin.x + dx, origin.z + dz];
                if self.populated.contains(&key) {
                    continue;
                }
                let [x, z] = key.map(|n| n * 16 + 8);
                if !population::ready(w, x, z) {
                    continue;
                }
                let y = surface_height(w, x, z) + 1;
                if !area.allows(center([x, y, z]), Category::Animal) {
                    continue;
                }
                // Nearer or unlit/unloaded columns remain available on a
                // later visit. Never displace existing keys on overflow.
                if self.populated.len() >= MAX_COLUMNS {
                    return;
                }
                self.populated.insert(key);
                let roll =
                    mix(w.seed() ^ (key[0] as u64).rotate_left(32) ^ u64::from(key[1] as u32));
                if roll % 100 >= habitat::generation_chance(w.habitat(x, y, z)) {
                    continue;
                }
                let mut draw = roll;
                for _ in 0..4 {
                    draw = mix(draw.wrapping_add(1));
                    let sx = x - 8 + (draw % 16) as i32;
                    let sz = z - 8 + ((draw >> 8) % 16) as i32;
                    if let Some(site) = surface(w, sx, sz)
                        && area.allows(center(site), Category::Animal)
                        && let Some(pack) = Pack::choose(w, site, Category::Animal, mix(roll))
                        // Each new column gets its own initial animal draw.
                        // The periodic cap only controls later replenishment.
                        && pack.place_members(self, w, area)
                    {
                        break;
                    }
                }
            }
        }
    }

    fn attempt(
        &mut self,
        w: &mut World,
        area: &Area,
        feet: Point,
        category: Category,
        mut draw: u64,
    ) {
        let [px, y, pz] = cell(feet);
        let chunks = (category == Category::Monster).then(|| population::monster_chunks(w, feet));
        if chunks.as_ref().is_some_and(Vec::is_empty) {
            return;
        }
        for _ in 0..12 {
            draw = mix(draw.wrapping_add(1));
            let (x, z) = if let Some(chunks) = &chunks {
                let q = chunks[(draw % chunks.len() as u64) as usize];
                (
                    q.x * 16 + ((draw >> 48) & 15) as i32,
                    q.z * 16 + ((draw >> 52) & 15) as i32,
                )
            } else {
                let x = px + (draw % 97) as i32 - 48;
                let z = pz + ((draw >> 8) % 97) as i32 - 48;
                if !population::ready(w, x, z) {
                    continue;
                }
                (x, z)
            };
            let site = match category {
                Category::Monster if w.generator().is_overworld() => {
                    let land = || monster_floor(w, x, z, draw);
                    // A submerged candidate can admit Drowned. A failed
                    // land species keeps its draw instead of becoming one.
                    if draw & (1 << 28) != 0 {
                        shelf(w, x, z, y, draw).or_else(land)
                    } else {
                        land()
                    }
                }
                Category::Ambient | Category::Monster => floor_near(w, x, z, y),
                Category::Animal if w.generator().is_nether() => lava_shore(w, x, z, y),
                Category::Squid => shelf(w, x, z, y, draw),
                Category::Fish | Category::Axolotl => water(w, x, z, y, draw >> 16),
                _ => surface(w, x, z),
            };
            let Some(site) = site else {
                continue;
            };
            if !area.allows_site(site, category) {
                continue;
            }
            if category == Category::Animal
                && w.generator().is_overworld()
                && self.village_resident(w, site)
            {
                break;
            }
            if let Some(pack) = Pack::choose(w, site, category, mix(draw))
                && pack.place(self, w, area)
            {
                break;
            }
        }
    }

    pub(in crate::life) fn spawn_near(&mut self, w: &mut World, players: &[Point]) {
        if players.is_empty() || (!self.rules.spawn_animals && !self.rules.spawn_monsters) {
            return;
        }
        let overworld = w.generator().is_overworld();
        let turn = self.time / 20;
        let batch = players.len().min(OBSERVERS_PER_TURN);
        let index_for = |i: usize| (turn as usize * batch + i) % players.len();
        if self.rules.spawn_monsters {
            for i in 0..batch {
                let feet = players[index_for(i)];
                if overworld {
                    self.mansion_residents(w, feet, players);
                    self.ruin_residents(w, feet, players);
                    self.monument_residents(w, feet, players);
                } else if w.generator().is_nether() {
                    self.bastion_residents(w, feet, players);
                }
            }
        }
        // Sulfur caves and the Nether each have a peaceful resident in
        // their monster table. The End table contains only Endermen.
        let monster_turn =
            self.rules.allows_monsters() || !w.generator().is_end() && self.rules.spawn_monsters;
        if !self.rules.spawn_animals && !monster_turn {
            return;
        }
        if overworld && self.rules.spawn_animals && self.time.is_multiple_of(24_000) {
            self.try_caravan(w, players);
        }
        if overworld
            && self.rules.spawn_animals
            && (self.time == 1 || self.time.is_multiple_of(1200))
        {
            self.stray_cat(w, players);
        }
        let cadence = if overworld { 160 } else { 120 };
        // Separate schedule and proximity rules for activated cages.
        if !w.generator().is_end() && (self.time == 1 || self.time.is_multiple_of(cadence)) {
            let n = self.time / cadence;
            let feet = players[n as usize % players.len()];
            let [x, y, z] = cell(feet);
            if (n / players.len() as u64).is_multiple_of(3)
                && (!overworld || y <= 48 || y < w.surface(x, z).height - 5)
            {
                self.spawn_from_cage(w, feet, cages::site_draw(w, n));
            }
        }
        let area = Area::new(w, players);
        for i in 0..batch {
            let index = index_for(i);
            let feet = players[index];
            let draw = mix(w
                .seed()
                .wrapping_add(turn.wrapping_mul(6364136223846793005))
                ^ index as u64);
            if overworld {
                self.hut_residents(w, feet, players);
            }
            if self.rules.spawn_animals && overworld {
                self.village_camels(w, feet, players);
                self.captive_residents(w, feet, players);
                self.populate_columns(w, &area, feet);
                self.underground_school(w, players, feet, draw);
                self.attempt(w, &area, feet, Category::Squid, mix(draw ^ 7));
                self.attempt(w, &area, feet, Category::Fish, mix(draw ^ 11));
                let [x, y, z] = cell(feet);
                let underground = y < w.surface(x, z).height;
                if underground || bat::sheltered(w, [x, y, z]) {
                    self.attempt(w, &area, feet, Category::Ambient, mix(draw ^ 29));
                }
                if underground {
                    self.attempt(w, &area, feet, Category::Axolotl, mix(draw ^ 31));
                }
            }
            // Rotate passive turns independently to avoid synchronizing
            // the 400-tick interval with the size of the party.
            if self.rules.spawn_animals && !w.generator().is_end() && self.time.is_multiple_of(400)
            {
                let pasture = players[(self.time as usize / 400 * batch + i) % players.len()];
                self.attempt(w, &area, pasture, Category::Animal, mix(draw ^ 17));
            }
            if monster_turn {
                self.attempt(w, &area, feet, Category::Monster, mix(draw ^ 23));
            }
        }
    }
}

#[cfg(test)]
mod columns {
    use super::*;
    use rustcraft_voxel::Generator;

    #[test]
    fn natural_parrots_find_the_crown_without_moving_ground_animals_up_the_tree() {
        let mut w = World::with_generator(64, Generator::Watersheds);
        let (x, z) = (1361, 2550);
        let c = ChunkPos::at(x, z);
        for i in -1..=1 {
            for j in -1..=1 {
                w.column(ChunkPos {
                    x: c.x + i,
                    z: c.z + j,
                });
            }
        }
        let n = w.loaded_count();
        let soil = surface(&w, x, z).unwrap();
        assert_eq!(soil, [x, 68, z]);
        assert_eq!(w.loaded_block([x, 80, z]), Some(Block::JungleLeaves));
        let players = [center([1400, 68, 2504])];
        let area = Area::new(&w, &players);
        let mut life = Life::default();
        life.populate_columns(&mut w, &area, players[0]);
        assert_eq!(life.entities.len(), 1);
        let e = &life.entities[0];
        assert!(matches!(e.body, Body::Creature(Creature::Parrot)));
        assert_eq!(cell(e.at), [x, 81, z]);
        assert!(area.allows(e.at, Category::Animal));
        let pack = (0..100)
            .find_map(|r| {
                Pack::choose(&w, soil, Category::Animal, r)
                    .filter(|p| p.group.kind == Creature::Pig)
            })
            .unwrap();
        assert_eq!(pack.site, soil);
        assert_eq!(crown(&w, soil, Creature::Ocelot), Some([x, 81, z]));
        // Logs can host parrots but not ocelots. A non-tree roof,
        // deep floor, water or unloaded column cannot supply a perch.
        w.set(x, 80, z, Block::JungleLog);
        assert_eq!(crown(&w, soil, Creature::Parrot), Some([x, 81, z]));
        assert_eq!(crown(&w, soil, Creature::Ocelot), None);
        w.set(x, 81, z, Block::Stone);
        assert_eq!(crown(&w, soil, Creature::Parrot), None);
        w.set(x, 81, z, Block::Air);
        w.set(x, 39, z, Block::Grass);
        assert_eq!(crown(&w, [x, 40, z], Creature::Parrot), None);
        w.set(x, 67, z, Block::Water);
        assert_eq!(crown(&w, soil, Creature::Parrot), None);
        assert_eq!(crown(&w, [x + 512, 68, z], Creature::Parrot), None);
        assert_eq!(n, w.loaded_count());
    }

    #[test]
    fn cold_column_draws_a_family_on_the_sheet_above_deep_water() {
        let mut w = World::with_generator(3_905_553, Generator::Watersheds);
        let (x, z) = (1321, -1559);
        let c = ChunkPos::at(x, z);
        for i in -1..=1 {
            for j in -1..=1 {
                w.column(ChunkPos {
                    x: c.x + i,
                    z: c.z + j,
                });
            }
        }
        let count = w.loaded_count();
        assert!(w.surface(x, z).height < 54);
        assert_eq!(w.loaded_block([x, 62, z]), Some(Block::Ice));
        assert_eq!(surface(&w, x, z), Some([x, 63, z]));
        let feet = center([1352, 63, -1559]);
        let mut life = Life::default();
        let players = [feet];
        let area = Area::new(&w, &players);
        life.populate_columns(&mut w, &area, feet);
        assert_eq!(life.entities.len(), 2);
        assert!(matches!(
            life.entities[0].body,
            Body::Creature(Creature::PolarBear)
        ));
        assert!(matches!(
            life.entities[1].body,
            Body::Young(Creature::PolarBear)
        ));
        for e in &life.entities {
            assert!(area.allows(e.at, Category::Animal));
            assert_eq!(e.at[1], 63.);
        }
        life.populate_columns(&mut w, &area, feet);
        assert_eq!(life.entities.len(), 2);
        assert_eq!(count, w.loaded_count());
        w.set(x, 62, z, Block::Water);
        assert_eq!(surface(&w, x, z), None);
    }
}
