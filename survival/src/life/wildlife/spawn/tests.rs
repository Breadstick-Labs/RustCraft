use super::*;
use Creature::*;
use rustcraft_voxel::climate::Habitat;

mod cave_spiders;
mod height;
mod outpost;

impl Life {
    pub(in crate::life::wildlife) fn try_patient(
        &mut self,
        w: &mut World,
        p: Cell,
        roll: u64,
    ) -> bool {
        let Some(pack) =
            Pack::choose(w, p, Category::Monster, roll).filter(|pack| pack.group.infected)
        else {
            return false;
        };
        let q = ChunkPos::at(p[0], p[2]);
        for dx in -1..=1 {
            for dz in -1..=1 {
                w.column(ChunkPos {
                    x: q.x + dx,
                    z: q.z + dz,
                });
            }
        }
        let mut observer = center(p);
        observer[0] += 32.;
        pack.place(self, w, &Area::new(w, &[observer]))
    }
    pub(in crate::life::wildlife) fn patient_draw(roll: u64) -> Option<bool> {
        let group = habitat::select(Habitat::Forest, Category::Monster, false, roll)?;
        (group.kind == Zombie).then_some(group.infected)
    }

    // Fixtures choose a specific represented species. Use the production
    // membership, light, placement, occupancy and quota checks for the pack.
    pub(in crate::life::wildlife) fn try_group(
        &mut self,
        w: &mut World,
        p: Cell,
        kind: Creature,
        roll: u64,
    ) -> bool {
        let category = Category::of(kind).unwrap();
        let [x, _, z] = p;
        let q = ChunkPos::at(x, z);
        let Some(pack) = (roll..roll + 600)
            .find_map(|r| Pack::choose(w, p, category, r).filter(|pack| pack.group.kind == kind))
        else {
            return false;
        };
        for dx in -2..=2 {
            for dz in -2..=2 {
                w.column(ChunkPos {
                    x: q.x + dx,
                    z: q.z + dz,
                });
            }
        }
        let mut observer = center(p);
        observer[0] += 32.;
        pack.place(self, w, &Area::new(w, &[observer]))
    }

    pub(in crate::life::wildlife) fn try_member(
        &mut self,
        w: &mut World,
        p: Cell,
        kind: Creature,
        draw: u64,
    ) {
        if let Some(pos) = self.natural_position(kind, w, p, draw)
            && self.spawn_room(w, Mob::unowned(kind, pos, false))
        {
            self.admit_natural(w, pos, kind, draw);
        }
    }
}

#[test]
fn distances_use_nearest_feet_in_all_axes_and_world_spawn_center() {
    let w = World::new(64);
    let players = [[512., 40., 128.], [600., 40., 128.]];
    let area = Area::new(&w, &players);
    for (n, animal, monster) in [
        (23.99, false, false),
        (24., false, false),
        (24.01, true, true),
        (64., true, true),
        (64.01, false, true),
        (127.99, false, true),
        (128., false, true),
        (128.01, false, false),
    ] {
        for p in [[512., 40. + n, 128.], [512. - n, 40., 128.]] {
            assert_eq!(area.allows(p, Category::Animal), animal);
            assert_eq!(area.allows(p, Category::Monster), monster);
        }
    }
    assert!(!area.allows([576., 40., 128.], Category::Monster));
    let players = [[512.5, 40., 128.5]];
    let area = Area::new(&w, &players);
    assert!(area.allows_site([384, 40, 128], Category::Monster));
    // Same distance to the feet, but the opposite chunk center is too far.
    assert!(!area.allows_site([640, 40, 128], Category::Monster));
    let [x, y, z] = w.generator().spawn(w.seed()).map(|v| v as f32 + 0.5);
    let players = [[x + 60., y, z]];
    let area = Area::new(&w, &players);
    assert!(!area.allows([x + 23.99, y, z], Category::Monster));
    assert!(area.allows([x + 24., y, z], Category::Monster));
    assert!(area.allows([x + 24.01, y, z], Category::Monster));
    for dim in [Generator::Nether, Generator::End] {
        let w = World::with_generator(64, dim);
        assert!(Area::new(&w, &players).allows([x, y, z], Category::Monster));
    }
}

#[test]
fn habitat_weights_are_grouped_and_empty_tables_stay_empty() {
    use Habitat::*;
    assert_eq!(Habitat::ALL.len(), 68);
    for &region in Habitat::ALL {
        for category in [
            Category::Animal,
            Category::Fish,
            Category::Squid,
            Category::Monster,
            Category::Underground,
            Category::Axolotl,
            Category::Ambient,
        ] {
            for roll in 0..600 {
                if let Some(group) = habitat::select(region, category, false, roll) {
                    if group.kind == Ocelot {
                        assert_eq!(category, Category::Monster);
                        assert_eq!(Category::of(Ocelot), Some(Category::Animal));
                    } else {
                        assert_eq!(Category::of(group.kind), Some(category));
                    }
                    assert!(group.min >= 1 && group.max >= group.min && group.max <= 8);
                    assert!(!matches!(region, TheVoid | DeepDark));
                    if matches!(
                        region,
                        TheEnd | EndHighlands | SmallEndIslands | EndBarrens | EndMidlands
                    ) {
                        assert_eq!(group.kind, Enderman);
                    }
                }
            }
        }
    }
    for (kind, n) in [
        (Sheep, 12),
        (Pig, 10),
        (Chicken, 10),
        (Cow, 8),
        (Horse, 5),
        (Donkey, 1),
    ] {
        assert_eq!(
            (0..46)
                .filter(|&r| habitat::select(Plains, Category::Animal, false, r)
                    .unwrap()
                    .kind
                    == kind)
                .count(),
            n
        );
    }
    assert!(habitat::select(MushroomFields, Category::Monster, false, 0).is_none());
    assert_eq!(
        habitat::select(Beach, Category::Animal, false, 0)
            .unwrap()
            .kind,
        Turtle
    );
    assert!(habitat::select(SnowyBeach, Category::Animal, false, 0).is_none());
}

#[test]
fn loaded_budget_is_shared_by_nearby_players_and_excludes_remote_and_other_populations() {
    let mut w = World::new(64);
    let mut l = Life::default();
    let home = [0.5, 66., 0.5];
    let away = [512.5, 66., 0.5];
    let site = [32, 66, 0];
    let remote = [544, 66, 0];
    let q = ChunkPos::at(32, 0);
    w.column(q);
    w.column(ChunkPos::at(544, 0));
    for _ in 0..9 {
        l.spawn_creature(center(site), Pig);
    }
    for _ in 0..300 {
        l.spawn_creature(center(remote), Cow);
    }
    let nearby = [home, home];
    let area = Area::new(&w, &nearby);
    assert!(area.room(&l, &w, site, Category::Animal));
    l.spawn_creature(center(site), Cow);
    assert!(!area.room(&l, &w, site, Category::Animal));
    assert!(area.room(&l, &w, site, Category::Monster));
    assert!(area.room(&l, &w, site, Category::Squid));
    l.entities.retain(|e| e.at[0] < 500.);
    let observers = [home, away];
    let area = Area::new(&w, &observers);
    assert!(!area.room(&l, &w, site, Category::Animal));
    assert!(area.room(&l, &w, remote, Category::Animal));
    w.unload(q);
    assert!(area.room(&l, &w, site, Category::Animal));
    assert_eq!(w.loaded_count(), 1);
}

#[test]
fn natural_clocks_reset_near_players_and_persist_through_a_checkpoint() {
    let mut w = World::new(64);
    w.column(ChunkPos::at(0, 0));
    let mut l = Life {
        time: 10,
        ..Default::default()
    };
    let p = [0.5, 65., 0.5];
    l.spawn_creature(p, Spider);
    let manual = l.next_id;
    l.admit_natural(&w, p, Spider, 1);
    let natural = l.next_id;
    l.admit_natural(&w, p, Cow, 1);
    assert_eq!(l.wild_since.len(), 1);
    let mut l: Life = serde_json::from_slice(&serde_json::to_vec(&l).unwrap()).unwrap();
    let observer = |distance| Observer::at([p[0] + distance, p[1], p[2]]);
    for (tick, d, since) in [
        (11, 31.99, 11),
        (12, 32., 11),
        (13, 32.01, 11),
        (14, 127.99, 11),
        (15, 128., 11),
    ] {
        l.time = tick;
        l.retire_wildlife(&w, &[observer(d)]);
        assert_eq!(l.wild_since[&natural], since);
    }
    l.retire_wildlife(&w, &[observer(128.01), observer(31.)]);
    assert_eq!(l.wild_since[&natural], 15);
    l.retire_wildlife(&w, &[observer(128.01)]);
    assert!(l.wild_since.is_empty());
    assert_eq!(l.entities.len(), 2);
    assert_eq!(l.entities[0].id, manual);
    assert!(matches!(l.entities[1].body, Body::Creature(Cow)));
}

#[test]
fn initial_population_is_saved_once_and_does_not_force_neighbor_loads() {
    for g in [
        Generator::Trials,
        Generator::Watersheds,
        Generator::WatershedsWilderness,
    ] {
        let mut w = World::with_generator(64, g);
        let p = Player::in_world(&w).feet;
        let q = ChunkPos::at(p[0].floor() as i32, p[2].floor() as i32);
        let mut l = Life {
            time: 1,
            ..Default::default()
        };
        l.rules.spawn_monsters = false;
        w.column(q);
        l.spawn_near(&mut w, &[p]);
        assert!(l.entities.is_empty() && l.populated.is_empty());
        assert_eq!(w.loaded_count(), 1);
        for dx in -3..=3 {
            for dz in -3..=3 {
                w.column(ChunkPos {
                    x: q.x + dx,
                    z: q.z + dz,
                });
            }
        }
        let loaded = w.loaded_count();
        l.rules.spawn_animals = false;
        l.spawn_near(&mut w, &[p]);
        assert!(l.populated.is_empty());
        l.rules.spawn_animals = true;
        l.spawn_near(&mut w, &[p]);
        assert!(!l.populated.is_empty());
        let observers = [p];
        let area = Area::new(&w, &observers);
        assert!(
            l.entities
                .iter()
                .all(|e| area.allows(e.at, Category::Animal))
        );
        assert_eq!(w.loaded_count(), loaded);
        let mut copy: Life = serde_json::from_slice(&serde_json::to_vec(&l).unwrap()).unwrap();
        assert_eq!(copy.populated, l.populated);
        let animals = |l: &Life| {
            l.entities
                .iter()
                .filter(|e| match e.body {
                    Body::Creature(k) | Body::Young(k) => Category::of(k) == Some(Category::Animal),
                    _ => false,
                })
                .count()
        };
        copy.time = 20;
        copy.spawn_near(&mut w, &[p]);
        assert_eq!(copy.populated, l.populated);
        assert_eq!(animals(&copy), animals(&l));
    }
}

#[test]
fn occupied_boats_and_leads_suspend_the_cap_and_distance_clock_until_released() {
    use crate::life::leads::Link;
    use rustcraft_voxel::vehicles::VehicleKind;
    let site = [0, 174, 0];
    let at = center(site);
    let near = [at];
    let far = [Observer::at([160.5, 174., 0.5])];
    for kind in [Skeleton, Zombie] {
        let mut w = World::new(26);
        w.set(0, 174, 0, Block::Water);
        let mut l = Life::default();
        let boat = l
            .fleet
            .launch(&mut w, VehicleKind::Boat, site, [0., 0., 1.])
            .unwrap();
        l.spawn_creature(at, kind);
        let id = l.next_id;
        l.wild_since.insert(id, 1);
        l.time = 2500;
        l.ride_passengers(&mut w, &near);
        assert!(l.vehicle_passenger(id));
        l.retire_wildlife(&w, &far);
        assert_eq!(l.wild_since[&id], 2500);
        let area = Area::new(&w, &near);
        for _ in 1..Category::Monster.cap() {
            l.spawn_creature(at, kind);
        }
        assert!(area.room(&l, &w, site, Category::Monster));
        let ticket = l.passengers[&id];
        l.fleet.dismount(ticket);
        l.sync_passengers();
        assert!(l.fleet.views().any(|v| v.id == boat));
        assert!(!area.room(&l, &w, site, Category::Monster));
        l.retire_wildlife(&w, &far);
        assert!(!l.entities.iter().any(|e| e.id == id));
    }
    for kind in [Squid, GlowSquid] {
        let mut l = Life::default();
        let mut w = World::new(26);
        w.set(0, 174, 0, Block::Water);
        if kind == GlowSquid {
            l.glow_arrival(at, Body::Creature(kind), 10, true);
        } else {
            l.spawn_creature(at, kind);
        }
        let id = l.next_id;
        l.wild_since.insert(id, 1);
        l.leads.push(Link::escort(id, 81, at));
        l.time = 2500;
        l.retire_wildlife(&w, &far);
        l.retire_glow_squids(&far);
        assert_eq!(l.wild_since[&id], 2500);
        l.leads.clear();
        l.retire_wildlife(&w, &far);
        l.retire_glow_squids(&far);
        assert!(l.entities.is_empty());
    }
}

#[test]
fn water_and_ordinary_ranges_have_distinct_edges_and_share_the_idle_grace_period() {
    let mut l = Life::default();
    l.spawn_creature([0., 64., 0.], Squid);
    let e = &l.entities[0];
    let mut since = 0;
    let observer = |d| [Observer::at([d, 64., 0.])];
    for radius in [64., 128.] {
        assert!(!distant(e, &observer(radius - 0.01), 1, &mut since, radius));
        assert!(!distant(e, &observer(radius), 1, &mut since, radius));
        assert!(distant(e, &observer(radius + 0.01), 1, &mut since, radius));
    }
    let tick = (601..100_000)
        .find(|&t: &u64| mix(e.id ^ t.rotate_left(23)).is_multiple_of(800))
        .unwrap();
    for age in [599, 600, 601] {
        since = tick - age;
        assert_eq!(
            distant(e, &observer(32.01), tick, &mut since, 64.),
            age > 600
        );
        assert!(!distant(e, &observer(32.), tick, &mut since, 64.));
    }
}

#[test]
fn each_new_member_respects_every_observer_before_the_first_movement_step() {
    for seed in [64, 3_905_553] {
        let mut w = World::with_generator(seed, Generator::Trials);
        let p = Player::at_spawn(&mut w).feet;
        let q = ChunkPos::at(p[0].floor() as i32, p[2].floor() as i32);
        for dx in -4..=4 {
            for dz in -4..=4 {
                w.column(ChunkPos {
                    x: q.x + dx,
                    z: q.z + dz,
                });
            }
        }
        let loaded = w.loaded_count();
        let players = [p, [p[0] + 12., p[1], p[2] + 10.]];
        let area = Area::new(&w, &players);
        let mut l = Life::default();
        for tick in [1, 20, 40, 60, 80, 100, 120, 140, 160, 180, 200] {
            l.time = tick;
            if tick == 20 {
                l.set_world_time(15000);
            }
            let before = l.entities.len();
            l.spawn_near(&mut w, &players);
            for e in &l.entities[before..] {
                let nearest = players
                    .iter()
                    .map(|&p| dist(p, e.at).sqrt())
                    .fold(f32::INFINITY, f32::min);
                println!(
                    "seed={seed} tick={tick} id={} body={:?} feet={:?} nearest={nearest} loaded={loaded}",
                    e.id, e.body, e.at
                );
                let category = match e.body {
                    Body::Creature(k) | Body::Young(k) if k.monster() => Category::Monster,
                    _ => Category::Animal,
                };
                assert!(area.allows(e.at, category));
            }
            assert_eq!(w.loaded_count(), loaded);
        }
        assert!(
            l.entities
                .iter()
                .any(|e| matches!(e.body,Body::Creature(k) if !k.monster()))
        );
        assert!(
            l.entities
                .iter()
                .any(|e| matches!(e.body,Body::Creature(k) if k.monster()))
        );
    }
}

#[test]
fn persistent_structure_residents_never_occupy_wild_slots() {
    for kind in [Shulker, Allay] {
        assert_eq!(Category::of(kind), None);
    }
    assert_eq!(Category::of(Cow), Some(Category::Animal));
}

#[test]
fn natural_monsters_can_use_a_loaded_distant_chunk_without_generating_neighbors() {
    let mut w = World::new(64);
    let player = Player::in_world(&w).feet;
    let mut life = Life::default();
    life.rules.spawn_animals = false;
    // Only the center column has the full lighting apron. All its sites
    // are beyond the simulation radius, but inside the despawn sphere.
    for x in 5..=7 {
        for z in -1..=1 {
            w.column(ChunkPos { x, z });
        }
    }
    let corner = ChunkPos { x: 7, z: 1 };
    w.unload(corner);
    life.time = 20;
    life.set_world_time(18_000);
    life.spawn_near(&mut w, &[player]);
    assert!(life.entities.is_empty());
    assert!(w.loaded(corner).is_none());
    w.column(corner);
    let loaded = w.loaded_count();
    // At noon only sheltered sites in the same chunk can pass the
    // darkness check. Keep this population separate from the night run.
    let mut day = Life::default();
    day.rules.spawn_animals = false;
    day.time = 20;
    day.set_world_time(6_000);
    day.spawn_near(&mut w, &[player]);
    assert!(!day.entities.is_empty());
    assert_eq!(w.loaded_count(), loaded);
    for e in &day.entities {
        assert!(matches!(e.body, Body::Creature(k) | Body::Young(k) if k.monster()));
        assert!(w.light_at(cell(e.at), 15) <= 7, "{e:?}");
    }
    assert_eq!(w.loaded_count(), loaded);
    life.set_world_time(18_000);
    life.rules.difficulty = crate::Difficulty::Peaceful;
    life.spawn_near(&mut w, &[player]);
    assert!(life.entities.is_empty());
    life.rules.difficulty = crate::Difficulty::Normal;
    for turn in 1..=8 {
        life.time = turn * 20;
        life.set_world_time(18_000);
        life.spawn_near(&mut w, &[player]);
    }
    assert_eq!(w.loaded_count(), loaded);
    assert!(!life.entities.is_empty());
    for e in &life.entities {
        assert!(matches!(e.body, Body::Creature(k) | Body::Young(k) if k.monster()));
        let distance = dist(e.at, player).sqrt();
        assert!(distance > 64. && distance <= 128.);
        if e.zombie_villager().is_none() {
            assert!(life.wild_since.contains_key(&e.id));
        }
    }
    let tracked = life.wild_since.len();
    assert!(tracked > 0);
    life.retire_wildlife(&w, &[Observer::at(player)]);
    assert_eq!(life.wild_since.len(), tracked);
    life.retire_wildlife(&w, &[Observer::at([-100., player[1], player[2]])]);
    assert!(life.wild_since.is_empty());
    assert!(life.entities.iter().all(|e| e.zombie_villager().is_some()));
}

#[test]
fn loaded_monsters_outside_local_chunks_still_count_against_the_global_limit() {
    let mut w = World::new(64);
    let home = [7.5, 80., 8.5];
    let site = [96, 80, 8];
    let edge = ChunkPos::at(128, 8);
    w.column(edge);
    w.column(ChunkPos::at(96, 8));
    let mut life = Life::default();
    // Each mob is within 128 blocks. Its chunk center is 128.5 blocks away.
    for i in 0..Category::Monster.cap() {
        let at = [128.5 + (i % 7) as f32, 80., 3.5 + (i / 7) as f32];
        assert!(dist(at, home) < 128. * 128.);
        life.admit_natural(&w, at, Skeleton, 1);
    }
    let solo = [home];
    let area = Area::new(&w, &solo);
    assert!(!area.room(&life, &w, site, Category::Monster));
    // A second, far-away player increases the global limit. These mobs
    // cannot fill the first player's local cap.
    let pair = [home, [512.5, 80., 8.5]];
    assert!(Area::new(&w, &pair).room(&life, &w, site, Category::Monster));
    w.unload(edge);
    assert!(area.room(&life, &w, site, Category::Monster));
}

#[test]
fn monsters_outside_ai_range_count_toward_the_player_cap_while_loaded() {
    let mut w = World::new(64);
    let players = [[0.5, 80., 0.5]];
    let area = Area::new(&w, &players);
    let site = [32, 80, 0];
    let distant = [96.5, 80., 0.5];
    let q = ChunkPos::at(96, 0);
    w.column(q);
    w.column(ChunkPos::at(32, 0));
    let mut life = Life::default();
    for _ in 1..Category::Monster.cap() {
        life.admit_natural(&w, distant, Skeleton, 1);
    }
    assert!(area.room(&life, &w, site, Category::Monster));
    life.admit_natural(&w, distant, Creeper, 1);
    assert!(!area.room(&life, &w, site, Category::Monster));
    w.unload(q);
    assert!(area.room(&life, &w, site, Category::Monster));
}

#[test]
fn fox_finds_come_from_a_real_saved_stack_and_drop_once() {
    use rustcraft_voxel::climate::Habitat::{SnowyTaiga, Taiga};
    let mut counts = std::collections::BTreeMap::new();
    for i in 0..100 {
        *counts.entry(fox_find(i).map_or(0, |s| s.id)).or_insert(0) += 1;
    }
    assert_eq!(
        counts,
        [
            (0, 80),
            (388, 1),
            (344, 3),
            (586, 2),
            (415, 2),
            (296, 4),
            (334, 4),
            (288, 4)
        ]
        .into()
    );
    let world = World::new(0);
    for (biome, snow) in [(Taiga, 0), (SnowyTaiga, 1)] {
        let mut missing = counts.clone();
        for roll in 0..4096 {
            let mut life = Life::default();
            life.hatch_adult(&world, [0.; 3], Creature::Fox, roll, biome);
            let found = life.carried(&life.entities[0]);
            if missing.remove(&found.map_or(0, |s| s.id)).is_none() {
                continue;
            }
            let mut life: Life =
                serde_json::from_slice(&serde_json::to_vec(&life).unwrap()).unwrap();
            let fox = life.entities[0].clone();
            assert_eq!(fox.fleece, snow);
            assert_eq!(life.carried(&fox), found);
            let view = life.visible(fox.at).remove(0);
            assert_eq!(view.fleece & 31, snow);
            assert_eq!(view.fox_find(), found.map(|s| s.id));
            life.creature_loot(&fox, 3);
            // Views cannot pay loot. Replaying the original death is also idempotent.
            life.creature_loot(&fox, 3);
            assert!(life.carried(&fox).is_none());
            let drops: Vec<_> = life
                .entities
                .iter()
                .filter_map(|e| match e.body {
                    Body::Drop(s) => Some(s),
                    _ => None,
                })
                .collect();
            assert_eq!(drops, found.into_iter().collect::<Vec<_>>());
            if missing.is_empty() {
                break;
            }
        }
        assert!(missing.is_empty(), "{missing:?}");
    }
}

#[test]
fn fox_find_ignores_illegal_goods_and_young_or_forged_carriers() {
    let mut life = Life::default();
    life.entity([0.; 3], Body::Creature(Creature::Fox), 10);
    life.entities[0].fleece = 0xe1;
    let id = life.entities[0].id;
    for stack in [
        Stack::one(264),
        Stack {
            count: 2,
            ..Stack::one(388)
        },
        Stack {
            meta: 1,
            ..Stack::one(388)
        },
    ] {
        life.families.carried.insert(id, stack);
        assert_eq!(life.carried(&life.entities[0]), None);
        assert_eq!(life.visible([0.; 3])[0].fox_find(), None);
    }
    life.families.carried.insert(id, Stack::one(388));
    life.entities[0].body = Body::Young(Creature::Fox);
    assert!(life.carried(&life.entities[0]).is_none());
    assert!(life.visible([0.; 3])[0].fox_find().is_none());
}
