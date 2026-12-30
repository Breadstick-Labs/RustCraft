use super::*;
use crate::{
    progress::{Goal, Mode},
    travel::Dimension,
};
use rustcraft_voxel::Generator;

const AIM: Aim = Aim {
    feet: [1.5, 80., 1.5],
    direction: [1., 0., 0.],
    slot: 0,
    hit: None,
    can_place: false,
};

fn dock() -> (World, Life, Explorer) {
    let mut w = World::with_generator(57, Generator::Void);
    for x in 0..12 {
        w.set(x, 79, 1, Block::Stone);
    }
    let mut a = Explorer {
        owner: 15,
        ..Default::default()
    };
    a.pack.items.belt[0] = Some(Stack::one(346));
    (w, Life::default(), a)
}

fn use_rod(w: &mut World, life: &mut Life, a: &mut Explorer) {
    life.act(w, a, AIM, false, Some(Command::Use));
}

fn check(life: &Life) -> std::io::Result<()> {
    Life::check_actors([(Dimension::Overworld, life)].into_iter()).map(|_| ())
}

#[test]
fn a_line_follows_the_first_mob_by_handle_across_a_checkpoint_and_pulls_once() {
    let (mut w, mut life, mut a) = dock();
    let kind = Creature::Cow;
    for x in [7.5, 6.5] {
        life.entity([x, 80., 1.5], Body::Creature(kind), kind.max_hp());
    }
    let id = life.entities[1].id;
    use_rod(&mut w, &mut life, &mut a);
    assert_eq!(life.fishing_hooks[&a.owner], id);
    let line = life.furnishings.lines[&a.owner];
    assert!(line.hooked() && !line.biting(0));
    assert_eq!(line.position(17), line.float);
    assert_eq!(a.pack.items.belt[0], Some(Stack::one(346)));
    let mut life: Life = serde_json::from_slice(&serde_json::to_vec(&life).unwrap()).unwrap();
    check(&life).unwrap();
    life.entities.swap(0, 1);
    life.entities[0].at[0] = 5.5;
    life.tick_furnishings(&mut w, &[AIM.feet]);
    life.follow_hooks();
    assert_eq!(life.furnishings.lines[&a.owner].float[0], 5.5);
    use_rod(&mut w, &mut life, &mut a);
    assert_eq!(life.entities[0].at, [5.1, 80., 1.5]);
    assert_eq!(life.entities[0].health, kind.max_hp());
    assert_eq!(life.entities[1].at[0], 7.5);
    assert_eq!(life.entities.len(), 2);
    assert_eq!(a.pack.items.belt[0].unwrap().damage(), 5);
    assert!(!a.journal.has(Goal::CatchFish));
    assert!(life.furnishings.lines.is_empty() && life.fishing_hooks.is_empty());
    assert!(life.alchemy.approaches.is_empty() && life.alchemy.closed_water.is_empty());
    check(&life).unwrap();
}

#[test]
fn an_offhand_pull_preserves_the_stack_thrower_delay_and_initial_motion() {
    let (mut w, mut life, mut a) = dock();
    a.gear.offhand = a.pack.items.belt[0].take();
    let stack = Stack::checked(264, 0, 7).unwrap();
    life.drop_stack([6.5, 80.7, 1.5], stack);
    let id = life.entities[0].id;
    life.entities[0].age = 11;
    life.pickups.toss(id, AIM.direction, 987);
    use_rod(&mut w, &mut life, &mut a);
    assert_eq!(life.fishing_hooks[&a.owner], id);
    use_rod(&mut w, &mut life, &mut a);
    assert_eq!(a.gear.offhand.unwrap().damage(), 3);
    assert!(a.pack.items.belt[0].is_none());
    assert_eq!(life.entities.len(), 1);
    let e = &mut life.entities[0];
    assert!(!life.pickups.available(e));
    life.pickups.advance(&mut w, e);
    assert_eq!(e.at[0], 6.25);
    assert!(matches!(e.body, Body::Drop(s) if s == stack));
    assert_eq!(e.id, id);
    assert!(!life.pickups.available(e));
    check(&life).unwrap();
}

#[test]
fn reeling_a_dropped_fish_checks_the_stack_at_retrieval_even_with_a_free_rod() {
    for mode in [Mode::Survival, Mode::Creative] {
        for (id, expected) in [
            (349, true),
            (515, true),
            (516, true),
            (518, true),
            (350, false),
            (517, false),
            (520, false),
        ] {
            let (mut w, mut life, mut a) = dock();
            a.mode = mode;
            life.drop_stack([6.5, 80.7, 1.5], Stack::one(id));
            use_rod(&mut w, &mut life, &mut a);
            assert!(life.furnishings.lines[&a.owner].hooked());
            assert!(!a.journal.has(Goal::CatchFish));
            use_rod(&mut w, &mut life, &mut a);
            assert_eq!(a.journal.has(Goal::CatchFish), expected, "{mode:?} {id}");
            assert_eq!(
                a.pack.items.belt[0].unwrap().damage(),
                if mode == Mode::Creative { 0 } else { 3 }
            );
            assert_eq!(life.entities.len(), 1);
        }
    }
}

#[test]
fn a_quiet_cast_and_reel_require_an_intact_rod_and_an_actual_use() {
    for action in ["cast", "wall", "reel", "break", "switch", "tick"] {
        let (mut w, mut life, mut a) = dock();
        let mut p = rustcraft_voxel::player::Player::from_pose(AIM.feet, 0., 0., 0);
        w.set(1, 80, 3, Block::SculkSensor);
        life.entity([6.5, 80., 1.5], Body::Creature(Creature::Cow), 10);
        if action == "wall" {
            w.set(4, 81, 1, Block::Glass);
        } else if action != "cast" {
            if action == "break" {
                let rod = a.pack.items.belt[0].as_mut().unwrap();
                rod.set_damage(rod.durability().unwrap().total - 5);
            }
            use_rod(&mut w, &mut life, &mut a);
            assert!(life.furnishings.lines[&a.owner].hooked());
            assert!(!a.journal.has(Goal::AvoidVibration));
        }
        p.sneaking = true;
        if action == "tick" {
            p.slot = 1;
            life.tick_avatar(&mut w, &mut a, &mut p, false);
        } else {
            let mut aim = AIM;
            aim.slot = usize::from(action == "switch");
            life.act_from(&mut w, &mut a, aim, false, Some(Command::Use), Some(&p));
        }
        assert_eq!(
            life.furnishings.lines.contains_key(&a.owner),
            action == "cast",
            "{action}"
        );
        assert_eq!(
            a.pack.items.belt[0].is_none(),
            action == "break",
            "{action}"
        );
        assert_eq!(
            a.journal.has(Goal::AvoidVibration),
            matches!(action, "cast" | "reel"),
            "{action}"
        );
    }
}

#[test]
fn a_solid_or_water_surface_intercepts_the_cast_before_a_mob() {
    let (mut w, mut life, mut a) = dock();
    life.entity([6.5, 80., 1.5], Body::Creature(Creature::Cow), 10);
    w.set(4, 81, 1, Block::Glass);
    use_rod(&mut w, &mut life, &mut a);
    assert!(life.furnishings.lines.is_empty() && life.fishing_hooks.is_empty());
    for x in 2..=5 {
        for z in 0..=2 {
            w.set(x, 81, z, Block::Water);
        }
    }
    use_rod(&mut w, &mut life, &mut a);
    let line = life.furnishings.lines[&a.owner];
    assert!(!line.hooked() && line.in_water(&mut w));
    assert!(life.fishing_hooks.is_empty());
    assert!(life.alchemy.approaches.contains_key(&a.owner));
}

#[test]
fn a_late_wall_lost_target_or_range_break_cancels_without_loot_or_wear() {
    for cause in 0..4 {
        let (mut w, mut life, mut a) = dock();
        life.drop_stack([6.5, 80.7, 1.5], Stack::one(349));
        use_rod(&mut w, &mut life, &mut a);
        assert!(life.furnishings.lines[&a.owner].hooked());
        match cause {
            0 => {
                w.set(4, 81, 1, Block::Stone);
            }
            1 => {
                life.entities.clear();
                life.drop_stack([6.5, 80.7, 1.5], Stack::one(265));
                check(&life).unwrap();
            }
            2 => {
                life.entities[0].at[0] = 33.6;
            }
            _ => {
                life.entities[0].health = 0;
            }
        };
        use_rod(&mut w, &mut life, &mut a);
        assert_eq!(a.pack.items.belt[0], Some(Stack::one(346)));
        assert!(!a.journal.has(Goal::CatchFish));
        assert_eq!(life.entities.len(), 1);
        assert!(life.fishing_hooks.is_empty() && life.furnishings.lines.is_empty());
    }
}

#[test]
fn a_removed_target_does_not_rebind_and_an_unissued_target_is_invalid() {
    let (mut w, mut life, mut a) = dock();
    life.drop_stack([6.5, 80.7, 1.5], Stack::one(264));
    use_rod(&mut w, &mut life, &mut a);
    life.entities.clear();
    check(&life).unwrap();
    let mut forged = life.clone();
    forged.fishing_hooks.insert(a.owner, life.next_id + 1);
    assert!(check(&forged).is_err());
    life.tick(&mut w, &[]);
    assert!(life.fishing_hooks.is_empty() && life.furnishings.lines.is_empty());
}

#[test]
fn a_low_obstacle_clips_the_pull_and_the_final_use_breaks_the_rod() {
    let (mut w, mut life, mut a) = dock();
    let rod = a.pack.items.belt[0].as_mut().unwrap();
    rod.set_damage(rod.durability().unwrap().total - 5);
    life.entity([6.5, 80., 1.5], Body::Creature(Creature::Cow), 10);
    use_rod(&mut w, &mut life, &mut a);
    w.set(5, 80, 1, Block::Slab);
    use_rod(&mut w, &mut life, &mut a);
    let cow = &life.entities[0];
    let PressureBody::Creature { radius, .. } = cow.pressure_body() else {
        unreachable!()
    };
    assert_eq!(cow.at[0], 6. + radius);
    assert!(a.pack.items.belt[0].is_none());
    assert!(life.fishing_hooks.is_empty() && life.furnishings.lines.is_empty());
}

#[test]
fn creative_pulls_are_free_and_putting_the_rod_away_releases_the_target() {
    let (mut w, mut life, mut a) = dock();
    life.entity([6.5, 80., 1.5], Body::Creature(Creature::Cow), 10);
    a.mode = Mode::Creative;
    use_rod(&mut w, &mut life, &mut a);
    use_rod(&mut w, &mut life, &mut a);
    assert_eq!(life.entities[0].at[0], 6.);
    assert_eq!(a.pack.items.belt[0], Some(Stack::one(346)));
    use_rod(&mut w, &mut life, &mut a);
    assert!(life.furnishings.lines[&a.owner].hooked());
    a.pack.items.belt[0] = None;
    life.act(&mut w, &mut a, AIM, false, None);
    assert!(life.fishing_hooks.is_empty() && life.furnishings.lines.is_empty());
    assert_eq!(life.entities[0].at[0], 6.);
}
