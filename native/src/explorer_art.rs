//! The surveyor's lamp, leather pack, scarf and pick are drawn on a 10 by 18 grid.
use crate::{panorama::rgb, view::Camera};
use eframe::egui::{Color32, Painter, Stroke};
const SPRITE: [&[u8; 10]; 18] = [
    b"...hhh....",
    b"..hhHHhh..",
    b".hhhHHhlll",
    b".kkkkkKLL.",
    b"..kfffekk.",
    b"...fFfek..",
    b"pppSSSss..",
    b"pPPtttss..",
    b"pPPtTtSS..",
    b"pPptTTTff.",
    b"ppktTTtff.",
    b"..bBBbB...",
    b"..jJjjj...",
    b"..jJ.jJ...",
    b"..jJ.jJ...",
    b"..jj.jj...",
    b".kkk.kkk..",
    b".bbb.bbb..",
];
pub fn draw(p: &Painter, c: &Camera, x: f32, y: f32, facing: i32, peer: bool, swing: bool) {
    for (row, line) in SPRITE.iter().enumerate() {
        for (col, &ch) in line.iter().enumerate() {
            let shade = match ch {
                b'h' => 0xc17746,
                b'H' => 0xf3b45e,
                b'l' => 0xbb8561,
                b'L' => 0xffe59a,
                b'k' => 0x29363f,
                b'K' => 0x405359,
                b'f' => 0xcd9170,
                b'F' => 0xf1bc8a,
                b'e' => 0x473e40,
                b'p' => 0x735246,
                b'P' => 0x997054,
                b'S' => 0xc16b47,
                b's' => 0xed9b60,
                b't' => {
                    if peer {
                        0x566289
                    } else {
                        0x3f7474
                    }
                }
                b'T' => {
                    if peer {
                        0x8f9aa9
                    } else {
                        0x65a597
                    }
                }
                b'b' => 0x59483e,
                b'B' => 0xdcaa68,
                b'j' => 0x374651,
                b'J' => 0x526572,
                _ => continue,
            };
            let col = if facing < 0 { 9 - col } else { col };
            p.rect_filled(
                c.rect(x + col as f32 * 0.3, y + row as f32 / 3., 0.302, 0.336),
                0.,
                rgb(shade),
            );
        }
    }
    let dir = if facing < 0 { -1. } else { 1. };
    let hand = x + if facing < 0 { 0.45 } else { 2.55 };
    let point = |dx: f32, dy: f32| c.rect(hand + dir * dx, y + dy, 0., 0.).min;
    let (dx, dy) = if swing { (2.1, 2.55) } else { (1.25, 1.65) };
    p.line_segment(
        [point(0., 3.45), point(dx, dy)],
        Stroke::new((c.cell() * 0.24).max(1.), rgb(0x815941)),
    );
    p.line_segment(
        [point(dx - 0.55, dy - 0.45), point(dx + 0.6, dy + 0.5)],
        Stroke::new((c.cell() * 0.3).max(1.), Color32::from_rgb(194, 199, 183)),
    );
}
