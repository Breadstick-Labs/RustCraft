//! Exercise actual drops on a chunk corner, including the tool and decay paths.
use rustcraft_survival::{
    Stack, enchant,
    life::{Aim, Body, Explorer, Life},
    placement,
};
use rustcraft_voxel::{Block, Generator, World};

const LEAF: [i32; 3] = [15, 156, -16];
const FEET: [f32; 3] = [15.5, 155., -13.5];
// This random tick both selects LEAF and rolls an ordinary apple.
const APPLE_TICK: u64 = 156_337;

fn scene(leaf: Block) -> (World, Life) {
    let mut w = World::with_generator(101, Generator::Fields);
    w.set(15, 154, -14, Block::Stone);
    w.set(15, 156, -16, leaf);
    let mut l = Life::default();
    l.rules.spawn_animals = false;
    l.rules.spawn_monsters = false;
    (w, l)
}

fn drops(l: &Life) -> Vec<Stack> {
    l.entities
        .iter()
        .filter_map(|e| match e.body {
            Body::Drop(s) if e.at[1] > 150. => Some(s),
            _ => None,
        })
        .collect()
}

fn mine(leaf: Block, tool: Option<Stack>, tick: u64) -> Vec<Stack> {
    let (mut w, mut l) = scene(leaf);
    let mut player = Explorer::default();
    player.pack.items.belt[0] = tool;
    let aim = Aim {
        feet: FEET,
        direction: [0., 0., -1.],
        slot: 0,
        hit: Some((LEAF, [15, 156, -15])),
        can_place: false,
    };
    // Keep the loot draw fixed while hand mining takes several actions.
    l.time = tick;
    for _ in 0..20 {
        if let Some(at) = l.act(&mut w, &mut player, aim, true, None).changed {
            assert_eq!(at, LEAF);
            assert_eq!(w.get(15, 156, -16), Block::Air);
            return drops(&l);
        }
    }
    panic!("failed to break {leaf:?}");
}

fn pick(effect: u8, level: u8) -> Stack {
    let mut s = Stack::one(278);
    let magic = (0..4096)
        .filter_map(|seed| enchant::roll(278, 40, seed))
        .find(|e| e.level(effect) == level)
        .unwrap();
    s.enchant(magic);
    assert!(s.valid());
    s
}

#[test]
fn a_lost_trunk_allows_one_apple_even_with_two_observers() {
    for leaf in [Block::Leaves, Block::DarkOakLeaves] {
        let (mut w, mut l) = scene(leaf);
        w.set(16, 156, -16, Block::DarkOakLog);
        l.time = APPLE_TICK - 1;
        l.tick(&mut w, &[FEET, FEET]);
        assert_eq!(w.get(15, 156, -16), leaf);
        assert!(drops(&l).is_empty());

        let (mut w, mut l) = scene(leaf);
        w.set(16, 156, -16, Block::DarkOakLog);
        l.time = APPLE_TICK - 1;
        assert!(l.change(&mut w, [16, 156, -16], Block::Air));
        l.tick(&mut w, &[FEET, FEET]);
        assert_eq!(w.get(15, 156, -16), Block::Air);
        assert_eq!(drops(&l), [Stack::one(260)]);
        l.tick(&mut w, &[FEET, FEET]);
        assert_eq!(drops(&l), [Stack::one(260)]);
        assert_eq!(mine(leaf, None, APPLE_TICK), drops(&l));

        let (mut w, mut l) = scene(leaf.placed());
        l.time = APPLE_TICK - 1;
        l.tick(&mut w, &[FEET]);
        assert_eq!(w.get(15, 156, -16), leaf.placed());
        assert!(drops(&l).is_empty());
    }
}

#[test]
fn silk_and_shears_keep_the_leaf_instead_of_rolling_fruit() {
    let silk = pick(33, 1);
    for leaf in [
        Block::Leaves,
        Block::DarkOakLeaves,
        Block::PlacedDarkOakLeaves,
    ] {
        assert_eq!(mine(leaf, None, APPLE_TICK), [Stack::one(260)]);
        for tool in [silk, Stack::one(359)] {
            assert_eq!(
                mine(leaf, Some(tool), APPLE_TICK),
                [placement::pick(leaf).unwrap()]
            );
        }
    }
}

#[test]
fn fortune_can_find_an_extra_apple_but_pale_oak_never_yields_one() {
    let fortune = pick(35, 3);
    for leaf in [Block::Leaves, Block::DarkOakLeaves] {
        assert!(mine(leaf, None, 323).is_empty());
        assert_eq!(mine(leaf, Some(fortune), 323), [Stack::one(260)]);
    }
    assert!(mine(Block::PaleOakLeaves, Some(fortune), 323).is_empty());
    assert!(mine(Block::PaleOakLeaves, None, APPLE_TICK).is_empty());
}
