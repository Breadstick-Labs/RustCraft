use super::*;
use Creature::*;

#[test]
fn protected_terrain_still_allows_one_charged_head_and_ordinary_tnt() {
    let (mut l, mut w) = arena();
    l.rules.mob_griefing = false;
    let id = add(&mut l, Creeper, 0, 0);
    l.creepers.entry(id).or_default().powered = true;
    for z in [0, 1] {
        l.entity(point(1, z), Body::Creature(Skeleton), 1);
    }
    w.set(-1, Y, 0, Block::Glass);
    w.set(0, Y, 1, Block::Tnt);
    l.resolve_actions(&mut w, vec![Action::Blast(id, point(0, 0), 6)]);
    assert_eq!(w.get(-1, Y, 0), Block::Glass);
    assert_eq!(w.get(0, Y, 1), Block::Tnt);
    assert!(l.blasts().last().unwrap().broken.is_empty());
    assert_eq!(
        l.entities
            .iter()
            .filter(|e| matches!(e.body, Body::Drop(s) if s == Stack::one(4324)))
            .count(),
        1
    );
    let blast = l.machines.detonate(&mut w, [0, Y, 0], 4, l.time);
    l.apply_blast(&mut w, blast);
    assert_eq!(w.get(-1, Y, 0), Block::Air);
    assert_eq!(w.get(0, Y, 1), Block::Air);
}

#[test]
fn protected_sites_keep_the_wither_blast_but_block_excavation() {
    for enabled in [false, true] {
        let (mut l, mut w) = arena();
        l.rules.mob_griefing = enabled;
        let id = add(&mut l, Wither, 0, 0);
        l.entities[0].health = 150;
        w.set(1, Y, 0, Block::Glass);
        l.resolve_actions(&mut w, vec![Action::Awaken(id, [0, Y, 0])]);
        assert_eq!(mob(&l, id).health, Wither.max_hp());
        assert_eq!(l.blasts().last().unwrap().power, 7.);
        assert_eq!(w.get(1, Y, 0) == Block::Glass, !enabled);
        w.set(1, Y, 0, Block::Obsidian);
        l.resolve_actions(&mut w, vec![Action::Sunder([0, Y, 0], false)]);
        assert_eq!(w.get(1, Y, 0) == Block::Obsidian, !enabled);
    }
}

#[test]
fn protected_sites_resist_blue_skulls_and_blaze_fire_after_reload() {
    for (kind, caster, wall) in [
        (ShotKind::BlueSkull, Wither, Block::Obsidian),
        (ShotKind::SmallFireball, Blaze, Block::Glass),
    ] {
        for enabled in [false, true] {
            let (mut l, mut w) = arena();
            l.rules.mob_griefing = enabled;
            let id = add(&mut l, caster, 0, 0);
            w.set(3, Y + 1, 0, wall);
            l.resolve_actions(
                &mut w,
                vec![Action::Shot(above(point(0, 0), 1.), [5., 0., 0.], kind, id)],
            );
            l = serde_json::from_slice(&serde_json::to_vec(&l).unwrap()).unwrap();
            l.step_spells(&mut w, &[Observer::at(point(9, 0))]);
            if caster == Wither {
                assert_eq!(l.blasts().len(), 1);
                assert_eq!(w.get(3, Y + 1, 0) == Block::Air, enabled);
            } else {
                assert_eq!(w.get(2, Y + 1, 0) == Block::Fire, enabled);
                assert_eq!(w.get(3, Y + 1, 0), wall);
            }
        }
    }
}
