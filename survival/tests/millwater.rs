use rustcraft_survival::{
    Difficulty, Stack,
    life::{
        Aim, Command, Explorer, Life, Outcome,
        mill::Status,
        trail::{Notice, Reward, Stage},
    },
    placement,
};
use rustcraft_voxel::{Block, World, millwater, player::Player};

// Exercise the ordinary collision solver, swim stroke and breath clock.
fn walk_to(
    [x, z]: [f32; 2],
    player: &mut Player,
    world: &mut World,
    life: &mut Life,
    actor: &mut Explorer,
) -> i16 {
    let distance = |p: [f32; 3]| (x - p[0]).hypot(z - p[2]);
    let mut air = actor.vitals.air;
    let mut jump = false;
    for _ in 0..900 {
        let start = distance(player.feet);
        player.yaw = (x - player.feet[0]).atan2(player.feet[2] - z);
        for _ in 0..3 {
            player.step(world, [0., 1.].into(), jump, 1. / 60.);
        }
        let at = player.feet;
        // Swim down under the lintel. Jump only at the banks and ledges.
        jump = (distance(at) - start).abs() < 0.01 && !(39.0..45.0).contains(&at[0]);
        assert!(!jump || at[0] < 48., "Bridge must be walkable at {at:?}");
        life.tick_players(world, [(&*actor, &*player)]);
        life.tick_actor(world, actor, at, true);
        life.take_changes();
        air = air.min(actor.vitals.air);
        assert_eq!(actor.vitals.health, 20, "at {at:?}");
        if distance(at) < 0.12 {
            return air;
        }
    }
    panic!("route blocked going to {x},{z} at {:?}", player.feet);
}

#[test]
fn dive_walk_mark_unload_reopen_and_return_without_flight() {
    for seed in [64, 9472, 0, u64::MAX] {
        let mut world = World::with_generator(seed, rustcraft_voxel::Generator::Landmarks);
        let h = millwater::deck(seed);
        let mut player = Player::in_world(&world);
        let mut actor = Explorer::default();
        let mut life = Life::default();
        life.rules.difficulty = Difficulty::Peaceful;
        let outward = walk_to([71.5, 0.5], &mut player, &mut world, &mut life, &mut actor);
        assert!((1..300).contains(&outward));
        assert_eq!(actor.vitals.air, 300);
        let light = world.light_at([71, h + 1, 0], 0);
        assert!(light > 0);
        world.set(70, h + 1, 1, Block::BlueWool);
        let mut terrain = Vec::new();
        world.snapshot().write_to(&mut terrain).unwrap();
        for pos in world.loaded_positions().collect::<Vec<_>>() {
            world.unload(pos);
        }
        world.get(800, h, -300);
        world = World::from_bytes(&terrain).unwrap();
        (life, actor, player) =
            serde_json::from_slice(&serde_json::to_vec(&(&life, &actor, &player)).unwrap())
                .unwrap();
        assert_eq!(world.get(70, h + 1, 1), Block::BlueWool);
        assert_eq!(world.light_at([71, h + 1, 0], 0), light);
        let home = walk_to([0.5, 0.5], &mut player, &mut world, &mut life, &mut actor);
        assert!((1..300).contains(&home));
        assert!(!actor.flying);
        println!(
            "seed {seed} round trip {} ticks, minimum air {outward}/{home}, hall light {light}",
            life.time
        );
    }
}

struct Visit {
    w: World,
    life: Life,
    a: Explorer,
    player: Player,
    y: i32,
}

impl Visit {
    fn new() -> Self {
        let w = World::with_generator(64, rustcraft_voxel::Generator::Landmarks);
        let player = Player::in_world(&w);
        let mut life = Life::default();
        life.rules.difficulty = Difficulty::Peaceful;
        Self {
            w,
            life,
            a: Explorer::default(),
            player,
            y: millwater::deck(64) + 1,
        }
    }
    fn walk(&mut self, x: f32, z: f32) {
        walk_to(
            [x, z],
            &mut self.player,
            &mut self.w,
            &mut self.life,
            &mut self.a,
        );
    }
    fn wait(&mut self, n: u32) {
        for _ in 0..n {
            self.life
                .tick_players(&mut self.w, [(&self.a, &self.player)]);
            self.life
                .tick_actor(&mut self.w, &mut self.a, self.player.feet, false);
            self.life.take_changes();
            // Rails run through cell centers. The sheep's center must stay on the inside.
            for id in self.mill().herd.into_iter().flatten() {
                let e = self.life.entities.iter().find(|e| e.id == id).unwrap();
                assert!(
                    (21.75..30.25).contains(&e.at[0]) && (5.75..11.25).contains(&e.at[2]),
                    "{e:?}"
                );
            }
        }
    }
    fn aim(&mut self, target: [i32; 3], mine: bool) -> Outcome {
        let eye = self.player.eye().to_array();
        let [x, y, z] = std::array::from_fn(|i| target[i] as f32 + 0.5 - eye[i]);
        self.player.yaw = x.atan2(-z);
        self.player.pitch = y.atan2(x.hypot(z));
        let selected = self.a.pack.items.belt[self.player.slot];
        let ray = placement::target(&mut self.w, &self.player, selected).unwrap();
        assert_eq!(ray.hit.0, target, "unexpected obstruction from {eye:?}");
        let aim = Aim {
            feet: self.player.feet,
            direction: self.player.forward().into(),
            slot: self.player.slot,
            hit: Some(ray.hit),
            can_place: ray.clear_of(&self.player),
        };
        let out = self.life.act_from(
            &mut self.w,
            &mut self.a,
            aim,
            mine,
            Some(if mine { Command::Attack } else { Command::Use }),
            Some(&self.player),
        );
        if let Some(dest) = out.teleport {
            self.player.relocate(dest);
        }
        out
    }
    fn mill(&self) -> &rustcraft_survival::life::mill::Mill {
        self.life.mill.as_ref().unwrap()
    }
    fn trade(&mut self) {
        self.walk(19.5, 0.5);
        self.walk(19.5, -6.5);
        self.walk(22.0, -6.5);
        for x in [21, 22] {
            let reed = [x, self.y, -8];
            assert_eq!(self.aim(reed, true).changed, Some(reed));
            self.wait(12);
        }
        assert_eq!(
            self.a.pack.items.belt[0],
            Some(Stack {
                id: 124,
                count: 2,
                meta: 0
            })
        );
        self.walk(19.5, -6.5);
        self.walk(19.5, 0.5);
        self.walk(26.5, 0.5);
        self.aim([26, self.y, -2], false);
        assert_eq!(
            self.a.pack.items.belt[0],
            Some(Stack {
                id: 297,
                count: 2,
                meta: 0
            })
        );
        assert_eq!(self.mill().stock, 0);
        assert!(self.a.trail.has_lead());
    }
}

#[test]
fn fresh_survival_harvest_supplies_a_trade_and_the_next_basket() {
    let mut v = Visit::new();
    v.trade();
    let mut returning = false;
    for _ in 0..300 {
        v.wait(1);
        if !returning && v.mill().status == Status::Returning {
            assert_eq!(v.w.get(26, v.y, -8), Block::Air);
            assert!(v.mill().carrying);
            returning = true;
        }
        if v.mill().stock == 1 {
            break;
        }
    }
    assert!(returning && v.mill().stock == 1, "{:?}", v.mill());
    v.wait(360);
    assert!(
        millwater::REEDS
            .clone()
            .all(|x| v.w.get(x, v.y, -8) == Block::Sunreed)
    );
    assert_eq!(v.mill().stock, 1);
}

#[test]
fn partial_fit_keeps_the_payment_and_the_last_basket_intact() {
    let mut v = Visit::new();
    v.walk(26.5, 0.5);
    let target = [26, v.y, -2];
    v.aim(target, false);
    assert!(matches!(v.a.trail.notice, Some((Notice::NeedReeds, _))));
    let items = &mut v.a.pack.items;
    items.bag.fill(Some(Stack::one(1)));
    items.belt.fill(Some(Stack::one(1)));
    items.belt[0] = Some(Stack {
        id: 124,
        count: 3,
        meta: 0,
    });
    items.belt[1] = Some(Stack {
        id: 297,
        count: 63,
        meta: 0,
    });
    let before = items.clone();
    v.aim(target, false);
    assert!(matches!(v.a.trail.notice, Some((Notice::Full, _))));
    assert_eq!(before, v.a.pack.items);
    assert_eq!(v.mill().stock, 1);
    assert!(v.mill().last_buyer.is_none());
    v.a.pack.items.belt[1] = None;
    v.aim(target, false);
    assert_eq!(v.mill().stock, 0);
    assert_eq!(v.a.pack.items.belt[0], Some(Stack::one(124)));
}

#[test]
fn sealed_route_times_out_and_moved_counter_gets_only_one_delivery() {
    let mut v = Visit::new();
    v.trade();
    // Close all four sides of the resident's bay, with no step over the wall.
    let wall = [[25, -3], [27, -3], [26, -4], [26, -2]];
    for [x, z] in wall {
        for dy in 0..3 {
            if [x, z] != [26, -2] || dy != 0 {
                v.w.set(x, v.y + dy, z, Block::Stone);
            }
        }
    }
    v.wait(325);
    assert_eq!(v.mill().stock, 0);
    assert_eq!(v.mill().status, Status::Blocked);
    assert!(v.mill().appointment.is_none());
    v.w.set(26, v.y, -2, Block::Air);
    v.wait(90);
    assert_eq!(v.mill().status, Status::Missing);
    for [x, z] in wall {
        for dy in 0..3 {
            v.w.set(x, v.y + dy, z, Block::Air);
        }
    }
    v.w.set(27, v.y, -2, Block::MillCounter);
    v.wait(300);
    assert_eq!(v.mill().counter, Some([27, v.y, -2]));
    assert_eq!(v.mill().stock, 1, "{:?}", v.mill());
    assert!(v.mill().herd.iter().all(Option::is_some));
}

#[test]
fn harvested_beds_need_water_and_light_and_sleeping_residents_do_not_deliver() {
    let mut v = Visit::new();
    v.trade();
    for x in millwater::REEDS {
        v.w.set(x, v.y, -8, Block::Air);
        v.w.set(x, v.y - 1, -9, Block::Clay);
    }
    v.wait(250);
    assert_eq!(v.mill().stock, 0);
    assert!(
        millwater::REEDS
            .clone()
            .all(|x| v.w.get(x, v.y, -8) == Block::Air)
    );
    for x in millwater::REEDS {
        v.w.set(x, v.y - 1, -9, Block::Water);
    }
    v.life.set_world_time(18000);
    v.wait(220);
    assert_eq!(v.mill().status, Status::Sleeping);
    assert!(
        millwater::REEDS
            .clone()
            .all(|x| v.w.get(x, v.y, -8) == Block::Air)
    );
    v.life.set_world_time(1000);
    v.wait(400);
    assert_eq!(v.mill().status, Status::Ready, "{:?}", v.mill());
}

#[test]
fn a_player_can_give_the_same_reeds_to_the_penned_sheep() {
    use rustcraft_survival::life::{Body, Creature, Feedback};
    let mut v = Visit::new();
    v.player.relocate([25.5, v.y as f32, 6.5]);
    v.wait(1);
    v.a.pack.items.belt[0] = Some(Stack {
        id: 124,
        count: 2,
        meta: 0,
    });
    for id in v.mill().herd.into_iter().flatten() {
        let animal = v.life.entities.iter().find(|e| e.id == id).unwrap().at;
        let dx = animal[0] - v.player.feet[0];
        let dz = animal[2] - v.player.feet[2];
        v.player.yaw = dx.atan2(-dz);
        v.player.pitch = (-0.92_f32).atan2(dx.hypot(dz));
        let ray = placement::target(&mut v.w, &v.player, v.a.pack.items.belt[0]);
        let aim = Aim {
            feet: v.player.feet,
            direction: v.player.forward().into(),
            slot: 0,
            hit: ray.map(|t| t.hit),
            can_place: ray.is_some_and(|t| t.clear_of(&v.player)),
        };
        let index = v
            .life
            .animal_target(&mut v.w, aim, Some(&v.player))
            .unwrap();
        assert_eq!(v.life.entities[index].id, id);
        let out = v.life.act_from(
            &mut v.w,
            &mut v.a,
            aim,
            false,
            Some(Command::Use),
            Some(&v.player),
        );
        assert!(out.changed.is_none());
        assert_eq!(v.a.interaction.message(v.life.time), Some(Feedback::Fed));
    }
    assert_eq!(v.a.pack.items.belt[0], None);
    v.wait(50);
    assert_eq!(v.a.interaction.message(v.life.time), Some(Feedback::Born));
    assert_eq!(
        v.life
            .entities
            .iter()
            .filter(|e| matches!(e.body, Body::Young(Creature::Sheep)))
            .count(),
        1
    );
    assert_eq!(v.mill().stock, 1);
}

#[test]
fn a_reserved_crop_or_removed_counter_cannot_pay_from_a_distance() {
    let mut v = Visit::new();
    v.trade();
    v.wait(110);
    let first = v.mill().appointment.unwrap();
    let [x, y, _] = first.destination;
    v.w.set(x, y, -8, Block::Air);
    v.wait(5);
    assert_ne!(v.mill().appointment.unwrap().destination, first.destination);
    for _ in 0..180 {
        v.wait(1);
        if v.mill().carrying {
            break;
        }
    }
    assert!(v.mill().carrying);
    v.w.set(26, y, -2, Block::Air);
    v.wait(220);
    assert_eq!(v.mill().stock, 0);
    assert_eq!(v.mill().status, Status::Missing);
    assert!(v.mill().carrying);
    v.w.set(25, y, -2, Block::MillCounter);
    v.wait(150);
    assert_eq!(v.mill().stock, 1);
    assert!(!v.mill().carrying);
    v.w.set(26, y, -2, Block::MillCounter);
    v.wait(5);
    v.a.pack.items.belt[0] = Some(Stack {
        id: 124,
        count: 2,
        meta: 0,
    });
    v.aim([25, y, -2], false);
    assert!(matches!(v.a.trail.notice, Some((Notice::WrongDesk, _))));
    assert_eq!(v.mill().stock, 1);
    v.aim([26, y, -2], false);
    assert_eq!(v.mill().stock, 0);
}

impl Visit {
    fn reload(&mut self) {
        let mut bytes = vec![];
        self.w.snapshot().write_to(&mut bytes).unwrap();
        self.w = World::from_bytes(&bytes).unwrap();
        (self.life, self.a, self.player) = serde_json::from_slice(
            &serde_json::to_vec(&(&self.life, &self.a, &self.player)).unwrap(),
        )
        .unwrap();
    }
    fn hall(&mut self) {
        self.trade();
        println!("Trade on tick {}", self.life.time);
        self.walk(71.5, 0.5);
        assert_eq!(self.a.trail.stage, Stage::Landed);
        println!(
            "Arrived on tick {}, {} air",
            self.life.time, self.a.vitals.air
        );
    }
    fn use_fixture(&mut self, [x, z]: [i32; 2]) -> Outcome {
        self.aim([x, self.y, z], false)
    }
    fn count(&self, id: u16) -> u8 {
        self.a
            .pack
            .items
            .belt
            .iter()
            .chain(&self.a.pack.items.bag)
            .flatten()
            .filter(|s| s.id == id)
            .map(|s| s.count)
            .sum()
    }
}

#[test]
fn choice_survives_a_quit_claims_once_and_unlocks_reusable_travel() {
    use millwater::{COFFER, SUN, TIDE};
    let mut v = Visit::new();
    v.hall();
    // The hall is navigable by shape as well as hue. The seals select,
    // the matching sheaf on the counter confirms.
    v.use_fixture(COFFER);
    assert!(matches!(v.a.trail.notice, Some((Notice::Choose, _))));
    v.use_fixture(SUN);
    v.use_fixture(TIDE);
    v.use_fixture(TIDE);
    assert_eq!(v.a.trail.stage, Stage::Chosen(Reward::Waylamp));
    assert_eq!(v.count(126) + v.count(127), 0);
    v.reload();
    v.use_fixture(COFFER);
    assert_eq!(v.a.trail.stage, Stage::Claimed(Reward::Waylamp));
    v.reload();
    v.use_fixture(COFFER);
    assert_eq!(v.count(126), 1);
    assert_eq!(v.count(127), 0);
    let dest = v.use_fixture(SUN).teleport.unwrap();
    assert_eq!(dest, [28.5, v.y as f32, 0.5]);
    v.walk(16.5, 0.5);
    v.player.slot =
        v.a.pack
            .items
            .belt
            .iter()
            .position(|s| s.is_some_and(|s| s.id == 126))
            .unwrap();
    let lamp = [14, v.y, 0];
    assert_eq!(v.aim([14, v.y - 1, 0], false).changed, Some(lamp));
    assert_eq!(v.w.get(14, v.y, 0), Block::Waylamp);
    assert_eq!(v.count(126), 0);
    v.reload();
    let home = v.aim(lamp, false);
    assert_eq!(home.teleport, Some(dest));
    assert_eq!(v.w.get(14, v.y, 0), Block::Waylamp);
    assert_eq!(v.a.vitals.health, 20);
    println!("Placed a Waylamp and returned on tick {}", v.life.time);
}

#[test]
fn full_pack_backs_out_a_partial_merge_and_blocked_landings_do_not_erase_builds() {
    use millwater::{COFFER, SUN, TIDE};
    let mut v = Visit::new();
    v.hall();
    v.use_fixture(SUN);
    let items = &mut v.a.pack.items;
    items.belt.fill(Some(Stack::one(1)));
    items.bag.fill(Some(Stack::one(1)));
    items.bag[10] = Some(Stack {
        id: 127,
        count: 62,
        meta: 0,
    });
    let before = items.clone();
    v.use_fixture(COFFER);
    assert_eq!(v.a.pack.items, before);
    assert!(matches!(v.a.trail.notice, Some((Notice::MakeRoom, _))));
    v.reload();
    assert_eq!(v.a.trail.stage, Stage::Chosen(Reward::Dayglass));
    v.a.pack.items.belt[3] = None;
    v.use_fixture(COFFER);
    assert_eq!(v.a.trail.stage, Stage::Claimed(Reward::Dayglass));
    assert_eq!(v.count(127), 66);
    for x in 23..=30 {
        for z in 0..=1 {
            v.w.set(x, v.y + 1, z, Block::Stone);
        }
    }
    assert!(v.use_fixture(TIDE).teleport.is_none());
    assert!(matches!(v.a.trail.notice, Some((Notice::NoLanding, _))));
    v.w.set(24, v.y + 1, 1, Block::Air);
    assert_eq!(v.use_fixture(SUN).teleport, Some([24.5, v.y as f32, 1.5]));
    assert_eq!(v.w.get(28, v.y + 1, 0), Block::Stone);
    // Take down the temporary test ceiling over the two building cells.
    for x in 25..=26 {
        v.w.set(x, v.y + 1, 1, Block::Air);
    }
    v.player.slot = 3;
    assert_eq!(v.aim([26, v.y - 1, 1], false).changed, Some([26, v.y, 1]));
    assert_eq!(v.w.get(26, v.y, 1), Block::Dayglass);
    assert_eq!(v.w.light_at([26, v.y + 1, 1], 0), 14);
    assert_eq!(v.count(127), 65);
}

#[test]
fn no_clue_or_skipping_the_dive_does_not_unlock_the_hall() {
    use millwater::{COFFER, TIDE};
    let mut v = Visit::new();
    v.walk(71.5, 0.5);
    v.use_fixture(TIDE);
    assert!(matches!(v.a.trail.notice, Some((Notice::NeedClue, _))));
    v.use_fixture(COFFER);
    assert_eq!(v.count(126), 0);
    v.player.relocate([26.5, v.y as f32, 0.5]);
    v.a.pack.items.belt[0] = Some(Stack {
        id: 124,
        count: 2,
        meta: 0,
    });
    v.use_fixture(millwater::COUNTER);
    v.player.relocate([71.5, v.y as f32, 0.5]);
    v.wait(1);
    v.use_fixture(TIDE);
    assert!(matches!(v.a.trail.notice, Some((Notice::NeedCrossing, _))));
    v.use_fixture(COFFER);
    assert_eq!(v.count(126), 0);
    for _ in 0..80 {
        v.aim([72, v.y, -2], true);
    }
    assert_eq!(v.w.get(72, v.y, -2), Block::TideSeal);
}

#[test]
fn fresh_worlds_offer_no_route_trade_or_reward() {
    use rustcraft_voxel::Generator;
    for seed in [64, 3905553] {
        for g in [Generator::CURRENT, Generator::WILDERNESS] {
            let mut world = World::with_generator(seed, g);
            let mut actor = Explorer::default();
            let mut life = Life::default();
            for x in [0, 26, 42, 72, 74] {
                let feet = [x as f32 + 0.5, (millwater::deck(seed) + 1) as f32, 0.5];
                life.tick(&mut world, &[feet]);
                life.tick_actor(&mut world, &mut actor, feet, false);
                assert!(life.mill.is_none());
                assert!(
                    actor
                        .millwater_hint(&world, feet, Block::MillCounter)
                        .is_none()
                );
                assert!(actor.trail.notice.is_none());
                assert_eq!(actor.trail.stage, Stage::Wharf);
                assert!(
                    !actor
                        .pack
                        .items
                        .belt
                        .iter()
                        .flatten()
                        .any(|s| Block::is_legacy_item(s.id))
                );
            }
        }
    }
    assert!(rustcraft_survival::creative::search("").all(|(_, s, _)| !Block::is_legacy_item(s.id)));
}
