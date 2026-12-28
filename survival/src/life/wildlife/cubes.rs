//! Slimes and magma cubes have a physical side length, independent of age.
//! Unmarked early saves retain the original size and health until a new spawn.
use super::*;
use crate::eggs::Egg;
use Creature::{MagmaCube, Slime};

const WILD: [u8; 3] = [1, 2, 4];
const CHAMBER: [u8; 2] = [2, 3];

impl Creature {
    pub(in crate::life) fn permits_cube_size(self, units: u8) -> bool {
        match self {
            Slime => WILD.contains(&units) || CHAMBER.contains(&units),
            MagmaCube => WILD.contains(&units),
            _ => false,
        }
    }
}

/// The chamber preset and a portable Slime egg share a preview but draw
/// from different sets. Admission and spawning use the same two sets.
#[derive(Clone, Copy)]
pub(super) enum CubeDraw {
    Wild(Creature),
    Chamber,
}

impl Egg {
    pub(super) fn cubes(self) -> Option<CubeDraw> {
        match self.kind {
            Slime if self.preset == Some(Block::TrialSlimeSpawner) => Some(CubeDraw::Chamber),
            Slime | MagmaCube => Some(CubeDraw::Wild(self.kind)),
            _ => None,
        }
    }
}

impl CubeDraw {
    pub(super) fn contains(self, units: u8) -> bool {
        match self {
            Self::Wild(_) => WILD.contains(&units),
            Self::Chamber => CHAMBER.contains(&units),
        }
    }

    pub(super) fn draw(self, life: &Life, at: Point, roll: u64) -> Mob {
        match self {
            Self::Wild(kind) => life.wild_cube(kind, at, roll),
            Self::Chamber => {
                // Both trial modes favor medium slimes 3:1 over size three.
                let units = CHAMBER[usize::from(mix(roll).is_multiple_of(4))];
                Mob::sized_cube(Slime, at, units)
            }
        }
    }
}

fn size(kind: Creature, young: bool, form: Form) -> Option<u8> {
    if !matches!(kind, Slime | MagmaCube) {
        return None;
    }
    Some(match form {
        Form::Cube { units } => units,
        _ if young => 1,
        _ => 2,
    })
}

impl crate::life::Actor {
    /// Side length in units of the smallest cube (0.52 blocks).
    pub fn cube_size(&self) -> Option<u8> {
        let (kind, young) = match self.body {
            Body::Creature(k) => (k, false),
            Body::Young(k) => (k, true),
            _ => return None,
        };
        size(kind, young, self.form)
    }

    /// Initialize a freshly created cube, including its full health.
    /// No effect for an unsupported size or another creature.
    pub fn set_cube_size(&mut self, units: u8) -> bool {
        let (Body::Creature(kind) | Body::Young(kind)) = self.body else {
            return false;
        };
        if !kind.permits_cube_size(units) {
            return false;
        }
        self.body = if units == 1 {
            Body::Young(kind)
        } else {
            Body::Creature(kind)
        };
        self.form = Form::Cube { units };
        self.health = u16::from(units).pow(2);
        true
    }
}

impl Mob {
    pub(super) fn cube_damage(self) -> u8 {
        match (self.kind, self.cube_size()) {
            (Slime, Some(1)) => 0,
            (Slime, Some(n)) => n,
            (MagmaCube, Some(n)) => n + 2,
            _ => 0,
        }
    }

    pub(super) fn touches_player(self, feet: Point) -> bool {
        // The contact envelope expands horizontally, never vertically.
        let [x, y, z] = self.at;
        let reach = self.radius() + 1.1;
        y < feet[1] + 1.8
            && feet[1] < y + self.height()
            && (feet[0] - x).abs().max((feet[2] - z).abs()) < reach
    }

    pub(super) fn cube_size(self) -> Option<u8> {
        size(self.kind, self.young, self.form)
    }

    pub(super) fn sized_cube(kind: Creature, at: Point, units: u8) -> Self {
        Self {
            form: Form::Cube { units },
            ..Self::unowned(kind, at, units == 1)
        }
    }
}

impl Life {
    // Use the same roll when checking the room and when creating the entity.
    // A second, independent roll can promote one size in well-established areas.
    pub(super) fn wild_cube(&self, kind: Creature, at: Point, draw: u64) -> Mob {
        let base = mix(draw) % 3;
        let chance = ((self.local_difficulty(cell(at)) - 2.) * 0.25).clamp(0., 0.5);
        let roll = (mix(draw ^ 0x4355_4245_5349_5a45) >> 40) as f32 / 16_777_216.;
        let index = base + u64::from(base < 2 && roll < chance);
        Mob::sized_cube(kind, at, WILD[index as usize])
    }

    pub(super) fn cube_arrival(&mut self, m: Mob) {
        let units = m.cube_size().expect("cube arrival");
        self.entity(m.at, Body::Creature(m.kind), u16::from(units).pow(2));
        let e = self.entities.last_mut().unwrap();
        e.set_cube_size(units);
    }
}
