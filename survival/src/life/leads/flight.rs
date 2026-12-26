//! A Happy Ghast carries a single paid link even when a broad
//! subject needs four attachment points in a viewer's snapshot.
use super::*;

pub(super) const VIEW_LENGTH: f32 = 19.;

#[derive(Clone, Copy)]
pub(super) struct Position {
    pub feet: Point,
    center: Point,
    ghast: bool,
}
impl Position {
    pub(super) fn new(feet: Point, rise: f32) -> Self {
        Self {
            feet,
            center: lift(feet, rise),
            ghast: false,
        }
    }

    pub(super) fn mob(e: &Entity) -> Self {
        let (kind, young) = match e.body {
            Body::Creature(k) => (k, false),
            Body::Young(k) => (k, true),
            Body::SaddledPig => (Creature::Pig, false),
            _ => return Self::new(e.at, 0.32),
        };
        let half = kind.species().dimensions(young)[1] * 0.5;
        Self {
            ghast: kind == Creature::HappyGhast,
            ..Self::new(e.at, half)
        }
    }

    pub(super) fn reaches(self, other: Self) -> bool {
        if self.ghast || other.ghast {
            let reach = if self.ghast { 16. } else { LENGTH };
            dist(self.center, other.center) <= reach * reach
        } else {
            dist(self.feet, other.feet) <= LENGTH * LENGTH
        }
    }
}

/// Return an array only for cargo with four lash points.
/// Geometry uses the same axis-aligned footprint as the host, so
/// neither interpolation nor client camera heading can change the solve.
pub(super) fn lines(e: &Entity, holder: Point) -> Option<[LeadView; 4]> {
    use Creature::*;
    let (side, along, rise, shift) = match e.body {
        Body::Vehicle(..) => (0.50, 0.83, 0.45, 0.),
        Body::Creature(k) | Body::Young(k) => {
            let [w, h, _] = k.species().dimensions(matches!(e.body, Body::Young(_)));
            match k {
                Horse | ZombieHorse | SkeletonHorse | Donkey | Mule => {
                    (0.23 * w, 0.52 * w, 0.87 * h, 0.04 * w)
                }
                Camel | CamelHusk => (0.25 * w, 0.48 * w, 0.82 * h, 0.02 * w),
                Sniffer => (0.38 * w, 0.63 * w, 1.15 * h, -0.01 * w),
                _ => return None,
            }
        }
        _ => return None,
    };
    let [x, y, z] = e.at;
    let [u, v, w] = holder;
    Some(
        [(-1., -1.), (-1., 1.), (1., 1.), (1., -1.)].map(|(a, b)| LeadView {
            from: [x + a * side, y + rise, z + b * along + shift],
            to: [u + a * 1.875, v + 0.125, w + b * 1.75 - 0.125],
            local: false,
            knot: false,
        }),
    )
}
