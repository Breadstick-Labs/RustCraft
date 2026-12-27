//! The appearance byte survives travel and reload. Older frogs use the
//! default temperate coat, even if the biome around them changes.
use super::*;
use Creature::{Frog, MagmaCube, Slime};

const WARM: u8 = 1;
const COLD: u8 = 2;

/// A frog lays sideways from dry ground. Neither a diagonal nor a
/// downward view into the water is enough. Never load a neighboring pen.
pub(super) fn spawn_site(w: &World, at: Point) -> Option<Cell> {
    let [x, y, z] = cell(at);
    if w.loaded_block([x, y, z])?.water_material().is_water() {
        return None;
    }
    [[1, 0], [-1, 0], [0, 1], [0, -1]]
        .into_iter()
        .find_map(|[dx, dz]| {
            let water = w.loaded_block([x + dx, y - 1, z + dz])?;
            let p = [x + dx, y, z + dz];
            (water.water_material().is_water_source()
                && !water.is_solid()
                && w.loaded_block(p) == Some(Block::Air))
            .then_some(p)
        })
}

impl Brain {
    pub(super) fn frog_nest(&self, w: &mut World, s: &Senses) -> Plan {
        let me = s.me;
        if spawn_site(w, me.at).is_some()
            && me.loaded_footprint(w, me.at)
            && terrain::floor_here(w, me) == Some(me.at[1])
        {
            return Plan::wait(Goal::Rest, me.at).until(s.now + 1);
        }
        if self.plan.until > s.now
            && (self.plan.goal == Goal::Roam
                || self.plan.goal == Goal::Shelter
                    && spawn_site(w, self.plan.destination).is_some())
        {
            return self.plan;
        }
        // Search from the animal outward. Select a reachable standing cell,
        // not the water itself. Shared navigation routes around obstacles.
        let [x, y, z] = cell(me.at);
        for r in 0_i32..=8 {
            for dx in -r..=r {
                for dz in -r..=r {
                    if dx.abs().max(dz.abs()) != r {
                        continue;
                    }
                    for h in [y, y + 1, y - 1, y + 2] {
                        let bank = [(x + dx) as f32 + 0.5, h as f32, (z + dz) as f32 + 0.5];
                        if w.loaded_block([x + dx, h - 1, z + dz])
                            .is_some_and(Block::is_solid)
                            && spawn_site(w, bank).is_some()
                            && me.loaded_footprint(w, bank)
                            && terrain::fits(w, me, bank)
                            && terrain::floor_here(w, Mob { at: bank, ..me }) == Some(bank[1])
                        {
                            return Plan::go(Goal::Shelter, bank, 0.095).until(s.now + 120);
                        }
                    }
                }
            }
        }
        self.roam(w, s, 0.055, 12.).until(s.now + 20)
    }
}

pub(super) fn variant(w: &World, at: Point) -> u8 {
    let [x, y, z] = cell(at);
    spawn::regional_coat(Frog, w.habitat(x, y, z), 0)
}

pub(super) fn prey(m: &Mob) -> bool {
    m.young && m.cube_size() == Some(1)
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
        if self.entities[index].cube_size() != Some(1) {
            return;
        }
        let item = match self.entities[index].body {
            Body::Young(Slime) => 341,
            Body::Young(MagmaCube) => match e.form.coat() {
                WARM => 4225,
                COLD => 4228,
                _ => 4224,
            },
            _ => return,
        };
        // Only a fatal blow yields a meal. Use the same armor, strength
        // and resistance rules as every other creature attack.
        let Some(source) = Mob::snapshot(e, &self.environment, false, self.time) else {
            return;
        };
        self.creature_strike(w, prey, source);
        let Some(index) = self
            .entities
            .iter()
            .position(|e| e.id == prey && e.health == 0)
        else {
            return;
        };
        let cube = self.entities.remove(index);
        self.finish_loss(w, cube, 0, Some(Stack::one(item)));
    }
}

#[test]
fn frogspawn_only_uses_an_open_cardinal_source_in_loaded_terrain() {
    let mut w = World::new(3905553);
    let at = [15.5, 112., 0.5];
    for x in 13..=15 {
        for z in 0..3 {
            w.set(x, 111, z, Block::Dirt);
            w.set(x, 112, z, Block::Air);
        }
    }
    for (x, y, z, block, ok) in [
        (14, 111, 0, Block::Water, true),
        (14, 111, 0, Block::Seagrass, true),
        (14, 111, 0, Block::FlowingWater, false),
        (14, 111, 0, Block::Lava, false),
        (14, 111, 1, Block::Water, false),
        (13, 111, 0, Block::Water, false),
        (14, 110, 0, Block::Water, false),
        (14, 112, 0, Block::Water, false),
    ] {
        w.set(x, y, z, block);
        assert_eq!(spawn_site(&w, at).is_some(), ok, "{block:?} at {x}/{y}/{z}");
        w.set(x, y, z, if y == 112 { Block::Air } else { Block::Dirt });
    }
    w.set(14, 111, 0, Block::Water);
    w.set(14, 112, 0, Block::Stone);
    assert!(spawn_site(&w, at).is_none());
    w.set(14, 112, 0, Block::Air);
    w.set(15, 112, 0, Block::Water);
    assert!(spawn_site(&w, at).is_none());
    assert!(w.loaded_block([16, 112, 0]).is_none());
}
