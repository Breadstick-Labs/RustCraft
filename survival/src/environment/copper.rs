//! Copper draws from the same three random section samples as plants. Only
//! a successful precheck inspects nearby finishes, with no terrain generation.
use super::{Block, Cell, Environment, World, mix, plants::roll};
use rustcraft_voxel::Patina;

/// Return the numerator and denominator after the common 64/1125 gate.
/// Keep the ratios exact, even with all 128 neighboring cells occupied.
fn chance(w: &World, [x, y, z]: Cell, stage: u8) -> (u64, u64) {
    let (mut later, mut total) = (1u64, 1u64);
    for dx in -4i32..=4 {
        let height = 4 - dx.abs();
        for dy in -height..=height {
            let reach = height - dy.abs();
            for dz in -reach..=reach {
                if [dx, dy, dz] == [0; 3] {
                    continue;
                }
                let (Some(nx), Some(nz)) = (x.checked_add(dx), z.checked_add(dz)) else {
                    continue;
                };
                let q = [nx, y + dy, nz];
                // Placed copper in an unloaded neighboring column can be
                // resolved directly from its persistent edit at a column seam.
                let Some(Patina {
                    stage: other,
                    waxed: false,
                }) = w
                    .loaded_block(q)
                    .or_else(|| w.edited_block(q))
                    .and_then(Block::patina)
                else {
                    continue;
                };
                if other < stage {
                    return (0, 1);
                }
                later += u64::from(other > stage);
                total += 1;
            }
        }
    }
    let (a, b) = if stage == 0 { (3, 4) } else { (1, 1) };
    (a * later * later, b * total * total)
}

impl Environment {
    /// Both halves own the same finish. Verify the original pose at both
    /// cells before either write, so a stale use cannot coat a neighbor.
    pub(crate) fn recoat(
        &mut self,
        w: &mut World,
        t: u64,
        p: Cell,
        old: Block,
        next: Block,
    ) -> bool {
        if old == next || super::get(w, p) != old {
            return false;
        }
        if let Some((other, expected)) = old.chest_partner(p) {
            let Some((_, mate)) = next.chest_partner(p) else {
                return false;
            };
            if super::get(w, other) != expected || !self.set(w, t, other, mate) {
                return false;
            }
        }
        if let Some((other, expected)) = old.door_partner(p) {
            let Some((q, new_top)) = next.door_partner(p) else {
                return false;
            };
            if q != other || super::get(w, other) != expected {
                return false;
            }
            if !self.set(w, t, other, new_top) {
                return false;
            }
        }
        self.set(w, t, p, next)
    }

    pub(super) fn oxidize(&mut self, w: &mut World, t: u64, p: Cell, draw: u64) {
        // The draw index differentiates two hits at the same cell in one tick.
        let ticket = roll(w.seed() ^ 0x4375_4f78 ^ draw, t, p);
        if ticket % 1125 >= 64 {
            return;
        }
        let Some(old) = w.loaded_block(p).filter(|b| b.can_oxidize()) else {
            return;
        };
        let Some(mut finish) = old.patina() else {
            return;
        };
        let (numerator, denominator) = chance(w, p, finish.stage);
        if mix(ticket) % denominator < numerator {
            finish.stage += 1;
            if let Some(next) = old.with_patina(finish) {
                self.recoat(w, t, p, old, next);
            }
        }
    }

    pub(super) fn struck_copper(&mut self, w: &mut World, t: u64, p: Cell, old: Block) {
        if let Some(Patina {
            stage: 1..=3,
            waxed: false,
        }) = old.patina()
            && let Some(fresh) = old.with_patina(Patina {
                stage: 0,
                waxed: false,
            })
        {
            self.recoat(w, t, p, old, fresh);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::environment::{Lightning, Weather};
    use rustcraft_voxel::{ChunkPos, climate::Biome};

    #[test]
    fn copper_weather_and_strikes_recoat_an_intact_pair_from_either_half() {
        let mut w = World::new(752);
        let mut env = Environment::default();
        let foot = [-16, 115, 15];
        let head = [-16, 116, 15];
        for source in [foot, head] {
            for right in [false, true] {
                let mut pose = Block::CopperDoor.copper_fixture().unwrap();
                pose.turn = 1;
                pose.open = true;
                pose.powered = true;
                pose.right = right;
                let put = |w: &mut World, p: rustcraft_voxel::CopperFixture| {
                    let low = p.block().unwrap();
                    w.set(-16, 115, 15, low);
                    w.set(-16, 116, 15, low.door_partner(foot).unwrap().1);
                };
                let check = |w: &mut World, p: rustcraft_voxel::CopperFixture| {
                    let low = p.block().unwrap();
                    assert_eq!(w.get(-16, 115, 15), low);
                    assert_eq!(w.get(-16, 116, 15), low.door_partner(foot).unwrap().1);
                };
                put(&mut w, pose);
                for target in 1..=3 {
                    for draw in 0..10_000 {
                        env.oxidize(&mut w, 71, source, draw);
                        if w.get(-16, 115, 15).variant() == target {
                            break;
                        }
                    }
                    pose.finish = target;
                    check(&mut w, pose);
                    assert_eq!(env.take_changes(), [foot, head]);
                }
                for wax in [true, false] {
                    pose.finish = if wax { 7 } else { 3 };
                    put(&mut w, pose);
                    let old = super::super::get(&mut w, source);
                    env.struck_copper(&mut w, 511, source, old);
                    if !wax {
                        pose.finish = 0;
                    }
                    check(&mut w, pose);
                    assert_eq!(
                        env.take_changes(),
                        if wax { vec![] } else { vec![foot, head] }
                    );
                }
                pose.finish = 3;
                put(&mut w, pose);
                let other = if source == head { foot } else { head };
                let old = super::super::get(&mut w, source);
                w.set(other[0], other[1], other[2], Block::Stone);
                env.struck_copper(&mut w, 592, source, old);
                assert_eq!(super::super::get(&mut w, source), old);
                assert_eq!(super::super::get(&mut w, other), Block::Stone);
                assert!(env.take_changes().is_empty());
            }
        }
    }

    #[test]
    fn copper_neighborhood_counts_manhattan_steps_and_saved_neighbors() {
        for (x, z, dx) in [
            (-17, 16, 1),
            (-16, -16, -1),
            (-1, -17, 1),
            (0, 15, -1),
            (15, -1, 1),
            (16, 0, -1),
        ] {
            let mut w = World::new(57);
            let p = [x, 114, z];
            w.set(x, 114, z, Block::ExposedCopper);
            assert_eq!(chance(&w, p, 0), (3, 4));
            assert_eq!(chance(&w, p, 1), (1, 1));
            w.set(x + dx, 114, z, Block::ExposedCopper);
            w.set(x + dx, 116, z + 1, Block::WeatheredCopper); // distance four
            w.set(x + dx, 116, z + 2, Block::CopperBlock); // distance five
            w.set(x + dx, 113, z, Block::WaxedCopperBlock);
            w.set(x + dx, 115, z, Block::CopperOre);
            assert_eq!(chance(&w, p, 1), (4, 9));
            let border = ChunkPos::at(x + dx, z);
            w.unload(border);
            assert_eq!(chance(&w, p, 1), (4, 9));
            assert!(w.loaded(border).is_none());
            w.set(x + dx, 114, z, Block::ExposedCutCopper);
            w.set(x + dx, 116, z + 1, Block::WeatheredChiseledCopper);
            w.set(x + dx, 113, z, Block::WaxedCutCopper);
            w.unload(border);
            assert_eq!(chance(&w, p, 1), (4, 9));
            assert!(w.loaded(border).is_none());
            for younger in [Block::CutCopper, Block::ChiseledCopper, Block::CopperBlock] {
                w.set(x + dx, 116, z + 1, younger);
                w.unload(border);
                assert_eq!(chance(&w, p, 1), (0, 1));
            }
            assert!(w.loaded(border).is_none());
        }
        let mut w = World::new(57);
        for x in -4..=4 {
            for y in 110..=118 {
                for z in -4..=4 {
                    w.set(x, y, z, Block::CopperBlock);
                }
            }
        }
        assert_eq!(chance(&w, [0, 114, 0], 0), (3, 4 * 129 * 129));
    }

    #[test]
    fn copper_natural_lightning_restores_only_the_exposed_unwaxed_impact() {
        let mut w = World::new(7);
        let t = (1..20_000)
            .find(|&t| mix(w.seed() ^ t).is_multiple_of(960))
            .unwrap();
        let r = mix(w.seed() ^ t);
        let x = (0..256)
            .find(|&x| {
                !matches!(
                    w.surface(x, 0).biome,
                    Biome::Desert | Biome::SandstoneBluffs | Biome::Savanna
                )
            })
            .unwrap();
        let observer = [
            (x - ((r >> 24) % 65) as i32 + 32) as f32 + 0.5,
            121.,
            (32 - ((r >> 40) % 65) as i32) as f32 + 0.5,
        ];
        let carved = (0..16).map(|m| {
            let source = Block::from_item(220, m).unwrap();
            let target = if m % 8 < 4 { m / 8 * 8 } else { m };
            (source, Block::from_item(220, target).unwrap())
        });
        let shapes = Block::ALL
            .iter()
            .copied()
            .filter(|b| matches!(b.launch_id(), 224..=227))
            .map(|b| {
                let fresh = if b.variant() >= 4 {
                    b
                } else if matches!(b.launch_id(), 226 | 227) {
                    Block::from_item(b.launch_id(), 0)
                        .unwrap()
                        .with_waterlogged(b.is_waterlogged())
                } else if let Some(s) = b.stair() {
                    Block::CutCopperStairs
                        .stair()
                        .unwrap()
                        .block(s.facing, s.upper, s.wet)
                } else if b.is_double_slab() {
                    Block::DoubleCutCopperSlab
                } else {
                    let half = if b.is_upper_slab() {
                        Block::UpperCutCopperSlab
                    } else {
                        Block::CutCopperSlab
                    };
                    half.with_waterlogged(b.is_waterlogged())
                };
                (b, fresh)
            });
        for (block, expected) in [
            (Block::CopperOre, Block::CopperOre),
            (Block::RawCopperBlock, Block::RawCopperBlock),
            (Block::WaxedOxidizedCopper, Block::WaxedOxidizedCopper),
            (Block::OxidizedCopper, Block::CopperBlock),
            (Block::WeatheredCopper, Block::CopperBlock),
            (Block::ExposedCopper, Block::CopperBlock),
            (Block::CopperBlock, Block::CopperBlock),
        ]
        .into_iter()
        .chain(carved)
        .chain(shapes)
        {
            let mut env = Environment {
                weather: Weather::Thunder,
                until: t + 100,
                ..Environment::default()
            };
            w.set(x, 119, 0, Block::OxidizedCopper);
            w.set(x, 120, 0, block);
            w.set(x, 121, 0, Block::Air);
            env.tick(&mut w, t, &[observer]);
            assert_eq!(
                env.lightning,
                Some(Lightning {
                    tick: t,
                    at: [x, 121, 0]
                })
            );
            assert_eq!(w.get(x, 119, 0), Block::OxidizedCopper);
            assert_eq!(w.get(x, 120, 0), expected);
            assert_eq!(w.get(x, 121, 0), Block::Fire);
        }
    }
}
