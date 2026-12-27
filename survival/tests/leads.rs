use rustcraft_survival::{CraftGrid, Inventory, Stack, creative, item};
use rustcraft_survival::{
    life::{Aim, Body, Command, Creature, Explorer, LeadView, Life},
    progress::Mode,
};
use rustcraft_voxel::{Block, World, player::Player, vehicles::VehicleKind};

#[path = "leads/flight.rs"]
mod flight;
#[path = "leads/sling.rs"]
mod sling;

const FEET: [f32; 3] = [0.5, 109., 0.5];
const COW: [f32; 3] = [0.5, 109., -2.5];

fn paddock() -> (Life, World, Explorer) {
    let mut life = Life::default();
    life.rules.spawn_animals = false;
    life.rules.spawn_monsters = false;
    let mut w = World::new(25);
    for x in -6..=6 {
        for z in -8..=24 {
            w.set(x, 108, z, Block::Stone);
            for y in 109..=113 {
                w.set(x, y, z, Block::Air);
            }
        }
    }
    let mut actor = Explorer::default();
    actor.pack.items.belt[0] = Some(Stack::one(420));
    (life, w, actor)
}

fn aim(feet: [f32; 3], target: [f32; 3]) -> Aim {
    let [x, y, z] = feet;
    let d = [target[0] - x, target[1] - y - 1.62, target[2] - z];
    let length = d.iter().map(|v| v * v).sum::<f32>().sqrt();
    Aim {
        feet,
        direction: d.map(|x| x / length),
        slot: 0,
        hit: None,
        can_place: false,
    }
}

fn at(feet: [f32; 3], mut target: [f32; 3]) -> Aim {
    target[1] += 0.42;
    aim(feet, target)
}

fn ropes(life: &Life, a: &Explorer, feet: [f32; 3]) -> Vec<LeadView> {
    life.lead_views(&life.visible(feet), a, feet, [])
}

fn drops(life: &Life) -> u32 {
    life.entities
        .iter()
        .map(|e| match e.body {
            Body::Drop(Stack { id: 420, count, .. }) => u32::from(count),
            _ => 0,
        })
        .sum()
}

fn save(l: &Life) -> Life {
    serde_json::from_slice(&serde_json::to_vec(l).unwrap()).unwrap()
}

#[test]
fn walking_a_cow_through_a_checkpoint_and_recovering_one_lead() {
    let (mut l, mut w, mut a) = paddock();
    let mut feet = FEET;
    l.entity(COW, Body::Creature(Creature::Cow), 10);
    l.act(&mut w, &mut a, at(feet, COW), false, Some(Command::Use));
    assert!(a.pack.items.belt[0].is_none());
    assert_eq!(ropes(&l, &a, feet).len(), 1);
    assert!(ropes(&l, &a, feet)[0].local);
    l.act(
        &mut w,
        &mut a,
        at(feet, COW),
        false,
        Some(Command::RepeatUse),
    );
    for step in 0..120 {
        if step == 55 {
            l = save(&l);
        }
        if step < 80 {
            feet[2] += 0.20;
        }
        l.tick(&mut w, &[feet]);
        let rope = ropes(&l, &a, feet);
        assert_eq!(rope.len(), 1, "step {step}");
        assert!((rope[0].from[2] - feet[2]).abs() < 7.);
    }
    let p = l.entities[0].at;
    assert!(p[2] > 12., "{p:?}");
    l.act(&mut w, &mut a, at(feet, p), false, Some(Command::Use));
    assert!(ropes(&l, &a, feet).is_empty());
    assert_eq!(drops(&save(&l)), 1);
    l.tick(&mut w, &[feet]);
    assert_eq!(drops(&l), 1);
}

#[test]
fn multiple_animals_can_share_a_post_without_consuming_another_coil() {
    for fence in [Block::Fence, Block::NetherFence] {
        let (mut l, mut w, mut a) = paddock();
        a.pack.items.belt[0].as_mut().unwrap().count = 2;
        for (kind, p) in [(Creature::Cow, COW), (Creature::Sheep, [2.5, 109., 0.5])] {
            l.entity(p, Body::Creature(kind), 10);
            l.act(&mut w, &mut a, at(FEET, p), false, Some(Command::Use));
        }
        assert_eq!(ropes(&l, &a, FEET).len(), 2);
        assert!(a.pack.items.belt[0].is_none());
        w.set(-2, 109, 0, fence);
        let mut hit = at(FEET, [-1.5, 109., 0.5]);
        hit.hit = Some(([-2, 109, 0], [-1, 109, 0]));
        for tied in [true, false, true] {
            l.act(&mut w, &mut a, hit, false, Some(Command::Use));
            l = save(&l);
            let lines = ropes(&l, &a, FEET);
            assert_eq!(lines.len(), 2);
            assert!(
                lines
                    .iter()
                    .all(|line| line.knot == tied && line.local != tied)
            );
        }
        for _ in 0..200 {
            l.tick(&mut w, &[[0., 109., 23.]]);
        }
        assert_eq!(ropes(&l, &a, FEET).len(), 2);
        w.set(-2, 109, 0, Block::Air);
        l.tick(&mut w, &[FEET]);
        l.tick(&mut w, &[FEET]);
        assert_eq!(drops(&l), 2);
        assert!(ropes(&l, &a, FEET).is_empty());
    }
}

#[test]
fn an_unsupported_or_obstructed_target_cannot_spend_a_lead() {
    for kind in [Creature::Zombie, Creature::Villager, Creature::Cow] {
        let (mut l, mut w, mut a) = paddock();
        l.entity(COW, Body::Creature(kind), 10);
        let mut hit = at(FEET, COW);
        if kind == Creature::Cow {
            for y in 109..112 {
                w.set(0, y, -1, Block::Stone);
            }
            hit.hit = Some(([0, 110, -1], [0, 110, 0]));
        }
        l.act(&mut w, &mut a, hit, false, Some(Command::Use));
        assert_eq!(a.pack.items.belt[0], Some(Stack::one(420)));
        assert!(ropes(&l, &a, FEET).is_empty());
    }
}

#[test]
fn creative_never_duplicates_leads_and_shears_detach_before_shearing() {
    for mode in [Mode::Creative, Mode::Survival] {
        let (mut l, mut w, mut a) = paddock();
        a.mode = mode;
        l.entity(COW, Body::Creature(Creature::Sheep), 10);
        let hit = at(FEET, COW);
        l.act(&mut w, &mut a, hit, false, Some(Command::Use));
        assert_eq!(a.pack.items.belt[0].is_some(), mode == Mode::Creative);
        a.pack.items.belt[0] = Some(Stack::one(359));
        l.act(&mut w, &mut a, hit, false, Some(Command::Use));
        assert_eq!(drops(&l), u32::from(mode != Mode::Creative));
        assert!(ropes(&l, &a, FEET).is_empty());
        assert_eq!(l.visible(FEET)[0].fleece & 16, 0);
        assert_eq!(
            a.pack.items.belt[0].unwrap().damage(),
            u16::from(mode != Mode::Creative)
        );
    }
}

#[test]
fn a_vertical_tether_catches_the_animal_and_a_longer_gap_snaps_it() {
    let (mut l, mut w, mut a) = paddock();
    l.entity(COW, Body::Creature(Creature::Cow), 10);
    l.act(&mut w, &mut a, at(FEET, COW), false, Some(Command::Use));
    let high = [0.5, 119., -2.5];
    for _ in 0..30 {
        l.tick(&mut w, &[high]);
    }
    assert!((l.entities[0].at[1] - 112.).abs() < 0.01);
    l.tick(&mut w, &[[0.5, 125., -2.5]]);
    assert!(ropes(&l, &a, FEET).is_empty());
    assert_eq!(drops(&l), 1);
}

#[test]
fn sneak_can_transfer_a_link_to_a_second_mob_without_creating_a_cycle() {
    let (mut l, mut w, mut a) = paddock();
    l.entity(COW, Body::Creature(Creature::Cow), 10);
    let pig = [2.5, 109., 0.5];
    l.entity(pig, Body::Creature(Creature::Pig), 10);
    let mut p = Player::new(w.seed());
    p.relocate(FEET);
    l.act(&mut w, &mut a, at(FEET, COW), false, Some(Command::Use));
    p.sneaking = true;
    l.act_from(
        &mut w,
        &mut a,
        at(FEET, COW),
        false,
        Some(Command::Use),
        Some(&p),
    );
    assert!(ropes(&l, &a, FEET)[0].local);
    l.act_from(
        &mut w,
        &mut a,
        at(FEET, pig),
        false,
        Some(Command::Use),
        Some(&p),
    );
    let rope = ropes(&save(&l), &a, FEET)[0];
    assert!(!rope.local && !rope.knot);
    assert_eq!(rope.to[0], pig[0]);
    assert_eq!(drops(&l), 0);
}

#[test]
fn boats_and_creatures_with_the_same_internal_number_keep_separate_links() {
    let (mut l, mut w, mut a) = paddock();
    for x in 1..=6 {
        for z in -1..=1 {
            w.set(x, 108, z, Block::Water);
        }
    }
    let pos = [2, 108, 0];
    l.fleet
        .launch(&mut w, VehicleKind::Boat, pos, [1., 0., 0.])
        .unwrap();
    l.entity(COW, Body::Young(Creature::Cow), 10);
    a.pack.items.belt[0].as_mut().unwrap().count = 2;
    let boat = l.fleet.views().next().unwrap();
    assert_eq!(l.entities[0].id, boat.id);
    for target in [COW, boat.at] {
        l.act(&mut w, &mut a, at(FEET, target), false, Some(Command::Use));
    }
    assert_eq!(ropes(&l, &a, FEET).len(), 2);
    assert!(a.mount.is_none());
    for _ in 0..18 {
        l.tick(&mut w, &[[6.5, 109., 0.5]]);
    }
    assert!(l.fleet.views().next().unwrap().at[0] > 3.);
    assert_eq!(ropes(&l, &a, FEET).len(), 2);
}

#[test]
fn all_supported_species_and_their_young_can_be_led() {
    use Creature::*;
    for kind in [
        Sheep, Cow, Pig, Chicken, Wolf, Mooshroom, SnowGolem, Squid, GlowSquid,
    ] {
        for young in [false, true] {
            if young && matches!(kind, SnowGolem | Squid) {
                continue;
            }
            let (mut l, mut w, mut a) = paddock();
            l.entity(
                COW,
                if young {
                    Body::Young(kind)
                } else {
                    Body::Creature(kind)
                },
                10,
            );
            let hit = aim(
                FEET,
                [COW[0], COW[1] + if young { 0.23 } else { 0.5 }, COW[2]],
            );
            l.act(&mut w, &mut a, hit, false, Some(Command::Use));
            let mut l = save(&l);
            assert_eq!(ropes(&l, &a, FEET).len(), 1, "{kind:?}, young {young}");
            assert_eq!(a.pack.items.belt[0], None);
            l.act(&mut w, &mut a, hit, false, Some(Command::Use));
            assert_eq!(drops(&l), 1);
        }
    }
}

#[test]
fn a_knot_has_its_own_hit_box_and_can_be_cut_only_once() {
    for projectile in [None, Some(false), Some(true)] {
        let (mut l, mut w, mut a) = paddock();
        l.entity(COW, Body::Creature(Creature::Cow), 10);
        l.act(&mut w, &mut a, at(FEET, COW), false, Some(Command::Use));
        let post = [-2, 109, 0];
        w.set(-2, 109, 0, Block::Fence);
        let mut click = aim(FEET, [-1.5, 109.8125, 0.5]);
        click.hit = Some((post, [-1, 109, 0]));
        l.act(&mut w, &mut a, click, false, Some(Command::Use));
        assert!(ropes(&l, &a, FEET)[0].knot);
        // The outer edge of the knot extends past the post itself.
        if let Some(missile) = projectile {
            w.set(-1, 109, 0, Block::Stone);
            l.entity(
                [0.5, 109.8125, 0.66],
                Body::Thrown {
                    velocity: [-2.5, 0., 0.],
                    item: 332,
                },
                1,
            );
            l.tick(&mut w, &[FEET]);
            assert_eq!(drops(&l), 0);
            w.set(-1, 109, 0, Block::Air);
            for z in [0.75, 0.66, 0.66] {
                l.entity(
                    [0.5, 109.8125, z],
                    if missile {
                        Body::Missile {
                            velocity: [-2.5, 0., 0.],
                            arrow: false,
                        }
                    } else {
                        Body::Thrown {
                            velocity: [-2.5, 0., 0.],
                            item: 332,
                        }
                    },
                    1,
                );
                l.tick(&mut w, &[FEET]);
                assert_eq!(drops(&l), u32::from(z < 0.7));
            }
        } else {
            let mut base = aim(FEET, [-1.5, 109.12, 0.5]);
            base.hit = click.hit;
            l.act(&mut w, &mut a, base, false, Some(Command::Attack));
            assert_eq!(drops(&l), 0);
            let edge = aim(FEET, [-1.5, 109.8125, 0.66]);
            l.act(&mut w, &mut a, edge, false, Some(Command::Attack));
            l.act(&mut w, &mut a, edge, false, Some(Command::Attack));
        }
        assert!(ropes(&l, &a, FEET).is_empty());
        assert_eq!(drops(&l), 1);
        assert_eq!(w.get(-2, 109, 0), Block::Fence);
    }
}

#[test]
fn leaving_a_cow_with_another_player_does_not_untie_or_take_it_away() {
    let (mut l, mut w, mut a) = paddock();
    a.owner = 41;
    l.entity(COW, Body::Creature(Creature::Cow), 10);
    l.act(&mut w, &mut a, at(FEET, COW), false, Some(Command::Use));
    let mut visitor = Explorer::default();
    visitor.owner = 55;
    visitor.pack.items.belt[0] = Some(Stack::one(296));
    let mut p = Player::in_world(&w);
    p.relocate([0.5, 109., 3.5]);
    for step in 0..350 {
        if step < 140 {
            p.feet[2] += 0.08;
        }
        if step == 80 {
            l = save(&l);
        }
        l.tick_players(&mut w, [(&visitor, &p)]);
    }
    assert!(l.entities[0].at[2] < COW[2] + 4., "{:?}", l.entities[0].at);
    p.relocate(FEET);
    l.tick_players(&mut w, [(&a, &p)]);
    assert!(ropes(&l, &a, FEET)[0].local);
    assert_eq!(drops(&l), 0);
}

#[test]
fn five_strings_make_two_coils_at_a_table() {
    assert_eq!(item(420).map(|i| (i.name, i.limit)), Some(("Lead", 64)));
    let mut leads = creative::search("Lead");
    let (_, full, name) = leads.next().unwrap();
    assert_eq!((name.as_str(), full.id, full.count), ("Lead", 420, 64));
    assert!(leads.next().is_none());
    for pattern in [[0, 1, 3, 4, 8], [1, 2, 4, 5, 6]] {
        let mut grid = CraftGrid::default();
        let mut inventory = Inventory::default();
        for i in pattern {
            grid.slots[i] = Some(Stack::one(287));
        }
        assert!(grid.result(false).is_none());
        let mut pair = Stack::one(420);
        pair.count = 2;
        assert_eq!(grid.collect(true, &mut inventory), Some(pair));
        assert_eq!(inventory.belt[0], Some(pair));
        assert!(grid.slots.iter().all(Option::is_none));
    }
}
