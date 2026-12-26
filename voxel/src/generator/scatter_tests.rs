use crate::{
    Block::{Air, CoarseDirt, Grass, Melon, Podzol, Pumpkin, SnowLayer, SweetBerryBush3},
    ChunkPos, Generator, World,
    structures::{Kind, sites_in},
};

#[test]
fn fields_restore_fruit_only_above_buried_reservations() {
    for (seed, [x, y, z], soil, fruit) in [
        (3, [-77, 72, -110], Podzol, SweetBerryBush3),
        (4, [-69, 71, 125], Grass, Melon),
        (7, [-70, 87, 70], Grass, Pumpkin),
    ] {
        let pos = ChunkPos::at(x, z);
        let sites = sites_in(Generator::Fields, seed, pos);
        assert_eq!(sites.len(), 1);
        assert_eq!(sites[0].kind, Kind::MonsterRoom);
        let old = Generator::Watersheds.column(seed, pos);
        let new = Generator::Fields.column(seed, pos);
        let mut wild = World::with_generator(seed, Generator::FieldsWilderness);
        assert_eq!(wild.get(x, y, z), fruit);
        assert_eq!(wild.get(x, y - 1, z), soil);

        // Compare the whole column, including the room and its ceiling.
        // Only the same fruit the wilderness pass chose may appear.
        for i in 0..16 {
            for j in 0..16 {
                for h in old.min_y()..old.max_y() {
                    let before = old.get_signed(i, h, j);
                    let after = new.get_signed(i, h, j);
                    if before == after {
                        continue;
                    }
                    let u = pos.x * 16 + i as i32;
                    let v = pos.z * 16 + j as i32;
                    assert_eq!(h, wild.surface(u, v).height + 1);
                    assert_eq!(before, Air);
                    assert!(matches!(after, Melon | Pumpkin | SweetBerryBush3));
                    assert_eq!(after, wild.get(u, h, v));
                }
            }
        }
        let (i, j) = (x.rem_euclid(16) as usize, z.rem_euclid(16) as usize);
        assert_eq!(old.get_signed(i, y, j), Air);
        assert_eq!(new.get_signed(i, y - 1, j), soil);
        assert_eq!(new.get_signed(i, y, j), fruit);
    }
}

#[test]
fn berries_cross_a_snowy_mineshaft_seam_in_either_order_and_respect_edits() {
    let mut old = World::with_generator(13, Generator::Watersheds);
    for z in [-97, -96] {
        let sites = sites_in(Generator::Fields, 13, ChunkPos::at(0, z));
        assert_eq!(sites.len(), 1);
        assert_eq!(sites[0].kind, Kind::Mineshaft);
        assert_eq!(old.get(0, 96, z), SnowLayer);
    }
    for order in [[-97, -96], [-96, -97]] {
        let mut world = World::with_generator(13, Generator::Fields);
        for z in order {
            assert_eq!(world.get(0, 96, z), SweetBerryBush3);
            assert_eq!(world.get(0, 95, z), Grass);
        }
        assert!(world.set(0, 96, order[0], Air));
        let mut bytes = Vec::new();
        world.snapshot().write_to(&mut bytes).unwrap();
        let mut restored = World::from_bytes(&bytes).unwrap();
        assert_eq!(restored.generator(), Generator::Fields);
        assert_eq!(restored.get(0, 96, order[0]), Air);
        assert_eq!(restored.get(0, 96, order[1]), SweetBerryBush3);
    }
}

#[test]
fn a_surface_camp_keeps_its_reservation_even_with_a_mineshaft_below_it() {
    let pos = ChunkPos::at(21, 75);
    let sites = sites_in(Generator::Fields, 70, pos);
    assert!(sites.iter().any(|s| s.kind == Kind::Mineshaft));
    assert!(sites.iter().any(|s| s.kind == Kind::AbandonedCamp));
    let mut wild = World::with_generator(70, Generator::FieldsWilderness);
    assert_eq!(wild.get(21, 83, 75), SweetBerryBush3);
    for g in [Generator::Watersheds, Generator::Fields] {
        let mut w = World::with_generator(70, g);
        assert_eq!(w.get(21, 82, 75), CoarseDirt);
        assert_eq!(w.get(21, 83, 75), Air);
    }
}

#[test]
fn the_fruit_pass_requires_clearance_and_soil_above_the_roof() {
    let pos = ChunkPos::at(-69, 125);
    let mut column = Generator::Watersheds.column(4, pos);
    let plant = |col: &mut crate::Column, roof| {
        super::arid::place(Generator::Fields, 4, pos, col, Some(roof))
    };
    let (x, z) = (11, 13);
    assert_eq!(column.get_signed(x, 70, z), Grass);
    plant(&mut column, 70);
    assert_eq!(column.get_signed(x, 71, z), Air);

    column.set_signed(x, 71, z, crate::Block::Leaves);
    plant(&mut column, 69);
    assert_eq!(column.get_signed(x, 71, z), crate::Block::Leaves);
    column.set_signed(x, 71, z, Air);
    column.set_signed(x, 70, z, crate::Block::Tuff);
    plant(&mut column, 69);
    assert_eq!(column.get_signed(x, 71, z), Air);
    column.set_signed(x, 70, z, Grass);
    plant(&mut column, 69);
    assert_eq!(column.get_signed(x, 71, z), Melon);
}
