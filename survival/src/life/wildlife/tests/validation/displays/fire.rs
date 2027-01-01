use super::*;

#[test]
fn ordinary_damage_never_breaks_a_stand_or_counts_as_a_tap() {
    let (mut l, mut w, _, p) = with_stand();
    let id = l.entities[0].id;
    for (floor, body, turns) in [
        (Block::MagmaBlock, Block::Air, 210),
        (Block::Dirt, Block::WitherRose, 40),
        (Block::Dirt, Block::PowderSnow, 180),
    ] {
        w.set(0, Y - 1, -2, floor);
        w.set(0, Y, -2, body);
        ticks(&mut l, &mut w, p.feet, turns);
        assert_eq!(mob(&l, id).health, 20, "{floor:?} {body:?}");
        assert!(!l.burning.contains_key(&id));
        assert!(!l.creature_recovery.contains_key(&id));
    }
    assert_eq!(l.alchemy.magical_hit(&l.entities[0], 6), None);
    assert_eq!(l.entities[0].physical_damage(5), 0);
}

#[test]
fn each_flame_counts_across_reload_and_only_the_gear_survives() {
    let (mut l, mut w, _, p) = with_stand();
    let id = l.entities[0].id;
    let helmet = Stack::one(310);
    assert!(l.dress_display(id, 0, helmet));
    // Straddle two flames. The same 0.30 HP each turn and a single 4 HP
    // pulse after every renewal leave 6.8 health on turn four.
    l.entities[0].at[0] = 1.;
    for x in 0..=1 {
        w.set(x, Y - 1, -2, Block::Netherrack);
        w.set(x, Y, -2, Block::Fire);
    }
    for (turn, hp) in [20, 16, 12, 7, 3].into_iter().enumerate() {
        ticks(&mut l, &mut w, p.feet, 1);
        assert_eq!(mob(&l, id).health, hp, "turn {}", turn + 1);
        assert_eq!(l.burning[&id], l.time + 160);
        if turn == 1 {
            l = reload(&l);
        }
    }
    ticks(&mut l, &mut w, p.feet, 1);
    assert!(!l.entities.iter().any(|e| e.id == id));
    assert!(!l.burning.contains_key(&id));
    assert!(!l.alchemy.armor_wounds.contains_key(&id));
    let drops: Vec<_> = l
        .entities
        .iter()
        .filter_map(|e| match e.body {
            Body::Drop(s) => Some(s),
            _ => None,
        })
        .collect();
    assert_eq!(drops, [helmet]);
}

#[test]
fn lava_suspends_pulses_until_exit_and_water_stops_them() {
    let (mut l, mut w, _, p) = with_stand();
    let id = l.entities[0].id;
    for (x, z) in [(0, -1), (0, -3), (-1, -2), (1, -2)] {
        w.set(x, Y, z, Block::Stone);
    }
    w.set(0, Y, -2, Block::Lava);
    ticks(&mut l, &mut w, p.feet, 25);
    assert_eq!(mob(&l, id).health, 20);
    assert_eq!(l.burning[&id], l.time + 300);
    w.set(0, Y, -2, Block::Air);
    ticks(&mut l, &mut w, p.feet, 1);
    assert_eq!(mob(&l, id).health, 16);
    let mut l = reload(&l);
    ticks(&mut l, &mut w, p.feet, 19);
    assert_eq!(mob(&l, id).health, 16);
    ticks(&mut l, &mut w, p.feet, 1);
    assert_eq!(mob(&l, id).health, 12);
    w.set(0, Y, -2, Block::Water);
    ticks(&mut l, &mut w, p.feet, 20);
    assert_eq!(mob(&l, id).health, 12);
    assert!(!l.burning.contains_key(&id));
}

#[test]
fn campfire_ignites_a_stand_unless_it_wears_frost_walker() {
    for equipped in [false, true] {
        let (mut l, mut w, _, p) = with_stand();
        let id = l.entities[0].id;
        if equipped {
            let mut boots = Stack::one(313);
            boots.enchant(Stack::one(403).spells());
            assert!(l.dress_display(id, 3, boots));
        }
        w.set(0, Y - 1, -2, Block::SoulCampfire);
        ticks(&mut l, &mut w, p.feet, 1);
        assert_eq!(mob(&l, id).health, 20);
        assert_eq!(
            l.burning.get(&id).copied(),
            (!equipped).then_some(l.time + 100)
        );
        ticks(&mut l, &mut w, p.feet, 7);
        assert_eq!(mob(&l, id).health, if equipped { 20 } else { 15 });
    }
}

#[test]
fn a_stand_breaks_on_crossing_half_a_point_between_pulses() {
    let (mut l, mut w, _, p) = with_stand();
    let id = l.entities[0].id;
    l.entities[0].health = 1;
    l.burning.insert(id, l.time + 10);
    w.set(0, Y - 1, -2, Block::Campfire);
    ticks(&mut l, &mut w, p.feet, 3);
    assert_eq!(mob(&l, id).health, 1);
    let mut l = reload(&l);
    ticks(&mut l, &mut w, p.feet, 1);
    assert!(!l.entities.iter().any(|e| e.id == id));
}
