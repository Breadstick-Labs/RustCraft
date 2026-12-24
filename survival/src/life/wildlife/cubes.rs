//! Slimes and magma cubes share a geometric size, independent of age.
//! Unmarked saves keep their original body and health until a new spawn.
//! Low codes 1/2/3 mark natural side lengths 1/2/4. A trial-only
//! size-three slime adds bit 2 to the medium code, yielding 6.
use super::*;
use Creature::{MagmaCube, Slime};

fn size(kind: Creature, young: bool, code: u8) -> Option<u8> {
    if !matches!(kind, Slime | MagmaCube) {
        return None;
    }
    if kind == Slime && code & 7 == 6 {
        return Some(3);
    }
    Some(match code & 3 {
        0 if young => 1,
        1 => 1,
        3 => 4,
        _ => 2,
    })
}

fn marker(size: u8) -> Option<u8> {
    match size {
        1 => Some(1),
        2 => Some(2),
        3 => Some(6),
        4 => Some(3),
        _ => None,
    }
}

impl Entity {
    pub(super) fn sized_cube_xp(&self) -> Option<u32> {
        self.cube_size()
            .filter(|_| self.fleece & 3 != 0)
            .map(u32::from)
    }

    /// Side length in units of the smallest cube (0.52 blocks).
    pub fn cube_size(&self) -> Option<u8> {
        let (kind, young) = match self.body {
            Body::Creature(k) => (k, false),
            Body::Young(k) => (k, true),
            _ => return None,
        };
        size(kind, young, self.fleece)
    }

    /// Initialize a freshly created cube, including its full health.
    /// No effect for an unsupported size or another creature.
    pub fn set_cube_size(&mut self, units: u8) -> bool {
        let Some(code) = marker(units) else {
            return false;
        };
        let (Body::Creature(kind) | Body::Young(kind)) = self.body else {
            return false;
        };
        if !matches!(kind, Slime | MagmaCube) || units == 3 && kind != Slime {
            return false;
        }
        self.body = if units == 1 {
            Body::Young(kind)
        } else {
            Body::Creature(kind)
        };
        self.fleece = (self.fleece & !7) | code;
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
        size(self.kind, self.young, self.appearance)
    }

    pub(super) fn sized_cube(kind: Creature, at: Point, units: u8) -> Self {
        Self {
            appearance: marker(units).expect("supported cube size"),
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
        Mob::sized_cube(kind, at, 1 << index)
    }

    pub(super) fn cube_arrival(&mut self, m: Mob) {
        let units = m.cube_size().expect("cube arrival");
        self.entity(m.at, Body::Creature(m.kind), u16::from(units).pow(2));
        let e = self.entities.last_mut().unwrap();
        e.set_cube_size(units);
    }
}
