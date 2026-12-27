//! The newly placed head is always the anchor. Check all required cells
//! before changing terrain, with a virtual head for dispenser attempts.
use super::*;
use Creature::{CopperGolem, IronGolem, SnowGolem};

struct Pattern {
    kind: Creature,
    base: Cell,
    middle: Option<Cell>,
    arms: Option<[Cell; 2]>,
}

// Translated signed coordinates are checked before querying a neighboring
// column. A missing corner at the world ceiling cannot count as empty air.
fn shift(w: &World, mut p: Cell, axis: usize, n: i32) -> Option<Cell> {
    p[axis] = p[axis].checked_add(n)?;
    (w.min_y()..w.max_y()).contains(&p[1]).then_some(p)
}

fn iron_arms(
    w: &mut World,
    head: Cell,
    middle: Cell,
    foot: Cell,
    axis: usize,
) -> Option<[Cell; 2]> {
    let mut arms = [middle; 2];
    for (arm, n) in arms.iter_mut().zip([-1, 1]) {
        *arm = shift(w, middle, axis, n)?;
        let high = shift(w, head, axis, n)?;
        let low = shift(w, foot, axis, n)?;
        if at(w, *arm) != Block::IronBlock || at(w, high) != Block::Air || at(w, low) != Block::Air
        {
            return None;
        }
    }
    Some(arms)
}

fn shape(w: &mut World, p: Cell) -> Option<Pattern> {
    let mut iron = None;
    let mut copper = None;
    for along in [1, 2, 0] {
        for sign in [-1, 1] {
            let Some(middle) = shift(w, p, along, sign) else {
                continue;
            };
            let block = at(w, middle);
            if block.launch_id() == 219 {
                copper.get_or_insert(Pattern {
                    kind: CopperGolem,
                    base: middle,
                    middle: None,
                    arms: None,
                });
                continue;
            }
            if !matches!(block, Block::Snow | Block::IronBlock) {
                continue;
            }
            let Some(base) = shift(w, middle, along, sign) else {
                continue;
            };
            if at(w, base) != block {
                continue;
            }
            if block == Block::Snow {
                return Some(Pattern {
                    kind: SnowGolem,
                    base,
                    middle: Some(middle),
                    arms: None,
                });
            }
            if iron.is_none()
                && let Some(arms) = (0..3)
                    .filter(|&a| a != along)
                    .find_map(|a| iron_arms(w, p, middle, base, a))
            {
                iron = Some(Pattern {
                    kind: IronGolem,
                    base,
                    middle: Some(middle),
                    arms: Some(arms),
                });
            }
        }
    }
    iron.or(copper)
}

impl Life {
    // Mixing finishes preserves the neighboring inventory. Only the new pair
    // shares the lighter patina. A complete seal requires wax on both halves.
    fn pair_cast_chest(&mut self, w: &mut World, p: Cell, chest: Block) {
        let turn = chest.chest_turn();
        for side in [1, 2] {
            let ([dx, _, dz], _) = chest.chest_pose(turn, side).chest_partner([0; 3]).unwrap();
            let Some(q) = shift(w, p, 0, dx).and_then(|q| shift(w, q, 2, dz)) else {
                continue;
            };
            let other = at(w, q);
            if other.launch_id() != 241 || other.chest_side() != 0 || other.chest_turn() != turn {
                continue;
            }
            let mut finish = chest.patina().unwrap();
            let neighbor = other.patina().unwrap();
            finish.stage = finish.stage.min(neighbor.stage);
            finish.waxed &= neighbor.waxed;
            let joined = chest.with_patina(finish).unwrap();
            if self.change(w, q, joined.chest_pose(turn, 3 - side))
                && !self.change(w, p, joined.chest_pose(turn, side))
            {
                self.change(w, q, other);
            }
            break;
        }
    }

    pub(in crate::life) fn construct_golem(
        &mut self,
        w: &mut World,
        p: Cell,
        dispenser: bool,
    ) -> bool {
        self.construct_facing(w, p, dispenser, 0)
    }

    pub(in crate::life) fn construct_facing(
        &mut self,
        w: &mut World,
        p: Cell,
        dispenser: bool,
        placement_turn: u8,
    ) -> bool {
        if !(w.min_y()..w.max_y()).contains(&p[1]) {
            return false;
        }
        let head = at(w, p);
        if dispenser && head != Block::Air || !dispenser && !matches!(head.launch_id(), 91 | 4256) {
            return false;
        }
        let Some(Pattern {
            kind,
            base,
            middle,
            arms,
        }) = shape(w, p)
        else {
            return false;
        };
        let mut form = Form::Natural;
        let mut origin = base;
        let replacement = if kind == CopperGolem {
            let Some(finish) = at(w, base).patina() else {
                return false;
            };
            // Only the chest inherits the seal. The new golem starts weathering.
            form = Form::Copper {
                stage: finish.stage,
                carrying: false,
            };
            origin = p;
            let Some(chest) = Block::CopperChest.with_patina(finish) else {
                return false;
            };
            chest.chest_pose(head.plant_turn().unwrap_or(placement_turn), 0)
        } else {
            // Only iron golems built from blocks are immune to player provocation.
            if kind == IronGolem {
                form = Form::Constructed;
            }
            Block::Air
        };
        if !self.change(w, base, replacement) {
            return false;
        }
        for q in middle.into_iter().chain(arms.into_iter().flatten()) {
            self.change(w, q, Block::Air);
        }
        if !dispenser {
            self.change(w, p, Block::Air);
        }
        if kind == CopperGolem {
            self.pair_cast_chest(w, base, replacement);
        }
        let mut feet = center(origin);
        feet[1] = origin[1] as f32 + 0.05;
        self.spawn_creature(feet, kind);
        self.entities.last_mut().unwrap().form = form;
        true
    }
}

#[test]
fn shape_offsets_do_not_wrap_into_a_distant_column() {
    let w = World::new(42);
    for axis in [0, 2] {
        for (edge, step) in [(i32::MIN, -1), (i32::MAX, 1)] {
            let mut p = [0; 3];
            p[axis] = edge;
            assert_eq!(shift(&w, p, axis, step), None);
        }
    }
}

// Leave a layer under each distinct foot corner, even on hot ground.
// The melt timer belongs to the golem and does not govern placement.
impl Life {
    pub(in crate::life::wildlife) fn trail_snow(&mut self, w: &mut World, [x, y, z]: Point) {
        if !self.rules.mob_griefing {
            return;
        }
        let [x0, y, z0] = cell([x - 0.25, y, z - 0.25]);
        if !w.contains_y(y) {
            return;
        }
        let [x1, _, z1] = cell([x + 0.25, y as f32, z + 0.25]);
        let Some(below) = y.checked_sub(1) else {
            return;
        };
        for x in x0..=x1 {
            for z in z0..=z1 {
                let p = [x, y, z];
                if w.loaded_block(p) != Some(Block::Air) {
                    continue;
                }
                let Some(base) = w.loaded_block([x, below, z]) else {
                    continue;
                };
                if !crate::placement::rejects_snow_layer(base)
                    && base != Block::Ice
                    && (matches!(base, Block::SoulSand | Block::HoneyBlock | Block::Mud)
                        || rustcraft_voxel::shape::full_face(base, [0, -1, 0]))
                {
                    self.change(w, p, Block::SnowLayer);
                }
            }
        }
    }
}
