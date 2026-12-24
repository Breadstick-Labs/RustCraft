//! Bone meal samples the existing terrain. It never changes a generated column
//! until a supported, empty flower site is selected.
use super::*;

fn bloom(w: &World, [x, _, z]: Cell, draw: u64) -> Block {
    use Block::*;
    let ordinary = [Flower, Poppy, AzureBluet, Cornflower, OxeyeDaisy];
    let tulips = [RedTulip, OrangeTulip, WhiteTulip, PinkTulip];
    // Keep local patches stable when replanted. Dappled forest is the
    // launch world's counterpart to the flower forest.
    let patch = roll(w.seed(), 0, [x.div_euclid(6), 0, z.div_euclid(6)]);
    match w.surface(x, z).biome {
        Biome::Swamp => BlueOrchid,
        Biome::BirchGrove => Wildflowers.flower_patch(draw as u8, 1),
        Biome::CherryGrove => PinkPetals.flower_patch(draw as u8, 1),
        Biome::DappledForest => match patch % 11 {
            0 => Allium,
            1 => LilyOfTheValley,
            i @ 2..=5 => tulips[(i - 2) as usize],
            i => ordinary[(i - 6) as usize],
        },
        Biome::Plains if patch.is_multiple_of(4) => tulips[(draw % tulips.len() as u64) as usize],
        Biome::Plains => ordinary[(draw % ordinary.len() as u64) as usize],
        Biome::PaleGarden => ClosedEyeblossom,
        Biome::MangroveSwamp | Biome::MushroomIsland | Biome::MushroomShore | Biome::HighPeaks => {
            Flower
        }
        _ if draw & 1 == 0 => Poppy,
        _ => Flower,
    }
}

impl Environment {
    pub(in crate::environment) fn feed_grass(&mut self, w: &mut World, t: u64, p: Cell) -> bool {
        if !w.generator().is_overworld()
            || !(w.min_y()..w.max_y() - 1).contains(&p[1])
            || get(w, add(p, UP)) != Block::Air
            || ![p[0], p[2]]
                .into_iter()
                .all(|v| v.checked_add(8).is_some() && v.checked_sub(8).is_some())
        {
            return false;
        }
        // A short walk over connected grass keeps plants within 15x5x15
        // and prevents reaching through walls or replanting occupied cells.
        let mut changed = false;
        let seed = roll(w.seed(), t, p);
        'trial: for i in 0..128 {
            let mut q = p;
            let mut draw = seed.wrapping_add(i);
            for _ in 0..i / 16 {
                draw = mix(draw);
                let dy = if draw & 3 == 0 {
                    ((draw >> 2) % 3) as i32 - 1
                } else {
                    0
                };
                q = add(
                    q,
                    [
                        ((draw >> 8) % 3) as i32 - 1,
                        dy,
                        ((draw >> 12) % 3) as i32 - 1,
                    ],
                );
                if (q[1] - p[1]).abs() > 2
                    || !(w.min_y()..w.max_y() - 1).contains(&q[1])
                    || get(w, q) != Block::Grass
                    || get(w, add(q, UP)).is_solid()
                {
                    continue 'trial;
                }
            }
            let site = add(q, UP);
            if get(w, site) == Block::Air {
                let draw = mix(draw);
                let plant = if draw.is_multiple_of(8) {
                    bloom(w, q, draw >> 3)
                } else {
                    Block::GrassTuft
                };
                changed |= if plant == Block::GrassTuft && draw % 16 == 1 {
                    self.grow_double(w, t, site, Block::DoubleTallGrass)
                } else {
                    self.set(w, t, site, plant)
                };
            }
        }
        changed
    }
}

#[test]
fn small_flowers_substrates_and_closed_sites() {
    use Block::*;
    let mut w = World::new(43);
    let mut env = Environment::default();
    let p = [0, 116, 0];
    for ground in [
        Grass,
        Dirt,
        Farmland,
        Mycelium,
        Podzol,
        RootedDirt,
        CoarseDirt,
        MossBlock,
        PaleMossBlock,
        Mud,
        MuddyMangroveRoots,
        MuddyMangroveRootsX,
        MuddyMangroveRootsZ,
        Sand,
        Stone,
        Netherrack,
        SoulSand,
    ] {
        w.set(0, 115, 0, ground);
        for &b in Block::ALL
            .iter()
            .filter(|b| matches!(b.launch_id(), 250 | 4305 | 4306))
        {
            let expected = match ground {
                Netherrack | SoulSand => b == WitherRose,
                Stone | Sand => false,
                _ => true,
            };
            assert_eq!(
                plant_supported(&mut w, p, b),
                expected,
                "{b:?} on {ground:?}"
            );
        }
    }
    w.set(0, 115, 0, Grass);
    w.set(0, 116, 0, Allium);
    assert!(!env.fertilize(&mut w, [0, 115, 0]));
    assert_eq!(get(&mut w, p), Allium);
}
