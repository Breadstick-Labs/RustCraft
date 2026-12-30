//! Hand and powered shears share eligibility, products and state changes.
use super::*;

impl Life {
    fn ready_to_shear(&self, e: &Entity) -> bool {
        use Creature::*;
        if e.health == 0 {
            return false;
        }
        match e.body {
            Body::Creature(Sheep) => !e.form.shorn(),
            Body::Creature(Mooshroom) => true,
            Body::Creature(Bogged | SnowGolem) => !e.form.shorn(),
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
        let (id, at, coat) = (e.id, e.at, e.form.coat());
        let product = match e.body {
            Body::Creature(Sheep) => {
                self.entities[index].set_shorn(true);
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
                self.entities[index].form = Form::Natural;
                Stack {
                    count: 5,
                    ..Stack::one(if coat == 1 { 39 } else { 40 })
                }
            }
            Body::Creature(Bogged) => {
                self.entities[index].form = Form::Sheared;
                let bits = mix(id ^ self.time);
                self.drop_stack(at, Stack::one(39 + (bits & 1) as u16));
                Stack::one(39 + ((bits >> 1) & 1) as u16)
            }
            Body::Creature(SnowGolem) => {
                self.entities[index].form = Form::Sheared;
                Stack::one(4256)
            }
            Body::Creature(k @ (CopperGolem | SulfurCube)) => {
                let Some(stack) = self.families.eject(id) else {
                    return false;
                };
                if k == SulfurCube {
                    self.families.pickup_delay.insert(id, 100);
                    self.entities[index].form = Form::Natural;
                } else {
                    self.entities[index].carry_copper(false);
                }
                stack
            }
            _ => return false,
        };
        self.drop_stack(at, product);
        true
    }

    pub(in crate::life) fn shear_outlet(&mut self, w: &mut World, at: Cell) -> bool {
        let sheared = self
            .outlet_residents(at, |_, _| true)
            .into_iter()
            .any(|(i, _)| {
                let e = &self.entities[i];
                self.shear_resident_leads(e.id, e.at) || self.shear_animal(i)
            });
        if !sheared {
            return false;
        }
        self.machines
            .apiary(self.time, at, rustcraft_voxel::machines::ApiarySound::Shear);
        self.machines.vibrate(w, at, self.time, 6, false);
        true
    }
}
