use super::*;
use rustcraft_survival::life::horses::Tack;

/// Append only the equipped pieces. A dyed leather layer can be drawn
/// directly for its owner without adding arbitrary colors to a model cache.
pub(in crate::avatars) fn equipment(
    mesh: &mut Vec<Vertex>,
    at: Point,
    tack: Tack,
    ridden: bool,
    ornate: bool,
) {
    let start = mesh.len();
    let mut animal = Horse {
        mesh,
        young: false,
        ornate,
    };
    if let Some(kind) = tack.material() {
        animal.barding(kind, tack.armor.and_then(Armor::tint));
    }
    if tack.saddle.is_some() {
        animal.saddle(ridden);
    }
    place(&mut mesh[start..], at, 1.);
}

impl Horse<'_> {
    fn saddle(&mut self, ridden: bool) {
        let hide = 0x78452a;
        let seam = 0xbd8151;
        let iron = 0xbac5d1;
        // Roll, pommel, seat and stirrups. The girth clears a worn blanket.
        self.part([0., 39., 1.], [19., 3., 15.], hide);
        self.part([0., 41., 7.], [17., 3., 3.], seam);
        self.part([0., 41., -5.], [14., 3., 2.], seam);
        if ridden {
            let sole = super::super::rider::sole(self.ornate);
            self.pair(
                [11.8, (sole + 39.5) * 0.5, -2.],
                [1., 41.5 - sole, 3.],
                hide,
            );
            self.pair([14.5, sole - 1., -2.], [6.2, 2., 5.], iron);
        } else {
            self.pair([11.8, 30., -2.], [1., 21., 3.], hide);
            self.pair([12., 20., -2.], [1.4, 2., 5.], iron);
        }
        if self.ornate {
            self.part([0., 40.7, 1.], [15., 0.7, 8.], 0x4b2d29);
            self.pair([12.4, 28., -2.], [1., 2., 3.3], 0xebba62);
        }
        let start = self.mesh.len();
        self.pair([6.95, 45., -21.], [0.9, 10., 1.8], hide);
        self.pair([6.95, 42., -25.], [0.9, 2., 9.], hide);
        self.part([0., 43., -30.], [11., 9., 1.8], hide);
        self.pair([7.35, 42., -28.], [1., 2.2, 2.2], iron);
        self.tilt(start, POLL, NOD, 30);
        // Reins lead up from the bit to either side of the rider's hands.
        if ridden {
            let start = self.mesh.len();
            let pivot = Vec3::from(POLL);
            let bit = pivot + Quat::from_rotation_x(NOD) * (Vec3::new(7.35, 42., -28.) - pivot);
            let hand = Vec3::new(bit.x, 48., -5.);
            let mid = ((hand + bit) * 0.5).to_array();
            let span = hand - bit;
            self.pair(mid, [0.8, 0.85, span.length()], hide);
            self.tilt(start, mid, -span.y.atan2(span.z), u32::MAX);
        }
    }

    fn barding(&mut self, material: Armor, tint: Option<[u8; 3]>) {
        let (plate, cloth, edge) = colors(material, tint);
        let laced = matches!(material, Armor::Leather | Armor::Copper);
        self.part([0., 37.8, 0.], [21., 1.2, 34.], cloth);
        self.pair([10.6, 31., 0.], [1., 13., 20.], cloth);
        self.pair([10.7, 24.5, 0.], [1., 1.7, 20.2], edge);
        self.part([0., 30.5, -13.], [22.5, 18., 11.], plate);
        self.part([0., 31., 13.], [22.5, 15., 11.], plate);
        self.part([0., 28., -18.], [16., 8., 3.], plate);
        self.part([0., 26., -19.5], [8., 3., 1.], edge);
        self.pair([11.35, 30.5, -9.], [0.7, 18.2, 1.5], edge);
        self.pair([11.35, 31., 9.], [0.7, 15.2, 1.5], edge);
        // Short guards move with the four knees, independently of the
        // blanket. Keep the stockings and hooves visible below them.
        for x in [-6.5, 6.5] {
            for z in [-11., 11.] {
                let start = self.mesh.len();
                // Overlap the joint instead of ending on the exact
                // bottom plane of the thigh.
                self.part([x, 16., z], [7., 8.4, 7.75], plate);
                if self.ornate {
                    self.part([x, 12., z], [7.2, 1.5, 8.], edge);
                }
                for v in &mut self.mesh[start..] {
                    v.tile = 26 + u32::from(x * z > 0.);
                }
            }
        }
        let start = self.mesh.len();
        self.part([0., 39., -12.], [11., 14., 12.5], plate);
        if self.ornate {
            for y in [35., 39., 43.] {
                self.part([0., y, -12.], [11.6, 1., 12.9], edge);
            }
        }
        self.tilt(start, [0., 29., -12.], -0.43, 31);
        // Brow and cheek guards leave the eyes, ears and nostrils clear.
        let start = self.mesh.len();
        self.part([0., 50.5, -23.], [13.5, 3., 10.], plate);
        self.part([0., 48., -27.7], [6., 5., 1.5], plate);
        self.part([0., 48.6, -30.], [7., 2.4, 5.], plate);
        self.part([0., 47., -33.], [8., 1.8, 4.], plate);
        self.part([0., 47., -34.8], [8.2, 1., 0.8], edge);
        self.pair([6.35, 45., -19.], [1.6, 10., 6.], plate);
        self.part([0., 51., -28.], [13., 1., 1.], edge);
        self.tilt(start, POLL, NOD, 30);
        if self.ornate {
            self.pair([11.35, 31., 3.], [0.8, 4., 4.], edge);
            self.pair([11.6, 31., 3.], [0.6, 2., 2.], plate);
            for z in [-15., 14.] {
                self.pair([11.3, 35., z], [0.7, 1.5, 1.5], edge);
                self.pair([11.3, 26., z], [0.7, 1.5, 1.5], edge);
            }
            if laced {
                self.pair([11.3, 30., -15.], [0.7, 7., 1.], cloth);
            } else {
                self.pair([11.3, 24., -13.], [0.7, 1.2, 9.5], edge);
            }
        }
    }
}

pub(in crate::avatars) fn colors(material: Armor, tint: Option<[u8; 3]>) -> (Rgb, Rgb, Rgb) {
    match material {
        Armor::Leather => (
            tint.map_or(0x9f5734, |[r, g, b]| Rgb::from_be_bytes([0, r, g, b])),
            0x822e36,
            0xe5a360,
        ),
        Armor::Copper => (0xcf7453, 0x24796e, 0xf2a376),
        Armor::Iron => (0xc0c6ca, 0x313240, 0xf1f5fa),
        Armor::Golden => (0xffc333, 0x972e30, 0xffec85),
        Armor::Diamond => (0x3eddd8, 0x246e69, 0xffd75e),
        Armor::Netherite => (0x4a434d, 0xd87927, 0x9a8891),
    }
}
