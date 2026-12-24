//! Dust feeds a bulb through a pointing end or from above. A passing line
//! must not create a new rising edge, even when the line is reloaded.
use rustcraft_voxel::{
    Block, ChunkPos, CopperBulb, World,
    machines::{Cell, Machines},
};

fn place(w: &mut World, m: &mut Machines, p: Cell, block: Block) {
    w.set(p[0], p[1], p[2], block);
    m.edit(w, p, [1., 0., 0.], [0, -1, 0]);
}

#[test]
fn a_line_powers_only_the_bulbs_it_points_at_or_rests_on() {
    let lever = [12, 120, 0];
    let end = [16, 120, 0];
    let below = [14, 119, 0];
    let above = [14, 121, 0];
    let side = [14, 120, 1];
    let diagonal = [16, 120, -1];
    for finish in 0..8 {
        let (mut w, mut m) = (World::new(51), Machines::default());
        let dark = CopperBulb {
            finish,
            lit: false,
            powered: false,
        }
        .block()
        .unwrap();
        for x in 12..=15 {
            w.set(x, 119, 0, Block::Stone);
        }
        for p in [end, below, above, side, diagonal] {
            place(&mut w, &mut m, p, dark);
        }
        place(&mut w, &mut m, lever, Block::Lever);
        for x in 13..=15 {
            place(&mut w, &mut m, [x, 120, 0], Block::RedstoneWire);
        }
        for (tick, lit, powered) in [
            (1, true, true),
            (2, true, true),
            (3, true, false),
            (4, false, true),
            (5, false, false),
        ] {
            if tick == 2 {
                let mut bytes = Vec::new();
                w.snapshot().write_to(&mut bytes).unwrap();
                w = World::from_bytes(&bytes).unwrap();
                m = serde_json::from_slice(&serde_json::to_vec(&m).unwrap()).unwrap();
                m.neighbor_change([14, 120, 0]);
            } else {
                assert!(m.interact(&mut w, lever, tick));
            }
            m.tick(&mut w, tick);
            assert_eq!(m.signal([15, 120, 0]), if powered { 13 } else { 0 });
            for [x, y, z] in [end, below] {
                let block = w.get(x, y, z);
                let state = block.copper_bulb().unwrap();
                assert_eq!(
                    state,
                    CopperBulb {
                        finish,
                        lit,
                        powered
                    }
                );
                let brightness = [15, 12, 8, 4][usize::from(finish % 4)];
                assert_eq!(block.emission(), if lit { brightness } else { 0 });
                assert_eq!(state.comparator_output(), if lit { 15 } else { 0 });
            }
            for [x, y, z] in [side, above, diagonal] {
                assert_eq!(w.get(x, y, z), dark, "{x} {y} {z} at tick {tick}");
            }
        }
    }
}

#[test]
fn a_single_dust_cross_can_reach_an_unloaded_saved_bulb() {
    let (mut w, mut m) = (World::new(38), Machines::default());
    // Feed the dust from its support so there is no horizontal connection.
    let lever = [14, 119, 8];
    w.set(15, 119, 8, Block::Stone);
    w.set(14, 119, 8, Block::Lever);
    m.edit(&mut w, lever, [1., 0., 0.], [1, 0, 0]);
    w.set(16, 120, 8, Block::LitWaxedWeatheredCopperBulb);
    w.unload(ChunkPos::at(16, 8));
    place(&mut w, &mut m, [15, 120, 8], Block::RedstoneWire);
    assert_eq!(w.loaded_block([16, 120, 8]), None);
    assert!(m.interact(&mut w, lever, 1));
    m.tick(&mut w, 1);
    assert_eq!(m.signal([15, 120, 8]), 15);
    assert_eq!(w.get(16, 120, 8), Block::PoweredWaxedWeatheredCopperBulb);
    // A transverse connection turns the line away without changing its level.
    w.set(15, 119, 9, Block::Stone);
    place(&mut w, &mut m, [15, 120, 9], Block::RedstoneWire);
    m.tick(&mut w, 2);
    assert_eq!(m.signal([15, 120, 8]), 15);
    assert_eq!(w.get(16, 120, 8), Block::WaxedWeatheredCopperBulb);
    place(&mut w, &mut m, [15, 120, 9], Block::Air);
    m.tick(&mut w, 3);
    assert_eq!(w.get(16, 120, 8), Block::LitPoweredWaxedWeatheredCopperBulb);
}
