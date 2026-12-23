//! Breaks and harvesting commit the voxel edit before releasing items.
use super::*;

fn smoked(w: &mut World, [x, y, z]: Cell) -> bool {
    for depth in 1..=5 {
        let b = w.get(x, y - depth, z);
        if b.campfire_lit() || depth == 1 && b.is_fire() {
            return true;
        }
        if !matches!(b.launch_id(), 0 | 171 | 227) {
            break;
        }
    }
    false
}

impl Life {
    pub(in crate::life) fn remove_home(
        &mut self,
        w: &mut World,
        p: Cell,
        block: Block,
        actor: &Explorer,
        silk: bool,
    ) -> bool {
        let creative = actor.mode == crate::progress::Mode::Creative;
        let Some(level) = block.honey() else {
            return false;
        };
        if !actor.item_set.supports_apiary() || at(w, p) != block {
            return false;
        }
        self.register_home(w, p, block);
        let occupied = self.bee_count(p) > 0;
        let preserve = if creative { occupied } else { silk };
        if occupied && preserve && self.apiary.issued == MAX_ISSUED {
            return false;
        }
        // Mining takes custody. Mark this colony empty for the generic
        // removal path so a first-time visit cannot recreate it from seed.
        let home = self
            .apiary
            .homes
            .insert(p, Home::empty(block.launch_id()))
            .unwrap();
        if !self.change(w, p, Block::Air) {
            self.apiary.homes.insert(p, home);
            return false;
        }
        if preserve {
            let item = self.apiary.seal(Dimension::of(w), home, level);
            self.drop_stack(center(p), item);
        } else if !creative {
            if home.id == 237 {
                self.drop_stack(center(p), Stack::one(237));
            }
            self.evacuate(p, home.residents);
            self.bee_alarm(center(p), actor.owner);
        }
        true
    }

    /// None identifies a dispenser or a Creative use. Neither provokes
    /// residents. Ordinary fire must be immediately under this particular home.
    pub(in crate::life) fn take_honey(
        &mut self,
        w: &mut World,
        p: Cell,
        harvester: Option<u64>,
    ) -> Option<Block> {
        let block = at(w, p);
        if block.honey() != Some(5) {
            return None;
        }
        self.register_home(w, p, block);
        if !self.change(w, p, block.with_honey(0).unwrap()) {
            return None;
        }
        if let Some(owner) = harvester
            && !smoked(w, p)
        {
            let residents = std::mem::take(&mut self.apiary.homes.get_mut(&p).unwrap().residents);
            self.evacuate(p, residents);
            self.bee_alarm(center(p), owner);
        }
        Some(block)
    }

    pub(in crate::life) fn shear_home(
        &mut self,
        w: &mut World,
        p: Cell,
        harvester: Option<u64>,
    ) -> bool {
        let Some(block) = self.take_honey(w, p, harvester) else {
            return false;
        };
        self.machines
            .apiary(self.time, p, rustcraft_voxel::machines::ApiarySound::Shear);
        let front = block.hive_face().unwrap();
        let outlet = std::array::from_fn(|axis| p[axis] + front[axis]);
        let drop = if at(w, outlet).is_solid() {
            [p[0], p[1] + 1, p[2]]
        } else {
            outlet
        };
        self.drop_stack(
            center(drop),
            Stack {
                count: 3,
                ..Stack::one(603)
            },
        );
        true
    }
}

#[test]
fn campfire_smoke_requires_lit_source_in_five_cells_without_solid_cover() {
    let mut w = World::new(591);
    for b in [Block::Campfire, Block::SoulCampfire] {
        w.set(1, 114, 1, b);
        let home = [1, 119, 1];
        for cover in [Block::Air, Block::WhiteCarpet, Block::CopperGrate] {
            w.set(1, 115, 1, cover);
            assert!(smoked(&mut w, home));
        }
        assert!(!smoked(&mut w, [1, 120, 1]));
        w.set(1, 115, 1, Block::Stone);
        assert!(!smoked(&mut w, home));
        w.set(1, 115, 1, Block::Air);
        w.set(1, 114, 1, b.with_campfire_lit(false));
        assert!(!smoked(&mut w, home));
    }
}
