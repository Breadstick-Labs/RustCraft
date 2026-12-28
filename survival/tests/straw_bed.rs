use rustcraft_survival::{
    CraftGrid, Inventory, Stack, creative,
    environment::Weather,
    harvest, item,
    life::{Aim, Body, Command, Explorer, Feedback, Life, REST_TICKS},
    placement,
};
use rustcraft_voxel::{
    Block::{self, *},
    Generator, World, lighting,
    machines::{DeviceSound, Instrument, ResourceSound},
    maps::Atlas,
    player::Player,
    shape,
};

const ID: u16 = 4173;
const FOOT: [i32; 3] = [0, 116, -2];
const HEAD: [i32; 3] = [0, 116, -3];
const HOME: [i32; 3] = [7, 116, 0];
const AIM: Aim = Aim {
    feet: [0.5, 116., 0.5],
    direction: [0., -0.5, -0.866_025_4],
    slot: 0,
    hit: Some((FOOT, [0, 117, -2])),
    can_place: true,
};

fn fixture() -> (World, Life, Explorer) {
    let mut w = World::new(79);
    for z in -4..=0 {
        w.set(0, 115, z, Stone);
    }
    w.set(0, 116, -2, StrawBedFootNorth);
    w.set(0, 116, -3, StrawBedHeadNorth);
    let mut life = Life::default();
    life.rules.spawn_animals = false;
    life.rules.spawn_monsters = false;
    life.set_world_time(15000);
    let mut a = Explorer::default();
    a.bed = Some(HOME);
    (w, life, a)
}

fn drops(life: &Life) -> Vec<Stack> {
    life.entities
        .iter()
        .filter_map(|e| match e.body {
            Body::Drop(stack) => Some(stack),
            _ => None,
        })
        .collect()
}

#[test]
fn straw_bed_recipe_stack_and_creative_slot() {
    let stack = Stack {
        count: 16,
        ..Stack::one(ID)
    };
    let def = item(ID).unwrap();
    assert_eq!(
        (def.block_key, def.item_key),
        (Some("straw_bed"), Some("straw_bed"))
    );
    assert_eq!(placement::block(stack), Some(StrawBedFootNorth));
    assert!(stack.valid());
    let mut entries = creative::search("straw_bed");
    let (slot, actual, name) = entries.next().unwrap();
    assert_eq!(name, "Straw Bed");
    assert_eq!(actual, stack);
    assert!(entries.next().is_none());
    assert_eq!(creative::stack(slot as usize), Some(stack));
    for bad in [Stack { count: 17, ..stack }, Stack { meta: 1, ..stack }] {
        assert!(!bad.valid());
        assert_eq!(placement::block(bad), None);
    }
    for row in 0..3 {
        let mut grid = CraftGrid::default();
        grid.slots[row * 3..row * 3 + 3].fill(Some(Stack::one(4099)));
        assert_eq!(grid.result(false), None);
        grid.slots[row * 3 + 1] = Some(Stack::one(35));
        assert_eq!(grid.result(true), None);
        grid.slots[row * 3 + 1] = Some(Stack::one(4099));
        assert_eq!(
            grid.collect(true, &mut Inventory::default()),
            Some(Stack { count: 4, ..stack })
        );
        assert_eq!(grid.slots, [None; 9]);
    }
    for (tool, ticks) in [(0, 6), (290, 3), (291, 2), (292, 1), (293, 1), (294, 1)] {
        let h = harvest(ID, tool, false, true).unwrap();
        assert_eq!((h.ticks, h.drop), (ticks, Some(Stack::one(ID))), "{tool}");
    }
}

#[test]
fn straw_bed_eight_poses_have_one_pick_and_no_color_metadata() {
    let mut w = World::new(71);
    let mut atlas = Atlas::default();
    let mut map = 0;
    let mut states = std::collections::HashSet::new();
    for [dx, dz] in [[0, -1], [1, 0], [0, 1], [-1, 0]] {
        let foot = StrawBedFootNorth.facing([dx as f32, 0., dz as f32]);
        let (p, head) = foot.bed_partner([0; 3]).unwrap();
        assert_eq!(p, [dx, 0, dz]);
        assert_eq!(head.bed_partner(p), Some(([0; 3], foot)));
        for b in [foot, head] {
            assert!(states.insert(b));
            assert_eq!((b.launch_id(), b.variant()), (ID, 0));
            assert!(!b.can_waterlog());
            assert_eq!(b.with_waterlogged(true), b);
            assert_eq!(b.is_bed_head(), b == head);
            assert_eq!(placement::pick(b), Some(Stack::one(ID)));
            assert_eq!(Block::from_state_id(b.state_id()), Some(b));
            assert_eq!(lighting::opacity(b), 0);
            assert_eq!(b.emission(), 0);
            assert_eq!(Instrument::above(b), Instrument::Harp);
            assert_eq!(shape::at(b, [Air; 4], true).parts()[0].max, [16, 9, 16]);
            let selector = shape::at(b, [Air; 4], false);
            assert_eq!(selector.parts().len(), if b == head { 2 } else { 1 });
            if b == head {
                let pillow = selector.parts()[1];
                let axis = if dx == 0 { 2 } else { 0 };
                let edge = if dx + dz < 0 {
                    pillow.min[axis]
                } else {
                    16 - pillow.max[axis]
                };
                assert_eq!((edge, pillow.max[1]), (1, 10));
            }
            w.set(4, 116, 4, b);
            let pixels = atlas.survey(&w, &mut map, [4, 4]);
            assert_eq!(pixels[pixels.len() / 2], 208);
        }
    }
    assert_eq!(states.len(), 8);
}

#[test]
fn straw_bed_placement_checks_both_cells_and_stays_after_support_loss_and_reload() {
    let (mut w, mut l, mut a) = fixture();
    w.set(0, 116, -2, Air);
    w.set(0, 116, -3, Stone);
    w.set(0, 115, -3, Air);
    let held = Some(Stack::one(ID));
    a.pack.items.belt[0] = held;
    let mut player = Player::new(w.seed());
    player.relocate(AIM.feet);
    player.yaw = 0.;
    player.pitch = -0.78;
    let ray = placement::target(&mut w, &player, held).unwrap();
    assert_eq!(ray.destination, FOOT);
    let mut bystander = player;
    bystander.relocate([0.5, 116., -2.5]);
    assert!(!ray.clear_of(&bystander));
    let aim = Aim {
        hit: Some(ray.hit),
        direction: player.forward().into(),
        ..AIM
    };
    for blocked in [true, false] {
        w.set(0, 116, -3, if blocked { Stone } else { Air });
        let out = l.act_from(
            &mut w,
            &mut a,
            aim,
            false,
            Some(Command::Use),
            Some(&player),
        );
        assert_eq!(out.changed, (!blocked).then_some(FOOT));
        assert_eq!(a.pack.items.belt[0], if blocked { held } else { None });
    }
    l.change(&mut w, [0, 115, -2], Air);
    for _ in 0..4 {
        l.tick(&mut w, &[AIM.feet]);
    }
    let mut bytes = vec![];
    w.snapshot().write_to(&mut bytes).unwrap();
    let mut w = World::from_bytes(&bytes).unwrap();
    assert_eq!(w.get(0, 116, -2), StrawBedFootNorth);
    assert_eq!(w.get(0, 116, -3), StrawBedHeadNorth);
    assert!(drops(&l).is_empty());
}

#[test]
fn straw_bed_uses_one_night_without_moving_the_respawn_point() {
    let (mut w, mut l, mut a) = fixture();
    l.set_world_time(6000);
    l.act(&mut w, &mut a, AIM, false, Some(Command::Use));
    assert_eq!(a.interaction.message(l.time), Some(Feedback::NightOnly));
    assert_eq!(a.bed, Some(HOME));
    l.environment.weather = Weather::Thunder;
    l.act(&mut w, &mut a, AIM, false, Some(Command::Use));
    let mut peer = Explorer::default();
    l.begin_sleep_tick([&a, &peer].into_iter());
    l.act(&mut w, &mut peer, AIM, false, Some(Command::Use));
    assert_eq!(peer.interaction.message(l.time), Some(Feedback::Occupied));
    assert_eq!(peer.bed, None);
    l.time += REST_TICKS - 1;
    l.finish_sleep_tick(&mut w, std::iter::once(&mut a));
    assert!(a.interaction.resting());
    assert_eq!(w.get(0, 116, -3), StrawBedHeadNorth);
    l.time += 1;
    l.act(&mut w, &mut a, AIM, false, None);
    assert_eq!(a.interaction.message(l.time), Some(Feedback::Morning));
    assert_eq!(l.environment.weather, Weather::Clear);
    assert_eq!(l.world_time(), 24000);
    assert_eq!(a.bed, Some(HOME));
    assert_eq!(w.get(0, 116, -3), Air);
    assert_eq!(w.get(0, 116, -2), Air);
    assert!(drops(&l).is_empty());
    w.set(7, 116, 0, Bed);
    a.vitals.health = 0;
    let respawn = l
        .act(&mut w, &mut a, AIM, false, Some(Command::Respawn))
        .teleport
        .unwrap();
    assert!((respawn[0] - 7.5).abs() <= 1.);
    assert_eq!(a.bed, Some(HOME));
}

#[test]
fn straw_bed_cancellation_disconnect_and_death_consume_only_the_occupied_pair() {
    for cause in 0..5 {
        let (mut w, mut l, mut a) = fixture();
        l.act(&mut w, &mut a, AIM, false, Some(Command::Use));
        assert!(a.interaction.resting());
        match cause {
            0 => {
                l.act(&mut w, &mut a, AIM, false, Some(Command::Use));
            }
            1 => {
                l.leave_bed(&mut w, &mut a);
                l.depart(&mut a, AIM.feet);
            }
            2 => {
                l.hit_player(&mut a, AIM.feet, 20, false);
                l.tick(&mut w, &[AIM.feet]);
            }
            3 => {
                l.hit_player(&mut a, AIM.feet, 1, false);
                l.act(&mut w, &mut a, AIM, false, None);
            }
            _ => {
                l.change(&mut w, HEAD, Air);
                l.change(&mut w, FOOT, StrawBedFootNorth);
                l.change(&mut w, HEAD, StrawBedHeadNorth);
                l.act(&mut w, &mut a, AIM, false, None);
            }
        }
        assert!(!a.interaction.resting());
        assert_eq!(a.bed, Some(HOME));
        assert_eq!(
            w.get(0, 116, -2),
            if cause == 4 { StrawBedFootNorth } else { Air }
        );
        assert_eq!(
            w.get(0, 116, -3),
            if cause == 4 { StrawBedHeadNorth } else { Air }
        );
        assert!(drops(&l).is_empty());
    }
}

#[test]
fn straw_bed_neither_explodes_nor_saves_a_checkpoint_outside_the_overworld() {
    for generator in [Generator::Nether, Generator::End] {
        let mut w = World::with_generator(79, generator);
        w.set(0, 116, -2, StrawBedFootNorth);
        w.set(0, 116, -3, StrawBedHeadNorth);
        w.set(1, 116, -2, Glass);
        let mut l = Life::default();
        let mut a = Explorer::default();
        l.act(&mut w, &mut a, AIM, false, Some(Command::Use));
        assert_eq!(w.get(0, 116, -2), Air);
        assert_eq!(w.get(0, 116, -3), Air);
        assert_eq!(w.get(1, 116, -2), Glass);
        assert_eq!(a.vitals.health, 20);
        assert_eq!(a.bed, None);
        assert!(!a.interaction.resting());
        assert!(drops(&l).is_empty());
    }
}

#[test]
fn straw_bed_external_breakage_drops_once_and_interrupts_rest() {
    for cause in [Air, Water, Lava, Fire, PistonEast] {
        let (mut w, mut l, mut a) = fixture();
        l.act(&mut w, &mut a, AIM, false, Some(Command::Use));
        assert!(a.interaction.resting());
        match cause {
            Air => {
                let mut miner = Explorer::default();
                miner.pack.items.belt[0] = Some(Stack::one(293));
                let out = l.act(&mut w, &mut miner, AIM, true, None);
                assert_eq!(out.changed, Some(FOOT));
            }
            Water => {
                for z in [-2, -3] {
                    l.change(&mut w, [0, 117, z], Water);
                }
                for _ in 0..5 {
                    l.tick(&mut w, &[AIM.feet]);
                }
                assert!(w.get(0, 116, -2).is_water());
                assert!(w.get(0, 116, -3).is_water());
            }
            PistonEast => {
                w.set(-2, 115, -2, Stone);
                w.set(-1, 116, -2, PistonEast);
                w.set(-2, 116, -2, Lever);
                for x in [-1, -2] {
                    l.machines
                        .edit(&mut w, [x, 116, -2], [1., 0., 0.], [0, -1, 0]);
                }
                assert!(l.machines.interact(&mut w, [-2, 116, -2], l.time));
                l.tick(&mut w, &[AIM.feet]);
                assert_eq!(w.get(0, 116, -2), Block::piston_head([1, 0, 0]));
            }
            _ => {
                l.change(&mut w, HEAD, cause);
            }
        }
        l.act(&mut w, &mut a, AIM, false, None);
        assert_eq!(
            a.interaction.message(l.time),
            Some(Feedback::Interrupted),
            "{cause:?}"
        );
        assert_eq!(drops(&l), vec![Stack::one(ID)], "{cause:?}");
        assert!(!w.get(0, 116, -2).is_bed());
        assert!(!w.get(0, 116, -3).is_bed());
    }
}

#[test]
fn paired_harvest_keeps_only_the_outlets_due_on_this_wave() {
    for feeds in [&[FOOT, HEAD][..], &[HEAD, FOOT], &[FOOT], &[HEAD]] {
        let (mut w, mut l, _) = fixture();
        for &[x, y, z] in feeds {
            l.change(&mut w, [x, y + 1, z], Water);
        }
        for _ in 0..4 {
            l.tick(&mut w, &[AIM.feet]);
        }
        assert_eq!(w.loaded_block(FOOT), Some(StrawBedFootNorth));
        assert_eq!(w.loaded_block(HEAD), Some(StrawBedHeadNorth));
        l.tick(&mut w, &[AIM.feet]);
        for p in [FOOT, HEAD] {
            let expected = if feeds.contains(&p) {
                FallingWater
            } else {
                Air
            };
            assert_eq!(w.loaded_block(p), Some(expected), "{feeds:?} {p:?}");
        }
        assert_eq!(drops(&l), vec![Stack::one(ID)]);
    }
}

#[test]
fn straw_bed_cannot_replace_a_missing_checkpoint_or_pair_with_wool() {
    let (mut w, mut l, mut a) = fixture();
    a.bed = Some(HEAD);
    a.vitals.health = 0;
    let respawn = l.act(&mut w, &mut a, AIM, false, Some(Command::Respawn));
    assert!(respawn.teleport.is_some());
    assert_eq!(a.bed, None);
    w.set(0, 116, -2, YellowBedFootNorth);
    l.act(&mut w, &mut a, AIM, false, Some(Command::Use));
    assert_eq!(a.interaction.message(l.time), Some(Feedback::BedBlocked));
    assert!(!a.interaction.resting());
    l.change(&mut w, HEAD, Air);
    assert_eq!(w.get(0, 116, -2), YellowBedFootNorth);
}

#[test]
fn straw_bed_neither_bounces_nor_softens_a_fall() {
    for z in [-1.5, -2.5] {
        let (mut w, mut l, mut a) = fixture();
        a.vitals.food = 10;
        let mut p = Player::new(w.seed());
        let top = 116. + 9. / 16.;
        p.relocate([0.5, top + 10., z]);
        l.tick_actor(&mut w, &mut a, p.feet, false);
        let mut landed = false;
        let mut checked_sound = false;
        for step in 1..=120 {
            p.step(&mut w, Default::default(), false, 1. / 60.);
            landed |= p.grounded();
            if landed {
                assert_eq!(p.feet[1], top);
            }
            if step % 3 == 0 {
                l.time += 1;
                l.tick_avatar(&mut w, &mut a, &mut p, false);
                if landed && !checked_sound {
                    let mut events = l.machines.audible_devices(l.time, p.feet);
                    assert_eq!(
                        events.next().unwrap().sound,
                        DeviceSound::ResourceFall(ResourceSound::Grass)
                    );
                    assert_eq!(events.next(), None);
                    checked_sound = true;
                }
            }
        }
        assert!(landed && checked_sound);
        assert_eq!(a.vitals.health, 13);
    }
}

#[test]
fn straw_bed_and_permanent_bed_share_a_sleep_vote_but_only_one_is_consumed() {
    let (mut w, mut l, mut a) = fixture();
    let mut peer = Explorer::default();
    w.set(1, 115, -2, Stone);
    w.set(1, 115, -3, Stone);
    w.set(1, 116, -2, YellowBedFootNorth);
    w.set(1, 116, -3, YellowBedHeadNorth);
    let aim = Aim {
        hit: Some(([1, 116, -3], [1, 117, -3])),
        ..AIM
    };
    l.rules.sleep_percentage = 100;
    l.begin_sleep_tick([&a, &peer].into_iter());
    l.act(&mut w, &mut a, AIM, false, Some(Command::Use));
    l.time += REST_TICKS;
    l.finish_sleep_tick(&mut w, [&mut a, &mut peer].into_iter());
    assert_eq!(a.interaction.message(l.time), Some(Feedback::Waiting(1, 2)));
    assert_eq!(w.get(0, 116, -2), StrawBedFootNorth);
    l.begin_sleep_tick([&a, &peer].into_iter());
    l.act(&mut w, &mut peer, aim, false, Some(Command::Use));
    l.time += REST_TICKS;
    l.finish_sleep_tick(&mut w, [&mut a, &mut peer].into_iter());
    for actor in [&a, &peer] {
        assert_eq!(actor.interaction.message(l.time), Some(Feedback::Morning));
    }
    assert_eq!(w.get(0, 116, -2), Air);
    assert_eq!(w.get(0, 116, -3), Air);
    assert_eq!(w.get(1, 116, -2), YellowBedFootNorth);
    assert_eq!(w.get(1, 116, -3), YellowBedHeadNorth);
    assert_eq!(a.bed, Some(HOME));
    assert_eq!(peer.bed, Some([1, 116, -3]));
    assert!(drops(&l).is_empty());
}
