use super::*;
use crate::progress::Mode;
use rustcraft_voxel::vehicles::VehicleKind;

const TARGET: Cell = [3, Y, -2];

fn look(p: &Player) -> Aim {
    Aim {
        feet: p.feet,
        hit: Some((TARGET, [3, Y, -1])),
        ..aim(0.)
    }
}

fn anger(l: &Life, id: u64) -> Option<u64> {
    l.brains.get(&id).and_then(|b| b.alarm).map(|a| a.owner)
}

fn open(l: &mut Life, w: &mut World, a: &mut Explorer, p: &Player) {
    a.pack.items.belt[0] = None;
    l.act_from(w, a, look(p), false, Some(Command::Use), Some(p));
}

#[test]
fn protected_storage_requires_a_successful_open_in_sight_of_an_idle_adult() {
    for (block, guarded) in [
        (Block::Chest, true),
        (Block::TrappedChest, true),
        (Block::CopperChest, true),
        (Block::EnderChest, true),
        (Block::Barrel, true),
        (Block::ShulkerBox, true),
        (Block::Hopper, false),
        (Block::Furnace, false),
    ] {
        let (mut l, mut w) = arena();
        let (mut a, p) = buyer();
        let clear = add(&mut l, Piglin, 0, 0);
        let hidden = add(&mut l, Piglin, 3, 4);
        let young = add(&mut l, Piglin, 3, -4);
        l.entities.last_mut().unwrap().body = Body::Young(Piglin);
        let brute = add(&mut l, PiglinBrute, 2, 0);
        w.set(3, Y + 1, 2, Block::Stone);
        w.set(3, Y, -2, block);
        open(&mut l, &mut w, &mut a, &p);
        assert!(!matches!(a.station, Station::Closed), "{block:?}");
        reload(&mut l);
        assert_eq!(anger(&l, clear), guarded.then_some(a.owner), "{block:?}");
        for id in [hidden, young, brute] {
            assert_eq!(anger(&l, id), None, "{block:?} {id}");
        }
    }
}

#[test]
fn loaded_shape_sight_and_inactive_cells_apply_to_witnesses_only() {
    for (cover, sees) in [
        (Block::Slab, true),
        (Block::UpperOakSlab, false),
        (Block::Air, true),
    ] {
        let (mut l, mut w) = arena();
        let (mut a, p) = buyer();
        let witness = add(&mut l, Piglin, 0, 0);
        let cold = add(&mut l, Piglin, -2, 0);
        let far = add(&mut l, Piglin, 20, 0);
        w.set(1, Y + 1, 0, cover);
        w.set(3, Y, -2, Block::Chest);
        let pos = rustcraft_voxel::ChunkPos::at(-2, 0);
        w.unload(pos);
        open(&mut l, &mut w, &mut a, &p);
        assert_eq!(anger(&l, witness), sees.then_some(a.owner));
        for id in [cold, far] {
            assert_eq!(anger(&l, id), None);
        }
        assert!(w.loaded(pos).is_none());
    }
}

#[test]
fn only_successful_survival_breaks_provoke_even_when_the_miner_is_hidden() {
    for (b, guarded) in [
        (Block::GoldBlock, true),
        (Block::RawGoldBlock, true),
        (Block::GildedBlackstone, true),
        (Block::GoldOre, true),
        (Block::NetherGoldOre, true),
        (Block::DeepslateGoldOre, true),
        (Block::Chest, true),
        (Block::Barrel, true),
        (Block::IronOre, false),
        (Block::Furnace, false),
        (Block::Hopper, false),
    ] {
        for mode in [Mode::Survival, Mode::Creative] {
            let (mut l, mut w) = arena();
            let (mut a, p) = buyer();
            let witness = add(&mut l, Piglin, 0, 0);
            a.mode = mode;
            let tool = Some(Stack::one(278));
            a.pack.items.belt[0] = tool;
            w.set(1, Y + 1, 0, Block::Stone);
            w.set(3, Y, -2, b);
            let mut out = Outcome::default();
            for _ in 0..200 {
                l.mine(&mut w, &mut a, look(&p), None, tool, &mut out);
                if out.changed.is_some() {
                    break;
                }
                assert_eq!(anger(&l, witness), None);
            }
            assert_eq!(out.changed, Some(TARGET), "{b:?}");
            reload(&mut l);
            assert_eq!(
                anger(&l, witness),
                (guarded && mode == Mode::Survival).then_some(a.owner),
                "{mode:?} {b:?}"
            );
        }
    }
}

#[test]
fn the_first_eligible_witness_targets_only_the_opener_after_reload() {
    for reverse in [true, false] {
        let (mut l, mut w) = arena();
        let (mut a, p) = buyer();
        let (mut b, q) = player(9, -2);
        b.gear.armor[0] = Some(Stack::one(314));
        let id = add(&mut l, Piglin, 0, 0);
        let busy = add(&mut l, Piglin, 2, 0);
        assert!(l.offer_gold(&mut a, 0, 1));
        w.set(3, Y, -2, Block::Chest);
        open(&mut l, &mut w, &mut a, &p);
        reload(&mut l);
        assert_eq!(anger(&l, busy), None);
        assert_eq!(anger(&l, id), Some(a.owner));
        l.anger_piglins(&mut w, &b, q.feet, Some(&q), true);
        let mut viewers = [(&a, &p), (&b, &q)];
        if reverse {
            viewers.reverse();
        }
        l.tick_players(&mut w, viewers);
        assert_eq!(
            l.brains[&id].plan.focus,
            Some(brain::Focus::Player(a.owner))
        );
        assert!(l.brains[&busy].inspecting_gold());
    }
}

#[test]
fn attacking_an_ally_beats_gold_armor_but_does_not_give_babies_a_target() {
    for body in [
        Body::Creature(Piglin),
        Body::Young(Piglin),
        Body::Creature(PiglinBrute),
    ] {
        let (mut l, mut w) = arena();
        let (mut a, mut p) = buyer();
        p.feet = point(0, 0);
        p.yaw = 0.;
        p.pitch = -0.4;
        let victim = add(&mut l, Piglin, 0, -2);
        l.entities[0].body = body;
        let adult = add(&mut l, Piglin, 5, -2);
        let far = add(&mut l, Piglin, 17, -2);
        let baby = add(&mut l, Piglin, 3, -2);
        l.entities.last_mut().unwrap().body = Body::Young(Piglin);
        let strike = Aim {
            feet: p.feet,
            direction: p.forward().to_array(),
            ..aim(0.)
        };
        l.act_from(
            &mut w,
            &mut a,
            strike,
            true,
            Some(Command::Attack),
            Some(&p),
        );
        assert!(mob(&l, victim).health < 20, "{body:?}");
        reload(&mut l);
        assert_eq!(anger(&l, adult), Some(a.owner));
        for id in [baby, far] {
            assert_eq!(anger(&l, id), None);
        }
        l.tick_players(&mut w, [(&a, &p)]);
        assert_eq!(
            l.brains[&adult].plan.focus,
            Some(brain::Focus::Player(a.owner))
        );
        assert_eq!(l.brains[&baby].plan.focus, None);
    }
}

#[test]
fn freight_is_guarded_on_open_but_ordinary_boarding_and_hopper_carts_are_quiet() {
    use VehicleKind::*;
    for kind in [
        ChestCart,
        HopperCart { enabled: true },
        ChestBoat(621),
        ChestBoat(631),
    ] {
        let boat = matches!(kind, ChestBoat(_));
        for riding in [false, true] {
            if riding && !boat {
                continue;
            }
            let (mut l, mut w) = arena();
            let (mut a, mut p) = buyer();
            let id = add(&mut l, Piglin, 0, 0);
            let at = [3, Y, -3];
            w.set(3, Y, -3, if boat { Block::PackedIce } else { Block::Rail });
            let vehicle = l.fleet.launch(&mut w, kind, at, [0., 0., -1.]).unwrap();
            p.feet = point(3, 0);
            p.sneaking = boat && !riding;
            p.yaw = 0.;
            let v = l.fleet.views().next().unwrap();
            p.pitch = (v.at[1] + 0.25 - p.eye().y).atan2(p.feet[2] - v.at[2]);
            let aim = Aim {
                feet: p.feet,
                direction: p.forward().to_array(),
                ..aim(0.)
            };
            l.vehicle_use(&mut w, &mut a, aim, Some(&p)).unwrap();
            if riding {
                assert!(a.mount.is_some());
                assert_eq!(anger(&l, id), None);
                l.act_from(
                    &mut w,
                    &mut a,
                    aim,
                    false,
                    Some(Command::Inventory),
                    Some(&p),
                );
            }
            assert_eq!(a.window, Some([vehicle, 0]));
            reload(&mut l);
            assert_eq!(
                anger(&l, id),
                (!matches!(kind, HopperCart { .. })).then_some(a.owner)
            );
        }
    }
}

#[test]
fn natural_weapons_see_only_the_opener_in_their_own_realm() {
    for weapon in [Weapon::Crossbow, Weapon::GoldenSword, Weapon::GoldenSpear] {
        let seed = (0..1024)
            .find(|&n| {
                loadout::outfit(Piglin, n, Difficulty::Normal, 0)
                    .unwrap()
                    .0
                    .weapon(Piglin)
                    == weapon
            })
            .unwrap();
        let (mut surface, mut world) = arena();
        let (mut under, mut nether) = arena_in(world.generator().nether());
        let (mut a, p) = buyer();
        for (l, w) in [(&mut surface, &mut world), (&mut under, &mut nether)] {
            w.set(3, Y, -2, Block::Chest);
            l.admit_natural(w, point(0, 0), Piglin, seed);
            l.admit_natural(w, point(3, 4), Piglin, seed);
            w.set(3, Y + 1, 2, Block::Stone);
            assert_eq!(l.entities[0].weapon(), weapon);
        }
        let near = under.entities[0].id;
        let hidden = under.entities[1].id;
        open(&mut under, &mut nether, &mut a, &p);
        reload(&mut surface);
        reload(&mut under);
        assert_eq!(anger(&surface, near), None);
        assert_eq!(anger(&under, near), Some(a.owner));
        assert_eq!(anger(&under, hidden), None);
        under.tick_players(&mut nether, [(&a, &p)]);
        assert_eq!(
            under.brains[&near].plan.focus,
            Some(brain::Focus::Player(a.owner))
        );
    }
}

#[test]
fn canceled_break_creative_sword_and_covered_chest_leave_the_group_idle() {
    let (mut l, mut w) = arena();
    let (mut a, p) = buyer();
    let id = add(&mut l, Piglin, 0, 0);
    w.set(3, Y, -2, Block::Chest);
    w.set(3, Y + 1, -2, Block::Stone);
    open(&mut l, &mut w, &mut a, &p);
    assert!(matches!(a.station, Station::Closed));
    assert_eq!(anger(&l, id), None);
    let mut out = Outcome::default();
    l.mine(&mut w, &mut a, look(&p), None, None, &mut out);
    assert!(a.mining_cell().is_some());
    l.mine(&mut w, &mut a, aim(0.), None, None, &mut out);
    assert_eq!(a.mining_cell(), None);
    a.mode = Mode::Creative;
    let sword = Some(Stack::one(276));
    a.pack.items.belt[0] = sword;
    l.mine(&mut w, &mut a, look(&p), None, sword, &mut out);
    assert_eq!(out.changed, None);
    assert_eq!(w.loaded_block(TARGET), Some(Block::Chest));
    assert_eq!(anger(&l, id), None);
}

#[test]
fn a_lethal_blow_warns_loaded_allies_without_confiscating_pending_gold() {
    let (mut l, mut w) = arena();
    let (mut a, _) = buyer();
    let victim = add(&mut l, Piglin, 0, -2);
    l.entities[0].health = 1;
    let witness = add(&mut l, Piglin, 5, -2);
    let cold = add(&mut l, Piglin, -3, -2);
    let missing = rustcraft_voxel::ChunkPos::at(-3, -2);
    w.unload(missing);
    assert!(l.offer_gold(&mut a, 0, 0));
    let press = Aim {
        feet: point(0, 0),
        ..aim(0.)
    };
    l.act(&mut w, &mut a, press, true, Some(Command::Attack));
    reload(&mut l);
    assert!(l.entities.iter().all(|e| e.id != victim));
    assert_eq!(anger(&l, witness), Some(a.owner));
    assert_eq!(anger(&l, cold), None);
    assert_eq!(drops(&l).iter().filter(|s| s.id == 266).count(), 1);
}
