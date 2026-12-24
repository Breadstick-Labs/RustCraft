//! The beak, crest and eyes move with the skull. Each folded wing
//! overlaps the flank at its hinge and opens into a fan in flight.
use super::*;

pub(super) fn parrot(m: &mut Model) {
    // Coat, coverts, flight feathers, cheek patch and crest.
    let [coat, mid, tip, cheek, crest] = [
        [0xd23d3c, HONEY, 0x2866b2, 0xffe5d0, 0xef5741],
        [0x305ba8, 0x52bacc, 0x293b82, 0xe9faff, 0x50a3dc],
        [0x509747, 0xa6cf44, 0x24735d, 0xf0edc6, 0xcee356],
        [0x28a5aa, 0xefbc46, 0x235599, 0xffedd5, CYAN],
        [0x989ca6, 0xd6d5cc, 0x534e5e, 0xf9824c, 0xfadc68],
    ][m.skin];
    let bill = if m.skin == 4 { 0x66574f } else { COAL };
    let bib = if m.skin == 3 { HONEY } else { shade(coat, 22) };
    let trunk = Joint(193, [0; 3]);
    let skull = Joint(194, [0, 17, -4]);
    m.part(trunk, [0, 12, 0], [12, 13, 13], coat);
    m.part(trunk, [0, 13, -6], [10, 9, 4], bib);
    m.part(trunk, [0, 9, 5], [10, 8, 8], shade(coat, -16));
    m.part(skull, [0, 21, -5], [13, 11, 13], coat);
    m.part(skull, [0, 25, -7], [12, 4, 10], shade(coat, 15));
    // The mask wraps around the temples so a side glance reads in profile.
    m.pair(skull, [4, 21, -11], [5, 6, 3], cheek);
    m.pair(skull, [6, 21, -8], [2, 5, 6], cheek);
    m.pair(skull, [4, 22, -13], [3, 3, 2], COAL);
    m.pair(skull, [7, 22, -9], [1, 3, 3], COAL);
    m.part(skull, [0, 21, -13], [5, 4, 5], bill);
    m.part(skull, [0, 20, -16], [4, 3, 2], bill);
    m.part(
        Joint(200, [0, 19, -11]),
        [0, 18, -12],
        [4, 3, 6],
        shade(bill, 34),
    );
    let plume = Joint(201, [0, 26, -2]);
    m.part(plume, [0, 27, -1], [4, 4, 7], crest);
    m.part(plume, [0, 30, 2], [2, 4, 5], crest);
    m.part(plume, [0, 28, 6], [2, 3, 4], shade(crest, -15));
    for s in [-1, 1] {
        let foot = Joint(195 + u8::from(s > 0), [s * 3, 7, 0]);
        m.part(foot, [3 * s, 5, 0], [3, 6, 4], 0x544858);
        m.part(foot, [3 * s, 1, -1], [4, 2, 7], 0x423a49);
        let pin = Joint(197 + u8::from(s > 0), [6 * s, 17, -2]);
        m.part(pin, [7 * s, 14, 1], [4, 8, 10], shade(coat, -15));
        m.part(pin, [8 * s, 10, 5], [4, 6, 11], mid);
        m.part(pin, [8 * s, 7, 9], [3, 4, 10], tip);
        m.part(pin, [8 * s, 5, 13], [2, 2, 8], shade(tip, -12));
        if m.ornate {
            m.part(pin, [10 * s, 11, 3], [1, 2, 5], shade(mid, 24));
            m.part(skull, [4 * s, 23, -14], [1, 1, 1], SHELL);
            m.part(foot, [3 * s, 1, -5], [2, 2, 2], 0x685a59);
        }
    }
    let fan = Joint(199, [0, 10, 6]);
    m.part(fan, [0, 8, 12], [8, 4, 10], coat);
    m.pair(fan, [2, 6, 19], [4, 3, 9], mid);
    m.part(fan, [0, 5, 24], [4, 2, 6], tip);
}
