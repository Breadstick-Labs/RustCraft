//! Run with cargo test --release -p rustcraft-voxel --lib scale_cost -- --ignored --nocapture
use super::*;
use crate::{Generator, lighting::ColumnLight};
use std::{hint::black_box, time::Instant};

const REGIONS: [(u64, i32, i32); 8] = [
    (3905553, 0, 6),
    (3905553, 6, 12),
    (3905553, 35, -9),
    (3905553, -12, -2),
    (64, -1, 0),
    (64, 7, -12),
    (193, 121, -62),
    (193, -116, 157),
];

fn measure(g: Generator) -> [u64; 5] {
    let start = Instant::now();
    let mut cols = Vec::new();
    for (seed, x, z) in REGIONS {
        for (dx, dz) in [
            (0, 0),
            (-1, 0),
            (1, 0),
            (0, -1),
            (0, 1),
            (-1, -1),
            (1, -1),
            (-1, 1),
            (1, 1),
        ] {
            cols.push(g.column(
                seed,
                ChunkPos {
                    x: x + dx,
                    z: z + dz,
                },
            ));
        }
    }
    let generation = start.elapsed().as_nanos() as u64 / cols.len() as u64;
    let mut section_bytes = 0;
    for col in &cols {
        for section in &col.sections {
            section_bytes += match section {
                Section::Uniform(_) | Section::Single(..) => 0,
                Section::Compact(..) => SECTION_VOLUME,
                Section::Deep(_) => SECTION_VOLUME / 2,
                Section::Dense(..) => SECTION_VOLUME * size_of::<Block>(),
            };
        }
    }
    let start = Instant::now();
    let mut light_bytes = 0;
    for region in cols.as_chunks::<9>().0 {
        let ring = std::array::from_fn(|i| Some(&region[i + 1]));
        let light = ColumnLight::build(&region[0], ring);
        light_bytes += black_box(light.center_solved()).len();
    }
    let light = start.elapsed().as_nanos() as u64 / REGIONS.len() as u64;
    let start = Instant::now();
    for col in &cols {
        for _ in 0..128 {
            black_box(col.clone());
        }
    }
    let clone = start.elapsed().as_nanos() as u64 / (128 * cols.len() as u64);
    [
        generation,
        light,
        clone,
        (section_bytes / cols.len()) as u64,
        (light_bytes / REGIONS.len()) as u64,
    ]
}

#[test]
#[ignore = "alternating optimized timing pass, no wall clock assertions"]
fn scale_cost() {
    for pair in [
        [Generator::Cages, Generator::Tall],
        [Generator::CagesNether, Generator::TallNether],
        [Generator::NaturalEnd, Generator::TallEnd],
    ] {
        let mut samples = [Vec::new(), Vec::new()];
        for pass in 0..10 {
            for n in 0..2 {
                let i = n ^ (pass % 2);
                let sample = measure(pair[i]);
                if pass > 0 {
                    samples[i].push(sample);
                }
            }
        }
        for (g, series) in pair.into_iter().zip(samples) {
            let medians: [u64; 5] = std::array::from_fn(|i| {
                let mut values = series.iter().map(|r| r[i]).collect::<Vec<_>>();
                values.sort_unstable();
                values[values.len() / 2]
            });
            println!(
                "{g:?}: generation_ns={} light_ns={} clone_ns={} section_payload_bytes={} solved_light_bytes={}",
                medians[0], medians[1], medians[2], medians[3], medians[4]
            );
        }
    }
}
