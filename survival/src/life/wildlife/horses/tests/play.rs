//! Exercise the public player actions as well as the underlying horse.
use super::*;
use crate::life::{Aim, Body, Command, Creature, Explorer, Life, Ride, Station};
use crate::progress::Mode;
use rustcraft_voxel::player::Player;

const FEET: Point = [0.5, 109., 2.5];
const PLACE: Point = [0.5, 109., -0.5];

fn yard() -> (Life, World, Explorer) {
    let mut w = World::new(25);
    let mut life = Life::default();
    life.rules.spawn_animals = false;
    life.rules.spawn_monsters = false;
    // Entity-count fixtures need an isolated floor. A generated spring
    // far below the pen can now wash moss off a bank and spawn drops.
    for x in -1..=0 {
        for z in -2..=1 {
            w.install(
                rustcraft_voxel::ChunkPos { x, z },
                rustcraft_voxel::Column::empty_for(w.generator()),
            );
        }
    }
    for x in -7..8 {
        for z in -21..19 {
            w.set(x, 108, z, Block::Stone);
        }
    }
    (life, w, Explorer::default())
}

fn aim(feet: Point, at: Point) -> Aim {
    let dir = [
        at[0] - feet[0],
        at[1] + 0.8 - feet[1] - 1.62,
        at[2] - feet[2],
    ];
    let length = dir.iter().map(|v| v * v).sum::<f32>().sqrt();
    Aim {
        feet,
        direction: dir.map(|v| v / length),
        hit: None,
        slot: 0,
        can_place: false,
    }
}

fn add(l: &mut Life, at: Point, young: bool) -> u64 {
    l.horse_arrival(at, young, Coat::from_code(23).unwrap(), wild().traits);
    l.entities.last().unwrap().id
}

fn entity(l: &Life, id: u64) -> &crate::life::Entity {
    l.entities.iter().find(|e| e.id == id).unwrap()
}

fn checkpoint(l: &Life, a: &Explorer) -> (Life, Explorer) {
    serde_json::from_slice(&serde_json::to_vec(&(l, a)).unwrap()).unwrap()
}

fn drops(l: &Life, s: Stack) -> usize {
    l.entities
        .iter()
        .filter(|e| matches!(e.body,Body::Drop(d) if d==s))
        .count()
}

#[test]
fn live_egg_checks_full_width_and_reaches_finite_care_and_taming() {
    let (mut life, mut w, mut a) = yard();
    life.rules.spawn_animals = true;
    let mut target = aim(FEET, PLACE);
    target.hit = Some(([0, 108, -1], [0, 109, -1]));
    target.can_place = true;
    let egg = Stack {
        meta: 100,
        ..Stack::one(383)
    };
    a.pack.items.belt[0] = Some(egg);
    // Center is clear but the horse's right flank would be inside the wall.
    w.set(1, 109, -1, Block::Stone);
    life.act(&mut w, &mut a, target, false, Some(Command::Use));
    assert!(life.entities.is_empty());
    assert_eq!(a.pack.items.belt[0], Some(egg));
    w.set(1, 109, -1, Block::Air);
    life.act(&mut w, &mut a, target, false, Some(Command::Use));
    assert!(a.pack.items.belt[0].is_none());
    assert_eq!(life.entities.len(), 1);
    let id = life.entities[0].id;
    let e = entity(&life, id);
    assert!(matches!(e.body, Body::Creature(Creature::Horse)));
    assert_eq!(e.health, life.horses[&id].traits.health);
    assert!(e.form.horse().is_some());
    let traits = life.horses[&id].traits;
    life.rules.spawn_animals = false;
    a.pack.items.belt[0] = Some(Stack {
        count: 10,
        ..Stack::one(322)
    });
    for _ in 0..10 {
        life.act(&mut w, &mut a, aim(FEET, PLACE), false, Some(Command::Use));
    }
    assert_eq!(life.horses[&id].temper, 100);
    assert!(a.pack.items.belt[0].is_none());
    assert!(!life.environment.love.contains_key(&id));
    let outcome = life.act(&mut w, &mut a, aim(FEET, PLACE), false, Some(Command::Use));
    let mut feet = outcome.teleport.expect("empty hand mount");
    assert!(matches!(a.mount,Some(Ride::Horse(i)) if i==id));
    for tick in 0..2000 {
        if tick == 1 {
            (life, a) = checkpoint(&life, &a);
        }
        life.tick(&mut w, &[feet]);
        let step = life.act(&mut w, &mut a, aim(feet, PLACE), false, None);
        feet = step.teleport.expect("ride followed");
        if life.horses[&id].tamer.is_some() {
            break;
        }
    }
    assert_eq!(life.horses[&id].tamer, Some(a.owner));
    life.record_progress(&mut a, FEET);
    assert!(a.journal.has(crate::progress::Goal::Tame));
    assert_eq!(life.horses[&id].traits, traits);
    assert!(
        !life.environment.owner.contains_key(&id),
        "horses do not use wolf ownership"
    );
}

fn ride(samples: usize) -> Vec<(Point, Point, u8)> {
    let (mut l, mut w, mut a) = yard();
    let id = add(&mut l, PLACE, false);
    *l.horses.get_mut(&id).unwrap() = tame();
    let mut player = Player::new(25);
    player.relocate(FEET);
    player.yaw = 0.;
    a.pack.items.belt[0] = Some(Stack::one(329));
    l.act(&mut w, &mut a, aim(FEET, PLACE), false, Some(Command::Use));
    assert!(a.pack.items.belt[0].is_none());
    let mount = l.act(&mut w, &mut a, aim(FEET, PLACE), false, Some(Command::Use));
    player.relocate(mount.teleport.unwrap());
    let mut trace = vec![];
    for t in 0..35 {
        let walk = if t < 20 { [0., 1.] } else { [0.; 2] };
        let jump = t < 10;
        for _ in 0..samples {
            a.move_player(&mut w, &mut player, walk, jump, false, false)
                .apply(&mut a);
            l.control_horse(&a, &player, Some((walk, jump)));
        }
        l.tick_players(&mut w, [(&a, &player)]);
        l.tick_avatar(&mut w, &mut a, &mut player, t < 20);
        let step = l.act_from(
            &mut w,
            &mut a,
            aim(player.feet, PLACE),
            false,
            None,
            Some(&player),
        );
        player.relocate(step.teleport.expect("attached seat"));
        let q = entity(&l, id).at;
        assert_eq!([q[0], q[1] + SEAT, q[2]], player.feet);
        trace.push((q, player.feet, l.horses[&id].charged()));
        if t == 13 {
            (l, a) = checkpoint(&l, &a);
            assert_eq!(l.horses[&id].rider(), Some(a.owner));
        }
    }
    let landing = entity(&l, id).at;
    assert!((PLACE[2] - landing[2] - 9.71325).abs() < 0.0001);
    assert_eq!(landing[1], PLACE[1]);
    let peak = trace
        .iter()
        .map(|(q, _, _)| q[1] - PLACE[1])
        .fold(0., f32::max);
    assert!((peak - 3.1242).abs() < 0.0002);
    trace
}

#[test]
fn occupied_horse_gets_one_step_at_either_input_rate() {
    assert_eq!(ride(1), ride(3));
}

#[test]
fn tied_and_handheld_ropes_survive_save_and_yield_one_reusable_lead() {
    for young in [false, true] {
        let (mut l, mut w, mut a) = yard();
        let id = add(&mut l, PLACE, young);
        a.pack.items.belt[0] = Some(Stack::one(420));
        l.act(&mut w, &mut a, aim(FEET, PLACE), false, Some(Command::Use));
        assert!(a.pack.items.belt[0].is_none());
        let mut feet = FEET;
        for step in 0..70 {
            feet[2] += 0.12;
            if step == 23 {
                (l, a) = checkpoint(&l, &a);
            }
            l.tick(&mut w, &[feet]);
            assert_eq!(l.lead_views(&l.visible(feet), &a, feet, []).len(), 1);
        }
        assert!(entity(&l, id).at[2] > PLACE[2] + 4.);
        let fence = [-2, 109, feet[2].floor() as i32];
        w.set(fence[0], fence[1], fence[2], Block::Fence);
        let mut knot = aim(feet, [-1.5, 109., feet[2]]);
        knot.hit = Some((fence, [-1, 109, fence[2]]));
        l.act(&mut w, &mut a, knot, false, Some(Command::Use));
        (l, a) = checkpoint(&l, &a);
        assert!(l.lead_views(&l.visible(feet), &a, feet, [])[0].knot);
        w.set(fence[0], fence[1], fence[2], Block::Air);
        for _ in 0..3 {
            l.tick(&mut w, &[feet]);
        }
        assert_eq!(drops(&l, Stack::one(420)), 1);
        assert!(l.lead_views(&l.visible(feet), &a, feet, []).is_empty());
        assert!(a.mount.is_none());
    }
}

#[test]
fn attack_respects_occlusion_protection_and_a_single_equipment_drop() {
    for material in [None, Some(Armor::Diamond), Some(Armor::Netherite)] {
        let (mut l, mut w, mut a) = yard();
        let id = add(&mut l, PLACE, false);
        let h = l.horses.get_mut(&id).unwrap();
        h.tamer = Some(27);
        assert!(h.equip(Stack::one(329), false));
        if let Some(plate) = material {
            assert!(h.equip(Stack::one(plate as u16), false));
        }
        a.pack.items.belt[0] = Some(Stack::one(267));
        let mut blocked = aim(FEET, PLACE);
        blocked.hit = Some(([0, 110, 1], [0, 110, 2]));
        w.set(0, 110, 1, Block::Stone);
        l.act(&mut w, &mut a, blocked, false, Some(Command::Attack));
        let hp = entity(&l, id).health;
        assert_eq!(hp, 25);
        w.set(0, 110, 1, Block::Air);
        l.act(
            &mut w,
            &mut a,
            aim(FEET, PLACE),
            false,
            Some(Command::Attack),
        );
        let (lost, scale) = match material {
            None => (6, 1.),
            Some(Armor::Diamond) => (3, 1.),
            Some(Armor::Netherite) => (1, 0.9),
            _ => unreachable!(),
        };
        assert_eq!(hp - entity(&l, id).health, lost);
        let distance = (entity(&l, id).at[2] - PLACE[2]).abs();
        let expected = 0.4 * scale * aim(FEET, PLACE).direction[2].abs();
        assert!((distance - expected).abs() < 0.0001);
        (l, a) = checkpoint(&l, &a);
        l.entities.iter_mut().find(|e| e.id == id).unwrap().health = 0;
        for _ in 0..2 {
            l.tick(&mut w, &[FEET]);
        }
        assert!(!l.horses.contains_key(&id));
        assert_eq!(drops(&l, Stack::one(329)), 1);
        if let Some(plate) = material {
            assert_eq!(drops(&l, Stack::one(plate as u16)), 1);
        }
        assert!(a.mount.is_none());
    }
}

#[test]
fn foal_rejects_gear_and_drops_no_items_and_no_experience() {
    let (mut l, mut w, mut a) = yard();
    let id = add(&mut l, PLACE, true);
    for item in [329, 512, 419] {
        a.pack.items.belt[0] = Some(Stack::one(item));
        l.act(&mut w, &mut a, aim(FEET, PLACE), false, Some(Command::Use));
        assert_eq!(a.pack.items.belt[0], Some(Stack::one(item)));
        assert_eq!(l.horses[&id].tack, Tack::default());
    }
    l.entities[0].health = 1;
    a.pack.items.belt[0] = Some(Stack::one(267));
    l.act(
        &mut w,
        &mut a,
        aim(FEET, PLACE),
        false,
        Some(Command::Attack),
    );
    l.tick(&mut w, &[FEET]);
    assert!(l.entities.is_empty());
    assert!(l.encounter.view(FEET).rewards.is_empty());
}

#[test]
fn an_untracked_crowd_cannot_spend_a_saddle_or_mount_an_invisible_horse() {
    let (mut l, mut w, mut a) = yard();
    for _ in 0..Life::VIEW_LIMIT {
        l.entity([1.5, 109., 2.5], Body::Creature(Creature::Chicken), 4);
    }
    let id = add(&mut l, PLACE, false);
    l.horses.get_mut(&id).unwrap().tamer = Some(1);
    assert!(l.visible(FEET).iter().all(|e| e.id != id));
    for mode in [Mode::Survival, Mode::Creative] {
        a.mode = mode;
        for stack in [Some(Stack::one(329)), None] {
            a.pack.items.belt[0] = stack;
            l.act(&mut w, &mut a, aim(FEET, PLACE), false, Some(Command::Use));
            assert_eq!(a.pack.items.belt[0], stack);
            assert!(a.mount.is_none());
            assert_eq!(a.station, Station::Closed);
            assert_eq!(l.horses[&id].tack, Tack::default());
        }
    }
}

mod birth;
mod cargo;
mod equines;

mod camel;
mod flight;
mod harness;
mod pasture;
mod strider;
mod tack;
