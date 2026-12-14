use rustcraft_survival::{
    Difficulty, Stack,
    life::{
        Aim, Command, Explorer, Life, Outcome,
        mill::{Notice, Status},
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
        let mut world = World::new(seed);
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
        let w = World::new(64);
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
        assert!(self.a.trail.lead);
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
    use rustcraft_survival::life::{Body, Creature};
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
        let aim = Aim {
            feet: v.player.feet,
            direction: v.player.forward().into(),
            slot: 0,
            hit: v
                .player
                .target(&mut v.w)
                .map(|h| (h.cell.into(), h.previous.into())),
            can_place: false,
        };
        v.life.act_from(
            &mut v.w,
            &mut v.a,
            aim,
            false,
            Some(Command::Use),
            Some(&v.player),
        );
    }
    assert_eq!(v.a.pack.items.belt[0], None);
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
