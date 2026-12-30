use super::*;

fn item(id: u16, meta: u64) -> Stack {
    Stack { id, meta, count: 1 }
}

fn step(l: &mut Life, w: &mut World) {
    let mobs: Vec<_> = l
        .entities
        .iter()
        .enumerate()
        .filter_map(|(i, e)| Mob::snapshot(e, &l.environment, l.night(), l.time).map(|m| (i, m)))
        .collect();
    l.partners(w, &mobs);
    l.time += 1;
}

#[test]
fn each_display_material_returns_the_original_block_only_once() {
    use Swallowed::*;
    let (original, mut w) = arena();
    for (n, (stack, group)) in [
        (item(163, 4), Stone),
        (item(5, 2), Wood),
        (item(252, 3), Earth),
        (item(219, 2), Metal),
        (item(216, 9), Coral),
        (item(35, 14), Wool),
        (item(4171, 0), PackedIce),
        (item(157, 4), Mushroom),
        (item(222, 0), Honeycomb),
        (item(88, 0), SoulSand),
        (item(46, 0), Tnt),
        (item(4230, 0), Magma),
        (item(4172, 0), BlueIce),
    ]
    .into_iter()
    .enumerate()
    {
        let mut l = original.clone();
        let id = add(&mut l, SulfurCube, 0, -2);
        let (mut a, mut p) = farmer(Survival);
        p.pitch = -0.55;
        a.pack.items.belt[0] = Some(Stack { count: 2, ..stack });
        press(&mut l, &mut w, &mut a, &p, Use);
        assert_eq!(a.pack.items.belt[0], Some(stack), "{group:?}");
        press(&mut l, &mut w, &mut a, &p, Use);
        assert_eq!(a.pack.items.belt[0], Some(stack));
        l = reload(&l);
        let e = mob(&l, id);
        assert_eq!(l.carried(e), Some(stack));
        assert_eq!(group as usize, n);
        assert_eq!(e.form.swallowed(), Some(group));
        let mut wrong = e.clone();
        wrong.body = Body::Creature(CopperGolem);
        assert!(!wrong.valid_form());
        let mut death = l.clone();
        death.creature_loot(e, 3);
        death.creature_loot(e, 3);
        assert_eq!(drops(&death), [stack]);
        a.pack.items.belt[0] = Some(Stack::one(359));
        press(&mut l, &mut w, &mut a, &p, Use);
        press(&mut l, &mut w, &mut a, &p, Use);
        assert_eq!(a.pack.items.belt[0].unwrap().damage(), 1);
        assert_eq!(mob(&l, id).form, Form::Natural);
        assert!(l.families.carried.is_empty());
        let e = mob(&l, id).clone();
        l.creature_loot(&e, 0);
        assert_eq!(drops(&l), [stack]);
    }
}

#[test]
fn replacement_releases_one_item_and_empty_or_forged_cubes_yield_nothing() {
    let (mut l, mut w) = arena();
    let id = add(&mut l, SulfurCube, 0, -2);
    assert!(
        !serde_json::to_value(&l).unwrap()["families"]
            .as_object()
            .unwrap()
            .contains_key("carried")
    );
    l = reload(&l);
    l.entities[0].form = Form::Sulfur(crate::life::Swallowed::Stone);
    assert!(!l.shear_outlet(&mut w, [0, Y, -2]));
    for s in [
        item(12, 0),
        item(163, 0),
        item(44, 0),
        item(35, 16),
        item(325, 0),
        item(7, 0),
        item(238, 0),
    ] {
        assert!(!l.give_block(0, s), "{s:?}");
    }
    l.entities[0].body = Body::Young(SulfurCube);
    assert!(!l.give_block(0, item(1, 0)));
    l.entities[0].body = Body::Creature(SulfurCube);
    l.wild_since.insert(id, 1);
    assert!(l.give_block(0, item(35, 12)));
    assert!(!l.wild_since.contains_key(&id));
    assert!(l.give_block(0, item(35, 1)));
    assert_eq!(drops(&l), [item(35, 12)]);
    let pos = rustcraft_voxel::ChunkPos::at(0, -2);
    w.unload(pos);
    l = reload(&l);
    step(&mut l, &mut w);
    assert!(w.loaded(pos).is_none());
    assert_eq!(l.carried(mob(&l, id)), Some(item(35, 1)));
    l.entities.remove(0);
    step(&mut l, &mut w);
    assert!(l.families.carried.is_empty());
}

#[test]
fn a_drop_can_feed_only_one_cube_and_shearing_delays_reabsorption() {
    let (mut l, mut w) = arena();
    let id = add(&mut l, SulfurCube, 0, -2);
    let other = add(&mut l, SulfurCube, 0, -2);
    l.drop_stack(point(0, -2), item(35, 4));
    step(&mut l, &mut w);
    assert!(l.families.carried.is_empty());
    l.entities[2].age = 50;
    l.rules.mob_griefing = false;
    step(&mut l, &mut w);
    assert!(l.families.carried.is_empty());
    assert_ne!(l.entities[2].health, 0);
    l.rules.mob_griefing = true;
    step(&mut l, &mut w);
    assert_eq!(l.carried(mob(&l, id)), Some(item(35, 4)));
    assert_eq!(l.carried(mob(&l, other)), None);
    assert_eq!(l.entities[2].health, 0);
    l.entities.truncate(1);
    assert!(l.shear_outlet(&mut w, [0, Y, -2]));
    l.entities[1].age = 50;
    for n in 0..99 {
        step(&mut l, &mut w);
        if n == 55 {
            l = reload(&l);
        }
        assert!(l.families.carried.is_empty());
    }
    step(&mut l, &mut w);
    assert_eq!(l.carried(mob(&l, id)), Some(item(35, 4)));
}

#[test]
fn only_an_uninterrupted_daytime_offer_equips_a_poppy() {
    let (mut base, mut w) = arena();
    let iron = add(&mut base, IronGolem, 3, -2);
    let copper = add(&mut base, CopperGolem, 0, -2);
    base.entities[1].set_patina(2);
    base.time = (0..)
        .find(|time| mix(w.seed() ^ iron.rotate_left(31) ^ time).is_multiple_of(8000))
        .unwrap();
    for block in ["night", "wall", "villager", "outside", "anger", "none"] {
        let mut l = base.clone();
        l.set_world_time(if block == "night" { 15000 } else { 1500 });
        if block == "wall" {
            for y in Y..=Y + 3 {
                w.set(1, y, -2, Block::Stone);
            }
        }
        if block == "villager" {
            add(&mut l, Villager, 2, -2);
        }
        for tick in 0..400 {
            step(&mut l, &mut w);
            if tick == 150 {
                l = reload(&l);
                l.entities.reverse();
                if block == "outside" {
                    l.entities[0].at = point(-12, -2);
                }
                if block == "anger" {
                    l.environment.angry.insert(iron, l.time + 300);
                }
            }
            assert_eq!(l.carried(mob(&l, copper)), None);
        }
        if block == "wall" {
            for y in Y..=Y + 3 {
                w.set(1, y, -2, Block::Air);
            }
        }
        step(&mut l, &mut w);
        let poppy = Block::Poppy;
        let expected = (block == "none").then_some(item(poppy.launch_id(), poppy.variant().into()));
        assert_eq!(l.carried(mob(&l, copper)), expected, "{block}");
        if let Some(expected) = expected {
            assert_eq!(
                mob(&l, copper).form,
                Form::Copper {
                    stage: 2,
                    carrying: true
                }
            );
            let mut second = l.clone();
            second.creature_loot(mob(&l, copper), 2);
            let loot = drops(&second);
            assert_eq!(loot.len(), 2);
            assert!(loot.contains(&expected));
            assert!(
                loot.iter()
                    .any(|s| s.id == 605 && (1..=5).contains(&s.count) && s.valid())
            );
            let (mut a, mut p) = farmer(Survival);
            p.pitch = -0.53;
            a.pack.items.belt[0] = Some(Stack::one(359));
            press(&mut l, &mut w, &mut a, &p, Use);
            assert_eq!(
                mob(&l, copper).form,
                Form::Copper {
                    stage: 2,
                    carrying: false
                }
            );
            assert_eq!(drops(&l), [expected]);
            assert!(!l.shear_outlet(&mut w, [0, Y, -2]));
        }
    }
}

#[test]
fn a_block_or_flint_offer_passes_over_full_wrong_or_primed_cubes() {
    let (mut life, _) = arena();
    let at = [0, Y, -2];
    let stone = Stack::one(1);
    let tnt = Stack::one(46);
    let first = add(&mut life, SulfurCube, 0, -2);
    let second = add(&mut life, SulfurCube, 0, -2);
    life.entities.reverse();
    assert!(life.dispense_cube(at, stone));
    assert_eq!(life.carried(mob(&life, first)), Some(stone));
    assert!(life.dispense_cube(at, stone));
    assert_eq!(life.carried(mob(&life, second)), Some(stone));
    assert!(!life.dispense_cube(at, stone));
    assert!(!life.prime_cube_outlet(at));
    assert!(drops(&life).is_empty());
    // The first cube still carries stone and cannot ignite.
    assert!(life.give_block(0, tnt));
    assert!(life.prime_cube_outlet(at));
    assert_eq!(life.families.primer[&second], 120);
    assert!(!life.prime_cube_outlet(at));
    let mut life = reload(&life);
    assert!(life.dispense_cube(at, tnt));
    assert!(life.prime_cube_outlet(at));
    assert_eq!(life.families.primer[&first], 120);
    assert!(!life.dispense_cube(at, stone));
    assert_eq!(drops(&life), [stone, stone]);
}
