//! Optional state comparison for the seven unpaced fixtures. Keep the four
//! columns separate so a divergence can be located by tick and subsystem.
use super::{Build, Layer, Result};
use rustcraft_survival::life::Cell;
use sha2::{Digest, Sha256};
use std::io::Write;

pub(super) fn write(
    output: &mut impl Write,
    build: &Build,
    tick: usize,
    layer: &mut Layer,
    changed: &[Cell],
    feet: [f32; 3],
) -> Result<()> {
    let blocks: Vec<_> = changed
        .iter()
        .map(|&p| (p, layer.world.get(p[0], p[1], p[2]).state_id()))
        .collect();
    let listeners = [[-30., 115., -28.], [0.5, 120., 0.5], [56., 117., -65.]];
    let sounds: Vec<_> = listeners
        .into_iter()
        .flat_map(|p| layer.life.machines.audible_devices(layer.life.time, p))
        .collect();
    let effects = (blocks, sounds, layer.world.after_push(feet));
    let mut terrain = Vec::new();
    if tick == 1 || tick.is_multiple_of(32) || tick == build.ticks {
        layer.world.snapshot().write_to(&mut terrain)?;
    }
    writeln!(
        output,
        "{} {tick} {:x} {:x} {:x} {:x}",
        serde_json::to_value(build.scenario)?,
        Sha256::digest(serde_json::to_vec(&layer.life.machines)?),
        // Record the stored residents, including private birth keys and
        // growth clocks. Their flattened save maps need a self-describing codec.
        Sha256::digest(serde_json::to_vec(&layer.life.entities)?),
        Sha256::digest(postcard::to_allocvec(&effects)?),
        Sha256::digest(terrain),
    )?;
    Ok(())
}

#[test]
fn edits_and_terrain_have_separate_columns() -> Result<()> {
    use super::{Block, Scenario};
    let (mut layer, build) = Build::prepare(Scenario::Control, 1, 40);
    let row = |layer: &mut Layer, tick, cells: &[Cell]| -> Result<Vec<String>> {
        let mut bytes = Vec::new();
        write(&mut bytes, &build, tick, layer, cells, [0.5, 123., 0.5])?;
        Ok(std::str::from_utf8(&bytes)?
            .split_whitespace()
            .map(str::to_owned)
            .collect())
    };
    let start = row(&mut layer, 1, &[])?;
    assert_eq!(start.len(), 6);
    assert_eq!(start[0], "\"Control\"");
    let empty = format!("{:x}", Sha256::digest([]));
    assert_ne!(start[5], empty);
    assert_eq!(row(&mut layer, 2, &[])?[5], empty);
    assert_eq!(row(&mut layer, 32, &[])?[5], start[5]);
    assert_eq!(row(&mut layer, 40, &[])?[5], start[5]);

    let edit = [[0, 120, 0]];
    layer.world.set(0, 120, 0, Block::Stone);
    let placed = row(&mut layer, 1, &edit)?;
    assert_eq!(placed, row(&mut layer, 1, &edit)?);
    layer.world.set(0, 120, 0, Block::Air);
    let cleared = row(&mut layer, 1, &edit)?;
    assert_eq!(&placed[..4], &cleared[..4]);
    assert_ne!(placed[4], cleared[4]);
    assert_ne!(placed[5], cleared[5]);

    // Exercise a populated tick. An empty list never invokes the resident codec.
    use rustcraft_survival::life::{Body, Creature};
    layer
        .life
        .entity([0.5, 123., 0.5], Body::Creature(Creature::Pig), 10);
    let resident = row(&mut layer, 2, &[])?;
    assert_eq!(resident, row(&mut layer, 2, &[])?);
    layer.life.entities.last_mut().unwrap().health -= 1;
    let hurt = row(&mut layer, 2, &[])?;
    assert_eq!(&resident[..3], &hurt[..3]);
    assert_ne!(resident[3], hurt[3]);
    assert_eq!(&resident[4..], &hurt[4..]);
    Ok(())
}
