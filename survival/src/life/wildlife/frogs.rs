//! The appearance byte survives travel and reload. Older frogs use the
//! default temperate coat, even if the biome around them changes.
use super::*;
use Creature::{Frog, MagmaCube, Slime};

const WARM: u8 = 1;
const COLD: u8 = 2;

pub(super) fn variant(w: &World, at: Point) -> u8 {
    use rustcraft_voxel::climate::Biome::*;
    let [x, _, z] = cell(at);
    if w.generator().is_nether() {
        WARM
    } else if w.generator().is_end() {
        COLD
    } else {
        match w.surface(x, z).biome {
            Desert | SandstoneBluffs | MangroveSwamp | Jungle | Savanna | WarmOcean => WARM,
            FrozenRiver | IcePlains | HighPeaks => COLD,
            _ => 0,
        }
    }
}

pub(super) fn prey(m: &Mob) -> bool {
    m.young && matches!(m.kind, Slime | MagmaCube)
}

impl Life {
    pub(super) fn eat_cube(&mut self, w: &mut World, frog: u64, prey: u64) {
        // Sight and reach come from the shared snapshot. Check live IDs
        // before paying out: two frogs can select the same cube.
        let Some(e) = self
            .entities
            .iter()
            .find(|e| e.id == frog && e.health > 0 && matches!(e.body, Body::Creature(Frog)))
        else {
            return;
        };
        let Some(index) = self
            .entities
            .iter()
            .position(|e| e.id == prey && e.health > 0)
        else {
            return;
        };
        let item = match self.entities[index].body {
            Body::Young(Slime) => 341,
            Body::Young(MagmaCube) => match e.fleece {
                WARM => 4225,
                COLD => 4228,
                _ => 4224,
            },
            _ => return,
        };
        let cube = self.entities.remove(index);
        self.finish_loss(w, cube, 0, Some(Stack::one(item)));
    }
}
