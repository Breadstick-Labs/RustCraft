use super::*;
use crate::{CraftGrid, creative, mining::harvest_state, placement};
use rustcraft_voxel::{Block::*, Generator, shape};

const SITE: Cell = [8, 112, 8];
const FEET: Point = [8.5, 112., 10.5];
const HIT: Aim = Aim {
    feet: FEET,
    direction: [0., 0., -1.],
    slot: 0,
    hit: Some((SITE, SITE)),
    can_place: true,
};

fn reload(w: &mut World, l: &mut Life) {
    let mut bytes = Vec::new();
    w.snapshot().write_to(&mut bytes).unwrap();
    *w = World::from_bytes(&bytes).unwrap();
    *l = serde_json::from_slice(&serde_json::to_vec(l).unwrap()).unwrap();
    at(w, SITE);
}

fn drops(l: &Life, id: u16) -> usize {
    l.entities
        .iter()
        .filter(|e| matches!(e.body,Body::Drop(s) if s==Stack::one(id)))
        .count()
}

#[test]
fn identities_recipes_and_breaking() {
    for (id, key) in [
        (4380, "beacon"),
        (4381, "conduit"),
        (689, "nether_star"),
        (690, "heart_of_the_sea"),
        (691, "nautilus_shell"),
    ] {
        let s = Stack::one(id);
        assert!(s.valid(), "{id}");
        assert!(!Stack { meta: 1, ..s }.valid());
        let entries: Vec<_> = creative::search(key)
            .filter(|(i, _, _)| creative::key(*i as usize) == Some(key))
            .collect();
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].1, Stack { count: 64, ..s });
    }
    for (id, base, count, inputs) in [
        (4380, Beacon, 16, [20, 20, 20, 20, 689, 20, 49, 49, 49]),
        (
            4381,
            Conduit,
            2,
            [691, 691, 691, 691, 690, 691, 691, 691, 691],
        ),
    ] {
        let s = Stack::one(id);
        let mut grid = CraftGrid {
            slots: inputs.map(|i| Some(Stack::one(i))),
        };
        assert_eq!(grid.result(true), Some(s));
        assert_eq!(grid.result(false), None);
        grid.slots.swap(0, 4);
        assert_eq!(grid.result(true), None);
        assert_eq!(placement::block(s), Some(base));
        let poses = Block::ALL.iter().copied().filter(|b| b.launch_id() == id);
        assert_eq!(poses.clone().count(), count);
        for b in poses {
            assert_eq!(b.variant(), 0);
            assert_eq!(b.emission(), 15);
            assert_eq!(placement::pick(b), Some(s));
            let bounds = shape::at(b, [Air; 4], true).bounds().unwrap();
            assert_eq!(bounds.max, if id == 4380 { [16; 3] } else { [11; 3] });
            assert_eq!(bounds.min, if id == 4380 { [0; 3] } else { [5; 3] });
            for tool in [0, 257] {
                let hand = harvest_state(b, tool, false, true).unwrap();
                assert_eq!(hand.drop, Some(s));
                assert_eq!(hand.ticks, if tool == 257 && id == 4381 { 15 } else { 90 });
            }
        }
    }
}

fn layer(w: &mut World, t: i32) {
    for x in 8 - t..=8 + t {
        for z in 8 - t..=8 + t {
            w.set(
                x,
                112 - t,
                z,
                [
                    IronBlock,
                    GoldBlock,
                    EmeraldBlock,
                    DiamondBlock,
                    NetheriteBlock,
                ][(x + z) as usize % 5],
            );
        }
    }
}

#[test]
fn beam_pyramid_tiers_and_live_selection() {
    let mut w = World::new(48);
    w.set(8, 112, 8, Beacon);
    assert!(channel::beam(&w, SITE).is_empty());
    for t in 1..=4 {
        layer(&mut w, t);
        let info = channel::beacon(&w, SITE);
        assert_eq!(info.tier, t as u8);
        for (i, need) in [1, 1, 2, 2, 3].into_iter().enumerate() {
            let primary = i as u8 + 1;
            assert_eq!(info.permits(primary, 0), t >= need);
            for secondary in 1..=2 {
                assert_eq!(info.permits(primary, secondary), t == 4);
            }
        }
        assert!(!info.permits(0, 0) && !info.permits(6, 0) && !info.permits(1, 3));
    }
    w.set(8, 113, 8, RedStainedGlass);
    w.set(8, 114, 8, BlueStainedGlassPaneWaterlogged);
    w.set(8, 115, 8, Bedrock);
    assert_eq!(
        channel::beam(&w, SITE),
        [(112, [255; 3]), (113, [176, 46, 38]), (114, [118, 57, 104])]
    );
    w.set(8, 117, 8, Stone);
    assert!(channel::beam(&w, SITE).is_empty());
    w.set(8, 117, 8, Air);
    let info = channel::beacon(&w, SITE);
    for primary in 1..=5 {
        for secondary in 0..=2 {
            w.set(8, 112, 8, info.selection(primary, secondary).unwrap());
            assert_eq!(
                channel::beacon(&w, SITE),
                channel::Beacon {
                    tier: 4,
                    primary,
                    secondary
                }
            );
        }
    }
    w.set(5, 109, 5, Stone);
    assert_eq!(channel::beacon(&w, SITE).tier, 2);
}

#[test]
fn payment_rejects_stale_windows_and_persists_one_selection() {
    let mut w = World::new(48);
    let mut l = Life::default();
    let mut a = Explorer::default();
    layer(&mut w, 1);
    a.pack.items.belt[0] = Some(Stack::one(4380));
    let aim = Aim {
        hit: Some(([8, 111, 8], SITE)),
        ..HIT
    };
    l.act(&mut w, &mut a, aim, false, Some(Command::Use));
    assert_eq!(at(&mut w, SITE), Beacon);
    l.act(&mut w, &mut a, HIT, false, Some(Command::Use));
    assert_eq!(a.station, Station::Beacon(SITE));
    for id in [264, 265, 266, 388, 644] {
        assert!(channel::payment(Stack::one(id)));
    }
    assert!(!channel::payment(Stack::one(689)));
    let payment = Stack {
        count: 2,
        ..Stack::one(265)
    };
    a.pack.cursor = Some(payment);
    l.act(
        &mut w,
        &mut a,
        HIT,
        false,
        Some(Command::Click(Slot::Grid(0), false)),
    );
    let confirm = |expected, primary, secondary| {
        Some(Command::Beacon {
            at: SITE,
            expected,
            primary,
            secondary,
        })
    };
    for cmd in [
        confirm(payment, 5, 0),
        confirm(payment, 1, 2),
        confirm(Stack::one(265), 1, 0),
    ] {
        l.act(&mut w, &mut a, HIT, false, cmd);
        assert_eq!(a.pack.grid.slots[0], Some(payment));
        assert_eq!(at(&mut w, SITE), Beacon);
    }
    l.act(&mut w, &mut a, HIT, false, confirm(payment, 2, 0));
    assert_eq!(a.station, Station::Closed);
    assert_eq!(a.pack.items.belt[0], Some(Stack::one(265)));
    reload(&mut w, &mut l);
    assert_eq!(at(&mut w, SITE), BeaconHaste);
    assert_eq!(
        w.channels_near(FEET).collect::<Vec<_>>(),
        [(SITE, BeaconHaste)]
    );
    l.act(&mut w, &mut a, HIT, false, Some(Command::Use));
    a.pack.grid.slots[0] = Some(Stack::one(264));
    l.change(&mut w, SITE, Air);
    l.change(&mut w, SITE, Beacon);
    l.act(&mut w, &mut a, HIT, false, confirm(Stack::one(264), 1, 0));
    assert_eq!(at(&mut w, SITE), Beacon);
    assert_eq!(a.station, Station::Closed);
}

#[test]
fn power_bounds_refresh_and_haste_breaking() {
    let mut w = World::new(48);
    let mut l = Life::default();
    for t in 1..=4 {
        layer(&mut w, t);
    }
    w.set(8, 112, 8, BeaconHasteII);
    l.time = 80;
    for (feet, expected) in [
        ([58.5, 62., 58.5], Some(1)),
        ([59., 112., 8.5], None),
        ([8.5, 61., 8.5], None),
        ([8.5, 124., 8.5], Some(1)),
    ] {
        let mut a = Explorer::default();
        l.channel_effects(&mut w, &mut a, feet);
        assert_eq!(a.gear.active(Effect::Haste), expected);
    }
    w.set(8, 112, 8, BeaconHasteRegen);
    let mut a = Explorer::default();
    l.tick_actor(&mut w, &mut a, FEET, false);
    assert_eq!(a.gear.active(Effect::Regeneration), Some(0));
    assert_eq!(a.gear.active(Effect::Haste), Some(0));
    assert!(a.gear.effects.iter().all(|d| d.ticks == 340));
    for _ in 0..74 {
        l.act(&mut w, &mut a, HIT, true, None);
    }
    assert_eq!(at(&mut w, SITE), BeaconHasteRegen);
    l.act(&mut w, &mut a, HIT, true, None);
    assert_eq!(at(&mut w, SITE), Air);
    assert_eq!(drops(&l, 4380), 1);
    assert_eq!(w.channels_near(FEET).count(), 0);
}

fn frame(w: &mut World) -> Vec<Cell> {
    let mut ring = Vec::new();
    for x in -2i32..=2 {
        for y in -2i32..=2 {
            for z in -2i32..=2 {
                let p = [8 + x, 112 + y, 8 + z];
                let b = if x.abs().max(y.abs()).max(z.abs()) <= 1 {
                    if p == SITE { WetConduit } else { Water }
                } else if x == 0 || y == 0 || z == 0 {
                    ring.push(p);
                    Air
                } else {
                    Prismarine
                };
                w.set(p[0], p[1], p[2], b);
            }
        }
    }
    assert_eq!(ring.len(), 42);
    ring
}

#[test]
fn conduit_frames_water_and_range() {
    let mut w = World::new(48);
    let ring = frame(&mut w);
    let mut l = Life {
        time: 20,
        ..Default::default()
    };
    assert_eq!(channel::conduit(&w, SITE), 0);
    for (i, [x, y, z]) in ring.into_iter().enumerate() {
        w.set(
            x,
            y,
            z,
            [SeaLantern, Prismarine, PrismarineBricks, DarkPrismarine][i % 4],
        );
        let count = (i + 1) as u8;
        assert_eq!(channel::conduit(&w, SITE), count);
        if matches!(count, 15 | 16 | 21 | 28 | 35 | 42) {
            let radius = i32::from(count / 7 * 16);
            for offset in [radius, radius + 1] {
                let mut a = Explorer::default();
                let feet = [8.5 + offset as f32, 112.5, 8.5];
                w.set(8 + offset, 112, 8, Water);
                l.channel_effects(&mut w, &mut a, feet);
                for e in [
                    Effect::ConduitPower,
                    Effect::WaterBreathing,
                    Effect::NightVision,
                    Effect::Haste,
                ] {
                    assert_eq!(
                        a.gear.active(e),
                        (offset == radius && count >= 16).then_some(0),
                        "{count} {offset} {e:?}"
                    );
                }
            }
        }
    }
    w.set(7, 111, 7, Air);
    assert_eq!(channel::conduit(&w, SITE), 0);
    w.set(7, 111, 7, FlowingWater);
    w.set(9, 111, 7, BlueStainedGlassPaneWaterlogged);
    assert_eq!(channel::conduit(&w, SITE), 42);
    let mut a = Explorer::default();
    l.channel_effects(&mut w, &mut a, [14.5, 112.5, 8.5]);
    assert_eq!(a.gear.active(Effect::ConduitPower), None);
    w.set(8, 112, 8, Conduit);
    assert_eq!(channel::conduit(&w, SITE), 0);
}

#[test]
fn one_wet_hostile_target_per_world_pulse_across_reload() {
    let mut w = World::new(48);
    let ring = frame(&mut w);
    for &[x, y, z] in &ring[..41] {
        w.set(x, y, z, Prismarine);
    }
    let mut l = Life::default();
    let feet = [FEET; 2];
    for (x, k) in [
        (11, Creature::Zombie),
        (12, Creature::Sheep),
        (17, Creature::Spider),
        (16, Creature::Skeleton),
        (14, Creature::Creeper),
    ] {
        if x != 11 {
            w.set(x, 112, 8, Water);
        }
        l.entity([x as f32 + 0.5, 112.5, 8.5], Body::Creature(k), 12);
    }
    l.time = 40;
    l.attack_conduits(&mut w, &feet);
    assert!(l.conduit_targets.is_empty());
    let [x, y, z] = ring[41];
    w.set(x, y, z, SeaLantern);
    l.time = 79;
    l.attack_conduits(&mut w, &feet);
    assert!(l.conduit_targets.is_empty());
    l.time = 80;
    l.attack_conduits(&mut w, &feet);
    assert_eq!(
        l.entities.iter().map(|e| e.health).collect::<Vec<_>>(),
        [12, 12, 12, 8, 12]
    );
    reload(&mut w, &mut l);
    w.get(16, 112, 8);
    w.set(11, 112, 8, Water);
    l.time = 120;
    l.attack_conduits(&mut w, &feet);
    assert_eq!(l.entities[3].health, 4);
    w.set(16, 112, 8, Air);
    l.time = 160;
    l.attack_conduits(&mut w, &feet);
    assert_eq!(l.entities[0].health, 8);
    assert_eq!(l.entities[3].health, 4);
    l.change(&mut w, SITE, Air);
    assert!(l.conduit_targets.is_empty());
}

#[test]
fn bucket_and_mining_restore_water() {
    let mut w = World::new(48);
    let mut l = Life::default();
    let mut a = Explorer::default();
    w.set(8, 111, 8, Stone);
    a.pack.items.belt[0] = Some(Stack::one(4381));
    l.act(
        &mut w,
        &mut a,
        Aim {
            hit: Some(([8, 111, 8], SITE)),
            ..HIT
        },
        false,
        Some(Command::Use),
    );
    assert_eq!(at(&mut w, SITE), Conduit);
    a.pack.items.belt[0] = Some(Stack::one(326));
    l.act(&mut w, &mut a, HIT, false, Some(Command::Use));
    assert_eq!(at(&mut w, SITE), WetConduit);
    assert_eq!(a.pack.items.belt[0], Some(Stack::one(325)));
    l.act(&mut w, &mut a, HIT, false, Some(Command::Use));
    assert_eq!(at(&mut w, SITE), Conduit);
    l.act(&mut w, &mut a, HIT, false, Some(Command::Use));
    a.pack.items.belt[0] = Some(Stack::one(257));
    for _ in 0..15 {
        l.act(&mut w, &mut a, HIT, true, None);
    }
    assert_eq!(at(&mut w, SITE), Water);
    assert_eq!(drops(&l, 4381), 1);
}

#[test]
fn heart_preserves_old_treasure_and_never_refills() {
    use rustcraft_voxel::{ChestSource, structures::Kind};
    let source = Some(ChestSource::Landmark(Kind::BuriedTreasure));
    let mut l = Life::default();
    l.prepare_chest(8, Generator::Cages, SITE, source);
    let old = *l.chest(SITE).unwrap();
    assert!(!old.contains(&Some(Stack::one(690))));
    for version in 1..=46 {
        let g = Generator::from_version(version).unwrap();
        let mut other = Life::default();
        other.prepare_chest(8, g, SITE, source);
        if matches!(version, 41 | 46) {
            assert!(other.chest(SITE).unwrap().contains(&Some(Stack::one(690))));
        } else {
            assert_eq!(*other.chest(SITE).unwrap(), old, "version {version}");
        }
    }
    l.prepare_chest(8, Generator::CopperVeins, SITE, source);
    assert_eq!(*l.chest(SITE).unwrap(), old);
    for kind in [Kind::Shipwreck, Kind::WarmOceanRuins, Kind::ColdOceanRuins] {
        let mut other = Life::default();
        other.prepare_chest(
            8,
            Generator::CopperVeins,
            SITE,
            Some(ChestSource::Landmark(kind)),
        );
        assert_eq!(*other.chest(SITE).unwrap(), old);
    }
    {
        let g = Generator::CopperVeins;
        let mut l = Life::default();
        l.prepare_chest(8, g, SITE, source);
        let slots = l.environment.chests.get_mut(&SITE).unwrap();
        let heart = slots
            .iter_mut()
            .find(|s| **s == Some(Stack::one(690)))
            .unwrap();
        *heart = None;
        assert_eq!(*slots, old);
        let mut saved: Life = serde_json::from_slice(&serde_json::to_vec(&l).unwrap()).unwrap();
        saved.prepare_chest(8, g, SITE, source);
        assert_eq!(*saved.chest(SITE).unwrap(), old);
    }
}

#[test]
fn the_old_blaze_roll_no_longer_yields_a_star() {
    let seed = (0..1000)
        .find(|&s| crate::environment::mix(s ^ 1u64.rotate_left(21) ^ 689).is_multiple_of(16))
        .unwrap();
    for (g, health, expected) in [
        (Generator::NetherOres, 1, 0),
        (Generator::NetherOresWilderness, 1, 0),
        (Generator::TallNether, 1, 0),
        (Generator::NetherOres, 20, 0),
        (Generator::CagesNether, 1, 0),
        (Generator::CopperVeins, 1, 0),
    ] {
        let mut w = World::with_generator(seed, g);
        let mut l = Life::default();
        let mut a = Explorer::default();
        l.entity(center(SITE), Body::Creature(Creature::Blaze), health);
        assert!(l.attack(&mut w, HIT, 0, &mut a, 0));
        assert_eq!(drops(&l, 689), expected);
    }
}

#[test]
fn peer_overlay_updates_channel_index_without_loading_terrain() {
    use rustcraft_voxel::ChunkPos;
    let mut w = World::with_generator(49, Generator::CopperVeins);
    let chunk = ChunkPos::at(8, 8);
    let h = (112 - w.min_y()) as u32;
    let i = h * 256 + 8 * 16 + 8;
    assert!(w.apply_edits(chunk, &[(i, BeaconSpeedII)]));
    assert_eq!(
        w.channels_near(FEET).collect::<Vec<_>>(),
        [(SITE, BeaconSpeedII)]
    );
    assert_eq!(w.loaded_block(SITE), None);
    assert!(channel::beam(&w, SITE).is_empty());
    assert_eq!(w.loaded_block(SITE), None);
    assert_eq!(w.loaded_channels().count(), 0);
    assert_eq!(at(&mut w, SITE), BeaconSpeedII);
    assert_eq!(
        w.loaded_channels().collect::<Vec<_>>(),
        [(SITE, BeaconSpeedII)]
    );
    assert!(w.apply_edits(chunk, &[(i, Air)]));
    assert!(w.channels_near(FEET).next().is_none());
}

#[test]
fn blast_drops_one_station_and_preserves_stars() {
    for b in [BeaconSpeedII, Conduit] {
        let mut w = World::new(43);
        let mut l = Life::default();
        l.change(&mut w, SITE, b);
        l.drop_stack(center(SITE), Stack::one(689));
        let blast = l.machines.detonate(&mut w, SITE, 5, l.time);
        assert_eq!(blast.broken.get(&SITE), Some(&b));
        l.apply_blast(&mut w, blast);
        assert_eq!(drops(&l, b.launch_id()), 1);
        assert_eq!(l.entities[0].health, 1);
    }
}

#[test]
fn buried_treasure_first_open_hopper_blast_and_replacement() {
    use rustcraft_voxel::{ChestSource, structures::Kind};
    const SEED: u64 = 3905553;
    let source = ChestSource::Landmark(Kind::BuriedTreasure);
    let cache = |g| {
        let mut w = World::with_generator(SEED, g);
        let p = (0..128)
            .map(|y| [-55, y, 345])
            .find(|&p| w.chest_source(p) == Some(source))
            .expect("generated beach cache");
        (w, p)
    };
    let (mut historical, p) = cache(Generator::Cages);
    let mut old = Life::default();
    historical.set(p[0], p[1] + 1, p[2], Air);
    assert!(old.open_storage(&mut historical, p));
    let original = *old.chest(p).unwrap();
    assert!(!original.contains(&Some(Stack::one(690))));
    for hopper in [false, true] {
        let (mut w, p) = cache(Generator::CopperVeins);
        let mut l = Life::default();
        assert!(l.chest(p).is_none());
        if hopper {
            assert!(l.hopper_chest(&mut w, p).is_some());
        }
        w.set(p[0], p[1] + 1, p[2], Air);
        assert!(l.open_storage(&mut w, p));
        let slots = l.environment.chests.get_mut(&p).unwrap();
        let heart = slots
            .iter_mut()
            .find(|s| **s == Some(Stack::one(690)))
            .unwrap();
        *heart = None;
        assert_eq!(*slots, original);
        slots.fill(None);
        assert!(l.open_storage(&mut w, p));
        assert_eq!(*l.chest(p).unwrap(), [None; 27]);
        let b = at(&mut w, p);
        assert!(l.change(&mut w, p, Air));
        assert!(l.change(&mut w, p, b));
        assert_eq!(w.chest_source(p), None);
        assert!(l.open_storage(&mut w, p));
        assert_eq!(*l.chest(p).unwrap(), [None; 27]);
    }
    let (mut w, p) = cache(Generator::CopperVeins);
    let mut l = Life::default();
    let blast = l.machines.detonate(&mut w, p, 5, l.time);
    assert_eq!(blast.site_chests.get(&p), Some(&source));
    assert_eq!(w.chest_source(p), None);
    assert!(l.chest(p).is_none());
    l.apply_blast(&mut w, blast);
    assert_eq!(drops(&l, 690), 1);
    assert!(l.chest(p).is_none());
}

#[test]
fn conduit_rain_shelter_submerged_air_and_expiration() {
    let mut w = World::new(79);
    let ring = frame(&mut w);
    for &[x, y, z] in &ring[..16] {
        w.set(x, y, z, Prismarine);
    }
    let mut l = Life {
        time: 20,
        ..Default::default()
    };
    l.environment.weather = crate::environment::Weather::Rain;
    let feet = [0.5, 115., 0.5];
    let mut a = Explorer::default();
    w.set(0, 120, 0, Glass);
    l.channel_effects(&mut w, &mut a, feet);
    assert!(a.gear.effects.is_empty());
    w.set(0, 120, 0, Air);
    l.tick_actor(&mut w, &mut a, feet, false);
    assert_eq!(a.gear.active(Effect::ConduitPower), Some(0));
    assert_eq!(a.gear.effects[0].ticks, 260);
    l.environment.weather = crate::environment::Weather::Clear;
    w.set(0, 115, 0, Water);
    w.set(0, 116, 0, Water);
    a.vitals.air = 100;
    l.time = 40;
    l.tick_actor(&mut w, &mut a, feet, false);
    assert_eq!(a.vitals.air, 300);
    grant(&mut a, Effect::Haste, 2, 1);
    assert_eq!(a.gear.active(Effect::Haste), Some(1));
    for _ in 0..3 {
        l.tick_effects(&mut a, feet);
    }
    assert_eq!(a.gear.active(Effect::Haste), Some(0));
    for _ in 3..260 {
        l.tick_effects(&mut a, feet);
    }
    assert_eq!(a.gear.active(Effect::WaterBreathing), None);
}

#[test]
fn unloaded_edits_and_idle_stations_do_not_spend_a_pulse() {
    use rustcraft_voxel::ChunkPos;
    let mut w = World::new(48);
    let mut l = Life::default();
    let remote = ChunkPos { x: -1, z: 0 };
    let start = (112 - w.min_y()) as u32 * 256;
    let edits = (0..BUDGET as u32)
        .map(|i| (start + i, WetConduit))
        .collect::<Vec<_>>();
    assert!(w.apply_edits(remote, &edits));
    for i in 0..BUDGET as i32 {
        w.set(i % 16, 90, i / 16, Beacon);
        w.set(i % 16, 91, i / 16, Conduit);
        w.set(i % 16, 250, i / 16, WetConduit);
    }
    layer(&mut w, 1);
    w.set(8, 112, 8, BeaconHaste);
    reload(&mut w, &mut l);
    assert_eq!(w.channels_near(FEET).count(), BUDGET * 4 + 1);
    assert_eq!(stations(&w, FEET, true, 0), [(SITE, BeaconHaste)]);
    let mut a = Explorer::default();
    l.time = 160;
    l.channel_effects(&mut w, &mut a, FEET);
    assert_eq!(a.gear.active(Effect::Haste), Some(0));

    for [x, y, z] in frame(&mut w) {
        w.set(x, y, z, Prismarine);
    }
    w.set(11, 112, 8, Water);
    l.entity([11.5, 112.5, 8.5], Body::Creature(Creature::Zombie), 12);
    l.attack_conduits(&mut w, &[FEET; 2]);
    assert_eq!(l.entities[0].health, 8);
    assert!(w.loaded(remote).is_none());
}

#[test]
fn dense_station_pulses_reach_every_active_beacon_across_reload() {
    let mut w = World::new(48);
    let mut l = Life::default();
    for x in -1..=16 {
        for z in -1..=9 {
            w.set(x, 111, z, IronBlock);
        }
    }
    for i in 0..BUDGET as i32 {
        w.set(i % 16, 112, i / 16, BeaconSpeed);
    }
    w.set(8, 112, 8, BeaconHaste);
    let mut a = Explorer::default();
    l.time = 160;
    let page = stations(&w, FEET, true, l.time / 80);
    assert_eq!(page.len(), BUDGET);
    assert!(page.iter().all(|&(p, _)| channel::beacon(&w, p).tier == 1));
    l.channel_effects(&mut w, &mut a, FEET);
    assert_eq!(a.gear.active(Effect::Speed), Some(0));
    assert_eq!(a.gear.active(Effect::Haste), None);
    reload(&mut w, &mut l);
    l.time += 80;
    l.channel_effects(&mut w, &mut a, FEET);
    assert_eq!(a.gear.active(Effect::Haste), Some(0));
}

#[test]
fn conduit_skips_only_primed_explosives_even_after_reloading_a_previous_target() {
    let mut w = World::new(48);
    let mut l = Life::default();
    for [x, y, z] in frame(&mut w) {
        w.set(x, y, z, Prismarine);
    }
    for (i, x) in [11, 12].into_iter().enumerate() {
        w.set(x, 112, 8, Water);
        l.entity(
            [x as f32 + 0.5, 112.5, 8.5],
            Body::Creature(Creature::SulfurCube),
            8,
        );
        assert!(l.give_block(i, Stack::one(46)));
    }
    l.time = 40;
    l.attack_conduits(&mut w, &[FEET]);
    assert_eq!(l.entities[0].health, 4);
    assert_eq!(l.entities[1].health, 8);
    assert!(l.families.prime_cube(l.entities[0].id, 120));
    reload(&mut w, &mut l);
    l.time = 80;
    l.attack_conduits(&mut w, &[FEET]);
    assert_eq!(l.entities[0].health, 4);
    assert_eq!(l.entities[1].health, 4);
}

#[test]
fn conduit_attack_rotates_on_its_own_clock_and_skips_dry_replacements() {
    let mut w = World::new(48);
    let mut l = Life::default();
    for i in 0..BUDGET as i32 {
        w.set(i % 16, 95, i / 16, WetConduit);
    }
    for [x, y, z] in frame(&mut w) {
        w.set(x, y, z, Prismarine);
    }
    w.set(11, 112, 8, Water);
    l.entity([11.5, 112.5, 8.5], Body::Creature(Creature::Zombie), 12);
    for (tick, hp) in [(80, 12), (120, 8)] {
        l.time = tick;
        l.attack_conduits(&mut w, &[FEET; 2]);
        assert_eq!(l.entities[0].health, hp);
    }
    w.set(8, 112, 8, Conduit);
    assert_eq!(w.channel_candidates(FEET).count(), BUDGET);
    assert_eq!(w.channels_near(FEET).count(), BUDGET + 1);
}

#[test]
fn a_conduit_keeps_its_wet_target_while_storm_protection_blocks_the_pulse() {
    let mut w = World::new(48);
    for [x, y, z] in frame(&mut w) {
        w.set(x, y, z, Prismarine);
    }
    let mut l = Life::default();
    for x in [11, 12] {
        w.set(x, 112, 8, Water);
        l.entity(
            [x as f32 + 0.5, 112.5, 8.5],
            Body::Creature(Creature::Skeleton),
            20,
        );
    }
    let target = l.entities[1].id;
    l.conduit_targets.insert(SITE, target);
    for age in [59, 60] {
        let mut l = l.clone();
        l.time = 80;
        // Storm arrivals save the final ordinary cooldown at spawn + 50.
        l.creature_recovery
            .insert(target, (l.time - age + 50, u8::MAX));
        reload(&mut w, &mut l);
        l.attack_conduits(&mut w, &[FEET]);
        assert_eq!(l.conduit_targets.get(&SITE), Some(&target));
        assert_eq!(l.entities[0].health, 20);
        assert_eq!(l.entities[1].health, if age == 59 { 20 } else { 16 });
        reload(&mut w, &mut l);
        l.time += 40;
        l.attack_conduits(&mut w, &[FEET]);
        assert_eq!(l.entities[1].health, if age == 59 { 16 } else { 12 });
    }
}

#[test]
fn the_activation_pulse_counts_all_nearby_players_before_payment() {
    use crate::progress::Goal;
    for tier in [1, 4] {
        let mut w = World::new(48);
        let mut l = Life::default();
        w.set(8, 112, 8, Beacon);
        for t in 1..=tier {
            layer(&mut w, t);
        }
        let mut observer = Explorer::default();
        l.time = 79;
        l.channel_effects(&mut w, &mut observer, FEET);
        assert!(!observer.journal.has(Goal::Beacon));
        l.time += 1;
        l.channel_effects(&mut w, &mut observer, [18.5, 112., 8.5]);
        assert!(!observer.journal.has(Goal::Beacon));
        for crawling in [false, true] {
            let mut below = Explorer::default();
            below.interaction.crawling = crawling;
            l.channel_effects(&mut w, &mut below, [8.5, 102., 8.5]);
            assert_eq!(below.journal.has(Goal::Beacon), !crawling);
            assert_eq!(below.journal.has(Goal::FullBeacon), !crawling && tier == 4);
        }
        for owner in [1, 2] {
            let mut near = Explorer {
                owner,
                ..Default::default()
            };
            l.channel_effects(&mut w, &mut near, FEET);
            assert!(near.journal.has(Goal::Beacon));
            assert_eq!(near.journal.has(Goal::FullBeacon), tier == 4);
            assert!(near.gear.effects.is_empty());
        }
        reload(&mut w, &mut l);
        l.time += 80;
        // Missing a pulse while nobody is around cannot reactivate the beam.
        l.attack_conduits(&mut w, &[]);
        l.channel_effects(&mut w, &mut observer, [60.5, 112., 8.5]);
        l.time += 80;
        l.attack_conduits(&mut w, &[FEET]);
        l.channel_effects(&mut w, &mut observer, FEET);
        assert!(!observer.journal.has(Goal::Beacon));
        w.set(8, 111, 8, Stone);
        l.time += 80;
        l.channel_effects(&mut w, &mut observer, FEET);
        assert!(!observer.journal.has(Goal::Beacon));
        w.set(8, 111, 8, GoldBlock);
        l.time += 80;
        l.channel_effects(&mut w, &mut observer, FEET);
        assert!(observer.journal.has(Goal::Beacon));
        l.change(&mut w, SITE, Air);
        l.change(&mut w, SITE, Beacon);
        let mut visitor = Explorer::default();
        l.time += 80;
        l.channel_effects(&mut w, &mut visitor, FEET);
        assert!(visitor.journal.has(Goal::Beacon));
    }
}
