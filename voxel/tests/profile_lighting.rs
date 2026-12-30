use rustcraft_voxel::{
    Block::{self, *},
    ChunkPos, World,
    lighting::{ColumnLight, passes_sky, receives_block_light, receives_sky},
};

#[test]
fn single_profiles_shade_the_shaft_but_the_open_top_receives_sky() {
    let mut world = World::new(6);
    for x in 7..=9 {
        for z in 7..=9 {
            for y in 114..=116 {
                world.set(x, y, z, Stone);
            }
        }
    }
    world.set(8, 115, 8, Air);
    for (roof, top, below) in [
        (MudBrickSlab, 15, 0),
        (SulfurBrickSlab, 15, 0),
        (WetPolishedCinnabarSlab, 12, 0),
        (DoubleCinnabarSlab, 0, 0),
        (WetUpperSulfurStairs, 0, 0),
        (Air, 15, 15),
        (UpperMudBrickSlab, 0, 0),
        (MudBrickStairs, 15, 0),
        (UpperMudBrickStairs, 0, 0),
        (WetMudBrickStairs, 12, 0),
        (WetUpperMudBrickSlab, 0, 0),
        (BrickSlab, 15, 0),
        (BrickStairs, 15, 0),
        (DoubleMudBrickSlab, 0, 0),
        (MudBricks, 0, 0),
        (Glass, 15, 15),
        (DragonEgg, 15, 15),
        (SnifferEgg, 15, 15),
        (Cactus, 15, 15),
        (Ice, 14, 14),
        (ShulkerBox, 14, 14),
        (BlackShulkerBox, 14, 14),
        (TestInstanceBlock, 14, 14),
        (SlimeBlock, 14, 14),
        (PowderSnow, 14, 14),
        (ChorusFlower, 14, 14),
        (ChorusPlant, 14, 14),
        (SculkShrieker, 14, 0),
        (SculkSensor, 15, 0),
        (CalibratedSculkSensor, 15, 0),
        (Stonecutter, 15, 0),
        (Lectern, 15, 0),
        (Farmland, 15, 0),
        (DirtPath, 15, 0),
        (SnowLayer, 15, 0),
        (SnowLayer6, 15, 0),
        (SnowLayer8, 0, 0),
        (DaylightDetector, 15, 0),
        (EndPortalFrame, 15, 0),
        (EnchantingTable, 15, 0),
        (PistonHead, 0, 0),
        (PistonHeadDown, 15, 0),
        (PistonHeadUp, 0, 0),
        (PistonHeadEast, 15, 15),
        (PistonHeadWest, 15, 15),
        (PistonHeadNorth, 15, 15),
        (OakShelf, 15, 15),
        (Block::wood_shelf(5, 3, 4, true), 12, 12),
        (PistonHeadSouth, 15, 15),
    ] {
        assert_eq!(receives_sky(roof), top == 15, "{roof:?}");
        assert_eq!(passes_sky(roof), below == 15, "{roof:?}");
        world.set(8, 116, 8, roof);
        assert_eq!(world.light_at([8, 115, 8], 15), below, "{roof:?}");
        let light = ColumnLight::build(world.column(ChunkPos::at(8, 8)), [None; 8]);
        assert_eq!(light.sample([8, 116, 8]) >> 4, top, "{roof:?}");
        assert_eq!(light.sample([8, 115, 8]) >> 4, below, "{roof:?}");
    }
}

// One sunlit torch at the west end of a sealed eastbound passage.
// The first profile and its southern neighbor straddle both negative seams.
fn passage() -> World {
    let mut world = World::new(6);
    for x in -3..=2 {
        for z in -2..=1 {
            for y in 115..=117 {
                world.set(x, y, z, Stone);
            }
        }
    }
    world.set(-2, 117, -1, Air);
    world.set(-2, 116, -1, Torch);
    world.set(0, 116, -1, Air);
    world.set(1, 116, -1, Air);
    world
}

#[test]
fn both_channels_require_an_open_quarter_on_each_shared_face() {
    let mut w = passage();
    for (first, second, sky, torch) in [
        (MudBrickSlab, BrickSlab, 12, 11),
        (PolishedSulfurStairsNorth, CinnabarBrickStairsNorth, 12, 11),
        (PolishedSulfurStairsNorth, CinnabarBrickStairs, 0, 0),
        (MudBrickSlab, UpperBrickSlab, 0, 0),
        (UpperMudBrickSlab, UpperBrickSlab, 12, 11),
        (UpperMudBrickSlab, WetBrickSlab, 0, 0),
        (MudBrickStairsWest, Air, 0, 0),
        (MudBrickStairsEast, Air, 0, 0),
        (MudBrickStairsNorth, BrickStairsNorth, 12, 11),
        (MudBrickStairsNorth, BrickStairs, 0, 0),
        (WetMudBrickStairsNorth, Air, 10, 9),
        (PistonHeadEast, Air, 0, 0),
        (PistonHeadWest, Air, 0, 0),
        (PistonHeadUp, PistonHeadDown, 12, 11),
        (PistonHeadNorth, PistonHeadSouth, 12, 11),
        (PistonHeadUp, SnowLayer5, 12, 11),
        (PistonHeadUp, SnowLayer6, 0, 0),
        (Farmland, PistonHeadUp, 0, 0),
        (Stonecutter, PistonHeadUp, 12, 11),
        (OakShelf, Block::wood_shelf(8, 2, 3, false), 12, 11),
        (Block::wood_shelf(1, 1, 1, false), Air, 0, 0),
        (Air, Block::wood_shelf(0, 3, 0, false), 0, 0),
        (DragonEgg, SnifferEgg, 12, 11),
        (SlimeBlock, ShulkerBox, 12, 11),
        (Stonecutter, Lectern, 12, 11),
        (EndPortalFrame, Farmland, 12, 11),
        (SnowLayer, UpperBrickSlab, 12, 11),
        (SnowLayer4, UpperBrickSlab, 0, 0),
        (Air, Air, 12, 11),
    ] {
        w.set(-1, 116, -1, first);
        w.set(0, 116, -1, second);
        let p = [1, 116, -1];
        assert_eq!(
            (w.light_at(p, 15), w.light_at(p, 0)),
            (sky, torch),
            "{first:?}, {second:?}"
        );
        // The weather check walks from the receiver to the emitter.
        // It should hit the same open faces as the forward light field.
        if !first.is_waterlogged() && !second.is_waterlogged() {
            assert_eq!(
                receives_block_light(&w, p, 11),
                torch == 11,
                "{first:?}, {second:?}"
            );
            assert!(!receives_block_light(&w, p, 12));
        }
    }
}

#[test]
fn a_drift_can_close_the_last_gap_between_the_light_and_the_weather_site() {
    let mut w = passage();
    w.set(-1, 116, -1, UpperBrickSlab);
    let p = [0, 116, -1];
    for (drift, expected) in [(SnowLayer3, 12), (SnowLayer4, 0), (SnowLayer, 12)] {
        w.set(0, 116, -1, drift);
        assert_eq!(w.light_at(p, 0), expected, "{drift:?}");
        assert_eq!(receives_block_light(&w, p, 12), expected == 12, "{drift:?}");
    }
}

#[test]
fn a_turn_in_the_diagonal_chunk_relights_a_cached_exit() {
    let mut w = passage();
    w.set(-1, 116, -1, MudBrickStairsNorth);
    for (neighbor, expected) in [
        (Air, (13, 12)),
        (BrickStairsEast, (0, 0)),
        (UpperBrickStairsEast, (13, 12)),
        (WetBrickStairsEast, (0, 0)),
        (Air, (13, 12)),
    ] {
        w.set(-1, 116, 0, neighbor);
        let p = [0, 116, -1];
        assert_eq!(
            (w.light_at(p, 15), w.light_at(p, 0)),
            expected,
            "{neighbor:?}"
        );
    }
}

#[test]
fn a_side_lit_stair_only_sends_light_down_through_matching_gaps() {
    let mut w = passage();
    w.set(-1, 114, -1, Stone);
    for (above, below, expected) in [
        (UpperMudBrickStairsNorth, BrickStairsNorth, (13, 12)),
        (UpperMudBrickStairsNorth, BrickStairs, (0, 0)),
        (UpperMudBrickStairsNorth, UpperBrickSlab, (0, 0)),
        (MudBrickSlab, Air, (0, 0)),
        (UpperMudBrickSlab, Air, (13, 12)),
    ] {
        w.set(-1, 116, -1, above);
        w.set(-1, 115, -1, below);
        let p = [-1, 115, -1];
        assert_eq!(
            (w.light_at(p, 15), w.light_at(p, 0)),
            expected,
            "{above:?} above {below:?}"
        );
    }
}

#[test]
fn a_blocked_bright_face_does_not_hide_weaker_skylight_from_the_other_side() {
    let mut w = passage();
    w.set(-1, 117, -1, Air);
    w.set(-1, 116, -1, MudBrickStairsEast);
    w.set(1, 117, -1, Leaves);
    assert_eq!(w.light_at([-1, 116, -1], 15), 15);
    assert_eq!(w.light_at([1, 116, -1], 15), 14);
    assert_eq!(w.light_at([0, 116, -1], 15), 13);
    // The torch can still travel eight steps over the roof and down through the leaves.
    assert_eq!(w.light_at([0, 116, -1], 0), 6);
}

#[test]
fn queued_profiles_at_the_build_limit_keep_real_level_two_emission() {
    let mut w = World::new(6);
    let roof = rustcraft_voxel::HEIGHT as i32 - 1;
    for x in 7..=9 {
        for z in 7..=9 {
            for y in roof - 2..=roof {
                w.set(x, y, z, Stone);
            }
        }
    }
    w.set(8, roof - 1, 8, BrickSlab);
    for (block, top, bottom) in [
        (MudBrickSlab, 0xf0, 0),
        (Tideglass2, 2, 1),
        (WetMudBrickStairs, 0xc0, 0),
        (Air, 0xf0, 0xf0),
    ] {
        w.set(8, roof, 8, block);
        let field = ColumnLight::build(w.column(ChunkPos::at(8, 8)), [None; 8]);
        assert_eq!(field.sample([8, roof, 8]), top, "{block:?}");
        assert_eq!(field.sample([8, roof - 1, 8]), bottom, "{block:?}");
    }
}
