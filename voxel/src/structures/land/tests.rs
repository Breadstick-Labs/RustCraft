use super::super::{Kind, Site, brush};
use crate::{Block, ChestSource, ChunkPos, Column, WIDTH};

#[test]
fn land_plans_keep_their_caches_and_view_targets_across_column_edges() {
    use Block::*;
    use Kind::*;
    // Split the plan at the origin so all four turns cross column boundaries.
    // Low and high bits exercise the two cellar and camp cache variants.
    for turn in 0..4 {
        let cellar = turn & 1 == 1;
        let buried_cache = turn < 2;
        let style = if buried_cache { turn } else { 0xf0 + turn };
        let variant = style << 2 | turn;
        for (kind, special, count) in [
            (DesertPyramid, Tnt, 4),
            (JunglePyramid, Spawner, 2),
            (Igloo, if cellar { BrewingStand } else { Furnace }, 1),
            (SwampHut, CauldronFull, 1),
            (PillagerOutpost, Chest, 1),
            (WoodlandMansion, Chest, 3),
            (AbandonedCamp, CopperGrate, if buried_cache { 2 } else { 1 }),
            (AncientCity, Glowstone, 4),
            (TrailRuins, Furnace, 2),
            (TrialChambers, Spawner, 3),
        ] {
            let site = Site {
                generator: crate::Generator::Landmarks,
                kind,
                origin: [0, 48, 0],
                variant,
            };
            let mut beds = std::collections::HashMap::new();
            let mut caches = 0;
            let mut target = None;
            let mut inside = None;
            let edge = site.radius();
            let span = ChunkPos::at(-edge, 0).x..=ChunkPos::at(edge, 0).x;
            for x in span.clone() {
                for z in span.clone() {
                    let mut col = Column::empty();
                    let pos = ChunkPos { x, z };
                    let (room, focus) = brush::draw(0, site, pos, &mut col);
                    let read = |[x, y, z]: [i32; 3]| {
                        let local = |n: i32| n.rem_euclid(WIDTH as i32) as usize;
                        (ChunkPos::at(x, z) == pos)
                            .then(|| col.get(local(x), (48 + y) as usize, local(z)))
                    };
                    target = target.or_else(|| read(focus));
                    inside = inside.or_else(|| read(room));
                    for x in 0..WIDTH {
                        for z in 0..WIDTH {
                            for y in 0..col.occupied_height() {
                                let block = col.get(x, y, z);
                                if block.launch_id() == Bed.launch_id() {
                                    let wx = x as i32 + pos.x * WIDTH as i32;
                                    let wz = z as i32 + pos.z * WIDTH as i32;
                                    beds.insert([wx, y as i32, wz], block);
                                }
                                if block != Chest {
                                    continue;
                                }
                                caches += 1;
                                assert_eq!(
                                    col.chest_source(x, y as i32, z),
                                    Some(ChestSource::Landmark(kind))
                                );
                                assert_ne!(col.get(x, y - 1, z), Air, "floating chest in {site:?}");
                                assert_eq!(col.get(x, y + 1, z), Air, "blocked lid in {site:?}");
                                if kind == Igloo {
                                    assert_eq!(y < 48, cellar, "cellar mismatch in {site:?}");
                                }
                            }
                        }
                    }
                }
            }
            let bed_count = match kind {
                Igloo | AbandonedCamp => 1,
                WoodlandMansion => 4,
                _ => 0,
            };
            assert_eq!(beds.len(), 2 * bed_count, "{site:?}");
            for (&at, &block) in &beds {
                let (partner, state) = block.bed_partner(at).unwrap();
                assert_eq!(beds.get(&partner), Some(&state), "{site:?}");
            }
            assert_eq!(target, Some(special), "{site:?}");
            assert_eq!(inside, Some(Air), "{site:?}");
            assert_eq!(caches, count, "{site:?}");
        }
    }
}
