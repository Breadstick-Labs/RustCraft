//! Two live viewers interact with one animal through the host's ordinary ray.
use super::*;
use crate::Frame;
use rustcraft_survival::life::{ActorView, Body, Creature};

fn pen(r: &mut Realm, kind: Creature, health: u16) -> u64 {
    let layer = r.layers.get_mut(&Dimension::Overworld).unwrap();
    for z in [-3, -2] {
        layer.world.set(0, 116, z, Block::Air);
    }
    layer
        .life
        .entity([0.5, 116., -1.5], Body::Creature(kind), health);
    layer.life.entities.last().unwrap().id
}

fn offer(r: &mut Realm, who: Id) -> Result<()> {
    r.input(
        &who,
        Input {
            pitch: -0.52,
            command: Some(Command::Use),
            ..Default::default()
        },
    )
}

fn animal(frame: &Frame, id: u64) -> &ActorView {
    frame.entities.iter().find(|e| e.id == id).unwrap()
}

fn tame(r: &mut Realm, id: u64, food: u16) -> Result<()> {
    // The next host step advances the clock before Use. A time equal to
    // the entity ID makes the first taming roll succeed for both species.
    r.layers.get_mut(&Dimension::Overworld).unwrap().life.time = id - 1;
    r.explorers.get_mut(&A).unwrap().pack.items.belt[0] = Some(Stack::one(food));
    offer(r, A)?;
    r.step();
    for who in [A, B] {
        let frame = snapshot(r, who)?;
        let pet = animal(&frame, id);
        assert!(pet.bonded() && pet.seated());
        assert!(frame.explorer.pack.items.belt[0].is_none());
    }
    Ok(())
}

fn in_pack(frame: &Frame, item: u16) -> u32 {
    let items = &frame.explorer.pack.items;
    items
        .belt
        .iter()
        .chain(&items.bag)
        .flatten()
        .filter(|s| s.id == item)
        .map(|s| u32::from(s.count))
        .sum()
}

fn dropped(frame: &Frame, item: u16) -> u32 {
    frame
        .entities
        .iter()
        .filter_map(|e| match e.body {
            Body::Drop(s) if s.id == item => Some(u32::from(s.count)),
            _ => None,
        })
        .sum()
}

#[test]
fn one_wolf_courtship_returns_one_bowl_even_with_two_full_packs() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut r = setup(dir.path())?;
    let id = pen(&mut r, Creature::Wolf, 8);
    tame(&mut r, id, 352)?;

    // Neither actor needs to eat. Both offer stew to the full-health wolf.
    // Submit the guest first to distinguish arrival order from actor order.
    for who in [B, A] {
        let items = &mut r.explorers.get_mut(&who).unwrap().pack.items;
        items.belt.fill(Some(Stack::one(1)));
        items.bag.fill(Some(Stack::one(1)));
        items.belt[0] = Some(Stack::one(413));
        offer(&mut r, who)?;
    }
    r.step();
    let check = |r: &Realm| -> Result<()> {
        for (who, paid) in [(A, true), (B, false)] {
            let f = snapshot(r, who)?;
            let wolf = animal(&f, id);
            assert_eq!(wolf.health, 40);
            assert!(wolf.bonded() && wolf.seated());
            assert!(f.courting.contains(&id));
            assert_eq!(in_pack(&f, 281), u32::from(paid));
            assert_eq!(in_pack(&f, 413), u32::from(!paid));
            assert_eq!(dropped(&f, 281) + dropped(&f, 413), 0);
            assert_eq!(
                f.explorer.journal.used.get(&413).copied().unwrap_or(0),
                u32::from(paid)
            );
            assert_eq!(
                f.peers[0].held,
                Some(Stack::one(if paid { 413 } else { 281 }))
            );
            assert!(!f.interaction.eating());
        }
        Ok(())
    };
    check(&r)?;
    let mut r = restart(r, dir.path())?;
    check(&r)?;
    offer(&mut r, B)?;
    r.step();
    check(&r)
}

#[test]
fn one_cat_can_be_healed_by_its_owner_and_fed_by_a_guest_on_the_same_tick() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut r = setup(dir.path())?;
    let id = pen(&mut r, Creature::Cat, 1);
    tame(&mut r, id, 349)?;
    // Leave a second fish for a repeated guest press after reload.
    for (who, food, count) in [(B, 349, 2), (A, 516, 1)] {
        r.explorers.get_mut(&who).unwrap().pack.items.belt[0] = Some(Stack {
            count,
            ..Stack::one(food)
        });
        offer(&mut r, who)?;
    }
    r.step();
    let check = |r: &Realm, bite| -> Result<()> {
        for who in [A, B] {
            let f = snapshot(r, who)?;
            let cat = animal(&f, id);
            assert_eq!(cat.health, 3);
            assert!(cat.bonded() && cat.seated() && cat.cat_courting());
            assert_eq!(cat.pet_meal_age(), bite);
            assert_eq!(in_pack(&f, 349), u32::from(who == B));
            assert_eq!(in_pack(&f, 516), 0);
            assert_eq!(f.explorer.journal.used[&349], 1);
            assert_eq!(
                f.explorer.journal.used.get(&516).copied().unwrap_or(0),
                u32::from(who == A)
            );
        }
        Ok(())
    };
    check(&r, Some(0))?;
    let mut r = restart(r, dir.path())?;
    check(&r, None)?;
    offer(&mut r, B)?;
    r.step();
    check(&r, None)
}

#[test]
fn two_milkings_pay_for_both_buckets_and_the_overflow_changes_hands_once() -> Result<()> {
    let dir = tempfile::tempdir()?;
    let mut r = setup(dir.path())?;
    let goat = pen(&mut r, Creature::Goat, 10);
    let pack = &mut r.explorers.get_mut(&B).unwrap().pack.items;
    pack.belt.fill(Some(Stack::one(1)));
    pack.bag.fill(Some(Stack::one(1)));
    pack.belt[0] = Some(Stack {
        count: 2,
        ..Stack::one(325)
    });
    r.explorers.get_mut(&A).unwrap().pack.items.belt[0] = Some(Stack::one(325));
    for who in [B, A] {
        offer(&mut r, who)?;
    }
    r.step();
    let check = |r: &Realm, loose: u32, drank: u32| -> Result<()> {
        for who in [A, B] {
            let f = snapshot(r, who)?;
            assert!(matches!(
                animal(&f, goat).body,
                Body::Creature(Creature::Goat)
            ));
            let first = who == A;
            assert_eq!(in_pack(&f, 325), if first { drank } else { 1 });
            assert_eq!(in_pack(&f, 335), if first { 2 - loose - drank } else { 0 });
            assert_eq!(dropped(&f, 335), loose);
            assert_eq!(dropped(&f, 325), 0);
            assert_eq!(f.explorer.journal.used[&325], 1);
            assert_eq!(
                f.explorer.journal.used.get(&335).copied().unwrap_or(0),
                if first { drank } else { 0 }
            );
        }
        Ok(())
    };
    check(&r, 1, 0)?;
    let mut r = restart(r, dir.path())?;
    check(&r, 1, 0)?;
    r.online
        .get_mut(&A)
        .unwrap()
        .player
        .relocate([0.5, 116., -1.]);
    for _ in 0..14 {
        r.step();
    }
    check(&r, 0, 0)?;
    tick(&mut r, Some(Command::Eat))?;
    for _ in 1..32 {
        tick(&mut r, None)?;
    }
    tick(&mut r, Some(Command::EndMeal))?;
    check(&r, 0, 1)?;
    let r = restart(r, dir.path())?;
    check(&r, 0, 1)
}

mod stacked_buckets {
    use super::*;
    use crate::realm::rest_tests::prepare;
    use rustcraft_survival::{
        Inventory,
        life::{ActionSound, Feedback},
        progress::Mode,
    };

    fn empties(count: u8) -> Stack {
        Stack {
            count,
            ..Stack::one(325)
        }
    }

    fn check_cue(f: &Frame, mine: bool, note: Feedback, sound: ActionSound) {
        let now = f.simulation_clock;
        assert_eq!(f.interaction.message(now), mine.then_some(note));
        assert_eq!(
            f.interaction.gesture(now).sound,
            mine.then_some((now, sound))
        );
        assert_eq!(f.peers[0].gesture.sound, (!mine).then_some((now, sound)));
    }

    #[test]
    fn only_the_milker_pays_and_the_empty_handed_peer_recovers_the_spill_once() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let mut r = setup(dir.path())?;
        pen(&mut r, Creature::Goat, 10);
        let mut full = Inventory::default();
        full.belt.fill(Some(Stack::one(1)));
        full.bag.fill(Some(Stack::one(1)));
        full.belt[0] = Some(empties(16));
        r.explorers.get_mut(&B).unwrap().pack.items = full.clone();
        offer(&mut r, B)?;
        r.step();
        full.belt[0] = Some(empties(15));
        for who in [A, B] {
            check_cue(
                &snapshot(&r, who)?,
                who == B,
                Feedback::Milked,
                ActionSound::FillMilk,
            );
        }

        let check = |r: &Realm, recovered: Option<Stack>| -> Result<()> {
            let mut recipient = Inventory::default();
            recipient.belt[0] = recovered;
            for (who, own, other) in [(A, &recipient, &full), (B, &full, &recipient)] {
                let f = snapshot(r, who)?;
                assert_eq!(&f.explorer.pack.items, own);
                assert_eq!(f.peers[0].held, other.belt[0]);
                assert_eq!(dropped(&f, 335), u32::from(recovered.is_none()));
                assert_eq!(dropped(&f, 325), 0);
                let used = &f.explorer.journal.used;
                assert_eq!(used.get(&325).copied(), (who == B).then_some(1));
                assert_eq!(
                    used.get(&335).copied(),
                    (who == A && recovered == Some(empties(1))).then_some(1)
                );
            }
            Ok(())
        };
        check(&r, None)?;
        let mut r = restart(r, dir.path())?;
        check(&r, None)?;
        r.online
            .get_mut(&A)
            .unwrap()
            .player
            .relocate([0.5, 116., -1.]);
        for _ in 0..14 {
            r.step();
        }
        check(&r, Some(Stack::one(335)))?;
        // Drink the recovered item in place without replacing the selected stack.
        tick(&mut r, Some(Command::Eat))?;
        for _ in 1..32 {
            tick(&mut r, None)?;
        }
        tick(&mut r, Some(Command::EndMeal))?;
        check(&r, Some(empties(1)))?;
        check(&restart(r, dir.path())?, Some(empties(1)))
    }

    #[test]
    fn only_one_of_two_full_stacks_draws_the_last_water_even_after_restart() -> Result<()> {
        for mode in [Mode::Survival, Mode::Hardcore] {
            for (source, drained) in [
                (Block::Water, Block::Air),
                (Block::CauldronFull, Block::Cauldron),
            ] {
                let dir = tempfile::tempdir()?;
                let mut r = Realm::open(dir.path(), "BedTest", None)?;
                r.mode = mode;
                let mut r = prepare(r)?;
                let world = &mut r.layers.get_mut(&Dimension::Overworld).unwrap().world;
                world.set(0, 116, -3, Block::Air);
                world.set(0, 116, -2, source);
                let mut unchanged = Inventory::default();
                unchanged.belt[0] = Some(empties(16));
                // Reverse arrival order. Both rays target the same source on the same tick.
                for who in [B, A] {
                    r.explorers.get_mut(&who).unwrap().pack.items = unchanged.clone();
                    offer(&mut r, who)?;
                }
                r.step();
                let mut winner = unchanged.clone();
                winner.belt[0] = Some(empties(15));
                winner.belt[1] = Some(Stack::one(326));
                let check = |r: &mut Realm, fresh: bool| -> Result<()> {
                    let world = &mut r.layers.get_mut(&Dimension::Overworld).unwrap().world;
                    assert_eq!(world.get(0, 116, -2), drained);
                    for (who, own, other) in [(A, &winner, &unchanged), (B, &unchanged, &winner)] {
                        let f = snapshot(r, who)?;
                        assert_eq!(f.explorer.mode, mode);
                        assert_eq!(&f.explorer.pack.items, own);
                        assert_eq!(f.peers[0].held, other.belt[0]);
                        assert_eq!(dropped(&f, 325) + dropped(&f, 326), 0);
                        assert_eq!(
                            f.explorer.journal.used.get(&325).copied(),
                            (who == A).then_some(1)
                        );
                        if fresh {
                            check_cue(&f, who == A, Feedback::DrewWater, ActionSound::DrawWater);
                        } else {
                            assert_eq!(f.interaction.message(f.simulation_clock), None);
                            assert_eq!(f.interaction.gesture(f.simulation_clock).sound, None);
                            assert_eq!(f.peers[0].gesture.sound, None);
                        }
                    }
                    Ok(())
                };
                check(&mut r, true)?;
                let mut r = restart(r, dir.path())?;
                check(&mut r, false)?;
                offer(&mut r, B)?;
                r.step();
                check(&mut r, false)?;
            }
        }
        Ok(())
    }
}
