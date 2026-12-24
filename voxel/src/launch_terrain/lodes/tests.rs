use super::*;
use crate::{Generator, climate::Biome};
use std::collections::BTreeSet;

#[test]
fn origins_on_a_four_chunk_corner_reassemble_one_deposit() {
    for size in [3, 4, 7, 8, 9, 12, 17, 20] {
        let mut crossed = false;
        for seed in 0..64 {
            let bits = hash(seed, -1, -1, 0);
            let mut whole = BTreeSet::new();
            nodule([8, -1, 8], size, bits, |x, y, z| {
                let x = x as i32 - 8;
                let z = z as i32 - 8;
                assert!((-3..=2).contains(&x) && (-3..=2).contains(&z) && (-4..=-1).contains(&y));
                assert!(whole.insert([x, y, z]));
            });
            let mut pieces = BTreeSet::new();
            let mut occupied = 0;
            for x0 in [0, -16] {
                for z0 in [-16, 0] {
                    let before = pieces.len();
                    nodule([-x0, -1, -z0], size, bits, |x, y, z| {
                        assert!(x < WIDTH && z < WIDTH);
                        assert!(pieces.insert([x as i32 + x0, y, z as i32 + z0]));
                    });
                    occupied += usize::from(before != pieces.len());
                }
            }
            crossed |= occupied > 1;
            assert_eq!(whole, pieces);
        }
        if size >= 7 {
            assert!(crossed);
        }
    }
}

#[test]
fn ore_placement_follows_the_rock_and_preserves_unrelated_materials() {
    for y in [-63, -1, 0, 3, 4, 8, 24, 80] {
        for b in [Stone, Andesite, Granite, Diorite] {
            assert_eq!(deep(b, y, false), Some(false));
        }
        assert_eq!(deep(Deepslate, y, false), Some(true));
        assert_eq!(deep(Tuff, y, false), Some(y < 4));
        for b in [Calcite, PackedIce] {
            assert_eq!(deep(b, y, false), None);
            assert_eq!(deep(b, y, true), Some(y < 4));
        }
        for b in [
            Bedrock,
            Water,
            Lava,
            Air,
            Sulfur,
            Cinnabar,
            RawIronBlock,
            RawCopperBlock,
            DeepslateDiamondOre,
            Spawner,
        ] {
            assert_eq!(deep(b, y, true), None);
        }
    }
}

#[test]
fn restricted_batches_are_chosen_by_source_habitat() {
    let choices = |gate: Host| Habitat::ALL.iter().filter(|&&h| gate.accepts(h)).count();
    assert_eq!(choices(Host::Mesa), 3);
    assert_eq!(choices(Host::Hills), 10);
    assert!(Host::Hills.accepts(Habitat::CherryGrove));
    assert!(!Host::Hills.accepts(Habitat::WindsweptSavanna));
    assert!(!Host::Mesa.accepts(Habitat::Desert));
    assert!(Host::Mesa.accepts(Habitat::ErodedBadlands));
    assert!(Host::Ordinary.accepts(Habitat::DeepDark));
}

#[test]
fn clipped_attempt_can_leave_a_miss_or_a_buried_ore() {
    let s = [[Surface {
        biome: Biome::Plains,
        height: 100,
    }; WIDTH]; WIDTH];
    let mut c = Column::empty_for(Generator::Watersheds);
    let openings = Openings::default();
    let r = Region {
        seed: 64,
        x0: -32,
        z0: 0,
        surfaces: &s,
        openings: &openings,
    };
    let batch = Batch::new(DiamondOre, 1, Uniform(-64, -64), 8, 100);
    for x in 0..WIDTH {
        for z in 0..WIDTH {
            for y in -64..=-57 {
                c.set_signed(x, y, z, if y == -64 { Bedrock } else { Deepslate });
            }
        }
    }
    r.attempt(&mut c, &batch, [0, -63, 0], 1);
    assert_eq!(c.get_signed(0, -64, 0), Bedrock);
    r.attempt(&mut c, &batch, [0, -60, 0], 1);
    assert_eq!(c.get_signed(0, -61, 0), DeepslateDiamondOre);
}

#[test]
fn buried_attempts_see_the_dry_face_on_the_far_side_of_a_seam() {
    // The camera side of this gallery is outside the receiving column.
    let mut w = crate::World::with_generator(2, Generator::Watersheds);
    assert_eq!(w.get(162, 6, -129), Stone);
    assert_eq!(w.get(162, 6, -128), Air);
    let surfaces = [[Surface {
        biome: Biome::Plains,
        height: 72,
    }; WIDTH]; WIDTH];
    let blank = Openings::default();
    let mut gallery = Openings::default();
    gallery.border(2, [160, -144]);
    assert!(gallery.on_wall(2, 6, 15));

    let mut substrate = Column::empty_for(Generator::Watersheds);
    substrate.set_signed(2, 6, 15, Stone);
    let mut totals = [0; 4];
    for (slot, (openings, discard)) in [
        (&blank, 100),
        (&gallery, 0),
        (&gallery, 50),
        (&gallery, 100),
    ]
    .into_iter()
    .enumerate()
    {
        let r = Region {
            seed: 2,
            x0: 160,
            z0: -144,
            surfaces: &surfaces,
            openings,
        };
        let b = Batch::new(DiamondOre, 1, Uniform(8, 8), 8, discard);
        for i in 0..64 {
            let mut c = substrate.clone();
            r.attempt(&mut c, &b, [2, 8, 15], hash(2, 162, i, -129));
            totals[slot] += usize::from(c.get_signed(2, 6, 15) == DiamondOre);
        }
    }
    let [sealed, kept, half, buried] = totals;
    assert_eq!(kept, sealed);
    assert!(half > 0 && half < kept);
    assert_eq!(buried, 0);
}
