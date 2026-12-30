use rustcraft_survival::{
    CraftGrid, Furnace, Inventory, Stack, creative, harvest, item,
    life::{Aim, Body, Command, Creature, Explorer, Life, villagers::Profession},
    placement,
};
use rustcraft_voxel::{Block, World, lighting, machines::Instrument, maps::Atlas};

#[test]
fn ore_furnace_routes_accept_silk_and_legacy_inputs() {
    for (ore, output, meta) in [
        (4103, 647, 0),
        (4104, 263, 0),
        (4105, 264, 0),
        (4106, 266, 0),
        (4107, 265, 0),
        (4108, 775, 0),
        (4109, 331, 0),
        (4110, 266, 0),
        (14, 266, 0),
        (15, 265, 0),
        (645, 266, 0),
        (646, 265, 0),
    ] {
        assert_eq!(
            Furnace::result_for(Stack::one(ore)),
            Some(Stack {
                id: output,
                meta,
                count: 1
            }),
            "{ore}"
        );
        if ore < 4103 {
            continue;
        }
        assert_eq!(
            Furnace::result_for(Stack {
                meta: 1,
                ..Stack::one(ore)
            }),
            None,
            "{ore}"
        );
    }
}

#[test]
fn stone_and_deepslate_metal_ores_supply_raw_materials() {
    for (ore, pick, raw) in [
        (14, 257, 645),
        (15, 274, 646),
        (4106, 257, 645),
        (4107, 274, 646),
    ] {
        assert_eq!(
            harvest(ore, pick, false, true).unwrap().drop,
            Some(Stack::one(raw))
        );
    }
}

#[test]
fn scrap_and_gold_combine_in_any_order_only_on_a_table() {
    for space in 0..9 {
        let mut grid = CraftGrid::default();
        let mut bag = Inventory::default();
        for i in 1..=8 {
            grid.slots[(space + i) % 9] = Some(Stack::one(if i % 2 == 0 { 647 } else { 266 }));
        }
        assert_eq!(grid.result(false), None);
        grid.slots[(space + 1) % 9] = Some(Stack::one(371));
        assert_eq!(grid.result(true), None);
        grid.slots[(space + 1) % 9] = Some(Stack::one(266));
        assert_eq!(grid.collect(true, &mut bag), Some(Stack::one(644)));
        assert_eq!(grid.slots, [None; 9]);
    }
}

const TARGET: [i32; 3] = [4, 114, 4];
const AIM: Aim = Aim {
    feet: [4.5, 113., 6.5],
    direction: [0., 0., -1.],
    hit: Some((TARGET, [4, 114, 5])),
    slot: 0,
    can_place: true,
};

#[test]
fn ore_items_have_unique_creative_slots_and_light_is_never_portable() {
    for (id, key) in [
        (4103, "ancient_debris"),
        (4104, "deepslate_coal_ore"),
        (4105, "deepslate_diamond_ore"),
        (4106, "deepslate_gold_ore"),
        (4107, "deepslate_iron_ore"),
        (4108, "deepslate_lapis_ore"),
        (4109, "deepslate_redstone_ore"),
        (4110, "nether_gold_ore"),
        (647, "netherite_scrap"),
    ] {
        let s = Stack {
            count: 64,
            ..Stack::one(id)
        };
        let def = item(id).unwrap();
        assert_eq!(def.item_key, Some(key));
        assert_eq!(def.block_key, (id != 647).then_some(key));
        let matches: Vec<_> = creative::search(key)
            .filter(|(slot, _, _)| creative::key(*slot as usize) == Some(key))
            .collect();
        assert_eq!(matches.len(), 1);
        let (slot, stack, label) = matches.into_iter().next().unwrap();
        assert_eq!((s, def.name), (stack, label.as_str()));
        assert_eq!(placement::block(s), Block::from_launch_id(id));
        assert_eq!(creative::stack(slot as usize), Some(s));
        assert_eq!(
            serde_json::from_value::<Stack>(serde_json::to_value(s).unwrap()).unwrap(),
            s
        );
        for bad in [
            Stack { meta: 1, ..s },
            Stack { count: 65, ..s },
            Stack { count: 0, ..s },
        ] {
            assert!(!bad.valid());
            assert_eq!(placement::block(bad), None);
            assert!(serde_json::from_value::<Stack>(serde_json::to_value(bad).unwrap()).is_err());
        }
    }
    let mut w = World::new(7);
    for &b in Block::ALL
        .iter()
        .filter(|b| matches!(b.launch_id(), 4103..=4110))
    {
        let id = b.launch_id();
        assert_eq!(placement::pick(b), Some(Stack::one(id)));
        let lit = b == Block::DeepslateGlowingOre;
        assert_eq!(b.ticks_randomly(), lit);
        assert_eq!(b.is_lit_redstone_ore(), lit);
        assert_eq!(
            (lighting::opacity(b), b.emission()),
            (15, if lit { 9 } else { 0 })
        );
        assert_eq!(
            Instrument::above(b),
            if id == 4103 {
                Instrument::Harp
            } else {
                Instrument::Drum
            }
        );
        w.set(4, 114, 4, b);
        let survey = Atlas::default().survey(&w, &mut 0, [4, 4]);
        assert_eq!(
            survey[survey.len() / 2],
            match id {
                4103 => 143,
                4110 => 192,
                _ => 224,
            }
        );
    }
}

#[test]
fn redstone_contact_changes_light_without_resetting_dig_progress() {
    use Block::{Air, DeepslateGlowingOre as Lit, DeepslateRedstoneOre as Dark};
    let mut w = World::new(7);
    let mut l = Life::default();
    let mut a = Explorer::default();
    a.pack.items.belt[0] = Some(Stack::one(257));
    w.set(4, 114, 4, Dark);
    for tick in 1..=23 {
        if tick == 11 {
            w.set(4, 114, 4, Dark);
        }
        l.act(&mut w, &mut a, AIM, true, None);
        assert_eq!(w.get(4, 114, 4), if tick == 23 { Air } else { Lit });
    }
    assert!(matches!(
        l.entities[0].body,
        Body::Drop(Stack {
            id: 331,
            meta: 0,
            count: 4..=5
        })
    ));
    w.set(4, 114, 4, Dark);
    l.entity([4.5, 115., 4.5], Body::Creature(Creature::Cow), 10);
    l.tick(&mut w, &[AIM.feet]);
    assert_eq!(w.get(4, 114, 4), Lit);

    let mut drops = Life::default();
    w.set(4, 114, 4, Dark);
    drops.drop_stack([4.5, 117., 4.5], Stack::one(4));
    assert!((0..20).any(|_| {
        drops.tick(&mut w, &[AIM.feet]);
        w.get(4, 114, 4) == Lit
    }));
}

#[test]
fn ore_products_partially_fill_the_last_matching_stack() {
    let mut w = World::new(7);
    w.set(4, 113, 4, Block::Stone);
    let feet = [4.5, 114., 4.5];
    for id in (644..=647).chain(4103..=4110) {
        let mut l = Life::default();
        l.rules.spawn_animals = false;
        l.rules.spawn_monsters = false;
        l.entity(
            feet,
            Body::Drop(Stack {
                id,
                meta: 0,
                count: 3,
            }),
            1,
        );
        for _ in 0..15 {
            l.tick(&mut w, &[feet]);
        }
        let mut a = Explorer::default();
        let full = Some(Stack {
            id: 4,
            meta: 0,
            count: 64,
        });
        a.pack.items.belt.fill(full);
        a.pack.items.bag.fill(full);
        a.pack.items.belt[0] = Some(Stack {
            id,
            meta: 0,
            count: 63,
        });
        l.tick_actor(&mut w, &mut a, feet, false);
        assert_eq!(a.pack.items.belt[0].unwrap().count, 64);
        assert!(matches!(l.entities[0].body,Body::Drop(s) if s.id==id && s.count==2));
    }
}

#[test]
fn ancient_debris_can_be_pushed_despite_its_blast_resistance() {
    let mut w = World::new(15);
    let mut machines = rustcraft_voxel::machines::Machines::default();
    let lever = [-1, 120, 0];
    w.set(1, 120, 0, Block::AncientDebris);
    for (p, b) in [([0, 120, 0], Block::Piston), (lever, Block::Lever)] {
        w.set(p[0], p[1], p[2], b);
        machines.edit(&mut w, p, [1., 0., 0.], [0, -1, 0]);
    }
    machines.interact(&mut w, lever, 0);
    machines.tick(&mut w, 0);
    assert_eq!(w.get(2, 120, 0), Block::AncientDebris);
}

#[test]
fn villagers_reject_ore_products_as_payment() {
    for &job in Profession::ALL {
        for id in (644..=647).chain(4103..=4110) {
            let held = Stack {
                count: 64,
                ..Stack::one(id)
            };
            let Some(offer) = job.offer_for(Some(held)) else {
                continue;
            };
            assert!(offer.sells.valid());
            for emeralds in [false, true] {
                assert_eq!(offer.exchange(held, emeralds), None);
            }
        }
    }
}

#[test]
fn redstone_lights_on_armed_repeat_without_consuming_an_extra_block() {
    for (dark, lit) in [
        (Block::DeepslateRedstoneOre, Block::DeepslateGlowingOre),
        (Block::RedstoneOre, Block::GlowingOre),
    ] {
        let mut world = World::new(7);
        let mut life = Life::default();
        let mut actor = Explorer::default();
        actor.pack.items.belt[0] = Some(Stack {
            count: 2,
            ..Stack::one(4)
        });
        world.set(4, 114, 4, dark);
        world.set(4, 114, 5, Block::Air);

        life.act(&mut world, &mut actor, AIM, false, Some(Command::RepeatUse));
        assert_eq!(world.get(4, 114, 4), dark);
        assert_eq!(world.get(4, 114, 5), Block::Air);

        // Start holding Use in the air, then aim at the ore with the same stack.
        life.act(
            &mut world,
            &mut actor,
            Aim { hit: None, ..AIM },
            false,
            Some(Command::Use),
        );
        let out = life.act(&mut world, &mut actor, AIM, false, Some(Command::RepeatUse));
        assert_eq!(out.changed, Some([4, 114, 5]));
        assert_eq!(world.get(4, 114, 5), Block::Cobblestone);
        assert_eq!(actor.pack.items.belt[0], Some(Stack::one(4)));
        assert_eq!(world.get(4, 114, 4), lit);
        assert!(life.take_changes().contains(&TARGET));
    }
}

#[test]
fn redstone_lights_on_fresh_attack_between_mining_samples() {
    let mut world = World::new(7);
    let mut life = Life::default();
    let mut actor = Explorer::default();
    world.set(4, 114, 4, Block::DeepslateRedstoneOre);
    life.entity([4.5, 113., 5.5], Body::Creature(Creature::Zombie), 20);
    // Two fresh punches must land on the zombie, not the ore. Its innate
    // armor keeps the first wound below one displayed health point.
    for (tick, health) in [(0, 20), (24, 19)] {
        life.time = tick;
        life.act(&mut world, &mut actor, AIM, false, Some(Command::Attack));
        assert_eq!(life.entities[0].health, health);
        assert_eq!(world.get(4, 114, 4), Block::DeepslateRedstoneOre);
    }

    life.entities[0].at[0] += 2.;
    life.time += 24;
    life.act(&mut world, &mut actor, AIM, false, Some(Command::Attack));
    assert_eq!(world.get(4, 114, 4), Block::DeepslateGlowingOre);
    assert_eq!(life.entities[0].health, 19);
}

#[test]
fn lapis_from_both_ore_depths_packs_as_a_mineral_and_grinds_into_blue_dye() {
    let gem = Stack::one(775);
    let dye = Stack::dye(4).unwrap();
    assert_eq!(
        dye,
        Stack {
            meta: 4,
            ..Stack::one(351)
        }
    );
    assert_eq!(gem.dye_color(), None);
    let (slot, stack, label) = creative::search("lapis_lazuli").next().unwrap();
    assert_eq!(creative::key(usize::from(slot)), Some("lapis_lazuli"));
    assert_eq!(stack, Stack { count: 64, ..gem });
    assert_eq!(label, "Lapis Lazuli");
    for stack in [gem, dye] {
        let saved = serde_json::to_vec(&stack).unwrap();
        assert_eq!(serde_json::from_slice::<Stack>(&saved).unwrap(), stack);
    }
    for ore in [21, 4108] {
        let mining = harvest(ore, 762, false, true).unwrap().drop.unwrap();
        assert_eq!(mining, Stack { count: 4, ..gem });
        assert_eq!(harvest(ore, 270, false, true).unwrap().drop, None);
        for station in [Block::Furnace, Block::BlastFurnace] {
            assert_eq!(Furnace::result_at(station, Stack::one(ore)), Some(gem));
        }
    }
    let mut grid = CraftGrid::default();
    grid.slots.fill(Some(dye));
    assert_eq!(grid.result(true), None);
    grid.slots.fill(Some(gem));
    let mut pack = Inventory::default();
    assert_eq!(grid.collect(true, &mut pack), Some(Stack::one(22)));
    grid.slots[0] = pack.belt[0].take();
    assert_eq!(
        grid.collect(false, &mut pack),
        Some(Stack { count: 9, ..gem })
    );
    grid.slots[4] = pack.belt[0].take();
    assert_eq!(grid.collect(false, &mut pack), Some(dye));
    assert_eq!(grid.slots[4], Some(Stack { count: 8, ..gem }));
    grid.slots[0] = Some(Stack::one(35));
    assert_eq!(grid.result(false), None);
    grid.slots[4] = Some(dye);
    assert_eq!(
        grid.result(false),
        Some(Stack {
            meta: 11,
            ..Stack::one(35)
        })
    );
}
