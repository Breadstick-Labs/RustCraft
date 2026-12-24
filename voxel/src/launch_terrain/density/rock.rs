//! Strength at the vertical knots used by both full rays and short surveys.
use super::Sample;

pub(super) struct Rock {
    pub strength: i32,
    pub resistance: i32,
    pub column: i32,
}

// A whole region shares the same loading through its layers. Compute it
// once at build time, including the closing knot above Y191.
#[derive(Clone, Copy)]
struct Layer {
    landing: i32,
    load: i32,
    bed: i32,
    fault: i32,
}

const fn layer(y: i32) -> Layer {
    const fn rise(d: i32) -> i32 {
        if d > 0 { d } else { 0 }
    }
    const fn ramp(d: i32, length: i32) -> i32 {
        if d < length { rise(d) } else { length }
    }

    Layer {
        landing: rise(-37 - y) * 11 + ramp(y - 11, 60) * 2 + rise(y - 48) * 3,
        // A resistant middle layer, then more weathered rock at low
        // hillsides. Avoid feeding long shafts down to the lava bed.
        load: ramp(-32 - y, 16) * 15 + ramp(y - 20, 22) * 4 - ramp(y - 42, 22) * 3
            + rise(y - 64) * 4,
        bed: rise(-56 - y) * 180,
        fault: rise(18 - y) * 10 + rise(y - 76) * 5,
    }
}

const LAYERS: [Layer; 65] = {
    let mut layers = [layer(-64); 65];
    let mut i = 1;
    while i < layers.len() {
        layers[i] = layer(i as i32 * 4 - 64);
        i += 1;
    }
    layers
};

impl Rock {
    pub(super) fn density(&self, y: i32, room: Sample, seams: Sample) -> i32 {
        let layer = LAYERS[((y + 64) / 4) as usize];
        let pillars = (95 - self.column + room[1] / 12).max(0) * 3;
        let chamber = (3 * room[0] + seams[0]) / 4 - self.resistance - pillars;
        let gallery =
            room[2] / 22 - (seams[1] + room[1] / 3).abs() - (seams[2] + room[2] / 4).abs();
        // Keep the full old ray under the landing. Blend the two density
        // fields over the next two chunks, before vertical interpolation.
        let landing = || (chamber - 400 - layer.landing).max(gallery + 74 - layer.landing / 3);
        if self.strength == 0 {
            return landing() - layer.bed;
        }
        // A tilted fracture follows a seam up to daylight at the edge
        // of a chamber. Restrict it to broken rock around the pillars.
        let tilt = room[2] + seams[2] / 4 + (y - 56) * 8;
        let throat = (self.column - 680) / 2 - tilt.abs() / 2 + seams[1] / 24 - layer.fault;
        let open = (chamber - 455 - layer.load)
            .max(gallery + 110 - layer.load / 3)
            .max(throat);
        if self.strength == 32 {
            return open - layer.bed;
        }
        (landing() * (32 - self.strength) + open * self.strength) / 32 - layer.bed
    }
}
