use super::*;

const RESIDENT: ChunkPos = ChunkPos { x: -1, z: 0 };

fn on_boundary() -> (Life, World) {
    let (mut l, mut w) = start(Difficulty::Normal, 1);
    // Exactly eight blocks from the only bed, on the far side of x=0.
    l.entities[0].at = [-7.5, 116., 0.5];
    w.set(-8, 115, 0, Block::Stone);
    assert!(Village::survey(&l, &w).contains(HOME));
    (l, w)
}

#[test]
fn the_clock_waits_for_a_resident_without_awakening_it_or_enlisting_a_patrol() {
    let (mut l, mut w) = on_boundary();
    advance(&mut l, &mut w, 19);
    l.spawn_creature([4.5, 116., 0.5], Creature::Pillager);
    let recruit = l.next_id;
    let before = serde_json::to_value(&l.raids).unwrap();
    w.unload(RESIDENT);
    let columns = w.loaded_count();
    for _ in 0..2 {
        l = reload(&l);
        assert!(!Village::survey(&l, &w).contains(HOME));
        advance(&mut l, &mut w, 20);
        assert_eq!(w.loaded_count(), columns);
        assert_eq!(serde_json::to_value(&l.raids).unwrap(), before);
    }
    w.column(RESIDENT);
    advance(&mut l, &mut w, 1);
    assert_eq!(l.raids.0[0].members, [recruit].into());
    assert_eq!(l.raids.0[0].active_ticks, 20);
    assert_eq!(l.raids.0[0].cooldown, 280);
}

#[test]
fn an_unclaimed_bed_does_not_replace_the_broken_one() {
    for deployed in [false, true] {
        let (mut l, mut w) = on_boundary();
        if deployed {
            advance(&mut l, &mut w, 300);
        }
        w.unload(RESIDENT);
        // Same section, but nine blocks from the villager.
        w.set(1, 116, 0, Block::Bed);
        w.set(0, 116, 0, Block::Air);
        let columns = w.loaded_count();
        let mut l = reload(&l);
        advance(&mut l, &mut w, 1);
        assert_eq!(w.loaded_count(), columns);
        if deployed {
            assert_eq!(l.raids.0[0].outcome, Outcome::Defeat);
        } else {
            assert!(l.raids.empty());
        }
    }
}

#[test]
fn a_killed_or_converted_resident_cannot_hold_the_clock() {
    for conversion in [false, true] {
        let (mut l, mut w) = on_boundary();
        if conversion {
            l.strike_creatures(
                &mut w,
                crate::environment::Lightning {
                    at: [-8, 116, 0],
                    tick: 1,
                },
            );
            assert!(matches!(
                l.entities[0].body,
                Body::Creature(Creature::Witch)
            ));
        } else {
            l.entities[0].health = 1;
            l.act(
                &mut w,
                &mut Explorer::default(),
                Aim {
                    feet: [-9.5, 116., 0.5],
                    direction: [1., 0., 0.],
                    slot: 0,
                    can_place: false,
                    hit: None,
                },
                false,
                Some(Command::Attack),
            );
            assert!(
                !l.entities
                    .iter()
                    .any(|e| e.health > 0 && e.villager().is_some())
            );
        }
        w.unload(RESIDENT);
        let mut l = reload(&l);
        advance(&mut l, &mut w, 1);
        assert!(l.raids.empty());
    }
}

#[test]
fn one_cold_resident_does_not_block_a_different_village() {
    let (mut l, mut w) = on_boundary();
    platform(&mut w, 10, 0, Block::Stone);
    w.set(160, 116, 0, Block::Bed);
    l.spawn_creature([161.5, 116., 0.5], Creature::Villager);
    l.raids.admit(
        Difficulty::Normal,
        &Village::survey(&l, &w),
        [160, 116, 0],
        2,
    );
    w.unload(RESIDENT);
    advance(&mut l, &mut w, 1);
    assert_eq!(l.raids.0.len(), 2);
    assert_eq!(l.raids.0[0].cooldown, 300);
    assert_eq!(l.raids.0[1].cooldown, 299);
    w.column(RESIDENT);
    advance(&mut l, &mut w, 1);
    assert_eq!(l.raids.0[0].cooldown, 299);
    assert_eq!(l.raids.0[1].cooldown, 298);
}

#[test]
fn another_resident_at_the_bell_resumes_the_wave_while_the_first_is_away() {
    let (mut l, mut w) = on_boundary();
    w.set(0, 116, 0, Block::Bell);
    advance(&mut l, &mut w, 300);
    let raider = l
        .entities
        .iter()
        .position(|e| l.raids.contains(e.id))
        .unwrap();
    assert!(l.raids.duty(&w, &l.entities[raider]).is_some());
    w.unload(RESIDENT);
    advance(&mut l, &mut w, 1);
    assert_eq!(l.raids.0[0].active_ticks, 300);
    assert!(l.raids.duty(&w, &l.entities[raider]).is_none());

    l.spawn_creature([7.5, 116., 0.5], Creature::Villager);
    advance(&mut l, &mut w, 1);
    assert!(w.loaded(RESIDENT).is_none());
    assert_eq!(l.raids.0[0].active_ticks, 301);
    assert!(l.raids.duty(&w, &l.entities[raider]).is_some());
}

fn paired_home(head: Block) -> (Life, World, ChunkPos) {
    let (life, mut world) = start(Difficulty::Normal, 1);
    let ([x, y, z], foot) = head.bed_partner(HOME).unwrap();
    world.set(0, 116, 0, head);
    world.set(x, y - 1, z, Block::Stone);
    world.set(x, y, z, foot);
    assert!(Village::survey(&life, &world).contains(HOME));
    (life, world, ChunkPos::at(x, z))
}

#[test]
fn an_unloaded_foot_preserves_the_wave_but_does_not_count_as_a_home() {
    for head in [Block::BedHeadEast, Block::YellowBedHeadSouth] {
        let ([x, y, z], foot) = head.bed_partner(HOME).unwrap();
        for resident_loaded in [true, false] {
            let (mut l, mut w, partner) = paired_home(head);
            if !resident_loaded {
                l.entities[0].at = [(x * 3) as f32 + 0.5, 116., (z * 3) as f32 + 0.5];
            }
            for wave in [0, 1] {
                if wave == 1 {
                    advance(&mut l, &mut w, 299);
                }
                assert_eq!(l.raids.0[0].wave, wave);
                let ticks = l.raids.0[0].active_ticks;
                let before = serde_json::to_value(&l.raids).unwrap();
                w.unload(partner);
                let columns = w.loaded_count();
                assert!(w.loaded_block(HOME).is_some());
                assert_eq!(
                    w.loaded_block(cell(l.entities[0].at)).is_some(),
                    resident_loaded
                );
                for _ in 0..2 {
                    l = reload(&l);
                    assert!(!Village::survey(&l, &w).contains(HOME));
                    advance(&mut l, &mut w, 20);
                    assert_eq!(w.loaded_count(), columns);
                    assert_eq!(w.loaded_block([x, y, z]), None);
                    assert_eq!(serde_json::to_value(&l.raids).unwrap(), before);
                }
                w.install(partner, Column::empty_for(w.generator()));
                assert_eq!(w.loaded_block([x, y, z]), Some(foot));
                assert!(Village::survey(&l, &w).contains(HOME));
                advance(&mut l, &mut w, 1);
                assert_eq!(l.raids.0[0].active_ticks, ticks + 1);
                assert_eq!(l.raids.0[0].outcome, Outcome::Ongoing);
            }
        }
    }
}

#[test]
fn a_known_invalid_half_or_absent_resident_still_ends_the_event() {
    for (p, block) in [
        ([0, 115, 0], Block::Air),
        ([0, 117, 0], Block::Stone),
        (HOME, Block::StrawBedHeadEast),
        ([-1, 116, 0], Block::Air),
        ([-1, 116, 0], Block::YellowBedFootEast),
        ([-1, 115, 0], Block::Air),
        ([-1, 118, 0], Block::Stone),
    ] {
        let (mut l, mut w, partner) = paired_home(Block::BedHeadEast);
        advance(&mut l, &mut w, 300);
        w.set(p[0], p[1], p[2], block);
        if p[0] == 0 {
            w.unload(partner);
        }
        let columns = w.loaded_count();
        let mut l = reload(&l);
        advance(&mut l, &mut w, 1);
        assert_eq!(w.loaded_count(), columns);
        assert_eq!(l.raids.0[0].outcome, Outcome::Defeat, "{p:?} {block:?}");
    }

    for resident in [None, Some([9.5, 116., 0.5])] {
        let (mut l, mut w, partner) = paired_home(Block::BedHeadEast);
        w.unload(partner);
        if let Some(at) = resident {
            l.entities[0].at = at;
        } else {
            l.entities.clear();
        }
        advance(&mut l, &mut w, 1);
        assert!(l.raids.empty());
    }
}
