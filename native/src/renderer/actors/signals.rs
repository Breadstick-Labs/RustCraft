//! A rising three-bar signal for a sounding block. Both cameras use the
//! same world geometry. The mixer's gain never controls visual feedback.
use crate::{avatars, terrain::Vertex};
use rustcraft_voxel::machines::Note;
use std::f32::consts::TAU;

pub(super) fn append(
    vertices: &mut Vec<Vertex>,
    notes: &[Note],
    tick: u64,
    feet: [f32; 3],
    yaw: f32,
) {
    for (note, _) in Note::audible(notes, tick, feet) {
        if matches!(
            note.instrument,
            rustcraft_voxel::machines::Instrument::Imitate(_)
        ) {
            continue;
        }
        let age = tick.wrapping_sub(note.tick) as f32 / Note::WINDOW as f32;
        let pitch = f32::from(note.pitch.min(24)) / 25.;
        let [x, y, z] = note.at.map(|i| i as f32);
        let center = [x + 0.5, y + 1.16 + 0.47 * age, z + 0.5];
        let color =
            [0., -1. / 3., 1. / 3.].map(|offset| 0.6 + 0.4 * (TAU * (pitch + offset)).cos());
        let size = 1. - age * age;
        let start = vertices.len();
        for (side, amplitude) in [(-1., 0.053), (0., 0.108), (1., 0.074)] {
            let half = amplitude * (0.85 + 0.15 * (TAU * (age - side * 0.2)).cos());
            avatars::cuboid(
                vertices,
                center,
                yaw,
                [side * 0.082 * size, 0., 0.],
                [0.026 * size, half * size, 0.018 * size],
                color,
            );
        }
        // Keep the indicator readable in a dark workshop without lighting
        // its neighbors or adding geometry to the saved terrain.
        for vertex in &mut vertices[start..] {
            vertex.light(0xff);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rustcraft_voxel::machines::Instrument;

    fn event(pitch: u8) -> Note {
        Note {
            at: [-16, 104, 15],
            tick: u64::MAX - 3,
            pitch,
            instrument: Instrument::Harp,
        }
    }

    #[test]
    fn every_pitch_reads_differently_and_the_signal_lifts_clear_of_the_block() {
        let mut colors = std::collections::HashSet::new();
        for pitch in 0..=24 {
            let n = event(pitch);
            let mut last = 105.;
            for age in 0..=Note::WINDOW {
                let mut mesh = Vec::new();
                let yaw = age as f32 * TAU / Note::WINDOW as f32;
                append(
                    &mut mesh,
                    &[n],
                    n.tick.wrapping_add(age),
                    [-15.5, 104., 16.5],
                    yaw,
                );
                if age == Note::WINDOW {
                    assert!(mesh.is_empty());
                    break;
                }
                assert_eq!(mesh.len(), 3 * 36);
                if age == 0 {
                    assert!(colors.insert(mesh[0].color.map(|v| (v * 255.) as u8)));
                }
                let mut bottom = 106_f32;
                for v in mesh {
                    let [x, y, z] = v.pos;
                    assert!((x + 15.5).hypot(z - 15.5) < 0.125);
                    assert!((105. ..106.).contains(&y));
                    assert_eq!(v.tile >> 20, 0);
                    bottom = bottom.min(y);
                }
                assert!(bottom > last);
                last = bottom;
            }
        }
    }

    #[test]
    fn hidden_and_distant_events_add_nothing_and_large_chords_are_bounded() {
        let n = event(0);
        let mut mesh = Vec::new();
        append(&mut mesh, &[], n.tick, [0.; 3], 0.);
        append(&mut mesh, &[n], n.tick, [-15.5, 104.5, 63.5], 0.);
        let head = Note {
            instrument: Instrument::Imitate(rustcraft_voxel::machines::HeadSound::Dragon),
            ..n
        };
        append(&mut mesh, &[head], n.tick, [-15.5, 104.5, 15.5], 0.);
        assert!(mesh.is_empty());
        append(&mut mesh, &[n; 256], n.tick, [-15.5, 104.5, 15.5], 0.);
        assert_eq!(mesh.len(), 128 * 3 * 36);
    }
}
