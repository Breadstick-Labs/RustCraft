//! Short original RustCraft effects made with OpenAI Sound. Edited,
//! faded and levelled in linear PCM, then packed as raw G.711 μ-law,
//! mono at 12 kHz. Decode only the two taps needed for each output
//! frame. The on-disk format is identical on native and the web.

const LINEAR: [f32; 256] = {
    let mut table = [0.; 256];
    let mut i = 0;
    while i < table.len() {
        let code = !(i as u8);
        let fraction = ((code & 15) as i32) << 3;
        let magnitude = ((fraction + 132) << ((code >> 4) & 7)) - 132;
        let signed = if code & 128 == 0 {
            magnitude
        } else {
            -magnitude
        };
        table[i] = signed as f32;
        i += 1;
    }
    table
};

/// Interpolate linear amplitudes into the 24 kHz mixer.
pub(in crate::audio) fn sample_clip(frames: &[u8], rate: f32, gain: f32) -> Vec<f32> {
    let step = rate * 0.5;
    let scale = gain / 32768.;
    let count = ((frames.len() - 1) as f32 / step).floor() as usize;
    (0..count)
        .map(|i| {
            let pos = i as f32 * step;
            let j = pos as usize;
            let a = LINEAR[usize::from(frames[j])];
            let b = LINEAR[usize::from(frames[j + 1])];
            (a + (b - a) * (pos - j as f32)) * scale
        })
        .collect()
}

#[test]
fn both_signs_of_silence_and_interpolated_peaks() {
    for x in 0..128 {
        assert_eq!(LINEAR[x], -LINEAR[128 + x]);
    }
    assert_eq!(LINEAR[0], -32124.);
    assert_eq!(LINEAR[127], 0.);
    assert_eq!(LINEAR[254], 8.);
    let linear = sample_clip(&[255, 128, 0, 127, 255], 1., 32768.);
    assert_eq!(linear, [0., 16062., 32124., 0., -32124., -16062., 0., 0.]);
}
