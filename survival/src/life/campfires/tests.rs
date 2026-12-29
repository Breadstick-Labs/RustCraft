use super::*;
use crate::{
    CraftGrid, creative,
    enchant::Enchantments,
    mining::{HarvestRoll, harvest_state},
    placement,
};
use rustcraft_voxel::{lighting, shape};

const SITE: Cell = [15, 116, 1];
const NEAR: Point = [15.5, 116., 3.5];

fn aim() -> Aim {
    Aim {
        feet: NEAR,
        slot: 0,
        hit: Some((SITE, [15, 117, 1])),
        can_place: true,
        direction: [0., -0.5, -0.866],
    }
}

fn setup(b: Block) -> (World, Life, Explorer) {
    let mut w = World::new(915);
    let mut l = Life::default();
    l.rules.spawn_animals = false;
    l.rules.spawn_monsters = false;
    assert!(l.change(&mut w, SITE, b));
    (w, l, Explorer::default())
}

fn interact(w: &mut World, l: &mut Life, a: &mut Explorer, id: u16) -> Option<Stack> {
    a.pack.items.belt[0] = Some(Stack::one(id));
    l.act(w, a, aim(), false, Some(Command::Use));
    a.pack.items.belt[0]
}

#[test]
fn campfire_poses_preserve_lighting_pick_shape_and_harvest() {
    let silk = (0..20)
        .map(|i| Enchantments(1u64 << (3 * i)))
        .find(|s| s.level(33) == 1)
        .unwrap();
    let roll = HarvestRoll::new(0, 0, SITE);
    for (base, key, light, normal) in [
        (
            Block::Campfire,
            "campfire",
            15,
            Stack {
                id: 263,
                meta: 1,
                count: 2,
            },
        ),
        (Block::SoulCampfire, "soul_campfire", 10, Stack::one(4231)),
    ] {
        let id = base.launch_id();
        let stack = Stack::one(id);
        let mut slots =
            creative::search(key).filter(|(i, _, _)| creative::key(*i as usize) == Some(key));
        assert_eq!(slots.next().unwrap().1, Stack { count: 64, ..stack });
        assert!(slots.next().is_none());
        assert_eq!(placement::block(stack), Some(base));
        assert_eq!(placement::block(Stack { meta: 1, ..stack }), None);
        assert_eq!(
            Block::ALL.iter().filter(|b| b.launch_id() == id).count(),
            24
        );
        for turn in 0..4 {
            for signal in [false, true] {
                for (lit, wet) in [(true, false), (false, false), (false, true)] {
                    let b = base.campfire_pose(turn, lit, signal, wet);
                    assert_eq!(
                        (
                            b.campfire_turn(),
                            b.campfire_lit(),
                            b.campfire_signal(),
                            b.is_waterlogged()
                        ),
                        (turn, lit, signal, wet)
                    );
                    assert_eq!(placement::pick(b), Some(stack));
                    assert_eq!(b.emission(), if lit { light } else { 0 });
                    assert_eq!(lighting::opacity(b), if wet { 3 } else { 0 });
                    assert_eq!(
                        shape::at(b, [Block::Air; 4], true).parts()[0].max,
                        [16, 7, 16]
                    );
                    let hand = harvest_state(b, 0, false, true).unwrap();
                    assert_eq!(hand.ticks, 60);
                    assert_eq!(harvest_state(b, 258, false, true).unwrap().ticks, 10);
                    assert_eq!(hand.drop, Some(normal));
                    assert_eq!(roll.product(b, 0, silk, hand.drop), Some(stack));
                }
            }
        }
    }
}

#[test]
fn campfire_recipes_take_mixed_logs_and_matching_fuel_only() {
    let mut g = CraftGrid {
        slots: [0, 280, 0, 280, 263, 280, 17, 151, 153].map(|id| (id != 0).then(|| Stack::one(id))),
    };
    g.slots[7].as_mut().unwrap().meta = 11;
    for (id, meta, expected) in [
        (263, 0, 4246),
        (263, 1, 4246),
        (88, 0, 4247),
        (4231, 0, 4247),
        (263, 2, 0),
        (87, 0, 0),
    ] {
        g.slots[4] = Some(Stack { id, meta, count: 1 });
        assert_eq!(
            g.result(true),
            (expected != 0).then(|| Stack::one(expected))
        );
        assert_eq!(g.result(false), None);
    }
    g.slots[4] = Some(Stack::one(263));
    g.slots[7] = Some(Stack::one(5));
    assert_eq!(g.result(true), None);
}

#[test]
fn campfire_signal_shovels_water_and_ignition() {
    for b in [Block::Campfire, Block::SoulCampfire] {
        let (mut w, mut l, mut a) = setup(b);
        let under = [15, 115, 1];
        for hay in [Block::HayBlock, Block::HayBlockX, Block::HayBlockZ] {
            l.change(&mut w, under, hay);
            assert!(at(&mut w, SITE).campfire_signal());
        }
        l.change(&mut w, under, Block::Air);
        assert_eq!(at(&mut w, SITE), b);
        for id in [256, 269, 273, 277, 284] {
            assert_eq!(interact(&mut w, &mut l, &mut a, id).unwrap().meta, 1);
            assert_eq!(at(&mut w, SITE), b.with_campfire_lit(false));
            assert_eq!(interact(&mut w, &mut l, &mut a, 259).unwrap().meta, 1);
            assert_eq!(at(&mut w, SITE), b);
        }
        assert_eq!(interact(&mut w, &mut l, &mut a, 326), Some(Stack::one(325)));
        assert!(at(&mut w, SITE).is_waterlogged());
        assert!(!at(&mut w, SITE).campfire_lit());
        assert_eq!(interact(&mut w, &mut l, &mut a, 325), Some(Stack::one(326)));
        assert_eq!(at(&mut w, SITE), b.with_campfire_lit(false));
    }
}

fn drops(l: &Life) -> Vec<u16> {
    l.entities
        .iter()
        .filter_map(|e| {
            if let Body::Drop(s) = e.body {
                Some(s.id)
            } else {
                None
            }
        })
        .collect()
}

#[test]
fn campfire_dries_kelp_and_rejects_non_food_smelting_inputs() {
    let (mut w, mut l, mut a) = setup(Block::SoulCampfire);
    assert_eq!(
        interact(&mut w, &mut l, &mut a, 4281),
        Some(Stack::one(4281))
    );
    assert_eq!(interact(&mut w, &mut l, &mut a, 4279), None);
    for _ in 0..599 {
        l.tick_campfires(&w);
    }
    assert!(drops(&l).is_empty());
    l.tick_campfires(&w);
    assert_eq!(drops(&l), vec![656]);
}

#[test]
fn campfire_bakes_one_potato_and_rejects_its_poisonous_variant() {
    use crate::orchard::{BAKED_POTATO, POISONOUS_POTATO, POTATO};
    let (mut w, mut l, mut a) = setup(Block::Campfire);
    assert_eq!(
        interact(&mut w, &mut l, &mut a, POISONOUS_POTATO),
        Some(Stack::one(POISONOUS_POTATO))
    );
    assert_eq!(interact(&mut w, &mut l, &mut a, POTATO), None);
    for _ in 0..599 {
        l.tick_campfires(&w);
    }
    assert!(drops(&l).is_empty());
    l.tick_campfires(&w);
    assert_eq!(drops(&l), vec![BAKED_POTATO]);
}
#[test]
fn campfire_four_foods_reload_cool_then_finish_without_xp() {
    for b in [Block::Campfire, Block::SoulCampfire] {
        let (mut w, mut l, mut a) = setup(b);
        let foods = [319, 349, 363, 365];
        for id in foods {
            assert_eq!(interact(&mut w, &mut l, &mut a, id), None);
        }
        assert_eq!(interact(&mut w, &mut l, &mut a, 516), Some(Stack::one(516)));
        for _ in 0..300 {
            l.tick_campfires(&w);
        }
        l = serde_json::from_slice(&serde_json::to_vec(&l).unwrap()).unwrap();
        let mut bytes = Vec::new();
        w.snapshot().write_to(&mut bytes).unwrap();
        w = World::from_bytes(&bytes).unwrap();
        assert_eq!(at(&mut w, SITE), b);
        assert_eq!(l.campfire_items(SITE), foods.map(|id| Some(Stack::one(id))));
        interact(&mut w, &mut l, &mut a, 256);
        for _ in 0..10 {
            l.tick_campfires(&w);
        }
        interact(&mut w, &mut l, &mut a, 259);
        for _ in 0..319 {
            l.tick_campfires(&w);
        }
        assert!(drops(&l).is_empty());
        l.tick(&mut w, &[NEAR]);
        assert_eq!(drops(&l), vec![320, 350, 364, 366]);
        assert_eq!(l.entities.len(), 4);
        assert_eq!(l.campfires().count(), 0);
    }
}

#[test]
fn campfire_rejects_invalid_saved_food_and_returns_raw_once() {
    let (mut w, mut l, mut a) = setup(Block::Campfire.with_campfire_lit(false));
    assert_eq!(interact(&mut w, &mut l, &mut a, 516), None);
    let mut state = serde_json::to_value(&l).unwrap();
    let slot = &mut state["campfires"][0][1]["slots"][0];
    assert_eq!(*slot, serde_json::json!([516, 0]));
    for bad in [[516, 600], [15, 0]] {
        let mut wrong = state.clone();
        wrong["campfires"][0][1]["slots"][0] = serde_json::json!(bad);
        assert!(serde_json::from_value::<Life>(wrong).is_err());
    }
    let entry = state["campfires"][0].clone();
    state["campfires"].as_array_mut().unwrap().push(entry);
    assert!(serde_json::from_value::<Life>(state).is_err());
    l.change(&mut w, SITE, Block::Air);
    l.tick_campfires(&w);
    assert_eq!(drops(&l), vec![516]);
}

#[test]
fn campfire_heat_is_contact_damage_only() {
    for (b, amount) in [(Block::Campfire, 1), (Block::SoulCampfire, 2)] {
        let (mut w, mut l, mut a) = setup(b);
        a.vitals.food = 17; // Keep healing from masking contact damage.
        l.tick_actor(&mut w, &mut a, [15.5, 117., 1.5], false);
        assert_eq!(a.vitals.health, 20);
        let top = [15.5, 116. + 7. / 16., 1.5];
        l.tick_actor(&mut w, &mut a, top, false);
        assert_eq!(a.vitals.health, 20 - amount);
        assert_eq!(a.vitals.fire_ticks, 0);
        l.change(&mut w, SITE, b.with_campfire_lit(false));
        for _ in 0..15 {
            l.tick_actor(&mut w, &mut a, top, false);
        }
        assert_eq!(a.vitals.health, 20 - amount);
    }
}

#[test]
fn campfire_contact_uses_armor_and_only_charges_for_accepted_hits() {
    let top = [15.5, 116. + 7. / 16., 1.5];
    for block in [Block::Campfire, Block::SoulCampfire] {
        let (mut w, mut l, mut a) = setup(block);
        a.vitals.food = 17;
        a.gear.armor = [310, 669, 312, 671].map(|id| Some(Stack::one(id)));
        for _ in 0..10 {
            l.tick_actor(&mut w, &mut a, top, false);
        }
        assert_eq!(a.vitals.health, 20);
        assert_eq!(a.vitals.fire_ticks, 0);
        assert_eq!(a.gear.armor.map(|s| s.unwrap().damage()), [1, 0, 1, 0]);
        let saved = serde_json::to_value(&a.vitals).unwrap();
        assert!((saved["exhaustion"].as_f64().unwrap() - 0.1).abs() < 1e-6);
        l.tick_actor(&mut w, &mut a, top, false);
        assert_eq!(a.gear.armor.map(|s| s.unwrap().damage()), [2, 0, 2, 0]);
    }
}

#[test]
fn lava_contact_preserves_only_fire_resistant_armor() {
    let (mut w, mut l, mut a) = setup(Block::Campfire);
    w.set(15, 116, 1, Block::Lava);
    a.gear.armor = [310, 669, 312, 671].map(|id| Some(Stack::one(id)));
    l.tick_actor(&mut w, &mut a, [15.5, 116., 1.5], false);
    assert!(a.vitals.fire_ticks > 0);
    assert_eq!(a.gear.armor.map(|s| s.unwrap().damage()), [1, 0, 1, 0]);
}

#[test]
fn blocking_with_a_sword_cannot_halve_soul_campfire_heat() {
    let (mut w, mut l, mut a) = setup(Block::SoulCampfire);
    a.weapon = Some(crate::life::combat::WeaponUse {
        hand: crate::life::Hand::Main,
        slot: 0,
        item: 272,
        since: 0,
    });
    a.pack.items.belt[0] = Some(Stack::one(272));
    assert!(a.blocking());
    l.tick_actor(&mut w, &mut a, [15.5, 116. + 7. / 16., 1.5], false);
    assert_eq!(a.vitals.health, 18);
}

#[test]
fn campfire_dispenser_and_nether_shots_ignite_dry_logs_only() {
    let b = Block::SoulCampfire.with_campfire_lit(false);
    let (mut w, mut l, _) = setup(b);
    let p = [15, 117, 1];
    let switch = [15, 118, 1];
    for (pos, block) in [(p, Block::Dispenser), (switch, Block::Lever)] {
        w.set(pos[0], pos[1], pos[2], block);
        l.machines.edit(&mut w, pos, [0., -1., 0.], [0, -1, 0]);
    }
    assert!(l.machines.load_dispenser(&mut w, p, 259, 0, 1));
    l.machines.interact(&mut w, switch, 0);
    for _ in 0..6 {
        l.tick(&mut w, &[NEAR]);
    }
    assert!(at(&mut w, SITE).campfire_lit());
    for shot in [51, 377] {
        for wet in [false, true] {
            let logs = b.campfire_pose(0, false, false, wet);
            let (mut w, mut l, _) = setup(logs);
            l.launch_projectile([15.5, 117.1, 1.5], [0., -0.9, 0.], shot, None);
            l.tick(&mut w, &[NEAR]);
            assert_eq!(at(&mut w, SITE), logs.with_campfire_lit(!wet));
        }
    }
}

#[test]
fn campfire_hopper_takes_only_the_loose_product() {
    let (mut w, mut l, mut a) = setup(Block::Campfire);
    let under = [15, 115, 1];
    l.change(&mut w, under, Block::Hopper);
    l.machines.edit(&mut w, under, [1., 0., 0.], [0, -1, 0]);
    interact(&mut w, &mut l, &mut a, 516);
    l.tick(&mut w, &[NEAR]);
    assert_eq!(l.hopper(under).unwrap(), &[None; 5]);
    assert_eq!(l.campfire_items(SITE)[0], Some(Stack::one(516)));
    for _ in 0..598 {
        l.tick_campfires(&w);
    }
    l.tick(&mut w, &[NEAR]);
    assert_eq!(l.hopper(under).unwrap()[0], product(516));
    assert!(drops(&l).is_empty());
}

#[test]
fn campfire_faces_placer_in_water_and_ignores_shovel_from_below() {
    for b in [Block::Campfire, Block::SoulCampfire] {
        let (mut w, mut l, mut a) = setup(b);
        a.pack.items.belt[0] = Some(Stack::one(256));
        let below = [15, 115, 1];
        let underside = Aim {
            hit: Some((SITE, below)),
            ..aim()
        };
        l.act(&mut w, &mut a, underside, false, Some(Command::Use));
        assert_eq!(at(&mut w, SITE), b);
        assert_eq!(a.pack.items.belt[0], Some(Stack::one(256)));
        w.set(15, 116, 1, Block::Water);
        let wet = placement::prepare(&mut w, b, (below, SITE), [1., 0., 0.], [0.5, 1., 0.5])
            .unwrap()
            .0;
        assert_eq!(wet, b.campfire_pose(3, false, false, true));
    }
}

#[test]
fn campfire_splash_puts_out_both_kinds_without_losing_food() {
    use crate::alchemy::{Delivery, Formula, Grade, Kind};
    let (mut w, mut l, mut a) = setup(Block::Campfire);
    interact(&mut w, &mut l, &mut a, 365);
    let other = [16, 116, 1];
    l.change(&mut w, other, Block::SoulCampfire);
    let flask = Formula::find(Kind::Water, Grade::Base)
        .unwrap()
        .stack(Delivery::Splash);
    l.cast_bottle(center(SITE), [0., -1., 0.], flask, Some(1), [0.; 3]);
    l.impacts.push(Impact {
        projectile: l.next_id,
        item: 373,
        at: center(SITE),
        owner: Some(1),
    });
    l.release_bottles(&mut w);
    assert_eq!(at(&mut w, SITE), Block::Campfire.with_campfire_lit(false));
    assert_eq!(
        at(&mut w, other),
        Block::SoulCampfire.with_campfire_lit(false)
    );
    assert_eq!(l.campfire_items(SITE)[0], Some(Stack::one(365)));
}

#[test]
fn campfire_damages_cows_but_spares_fireproof_mobs_and_drops() {
    for (b, damage) in [(Block::Campfire, 1), (Block::SoulCampfire, 2)] {
        let (mut w, mut l, _) = setup(b);
        l.time = 9;
        let top = [15.5, 116. + 7. / 16., 1.5];
        l.entity(top, Body::Creature(Creature::Cow), 10);
        let cow = l.next_id;
        l.entity(top, Body::Creature(Creature::Pigman), 20);
        let pigman = l.next_id;
        l.drop_stack(top, Stack::one(319));
        l.tick(&mut w, &[NEAR]);
        let hp = |id| l.entities.iter().find(|e| e.id == id).unwrap().health;
        assert_eq!(hp(cow), 10 - damage);
        assert_eq!(hp(pigman), 20);
        assert!(!l.burning.contains_key(&cow));
        assert_eq!(drops(&l), vec![319]);
    }
}

#[test]
fn campfire_creative_fills_rack_without_spending_held_item() {
    let (mut w, mut l, mut a) = setup(Block::Campfire);
    a.mode = crate::progress::Mode::Creative;
    assert_eq!(interact(&mut w, &mut l, &mut a, 319), Some(Stack::one(319)));
    assert_eq!(
        l.campfire_items(SITE),
        [Some(Stack::one(319)), None, None, None]
    );
}

#[test]
fn campfire_wire_rejects_bad_racks() {
    let p = [0, 70, 0];
    let rack = |stack| (p, [Some(stack), None, None, None]);
    let pork = Stack::one(319);
    assert!(Life::valid_campfire_view(&vec![rack(pork)]));
    for input in [
        vec![rack(pork), rack(pork)],
        vec![(p, [None; 4])],
        vec![rack(Stack::one(320))],
        vec![rack(Stack { count: 2, ..pork })],
        vec![rack(Stack { meta: 1, ..pork })],
        vec![([i32::MAX, 70, 0], rack(pork).1)],
        (0..257).map(|x| ([x, 70, 0], rack(pork).1)).collect(),
    ] {
        assert!(!Life::valid_campfire_view(&input));
    }
}

#[test]
fn campfire_view_caps_nearest_racks_keeps_gaps_and_breaks_ties_by_cell() {
    let mut life = Life::default();
    let rack = Rack {
        block: 4246,
        slots: [None, Some((319, 1)), None, Some((363, 599))],
    };
    let origin = [0, -22, 0];
    let feet = center(origin);
    for x in [33, 32, 1, -1, -32, -33] {
        life.campfires.insert([x, -22, 0], rack);
    }
    let view = life.campfire_view(feet);
    assert!(view.iter().map(|(p, _)| p[0]).eq([-1, 1, -32, 32]));
    assert_eq!(
        view[0].1,
        [None, Some(Stack::one(319)), None, Some(Stack::one(363))]
    );
    for x in -10..=10 {
        for z in -10..=10 {
            life.campfires.insert([x, -22, z], rack);
        }
    }
    let view = life.campfire_view(feet);
    assert_eq!(view.len(), 256);
    assert_eq!(view[0].0, origin);
    assert!(view.windows(2).all(|w| {
        let [a, b] = [w[0].0, w[1].0];
        (dist(feet, center(a)), a) < (dist(feet, center(b)), b)
    }));
}
