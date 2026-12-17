//! Travel from a Creative stack or wild ore to a usable Survival item.
use rustcraft_survival::{
    CraftGrid, Furnace, Inventory, Stack, creative, enchant, harvest, item, labels,
    life::{Aim, Body, Command, Explorer, Life},
    placement,
    progress::Mode,
};
use rustcraft_voxel::{Block, World, machines::Instrument};

const SITE: [i32; 3] = [0, 116, -2];
const HIT: Aim = Aim {
    feet: [0.5, 115., 0.5],
    direction: [0., 0., -1.],
    hit: Some((SITE, [0, 116, -1])),
    slot: 0,
    can_place: false,
};

#[test]
fn append_only_stacks_survive_pick_placement_and_reload() {
    use Block::{Air, CyanBedHeadWest, DeepslateEmeraldOre, EmeraldBlock, EmeraldOre, Stone};
    assert_eq!(item(264).unwrap().name, "Diamond");
    assert_eq!(Block::from_state_id(388), Some(CyanBedHeadWest));
    for (slot, id, name, block) in [
        (455, 142, "Emerald Ore", Some(EmeraldOre)),
        (456, 143, "Deepslate Emerald Ore", Some(DeepslateEmeraldOre)),
        (457, 144, "Block of Emerald", Some(EmeraldBlock)),
        (458, 388, "Emerald", None),
    ] {
        let one = Stack::one(id);
        assert_eq!(one.fuel_ticks(), 0);
        assert_eq!(item(id).unwrap().limit, 64);
        assert!(one.valid());
        assert_eq!(labels::name(Some(one)), name);
        assert_eq!(creative::PALETTE[slot], (id, 0));
        assert_eq!(placement::block(one), block);
        for meta in [1, 16, 8192, u64::MAX] {
            let bad = Stack { meta, ..one };
            assert!(!bad.valid());
            assert_eq!(placement::block(bad), None);
            assert_eq!(Furnace::result_for(bad), None);
        }
        let (mut w, mut l, mut actor) = (World::new(79), Life::default(), Explorer::default());
        w.set(0, 115, -2, Stone);
        actor.mode = Mode::Creative;
        let place = Aim {
            hit: Some(([0, 115, -2], SITE)),
            can_place: true,
            ..HIT
        };
        for cmd in [
            Command::Inventory,
            Command::CreativeSlot(slot as u16),
            Command::Close,
            Command::Use,
        ] {
            l.act(&mut w, &mut actor, place, false, Some(cmd));
        }
        assert_eq!(actor.pack.items.belt[0], Some(Stack { count: 64, ..one }));
        assert_eq!(w.get(0, 116, -2), block.unwrap_or(Air));
        let Some(b) = block else { continue };
        assert_eq!(Block::from_state_id(id).unwrap().launch_id(), 35);
        assert_eq!(b.state_id(), 938 + id - 142);
        assert!(b.is_solid() && b.emission() == 0);
        assert_eq!(
            Instrument::above(b),
            if id == 144 {
                Instrument::Bit
            } else {
                Instrument::Drum
            }
        );
        actor.pack.items.belt[0] = None;
        l.act(&mut w, &mut actor, HIT, false, Some(Command::PickBlock));
        assert_eq!(actor.pack.items.belt[0], Some(one));
        l.change(&mut w, SITE, Air);
        actor.mode = Mode::Survival;
        l.act(&mut w, &mut actor, place, false, Some(Command::Use));
        assert!(actor.pack.items.belt[0].is_none());
        let mut bytes = Vec::new();
        w.snapshot().write_to(&mut bytes).unwrap();
        assert_eq!(World::from_bytes(&bytes).unwrap().get(0, 116, -2), b);
    }
}

#[test]
fn nine_emeralds_pack_at_the_bench_and_unpack_in_every_personal_slot() {
    let gem = Stack::one(388);
    let block = Stack::one(144);
    let nine = Stack { count: 9, ..gem };
    let mut grid = CraftGrid {
        slots: [Some(gem); 9],
    };
    assert!(grid.result(false).is_none());
    assert_eq!(grid.result(true), Some(block));
    for i in 0..9 {
        for bad in [None, Some(Stack::one(264)), Some(Stack { meta: 1, ..gem })] {
            grid.slots[i] = bad;
            assert_eq!(grid.result(true), None);
        }
        grid.slots[i] = Some(gem);
    }
    let mut full = Inventory {
        belt: [Some(gem); 9],
        bag: [Some(gem); 27],
    };
    assert!(grid.collect(true, &mut full).is_none());
    assert_eq!(grid.slots, [Some(gem); 9]);
    assert_eq!(grid.collect(true, &mut Inventory::default()), Some(block));
    for i in 0..9 {
        grid.slots[i] = Some(block);
        assert_eq!(
            grid.result(false),
            [0, 1, 3, 4].contains(&i).then_some(nine)
        );
        assert_eq!(grid.collect(true, &mut Inventory::default()), Some(nine));
        assert_eq!(grid.slots, [None; 9]);
    }
    for bad in [Stack::one(57), Stack { meta: 1, ..block }] {
        grid.slots[0] = Some(bad);
        assert_ne!(grid.result(false), Some(nine));
    }
}

fn pick(id: u16, enchantment: u8, rank: u8) -> Stack {
    let mut s = Stack::one(id);
    let enchantments = (0..20000)
        .filter_map(|seed| enchant::roll(id, 10 + 10 * rank, seed))
        .find(|e| e.level(enchantment) == rank)
        .unwrap();
    s.enchant(enchantments);
    s
}

#[test]
fn silk_fortune_and_normal_harvest_require_iron_and_preserve_the_correct_stack() {
    let mut w = World::new(79);
    w.set(0, 115, -2, Block::Stone);
    for id in [142, 143, 144] {
        let block = Block::from_launch_id(id).unwrap();
        let base = if id == 144 { 144 } else { 388 };
        for tool in [0, 270, 274, 285, 257, 278] {
            let rate = harvest(id, tool, false, true).unwrap();
            let eligible = matches!(tool, 257 | 278);
            assert_eq!(rate.drop, eligible.then_some(Stack::one(base)));
            println!(
                "emerald {id} tool {tool} actual {} ticks eligible {eligible}",
                rate.ticks
            );
        }
        for tool in [285, 257, 278] {
            for (effect, rank) in [(33, 1), (35, 1), (35, 2), (35, 3)] {
                let gear = pick(tool, effect, rank);
                let mut seen = std::collections::BTreeSet::new();
                for t in 0..48 {
                    let mut l = Life::default();
                    let mut actor = Explorer::default();
                    actor.pack.items.belt[0] = Some(gear);
                    w.set(0, 116, -2, block);
                    l.time = t;
                    for _ in 0..64 {
                        if l.act(&mut w, &mut actor, HIT, true, None).changed.is_some() {
                            break;
                        }
                    }
                    assert_eq!(w.get(0, 116, -2), Block::Air);
                    let drops: Vec<_> = l
                        .entities
                        .iter()
                        .filter_map(|e| match e.body {
                            Body::Drop(s) => Some(s),
                            _ => None,
                        })
                        .collect();
                    let xp = l.encounter.view(HIT.feet).rewards;
                    assert_eq!(
                        xp.len(),
                        usize::from(tool != 285 && effect != 33 && id != 144)
                    );
                    if tool == 285 {
                        assert!(drops.is_empty());
                    } else {
                        assert_eq!(drops.len(), 1);
                        let product = if effect == 33 { id } else { base };
                        assert_eq!((drops[0].id, drops[0].meta), (product, 0));
                        seen.insert(drops[0].count);
                    }
                }
                let max = if tool == 285 {
                    0
                } else if effect == 33 || id == 144 {
                    1
                } else {
                    1 + rank
                };
                assert_eq!(seen, (1..=max).collect());
            }
        }
    }
}
