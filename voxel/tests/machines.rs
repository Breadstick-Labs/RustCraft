use rustcraft_voxel::{
    Block, World,
    machines::{Cell, Effect, Machines},
};
fn place(w: &mut World, m: &mut Machines, p: Cell, b: Block) {
    w.set(p[0], p[1], p[2], b);
    m.edit(w, p, [1., 0., 0.], [0, -1, 0]);
}
#[test]
fn dust_repeater_sticky_door_crosses_chunk_seam_and_retracts() {
    let (mut w, mut m) = (World::new(44), Machines::default());
    let y = 119;
    for (x, b) in [
        (13, Block::Lever),
        (14, Block::RedstoneWire),
        (15, Block::RedstoneWire),
        (16, Block::Repeater),
        (17, Block::StickyPiston),
        (18, Block::Stone),
    ] {
        place(&mut w, &mut m, [x, y, 1], b);
    }
    m.interact(&mut w, [13, y, 1], 0);
    m.tick(&mut w, 0);
    assert_eq!(m.signal([14, y, 1]), 15);
    assert_eq!(m.signal([15, y, 1]), 14);
    assert_eq!(w.get(18, y, 1), Block::Stone);
    m.tick(&mut w, 2);
    assert_eq!(w.get(18, y, 1), Block::PistonHead);
    assert_eq!(w.get(19, y, 1), Block::Stone);
    m.interact(&mut w, [13, y, 1], 3);
    m.tick(&mut w, 3);
    m.tick(&mut w, 5);
    assert_eq!(w.get(18, y, 1), Block::Stone);
    assert_eq!(w.get(19, y, 1), Block::Air);
}
#[test]
fn piston_rejects_thirteen_blocks_and_obsidian_without_partial_edits() {
    for (count, block) in [(13, Block::Stone), (1, Block::Obsidian), (12, Block::Stone)] {
        let (mut w, mut m) = (World::new(15), Machines::default());
        let p = [0, 120, 0];
        for x in 1..=count {
            w.set(x, 120, 0, block);
        }
        place(&mut w, &mut m, p, Block::Piston);
        place(&mut w, &mut m, [-1, 120, 0], Block::Lever);
        m.interact(&mut w, [-1, 120, 0], 0);
        m.tick(&mut w, 0);
        assert_eq!(
            w.get(1, 120, 0),
            if count == 12 {
                Block::PistonHead
            } else {
                block
            }
        );
        assert_eq!(
            w.get(count + 1, 120, 0),
            if count == 12 { block } else { Block::Air }
        );
    }
}
#[test]
fn chest_dispenser_note_and_tnt_respond_once_to_a_pulse() {
    let (mut w, mut m) = (World::new(1), Machines::default());
    for (p, b) in [
        ([0, 121, 0], Block::StoneButton),
        ([1, 121, 0], Block::Dispenser),
        ([0, 121, 1], Block::NoteBlock),
        ([-1, 121, 0], Block::Tnt),
    ] {
        place(&mut w, &mut m, p, b);
    }
    assert!(m.load_dispenser(&mut w, [1, 121, 0], 262, 0, 64));
    m.interact(&mut w, [0, 121, 0], 0);
    m.tick(&mut w, 0);
    let fx = m.take_effects();
    assert!(
        fx.iter()
            .any(|v| matches!(v, Effect::Dispense { item: 262, .. }))
    );
    assert!(fx.iter().any(|v| matches!(v, Effect::Note { .. })));
    for t in 1..80 {
        m.tick(&mut w, t);
    }
    assert_eq!(m.signal([0, 121, 0]), 0);
    assert!(m.take_effects().is_empty());
    m.tick(&mut w, 80);
    assert!(matches!(m.take_effects()[..], [Effect::Blast { .. }]));
}
