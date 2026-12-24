//! Pin real landfalls in both new and existing saves. Read across the
//! boundary in each order so a crown never depends on its loaded neighbor.
use Block::*;
use Generator::*;
use rustcraft_voxel::{Block, ChunkPos, Generator, World};

fn sample(g: Generator, cells: &[([i32; 3], Block)]) {
    let mut world = World::with_generator(64, g);
    for &([x, y, z], block) in cells {
        assert_eq!(world.get(x, y, z), block, "{g:?} at {x} {y} {z}");
    }
    for &([x, _, z], _) in cells {
        world.unload(ChunkPos::at(x, z));
    }
    let mut data = vec![];
    world.snapshot().write_to(&mut data).unwrap();
    let mut restored = World::from_bytes(&data).unwrap();
    assert_eq!(restored.generator(), g);
    for &(p @ [x, y, z], block) in cells.iter().rev() {
        assert_eq!(restored.get(x, y, z), block, "{g:?} at {p:?}");
        assert_eq!(restored.edited_block(p), None);
    }
}

#[test]
fn pale_oaks_and_huge_mushrooms_have_natural_interiors() {
    for g in [CopperVeins, CopperVeinsWilderness, Trials] {
        sample(
            g,
            &[
                ([-1239, 83, 336], ClosedEyeblossom),
                ([-1206, 77, 1191], Block::creaking_heart(1, 1, true)),
                ([-1206, 76, 1191], PaleOakLog),
                ([-1206, 78, 1191], PaleOakLog),
                ([-1234, 65, 633], Block::mushroom_stem(8)),
                ([-1234, 66, 633], Block::mushroom_stem(12)),
                ([-1232, 77, 727], BrownMushroomBlock),
                ([-1236, 67, 632], RedMushroomBlock),
            ],
        );
    }
    sample(
        Tall,
        &[
            ([-1239, 83, 336], Air),
            ([-1206, 77, 1191], PaleOakLog),
            ([-1234, 65, 633], BrownMushroomBlock),
        ],
    );
}

#[test]
fn exposed_soul_soil_can_carry_fire_above_the_magma_band() {
    for g in [NetherOres, NetherOresWilderness] {
        sample(
            g,
            &[
                ([53, 31, -1219], SoulSoil),
                ([63, 30, -1217], MagmaBlock),
                ([50, 38, -1205], SoulFire),
                ([50, 37, -1205], SoulSoil),
            ],
        );
    }
    sample(
        TallNether,
        &[
            ([53, 31, -1219], SoulSand),
            ([63, 30, -1217], Netherrack),
            ([50, 38, -1205], Air),
        ],
    );
}

#[test]
fn chorus_stems_cross_the_seam_and_leave_the_far_gate_clear() {
    sample(
        FurnishedEnd,
        &[
            ([1152, 64, -1210], ChorusPlant),
            ([1152, 63, -1210], EndStone),
            ([1150, 79, -1209], DeadChorusFlower),
            ([1152, 69, -1210], ChorusPlant),
            ([1151, 69, -1210], ChorusPlant),
            ([1153, 65, 0], Air),
        ],
    );
    sample(
        TallEnd,
        &[
            ([1152, 64, -1210], Air),
            ([1152, 63, -1210], EndStone),
            ([1150, 79, -1209], Air),
        ],
    );
}

#[test]
fn submerged_monument_gardens_agree_with_the_preview_without_changing_tall_saves() {
    use rustcraft_voxel::structures::{Kind, preview_at, sites_in};
    let seed = 3_905_553;
    let historical = sites_in(Trials, seed, ChunkPos::at(712, -2360))
        .into_iter()
        .find(|s| s.kind == Kind::OceanMonument)
        .expect("existing monument");
    let site = preview_at(seed, historical);
    let mut old = World::with_generator(site.seed, Tall);
    let mut new = World::with_generator(site.seed, CopperVeins);
    let [a, b, c] = site.origin;
    let mut checked = 0;
    for ([dx, dy, dz], preview) in site.blocks {
        if matches!(preview, Sponge | WetSponge) {
            let [x, y, z] = [a + dx, b + dy, c + dz];
            assert_eq!(old.get(x, y, z), Sponge);
            assert_eq!(new.get(x, y, z), WetSponge);
            assert_eq!(preview, WetSponge);
            checked += 1;
        }
    }
    assert_eq!(checked, 24);
}
