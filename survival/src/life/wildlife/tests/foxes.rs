use super::*;
use Creature::Fox;

fn save(l: &Life) -> Life {
    let r: Life = serde_json::from_slice(&serde_json::to_vec(l).unwrap()).unwrap();
    assert!(r.valid_mouths());
    Life::check_custody(
        std::iter::once((crate::travel::Dimension::Overworld, &r)),
        std::iter::empty(),
    )
    .unwrap();
    r
}

fn loose(l: &mut Life, p: Point, s: Stack) {
    l.drop_stack(p, s);
    l.entities.last_mut().unwrap().age = 99;
}
fn carry(l: &Life, id: u64) -> Option<Stack> {
    let here = point(1, 0);
    let view = l.village_view(here, 1, &l.visible(here));
    assert!(view.valid());
    view.mouth_item(id)
}
fn tool() -> Stack {
    Stack {
        id: 257,
        count: 1,
        meta: 31,
    }
}

#[test]
fn fox_approaches_one_loaded_pile_but_not_a_wall_or_fresh_toss() {
    for mode in ["near", "far", "wall", "toss"] {
        let (mut l, mut w) = arena();
        let id = add(&mut l, Fox, 0, 0);
        let x = if mode == "far" {
            15
        } else if mode == "toss" {
            0
        } else {
            6
        };
        loose(&mut l, point(x, 0), tool());
        if mode == "wall" {
            for z in -9..=9 {
                for y in Y..=Y + 3 {
                    w.set(1, y, z, Block::Stone);
                }
            }
        } else if mode == "toss" {
            l.entities.last_mut().unwrap().age = 0;
        }
        ticks(
            &mut l,
            &mut w,
            point(-5, 0),
            if mode == "toss" { 1 } else { 80 },
        );
        assert_eq!(
            carry(&l, id),
            (mode == "near").then(tool),
            "{mode} at {:?}",
            mob(&l, id).at
        );
        assert_eq!(save(&l).physical_stacks().collect::<Vec<_>>(), [tool()]);
    }
}

#[test]
fn fox_mouth_has_one_owner_until_visible_death_or_void() {
    for void in [false, true] {
        let (mut l, mut w) = arena();
        let a = add(&mut l, Fox, 0, 0);
        let b = add(&mut l, Fox, 1, 0);
        l.entities[1].body = Body::Young(Fox);
        loose(&mut l, point(0, 0), tool());
        ticks(&mut l, &mut w, point(2, 0), 1);
        let carrier = if carry(&l, a).is_some() { a } else { b };
        assert_eq!(carry(&l, carrier), Some(tool()));
        assert_eq!(l.families.mouths.len(), 1);
        let mut view = l.visible(point(2, 0));
        view.reverse();
        let mut hints = l.village_view(point(2, 0), 7, &view);
        assert_eq!(hints.mouth_item(carrier), Some(tool()));
        assert!(l.village_view(point(2, 0), 7, &[]).mouth_items.is_empty());
        hints.mouth_items.push((carrier, tool()));
        assert!(!hints.valid());
        hints.mouth_items.pop();
        hints.mouth_items[0].1.count = 2;
        assert!(!hints.valid());
        l = save(&l);
        for fox in l.entities.iter_mut() {
            if fox.id == carrier {
                fox.health = 0;
                if void {
                    fox.at[1] = w.min_y() as f32 - 80.;
                }
            }
        }
        ticks(&mut l, &mut w, point(2, 0), 2);
        assert_eq!(carry(&l, carrier), None);
        assert_eq!(
            save(&l).physical_stacks().filter(|s| *s == tool()).count(),
            usize::from(!void)
        );
    }
}

#[test]
fn fox_exchanges_only_a_single_unit_and_carries_its_bowl_after_the_meal() {
    let (mut l, mut w) = arena();
    let id = add(&mut l, Fox, 0, 0);
    loose(&mut l, point(0, 0), tool());
    ticks(&mut l, &mut w, point(1, 0), 1);
    assert_eq!(carry(&l, id), Some(tool()));
    loose(&mut l, point(0, 0), Stack::one(413));
    ticks(&mut l, &mut w, point(1, 0), 1);
    assert_eq!(carry(&l, id), Some(Stack::one(413)));
    assert_eq!(l.physical_stacks().filter(|s| *s == tool()).count(), 1);
    loose(
        &mut l,
        point(0, 0),
        Stack {
            id: 260,
            count: 3,
            meta: 0,
        },
    );
    ticks(&mut l, &mut w, point(1, 0), 560);
    assert_eq!(l.fox_pose(id), FoxPose::Ordinary);
    l = save(&l);
    ticks(&mut l, &mut w, point(1, 0), 1);
    assert_eq!(l.fox_pose(id), FoxPose::Chew);
    l = save(&l);
    ticks(&mut l, &mut w, point(1, 0), 39);
    assert_eq!(carry(&l, id), Some(Stack::one(413)));
    ticks(&mut l, &mut w, point(1, 0), 1);
    assert_eq!(carry(&l, id), Some(Stack::one(281)));
    assert_eq!(
        l.physical_stacks()
            .filter(|s| s.id == 260)
            .map(|s| s.count)
            .sum::<u8>(),
        3
    );
    assert_eq!(
        save(&l).physical_stacks().filter(|s| s.id == 413).count(),
        0
    );
}

#[test]
fn fox_arrival_prizes_are_separate_from_breeding_and_survive_aging() {
    let (mut l, w) = arena();
    for draw in 0..500 {
        let at = point(0, 0);
        if draw % 2 == 0 {
            l.admit_natural(&w, at, Fox, draw);
        } else {
            l.spawn_hatchling(&w, Mob::unowned(Fox, at, true), draw);
        }
    }
    assert!((70..=130).contains(&l.families.mouths.len()));
    l = save(&l);
    let id = *l
        .families
        .mouths
        .keys()
        .find(|&&id| matches!(mob(&l, id).body, Body::Young(Fox)))
        .unwrap();
    let item = l.families.mouths[&id].item;
    l.entities.iter_mut().find(|e| e.id == id).unwrap().body = Body::Creature(Fox);
    assert_eq!(save(&l).families.mouths[&id].item, item);
    l.entities.push(mob(&l, id).clone());
    assert!(!l.valid_mouths());
    l.entities.pop();
    l.entities.retain(|e| e.id != id);
    assert!(!l.valid_mouths());
    let empty = serde_json::to_value(Life::default()).unwrap();
    assert!(!empty.to_string().contains("mouths"));
    assert!(
        serde_json::from_value::<Life>(empty)
            .unwrap()
            .valid_mouths()
    );
}

#[test]
fn fox_aging_and_layer_changes_cannot_copy_a_packed_inventory_or_an_engraved_tag() {
    use crate::travel::Dimension::{Nether, Overworld};
    for boxed in [false, true] {
        let (mut l, mut w) = arena();
        l.entity(point(0, 0), Body::Young(Fox), Fox.max_hp());
        let id = l.next_id;
        let other = Life::default();
        if boxed {
            let p = cell(point(0, 0));
            l.register_shulker(&w, p, Block::ShulkerBox);
            l.environment.chests.get_mut(&p).unwrap()[2] = Some(Stack::one(264));
            l.detach_shulker(p, Block::Air, p);
            l.entities.last_mut().unwrap().age = 10;
        } else {
            let item = l
                .library
                .engrave(&w, Stack::one(421), TagName::new("Den").unwrap())
                .unwrap();
            loose(&mut l, point(0, 0), item);
        }
        ticks(&mut l, &mut w, point(3, 0), 1);
        let s = carry(&l, id).unwrap();
        assert_ne!(s.meta, 0);
        l = save(&l);
        l.entities[0].age = Fox.growth_ticks() - 1;
        ticks(&mut l, &mut w, point(3, 0), 1);
        assert!(matches!(mob(&l, id).body, Body::Creature(Fox)));
        assert_eq!(carry(&l, id), Some(s));
        l.wild_since.insert(id, 0);
        l.retire_wildlife(&w, &[Observer::at(point(180, 0))]);
        l.wildlife_step(&mut w, &[]);
        let mut p = Explorer::default();
        p.journey.teleported(Nether);
        Life::check_custody(
            [(Overworld, &l), (Nether, &other)].into_iter(),
            std::iter::once(&p),
        )
        .unwrap();
        assert_eq!(l.physical_stacks().filter(|&item| item == s).count(), 1);
        assert!(other.physical_stacks().next().is_none());
        l = save(&l);
        l.entities[0].health = 0;
        ticks(&mut l, &mut w, point(3, 0), 1);
        assert_eq!(
            save(&l).physical_stacks().filter(|&item| item == s).count(),
            1
        );
        if boxed {
            assert_eq!(l.shulkers.packed[&s.meta][2], Some(Stack::one(264)));
        } else {
            assert_eq!(l.library.tag_name(s), Some("Den"));
        }
        l.drop_stack(point(0, 0), s);
        assert!(Life::check_custody([(Overworld, &l)].into_iter(), std::iter::empty()).is_err());
    }
}

#[test]
fn fox_consumes_a_single_food_after_six_hundred_active_ticks_and_reacts_to_its_contents() {
    use crate::alchemy::Effect::*;
    let (mut l, mut w) = arena();
    for (food, expected) in [
        (375, Some(Poison)),
        (701, Some(FireResistance)),
        (682, Some(JumpBoost)),
        (650, None),
        (260, None),
    ] {
        l.entities.clear();
        let id = add(&mut l, Fox, 0, 0);
        let stack = Stack {
            id: food,
            count: if food == 260 { 3 } else { 1 },
            meta: u64::from(food == 682),
        };
        loose(&mut l, point(0, 0), stack);
        ticks(&mut l, &mut w, point(2, 0), 1);
        assert_eq!(carry(&l, id), Some(Stack { count: 1, ..stack }));
        l.families.mouths.get_mut(&id).unwrap().held = 600;
        l = save(&l);
        l.wildlife_step(&mut w, &[]);
        assert!(carry(&l, id).is_some());
        let before = mob(&l, id).at;
        let loaded = w.loaded_count();
        ticks(&mut l, &mut w, point(2, 0), 1);
        if let Some(effect) = expected {
            assert!(l.alchemy.active(id, effect).is_some());
        }
        if food == 650 {
            assert!(
                dist(before, mob(&l, id).at) > 1.,
                "before={before:?}, after={:?}, hand={:?}",
                mob(&l, id).at,
                carry(&l, id)
            );
            assert_eq!(w.loaded_count(), loaded);
        }
        assert_eq!(carry(&l, id), (food == 682).then(|| Stack::one(281)));
        assert_eq!(
            l.physical_stacks()
                .filter(|s| s.id == food)
                .map(|s| s.count)
                .sum::<u8>(),
            stack.count - 1
        );
        assert!(save(&l).valid_mouths());
        l.families.mouths.clear();
    }
}
