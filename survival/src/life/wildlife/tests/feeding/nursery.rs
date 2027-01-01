use super::*;

#[test]
fn approaching_partners_share_the_last_step_even_with_swiftness() {
    use Creature::*;
    for kind in [Wolf, Cow, Sheep, Pig, Mooshroom, Chicken] {
        for swift in [false, true] {
            let (mut life, mut w) = arena();
            let (farmer, p) = player(123, 0);
            let a = add(&mut life, kind, -1, -2);
            let b = add(&mut life, kind, 1, -2);
            if kind == Wolf {
                for pet in &mut life.entities {
                    pet.health = 40;
                }
            }
            for id in [a, b] {
                life.environment.love.insert(id, 600);
                if kind == Wolf {
                    life.environment.owner.insert(id, farmer.owner);
                }
            }
            if swift {
                life.alchemy.bottles.insert(50, 16418);
                life.alchemy.tick(
                    &[Impact {
                        projectile: 50,
                        item: 373,
                        at: point(0, -2),
                        owner: Some(farmer.owner),
                    }],
                    &mut life.entities,
                    &life.environment.owner,
                    &life.horses,
                );
                life.alchemy.finish_step(&life.entities, life.time);
                for id in [a, b] {
                    assert_eq!(life.alchemy.speed(id), 1.4);
                }
            }

            // The adult skull reaches 0.70 blocks forward and 0.23 to
            // either side. The noses may touch, but the heads must not merge.
            let clearance = if kind == Chicken {
                0.84
            } else {
                2. * 0.70_f32.hypot(0.23)
            };
            for t in 1..=50 {
                life.tick_players(&mut w, [(&farmer, &p)]);
                let gap = dist(mob(&life, a).at, mob(&life, b).at).sqrt();
                assert!(
                    gap >= clearance,
                    "{kind:?} swift={swift} tick {t} gap {gap}"
                );
                if t == 2 {
                    life = reload(&life);
                    life.entities.reverse();
                }
                assert_eq!(life.entities.len(), if t < 50 { 2 } else { 3 });
            }
            assert!(matches!(life.entities[2].body, Body::Young(k) if k == kind));
        }
    }
}

#[test]
fn newborn_has_room_between_or_beside_both_parents_after_reloading() {
    use Creature::*;
    for (kind, feed) in [
        (Wolf, 366),
        (Chicken, 295),
        (Sheep, 124),
        (Cow, 296),
        (Mooshroom, 296),
        (Pig, crate::alchemy::CARROT),
    ] {
        let (mut life, mut w) = arena();
        let (mut farmer, mut p) = player(123, 0);
        farmer.pack.items.belt[0] = stack(feed, 3);
        farmer.vitals.food = 4;
        for side in [-1, 1] {
            let parent = add(&mut life, kind, side, -2);
            if kind == Wolf {
                life.entities.last_mut().unwrap().health = 40;
                life.environment.owner.insert(parent, farmer.owner);
            }
        }
        p.pitch = if matches!(kind, Wolf | Chicken) {
            -0.46
        } else {
            -0.38
        };
        for t in 1..=63 {
            life.tick_players(&mut w, [(&farmer, &p)]);
            life.tick_actor(&mut w, &mut farmer, p.feet, false);
            match t {
                5 | 9 | 13 => {
                    p.yaw = if t == 13 {
                        0.5_f32.atan()
                    } else {
                        -0.5_f32.atan()
                    };
                    point_use(&mut life, &mut w, &mut farmer, &p);
                }
                10 if kind == Wolf => {
                    // The repeat press at t9 orders a full wolf to sit.
                    assert_eq!(life.environment.sitting.len(), 1);
                    assert_eq!(
                        farmer.interaction.message(life.time),
                        Some(Feedback::WolfFull)
                    );
                    assert_eq!(farmer.interaction.last_sound, Some((5, ActionSound::Feed)));
                    farmer.pack.items.belt.swap(0, 1);
                    point_use(&mut life, &mut w, &mut farmer, &p);
                    farmer.pack.items.belt.swap(0, 1);
                    assert!(life.environment.sitting.is_empty());
                }
                30 => life = reload(&life),
                _ => {}
            }
            if t < 63 {
                assert_eq!(life.entities.len(), 2, "{kind:?} at {t}");
            }
        }
        assert_eq!(life.entities.len(), 3, "{kind:?}");
        let baby = &life.entities[2];
        assert!(matches!(baby.body, Body::Young(k) if k == kind));
        let child = baby.collision_body().unwrap();
        for parent in &life.entities[..2] {
            assert!(
                !child.overlaps(parent.collision_body().unwrap()),
                "{kind:?} newborn at {:?} overlaps parent at {:?}",
                child.at,
                parent.at
            );
            assert_eq!(life.environment.cooldown[&parent.id], life.time + 6000);
        }
        if kind == Wolf {
            assert_eq!(life.environment.owner[&baby.id], farmer.owner);
        }
        assert_eq!(farmer.vitals.food, 4);
        assert_eq!(farmer.pack.items.belt[0], stack(feed, 1));
        assert_eq!(farmer.journal.used[&feed], 2);
        assert_eq!(farmer.interaction.message(life.time), Some(Feedback::Born));
    }
}

#[test]
fn open_ground_leaves_room_beside_the_pair_and_a_lane_keeps_the_midpoint() {
    let (mut life, mut w) = arena();
    let center = point(0, 0);
    let calf = Mob::unowned(Creature::Cow, center, true);
    // The clear direction is diagonal, not aligned with a world axis.
    let parents = [[0., center[1], 0.], [1., center[1], 1.]];
    for at in parents {
        life.entity(at, Body::Creature(Creature::Cow), 10);
    }
    let side = life.newborn_landing(&mut w, calf, parents).unwrap();
    for p in parents {
        assert!(dist(p, side) >= 1.);
    }
    assert!(dist(side, center) <= 1.);
    life.growth_players.push(side);
    let opposite = life.newborn_landing(&mut w, calf, parents).unwrap();
    assert!(dist(side, opposite) > 1.);
    assert!(dist(opposite, center) <= 1.);

    let (mut life, mut w) = arena();
    let parents = [[-0.24, center[1], 0.5], [1.24, center[1], 0.5]];
    for at in parents {
        life.entity(at, Body::Creature(Creature::Cow), 10);
    }
    for z in [-1, 1] {
        w.set(0, Y, z, Block::Stone);
    }
    assert_eq!(life.newborn_landing(&mut w, calf, parents), Some(center));
}

#[test]
fn occupied_landing_uses_a_clear_neighbor_and_waits_in_a_closed_pen() {
    let (mut life, mut w) = arena();
    let center = point(0, 0);
    let calf = Mob::unowned(Creature::Cow, center, true);
    assert_eq!(
        life.newborn_landing(&mut w, calf, [center; 2]),
        Some(center)
    );
    life.growth_players.push(center);
    let side = life.newborn_landing(&mut w, calf, [center; 2]).unwrap();
    assert_ne!(side, center);
    assert_eq!(side[1], center[1]);
    life.entity(side, Body::Young(Creature::Cow), 10);
    let second = life.newborn_landing(&mut w, calf, [center; 2]).unwrap();
    assert_ne!(second, center);
    assert_ne!(second, side);
    for x in -1..=1 {
        for z in -1..=1 {
            if x != 0 || z != 0 {
                w.set(x, Y, z, Block::Stone);
            }
        }
    }
    assert_eq!(life.newborn_landing(&mut w, calf, [center; 2]), None);
    // A gap over water, a hole or a hot surface is not a safe way out.
    for block in [Block::Water, Block::Fire, Block::Cactus, Block::Lava] {
        w.set(1, Y, 0, block);
        assert_eq!(life.newborn_landing(&mut w, calf, [center; 2]), None);
    }
    w.set(1, Y, 0, Block::Air);
    w.set(1, Y - 1, 0, Block::Air);
    assert_eq!(life.newborn_landing(&mut w, calf, [center; 2]), None);
    w.set(1, Y - 1, 0, Block::Stone);
    let through = life.newborn_landing(&mut w, calf, [center; 2]).unwrap();
    assert_eq!(cell(through), [1, Y, 0]);
}

#[test]
fn full_pen_resumes_once_without_repeating_the_courtship_or_reward() {
    let (mut life, mut w) = arena();
    for x in [0, 1] {
        let parent = add(&mut life, Creature::Cow, x, 0);
        life.environment.love.insert(parent, 600);
    }
    ticks(&mut life, &mut w, point(10, 0), 49);
    // Active visitors fill every landing near the two adults.
    let mut visitors = Vec::new();
    for x in -2..=2 {
        for z in -2..=2 {
            visitors.push([1. + x as f32 * 0.5, Y as f32, 0.5 + z as f32 * 0.5]);
        }
    }
    for _ in 0..4 {
        life.tick(&mut w, &visitors);
        assert_eq!(life.entities.len(), 2);
        assert!(life.environment.cooldown.is_empty());
        assert_eq!(life.environment.love.len(), 2);
        assert!(life.encounter.view(point(0, 0)).rewards.is_empty());
    }
    let mut restored: Life = reload(&life);
    restored.entities.reverse();
    for current in [&mut life, &mut restored] {
        current.tick(&mut w, &[point(10, 0)]);
        assert_eq!(current.entities.len(), 3);
        assert_eq!(current.entities[2].age, 0);
        assert_eq!(current.environment.cooldown.len(), 2);
        assert!(current.environment.love.is_empty());
        ticks(current, &mut w, point(10, 0), 3);
        assert_eq!(current.encounter.view(point(0, 0)).rewards.len(), 1);
        assert_eq!(current.entities.len(), 3);
    }
    assert_eq!(life.entities[2].at, restored.entities[2].at);
    assert_eq!(life.environment.cooldown, restored.environment.cooldown);
}
