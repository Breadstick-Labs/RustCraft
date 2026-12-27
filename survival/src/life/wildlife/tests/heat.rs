use super::*;
use Creature::{Blaze, Cow};

#[test]
fn contact_heat_respects_loaded_edges_and_the_actual_body() {
    let (_, mut w) = arena();
    w.unload(rustcraft_voxel::ChunkPos::at(16, 0));
    let cow = Mob::unowned(Cow, [15.9, Y as f32, 0.5], false);
    assert!(!cow.touches_heat(&w));
    w.set(15, Y + 1, 0, Block::Fire);
    let heat = cow.heat_contact(&w, false);
    assert_eq!((heat.damage, heat.ignition), (1, 160));
    assert!(!Mob::unowned(Cow, cow.at, true).touches_heat(&w));
    w.set(15, Y, 0, Block::Lava);
    let heat = cow.heat_contact(&w, false);
    assert_eq!((heat.damage, heat.ignition), (4, 300));
    assert!(w.loaded_block([16, Y, 0]).is_none());
}

#[test]
fn contact_heat_keeps_the_stronger_hit_and_never_burns_a_blaze() {
    for kind in [Cow, Blaze] {
        let (mut l, mut w) = arena();
        let id = add(&mut l, kind, 0, 0);
        for (source, damage, duration) in [
            (Block::Fire, 1, 160),
            (Block::Lava, 4, 300),
            (Block::Fire, 4, 299),
        ] {
            l.entities.iter_mut().find(|e| e.id == id).unwrap().at = point(0, 0);
            w.set(0, Y, 0, source);
            ticks(&mut l, &mut w, point(6, 0), 1);
            if kind == Blaze {
                assert_eq!(mob(&l, id).health, 20);
                assert!(!l.burning.contains_key(&id));
            } else {
                assert_eq!(mob(&l, id).health, 20 - damage);
                assert_eq!(l.burning[&id], l.time + duration);
            }
            l = serde_json::from_slice(&serde_json::to_vec(&l).unwrap()).unwrap();
        }
    }
}

#[test]
fn contact_heat_cannot_double_hit_when_leaving_flames_before_a_burn_pulse() {
    let (mut l, mut w) = arena();
    l.time = 18;
    let id = add(&mut l, Cow, 0, 0);
    w.set(0, Y, 0, Block::Fire);
    ticks(&mut l, &mut w, point(6, 0), 1);
    assert_eq!(mob(&l, id).health, 19);
    w.set(0, Y, 0, Block::Air);
    l = serde_json::from_slice(&serde_json::to_vec(&l).unwrap()).unwrap();
    ticks(&mut l, &mut w, point(6, 0), 1);
    assert_eq!(mob(&l, id).health, 19);
    ticks(&mut l, &mut w, point(6, 0), 20);
    assert_eq!(mob(&l, id).health, 18);
}

#[test]
fn contact_heat_discards_pending_burn_pulses_from_before_immunity() {
    for kind in [Creature::Warden, Creature::Vex, Cow] {
        let (mut l, mut w) = arena();
        let id = add(&mut l, kind, 0, 0);
        l.time = 19;
        l.burning.insert(id, 80);
        let mut l: Life = serde_json::from_slice(&serde_json::to_vec(&l).unwrap()).unwrap();
        ticks(&mut l, &mut w, point(6, 0), 1);
        assert_eq!(mob(&l, id).health, 20 - u16::from(kind == Cow), "{kind:?}");
        assert_eq!(l.burning.contains_key(&id), kind == Cow, "{kind:?}");
    }
}

#[test]
fn contact_heat_skips_surface_sampling_only_when_every_cell_is_clear() {
    let (_, mut w) = arena();
    let cow = Mob::unowned(Cow, [0.9, Y as f32, 0.5], false);
    for b in [
        Block::Air,
        Block::Water,
        Block::FlowingWater,
        Block::BubbleColumn,
    ] {
        w.set(0, Y, 0, b);
        let heat = cow.heat_contact(&w, false);
        assert!(heat.touch.is_none(), "{b:?}");
        assert_eq!((heat.damage, heat.ignition), (0, 0));
    }
    w.set(0, Y, 0, Block::Water);
    w.set(0, Y - 1, 0, Block::MagmaBlock);
    assert_eq!(cow.heat_contact(&w, false).damage, 1);
    assert_eq!(cow.heat_contact(&w, true).damage, 0);
    // A flame in the last occupied cell still ignites the animal and the
    // same contact must retain the water needed to extinguish it.
    w.set(1, Y + 1, 0, Block::SoulFire);
    let heat = cow.heat_contact(&w, false);
    assert_eq!((heat.damage, heat.ignition), (2, 160));
    assert!(heat.touch.unwrap().water);
}
