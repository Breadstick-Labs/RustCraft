//! Support, harvest and age follow actual neighbors, including across column borders.
use super::*;
use Block::*;
use rustcraft_voxel::{Tilt, shape};

fn surface(b: Block) -> bool {
    matches!(
        b,
        Dirt | Grass | CoarseDirt | RootedDirt | Podzol | Farmland | Mud | MossBlock
    ) || b.root_axis().is_some()
}

fn room(w: &mut World, p: Cell) -> bool {
    w.contains_y(p[1]) && matches!(get(w, p), Air | Water)
}

pub(super) fn supported(w: &mut World, p: Cell, b: Block) -> bool {
    match b.launch_id() {
        188 => get(w, add(p, DOWN)) != Air,
        189 if b.moss_fringe_mask() != 0 => get(w, add(p, DOWN)) == PaleMossCarpet,
        189 => get(w, add(p, DOWN)) != Air,
        190 | 195 | 196 | 199 => {
            let top = get(w, add(p, UP));
            match b.launch_id() {
                190 | 199 if top.launch_id() == b.launch_id() => true,
                196 if top.is_leaves() => false,
                _ => shape::full_face(top, UP),
            }
        }
        191 | 192 => {
            let soil = get(w, add(p, DOWN));
            surface(soil) || matches!(soil, Clay | Mycelium | PaleMossBlock)
        }
        197 => {
            let soil = get(w, add(p, DOWN));
            surface(soil) || matches!(soil, Mycelium | PaleMossBlock)
        }
        198 => shape::full_face(get(w, add(p, DOWN)), DOWN),
        200 => {
            let soil = get(w, add(p, DOWN));
            if b.small_upper() {
                return soil.launch_id() == 200
                    && !soil.small_upper()
                    && soil.plant_turn() == b.plant_turn();
            }
            matches!(soil, Clay | MossBlock)
                || b.is_waterlogged() && (surface(soil) || matches!(soil, Mycelium | PaleMossBlock))
        }
        201 => {
            let soil = get(w, add(p, DOWN));
            if soil.tilt().is_some() && b.tilt() != Some(Tilt::Stem) {
                return true;
            }
            let base =
                surface(soil) || matches!(soil, Clay | Mycelium) || soil.tilt() == Some(Tilt::Stem);
            base && (b.tilt() != Some(Tilt::Stem) || get(w, add(p, UP)).launch_id() == 201)
        }
        _ => true,
    }
}

impl Environment {
    /// A fringe can only continue where walls support both carpet cells.
    pub(crate) fn moss_climbing_sides(w: &mut World, base: Cell) -> u8 {
        let lower = shape::moss_supports(base, |q| get(w, q));
        if lower == 0 {
            return 0;
        }
        lower & shape::moss_supports(add(base, UP), |q| get(w, q))
    }

    /// Each eligible wall rolls independently on placement. Feeding the
    /// carpet fills the missing sides, including on a partial upper fringe.
    pub(crate) fn grow_moss_fringe(
        &mut self,
        w: &mut World,
        t: u64,
        p: Cell,
        fertilized: bool,
    ) -> bool {
        let top = add(p, UP);
        if !w.contains_y(top[1]) || get(w, p) != PaleMossCarpet {
            return false;
        }
        let old = get(w, top);
        if old.moss_fringe_mask() == 0
            && (old.is_fluid() || old.is_waterlogged() || !crate::placement::replaceable(old))
        {
            return false;
        }
        let mut mask = Self::moss_climbing_sides(w, p);
        if !fertilized {
            mask &= roll(w.seed(), t, p) as u8;
        }
        Block::moss_fringe(mask).is_some_and(|next| next != old && self.set(w, t, top, next))
    }

    pub(in crate::environment) fn repair_garden(
        &mut self,
        w: &mut World,
        t: u64,
        p: Cell,
        b: Block,
    ) {
        let below = add(p, DOWN);
        match b.launch_id() {
            189 => {
                // Losing a lower wall only wakes the bottom cell. Check both
                // halves here so a diagonal upper strip cannot float.
                let base = if b == PaleMossCarpet { p } else { below };
                let top = add(base, UP);
                let current = get(w, top);
                let mask = current.moss_fringe_mask();
                if mask != 0 {
                    let remaining = mask & Self::moss_climbing_sides(w, base);
                    if remaining != mask {
                        self.set(w, t, top, Block::moss_fringe(remaining).unwrap_or(Air));
                    }
                }
            }
            199 => {
                let tip = get(w, below).launch_id() != 199;
                if tip != b.cave_age().is_some() {
                    let age = tip.then(|| (roll(w.seed(), t, p) % 25) as u8);
                    self.set(w, t, p, Block::cave_vine(age, b.berries()));
                }
            }
            190 => {
                let state = if get(w, below).launch_id() == 190 {
                    PaleHangingMossPlant
                } else {
                    PaleHangingMoss
                };
                if state != b {
                    self.set(w, t, p, state);
                }
            }
            200 if !b.small_upper() => {
                let top = get(w, add(p, UP));
                if !top.small_upper() || top.plant_turn() != b.plant_turn() {
                    self.uproot(w, t, p, b);
                }
            }
            201 if b.tilt() != Some(Tilt::Stem)
                && get(w, add(p, UP)).tilt().is_some_and(|t| t != Tilt::Stem) =>
            {
                self.set(
                    w,
                    t,
                    p,
                    Block::big_leaf(b.plant_turn().unwrap(), Tilt::Stem, b.is_waterlogged()),
                );
            }
            _ => {}
        }
    }

    pub(super) fn grow_cave_tip(&mut self, w: &mut World, t: u64, p: Cell, b: Block, bits: u64) {
        let below = add(p, DOWN);
        if let Some(age @ 0..=24) = b.cave_age()
            && bits.is_multiple_of(10)
            && below[1] >= w.min_y()
            && get(w, below) == Air
        {
            self.set(w, t, p, Block::cave_vine(None, b.berries()));
            self.set(
                w,
                t,
                below,
                Block::cave_vine(Some(age + 1), mix(bits) % 100 < 11),
            );
        }
    }

    fn grow_dripleaf(&mut self, w: &mut World, t: u64, mut p: Cell, b: Block) -> bool {
        let small = b.launch_id() == 200;
        let turn = b.plant_turn().unwrap();
        if small {
            if b.small_upper() {
                p = add(p, DOWN);
            }
            if !get(w, add(p, UP)).small_upper() {
                return false;
            }
        } else {
            while get(w, p).tilt() == Some(Tilt::Stem) {
                p = add(p, UP);
            }
            if get(w, p).tilt().is_none() || !room(w, add(p, UP)) {
                return false;
            }
        }
        let first = add(p, UP);
        let mut top = first;
        if small {
            for _ in 0..roll(w.seed(), t, p) % 4 {
                let next = add(top, UP);
                if !room(w, next) {
                    break;
                }
                top = next;
            }
        }
        while p[1] <= top[1] {
            let wet = get(w, p).water_material() == Water;
            let tilt = if p == top { Tilt::Flat } else { Tilt::Stem };
            self.set(w, t, p, Block::big_leaf(turn, tilt, wet));
            p = add(p, UP);
        }
        true
    }

    pub(in crate::environment) fn feed_garden(
        &mut self,
        w: &mut World,
        t: u64,
        p: Cell,
        b: Block,
    ) -> bool {
        let below = add(p, DOWN);
        match b.launch_id() {
            182 => {
                below[1] >= w.min_y() && get(w, below) == Air && self.set(w, t, below, HangingRoots)
            }
            189 => b == PaleMossCarpet && self.grow_moss_fringe(w, t, p, true),
            190 => {
                let mut q = below;
                while get(w, q).launch_id() == 190 {
                    q = add(q, DOWN);
                }
                q[1] >= w.min_y() && get(w, q) == Air && self.set(w, t, q, PaleHangingMoss)
            }
            197 => {
                let mut sides = SIDES;
                sides.rotate_left(roll(w.seed(), t, p) as usize % SIDES.len());
                sides.into_iter().any(|d| {
                    let q = add(p, d);
                    get(w, q) == Air && supported(w, q, Bush) && self.set(w, t, q, Bush)
                })
            }
            199 => !b.berries() && self.set(w, t, p, Block::cave_vine(b.cave_age(), true)),
            200 | 201 => self.grow_dripleaf(w, t, p, b),
            _ => false,
        }
    }
}
