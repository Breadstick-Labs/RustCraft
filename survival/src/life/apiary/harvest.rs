//! Breaks and harvesting commit the voxel edit before releasing items.
use super::*;

pub(in crate::life) fn smoked(w: &mut World, [x, y, z]: Cell) -> bool {
    for depth in 1..=5 {
        let b = w.get(x, y - depth, z);
        if b.campfire_lit() {
            return true;
        }
        // A four-pixel smoke column can pass an open gate or a side panel.
        // At its first collision only a lit source touching that cover counts.
        let shape = rustcraft_voxel::shape::resolve(b, [x, y - depth, z], true, |q| at(w, q));
        if shape
            .parts()
            .iter()
            .any(|part| [0, 2].iter().all(|&i| part.min[i] < 10 && part.max[i] > 6))
        {
            return w.get(x, y - depth - 1, z).campfire_lit();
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
        actor: &mut Explorer,
        silk: bool,
    ) -> bool {
        let creative = actor.mode == crate::progress::Mode::Creative;
        let Some(level) = block.honey() else {
            return false;
        };
        if at(w, p) != block {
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
        if silk && home.id == 236 && home.residents.len() == 3 {
            actor.achieve(crate::progress::Goal::SilkNest);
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
    /// residents. Only an occupied home sends out an alarm.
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
            && self.bee_count(p) > 0
            && !smoked(w, p)
        {
            let residents = std::mem::take(&mut self.apiary.homes.get_mut(&p).unwrap().residents);
            // An emergency release leaves the nest intact. Spawning inside
            // that solid block would trap the defenders even at a clear exit.
            let face = block.hive_face().unwrap();
            let front = std::array::from_fn(|i| p[i] + face[i]);
            let outlet = match w.loaded_block(front) {
                Some(b) if !b.is_solid() && !b.is_fluid() => front,
                _ => p,
            };
            for r in residents {
                self.release_bee(r.exit_feet(outlet), r, None);
            }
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
fn campfire_smoke_reaches_only_the_first_obstruction_and_its_support() {
    let mut w = World::new(591);
    for b in [Block::Campfire, Block::SoulCampfire] {
        w.set(1, 114, 1, b);
        let home = [1, 119, 1];
        for cover in [Block::Air, Block::WhiteCarpet, Block::CopperGrate] {
            w.set(1, 115, 1, cover);
            assert!(smoked(&mut w, home));
        }
        w.set(1, 115, 1, Block::Air);
        assert!(!smoked(&mut w, [1, 120, 1]));
        w.set(1, 115, 1, Block::Stone);
        assert!(smoked(&mut w, home));
        // The fifth cell can itself be the cover, though open air at
        // that depth cannot reveal a campfire six cells away.
        assert!(smoked(&mut w, [1, 120, 1]));
        w.set(1, 116, 1, Block::Stone);
        assert!(!smoked(&mut w, home));
        w.set(1, 115, 1, Block::Air);
        assert!(!smoked(&mut w, home));
        w.set(1, 116, 1, Block::Air);
        w.set(1, 114, 1, b.with_campfire_lit(false));
        assert!(!smoked(&mut w, home));
        w.set(1, 115, 1, Block::WhiteCarpet);
        assert!(!smoked(&mut w, home));
    }
}
