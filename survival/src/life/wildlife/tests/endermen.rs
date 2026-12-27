use super::*;
use Creature::Enderman;

fn stage() -> (Life, World) {
    let (mut l, mut w) = arena_on(World::new(4_167_013));
    add(&mut l, Enderman, 0, 0);
    w.set(-2, Y, 0, Block::Gravel);
    (l, w)
}

#[test]
fn enderman_uses_only_visible_eligible_blocks() {
    for (block, cover, enabled, success) in [
        (Block::Stone, Block::Air, true, false),
        (Block::Gravel, Block::Glass, true, false),
        (Block::Gravel, Block::Air, false, false),
        (Block::Gravel, Block::Air, true, true),
    ] {
        let (mut l, mut w) = stage();
        l.rules.mob_griefing = enabled;
        w.set(-2, Y, 0, block);
        w.set(-1, Y, 0, cover);
        ticks(&mut l, &mut w, point(5, 0), 1);
        assert_eq!(w.get(-2, Y, 0), if success { Block::Air } else { block });
        assert_eq!(l.entities[0].form.block_slot() != 0, success);
    }
}

#[test]
fn enderman_bodies_and_support_protect_the_placement_cell() {
    for obstruction in 0..7 {
        let (mut l, mut w) = stage();
        ticks(&mut l, &mut w, point(5, 0), 1);
        assert_eq!(l.entities[0].enderman_block(), Some(Block::Gravel));
        let mut visitor = point(6, 0);
        match obstruction {
            0 => l.rules.mob_griefing = false,
            1 => {
                w.set(0, Y - 1, 1, Block::Bedrock);
            }
            2 => {
                w.set(0, Y - 1, 1, Block::Air);
            }
            3 => {
                w.set(0, Y, 1, Block::Water);
            }
            4 => visitor = point(0, 1),
            5 => {
                add(&mut l, Creature::Cow, 0, 1);
            }
            _ => {}
        }
        let mut l: Life = serde_json::from_slice(&serde_json::to_vec(&l).unwrap()).unwrap();
        l.tick(&mut w, &[point(5, 0), visitor]);
        assert_eq!(
            l.entities[0].enderman_block().is_none(),
            obstruction == 6,
            "{obstruction}"
        );
        assert_eq!(w.get(0, Y, 1) == Block::Gravel, obstruction == 6);
    }
}

#[test]
fn enderman_legacy_and_corrupt_hands() {
    let (l, _) = stage();
    let mut old = serde_json::to_value(&l).unwrap();
    old["entities"][0].as_object_mut().unwrap().remove("form");
    let empty: Life = serde_json::from_value(old.clone()).unwrap();
    assert_eq!(empty.entities[0].enderman_block(), None);
    for code in 1..=u8::MAX {
        old["entities"][0]["fleece"] = serde_json::json!(code);
        let restored = serde_json::from_value::<Life>(old.clone());
        if let Some(block) = Enderman.held_block(code) {
            let e = &restored.unwrap().entities[0];
            assert_eq!(e.enderman_block(), Some(block));
            let stack = crate::placement::pick(block).unwrap();
            assert!(stack.valid_for_transfer(), "{block:?} {stack:?}");
            assert_eq!(stack.count, 1);
        } else {
            assert!(restored.is_err());
        }
    }
}

#[test]
fn enderman_cannot_claim_a_cold_cell_or_duplicate_a_pickup() {
    let mut w = World::new(3);
    w.set(1, Y, 1, Block::Gravel);
    let mut l = Life::default();
    let a = add(&mut l, Enderman, 2, 1);
    let b = add(&mut l, Enderman, 2, 2);
    let before = w.loaded_count();
    for id in [a, b] {
        l.move_block(&mut w, id, mob(&l, id).at, [-1, Y, 1], &[]);
        assert_eq!(w.loaded_count(), before);
        l.move_block(&mut w, id, mob(&l, id).at, [1, Y, 1], &[]);
    }
    assert_eq!(mob(&l, a).enderman_block(), Some(Block::Gravel));
    assert_eq!(mob(&l, b).enderman_block(), None);
    assert_eq!(w.get(1, Y, 1), Block::Air);
    assert_eq!(w.loaded_count(), before);
}

#[test]
fn enderman_evades_snowballs_and_arrows_even_across_a_save() {
    for arrow in [false, true] {
        let (mut l, mut w) = arena();
        let source = add(
            &mut l,
            if arrow {
                Creature::Skeleton
            } else {
                Creature::SnowGolem
            },
            0,
            0,
        );
        let target = add(&mut l, Enderman, 2, 0);
        l.resolve_actions(
            &mut w,
            vec![Action::Missile(
                above(point(0, 0), 1.1),
                [5., 0., 0.],
                arrow,
                source,
            )],
        );
        let mut l: Life = serde_json::from_slice(&serde_json::to_vec(&l).unwrap()).unwrap();
        ticks(&mut l, &mut w, point(22, 0), 2);
        assert!(dist(mob(&l, target).at, point(2, 0)) > 12.);
        assert_eq!(mob(&l, target).health, 20);
    }
}

#[test]
fn enderman_juveniles_can_only_have_an_empty_hand() {
    let (mut l, _) = stage();
    l.entities[0].body = Body::Young(Enderman);
    for code in 0..=u8::MAX {
        l.entities[0].form = if code == 0 {
            Form::Natural
        } else {
            Form::CarriedBlock { slot: code }
        };
        let bytes = serde_json::to_vec(&l).unwrap();
        assert_eq!(
            serde_json::from_slice::<Life>(&bytes).is_ok(),
            code == 0,
            "{code}"
        );
    }
}
