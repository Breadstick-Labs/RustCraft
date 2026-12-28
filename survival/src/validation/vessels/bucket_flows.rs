use super::*;
use Block::*;

fn pit(generator: Generator) -> (World, Life, Player, Explorer) {
    let (mut w, mut p) = scene(generator);
    for [x, z] in [[-1, -2], [1, -2], [0, -1], [0, -3]] {
        w.set(x, 116, z, Stone);
    }
    p.relocate([0.5, 117., -0.5]);
    p.pitch = -1.15;
    p.step(&mut w, Default::default(), false, 0.05);
    let mut life = Life::default();
    life.rules.spawn_animals = false;
    life.rules.spawn_monsters = false;
    (w, life, p, Explorer::default())
}

fn use_once(w: &mut World, life: &mut Life, p: &Player, actor: &mut Explorer) -> Option<[i32; 3]> {
    let aim = look(w, p, actor);
    life.act_from(w, actor, aim, false, Some(Command::Use), Some(p))
        .changed
}

#[test]
fn one_bucket_in_a_sealed_pit_returns_once_and_holding_use_never_pours_it_back() {
    for (item, source) in [(326, Water), (327, Lava)] {
        let (mut w, mut life, p, mut actor) = pit(Generator::CURRENT);
        actor.pack.items.belt[p.slot] = Some(Stack::one(item));
        for (after, held) in [(source, 325), (Air, item)] {
            assert_eq!(use_once(&mut w, &mut life, &p, &mut actor), Some(SITE));
            for _ in 0..15 {
                life.tick(&mut w, &[p.feet]);
                let aim = look(&mut w, &p, &actor);
                let out = life.act_from(
                    &mut w,
                    &mut actor,
                    aim,
                    false,
                    Some(Command::RepeatUse),
                    Some(&p),
                );
                assert_eq!(out.changed, None);
            }
            assert_eq!(w.loaded_block(SITE), Some(after));
            assert_eq!(actor.pack.items.belt[p.slot], Some(Stack::one(held)));
            assert_eq!(actor.pack.items.belt.iter().flatten().count(), 1);
            assert!(actor.pack.items.bag.iter().all(Option::is_none));
            assert!(life.entities.is_empty());
        }
    }
}

#[test]
fn nether_pour_evaporates_on_stone_but_a_cauldron_can_return_the_water() {
    let (mut w, mut life, p, mut actor) = pit(Generator::Nether);
    actor.pack.items.belt[p.slot] = Some(Stack::one(326));
    use_once(&mut w, &mut life, &p, &mut actor);
    assert!(life.take_changes().is_empty());
    assert_eq!(w.loaded_block(SITE), Some(Air));
    assert_eq!(actor.pack.items.belt[p.slot], Some(Stack::one(325)));
    w.set(0, 116, -2, Cauldron);
    actor.pack.items.belt[p.slot] = Some(Stack::one(326));
    for (target, held) in [(CauldronFull, 325), (Cauldron, 326)] {
        assert_eq!(use_once(&mut w, &mut life, &p, &mut actor), Some(SITE));
        assert_eq!(w.loaded_block(SITE), Some(target));
        assert_eq!(actor.pack.items.belt[p.slot], Some(Stack::one(held)));
    }
    assert!(life.entities.is_empty());
}

#[test]
fn waterlogged_fittings_retain_their_pose_on_draining_and_leave_one_source_on_breaking() {
    for dry in [Slab, StoneStairsNorth, BlueStainedGlassPane] {
        let (mut w, mut life, p, mut actor) = pit(Generator::CURRENT);
        w.set(0, 116, -2, dry);
        let wet = dry.with_waterlogged(true);
        actor.pack.items.belt[p.slot] = Some(Stack::one(326));
        for (after, held) in [(wet, 325), (dry, 326), (wet, 325)] {
            assert_eq!(
                use_once(&mut w, &mut life, &p, &mut actor),
                Some(SITE),
                "{dry:?}"
            );
            assert_eq!(w.loaded_block(SITE), Some(after));
            assert_eq!(actor.pack.items.belt[p.slot], Some(Stack::one(held)));
        }
        actor.pack.items.belt[p.slot] = Some(Stack::one(278));
        for _ in 0..200 {
            life.tick(&mut w, &[p.feet]);
            let aim = look(&mut w, &p, &actor);
            assert_eq!(aim.hit.unwrap().0, SITE);
            if life
                .act_from(&mut w, &mut actor, aim, true, None, Some(&p))
                .changed
                .is_some()
            {
                break;
            }
        }
        assert_eq!(w.loaded_block(SITE), Some(Water), "{dry:?}");
        actor.pack.items.belt[p.slot] = Some(Stack::one(325));
        assert_eq!(use_once(&mut w, &mut life, &p, &mut actor), Some(SITE));
        assert_eq!(actor.pack.items.belt[p.slot], Some(Stack::one(326)));
        assert_eq!(w.loaded_block(SITE), Some(Air));
    }
}

#[test]
fn lava_pours_next_to_a_dry_slab_and_cannot_displace_a_wet_one() {
    let (mut w, mut life, p, mut actor) = pit(Generator::CURRENT);
    w.set(0, 116, -2, Slab);
    actor.pack.items.belt[p.slot] = Some(Stack::one(327));
    let above = [0, 117, -2];
    assert_eq!(use_once(&mut w, &mut life, &p, &mut actor), Some(above));
    assert_eq!(actor.pack.items.belt[p.slot], Some(Stack::one(325)));
    assert_eq!(w.loaded_block(SITE), Some(Slab));
    assert_eq!(w.loaded_block(above), Some(Lava));
    let (mut w, mut life, p, _) = pit(Generator::CURRENT);
    let wet = Slab.with_waterlogged(true);
    w.set(0, 116, -2, wet);
    for [x, z] in [[-1, -2], [1, -2], [0, -1], [0, -3]] {
        w.set(x, 117, z, Stone);
    }
    assert!(life.change(&mut w, [0, 118, -2], Lava));
    for _ in 0..90 {
        life.tick(&mut w, &[p.feet]);
    }
    assert!(w.loaded_block(above).is_some_and(|b| b.launch_id() == 10));
    assert_eq!(w.loaded_block(SITE), Some(wet));
}

#[test]
fn two_dispenser_pulses_collect_only_the_addressed_source_and_drain_the_channel() {
    let device = [0, 116, -3];
    let button = [0, 116, -4];
    for (item, source, reach) in [(326, Water, 7), (327, Lava, 3)] {
        let (mut w, mut life, p, _) = pit(Generator::CURRENT);
        for z in -4..=7 {
            w.set(0, 115, z, Stone);
            w.set(0, 116, z, Air);
            w.set(-1, 116, z, Stone);
            w.set(1, 116, z, Stone);
        }
        for (cell, block) in [(device, Dispenser), (button, StoneButton)] {
            life.change(&mut w, cell, block);
            life.machines.edit(&mut w, cell, [0., 0., 1.], [0, -1, 0]);
        }
        assert!(life.machines.load_dispenser(&mut w, device, item, 0, 1));
        for (after, held) in [(source, 325), (Air, item)] {
            assert!(life.machines.interact(&mut w, button, life.time));
            for _ in 0..240 {
                life.tick(&mut w, &[p.feet]);
                life.take_changes();
            }
            assert_eq!(w.loaded_block(SITE), Some(after));
            for n in 1..=8 {
                assert_eq!(
                    w.get(0, 116, -2 + n).is_fluid(),
                    after != Air && n <= reach,
                    "{source:?} {after:?} {n}"
                );
            }
            assert_eq!(
                life.machines.dispenser_stacks(device).collect::<Vec<_>>(),
                [(held, 0, 1)]
            );
            assert!(life.entities.is_empty());
        }
    }
}
