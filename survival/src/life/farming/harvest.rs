//! Hand and powered shears share eligibility, products and state changes.
use super::*;

impl Life {
    fn ready_to_shear(&self, e: &Entity) -> bool {
        use Creature::*;
        if e.health == 0 {
            return false;
        }
        match e.body {
            Body::Creature(Sheep) => e.fleece & 16 == 0 && !self.environment.shorn.contains(&e.id),
            Body::Creature(Mooshroom) => true,
            Body::Creature(Bogged | SnowGolem) => e.fleece & 15 == 0,
            Body::Creature(CopperGolem | SulfurCube) => {
                self.carried(e).is_some() && !self.families.primer.contains_key(&e.id)
            }
            _ => false,
        }
    }

    pub(super) fn shear_animal(&mut self, index: usize) -> bool {
        use Creature::*;
        let e = &self.entities[index];
        if !self.ready_to_shear(e) {
            return false;
        }
        let (id, at, coat) = (e.id, e.at, e.fleece & 15);
        let product = match e.body {
            Body::Creature(Sheep) => {
                self.environment.shorn.insert(id);
                self.entities[index].fleece |= 16;
                Stack {
                    id: 35,
                    meta: u64::from(coat),
                    count: 1 + (mix(id ^ self.time) % 3) as u8,
                }
            }
            Body::Creature(Mooshroom) => {
                self.environment.love.remove(&id);
                self.families.forget(id);
                self.affection.remove(&id);
                self.entities[index].body = Body::Creature(Cow);
                self.entities[index].fleece = 0;
                Stack {
                    count: 5,
                    ..Stack::one(if coat == 1 { 39 } else { 40 })
                }
            }
            Body::Creature(Bogged) => {
                self.entities[index].fleece |= 1;
                let bits = mix(id ^ self.time);
                self.drop_stack(at, Stack::one(39 + (bits & 1) as u16));
                Stack::one(39 + ((bits >> 1) & 1) as u16)
            }
            Body::Creature(SnowGolem) => {
                self.entities[index].fleece |= 1;
                Stack::one(4256)
            }
            Body::Creature(k @ (CopperGolem | SulfurCube)) => {
                let Some(stack) = self.families.eject(id) else {
                    return false;
                };
                if k == SulfurCube {
                    self.families.pickup_delay.insert(id, 100);
                    self.entities[index].fleece &= !31;
                } else {
                    self.entities[index].fleece &= !16;
                }
                stack
            }
            _ => return false,
        };
        self.drop_stack(at, product);
        true
    }

    // The dispenser checks the cell in front of its face. Include bodies
    // straddling a cell boundary, but not those merely touching that face.
    pub(in crate::life) fn shear_outlet(&mut self, w: &mut World, at: Cell) -> bool {
        let middle = at.map(|n| n as f32 + 0.5);
        let Some((index, _)) = self
            .entities
            .iter()
            .enumerate()
            .filter(|(_, e)| {
                let Body::Creature(kind) = e.body else {
                    return false;
                };
                if !self.ready_to_shear(e) {
                    return false;
                }
                let [width, height, _] = kind.species().dimensions(false);
                e.at[1] < middle[1] + 0.5
                    && e.at[1] + height > middle[1] - 0.5
                    && [0, 2]
                        .iter()
                        .all(|&axis| (e.at[axis] - middle[axis]).abs() < (1. + width) * 0.5)
            })
            .min_by(|(_, a), (_, b)| {
                dist(a.at, middle)
                    .total_cmp(&dist(b.at, middle))
                    .then(a.id.cmp(&b.id))
            })
        else {
            return false;
        };
        if !self.shear_animal(index) {
            return false;
        }
        self.machines
            .apiary(self.time, at, rustcraft_voxel::machines::ApiarySound::Shear);
        self.machines.vibrate(w, at, self.time, 6, false);
        true
    }
}
