//! Bee food is variant-sensitive. The same plant may be eaten as an
//! item while only its dry form offers nectar in the world.
use super::*;
use rustcraft_voxel::ChunkPos;
use std::collections::BTreeMap;

const RANGE: i32 = 22;

pub(in crate::life) fn food(item: Stack) -> bool {
    matches!(
        (item.id, item.meta),
        (6, 6) | (18, 7) | (250, 0..=3 | 5..=12)
            | (37 | 38 | 192 | 194 | 196, 0)
            | (4187 | 4190..=4192 | 4194 | 4196 | 4199 | 4301 | 4306, 0)
            | (4369 | 4370, 0) // Harvested pitcher plant and torchflower.
    ) && item.valid()
}

fn in_reach(point: Point, p: Cell) -> bool {
    dist(point, center(p)) <= (RANGE * RANGE) as f32
}

fn approach(p: Cell, b: Block) -> Point {
    // Broad leaves are solid. Land above them and below a hanging bloom.
    let dy = match b {
        Block::SporeBlossom => -0.79,
        _ if b.is_solid() => 1.1,
        _ => 0.54,
    };
    [p[0] as f32 + 0.5, p[1] as f32 + dy, p[2] as f32 + 0.5]
}

fn flower(w: &World, at: Point, avoid: Option<Cell>) -> Option<Cell> {
    let [x, _, z] = cell(at);
    let first = ChunkPos::at(x - RANGE, z - RANGE);
    let last = ChunkPos::at(x + RANGE, z + RANGE);
    let mut best = None;
    for x in first.x..=last.x {
        for z in first.z..=last.z {
            let chunk = ChunkPos { x, z };
            let Some(column) = w.loaded(chunk) else {
                continue;
            };
            for p in column.flowers(chunk) {
                if Some(p) == avoid || !in_reach(at, p) {
                    continue;
                }
                let d = dist(at, center(p));
                if best.is_some_and(|v| v <= (d, p)) {
                    continue;
                }
                let Some(b) = w.loaded_block(p).filter(|b| b.bee_plant()) else {
                    continue;
                };
                let head = cell(approach(p, b));
                if w.loaded_block(head)
                    .is_some_and(|c| !c.is_solid() && !c.is_fluid())
                {
                    best = Some((d, p));
                }
            }
        }
    }
    best.map(|(_, p)| p)
}

impl Forager {
    pub(super) fn forage(&mut self, w: &mut World, s: &Senses) -> Option<Plan> {
        let me = s.me;
        if let Some(p) = self.flower
            && (!in_reach(me.at, p) || !at(w, p).bee_plant())
        {
            self.flower = None;
            self.hover = 0;
        }
        if self.flower.is_none() && self.retry == 0 {
            self.flower = flower(w, me.at, self.avoid.take());
            self.retry = 20;
        }
        let p = self.flower?;
        let target = approach(p, at(w, p));
        if dist(me.at, target) > 0.85 * 0.85
            || !clear_line(w, above(me.at, me.eye_height()), above(target, 0.15))
        {
            self.hover = 0;
            return Some(Plan::go(Goal::Forage, target, 0.12));
        }
        self.hover += 1;
        if self.hover > 400 {
            self.nectar = true;
            self.pollinated = 0;
            self.hover = 0;
        }
        let angle = (self.hover as f32) * 0.11 + (me.id & 31) as f32;
        let (a, b) = angle.sin_cos();
        let circle = [
            target[0] + a * 0.31,
            target[1] + 0.07 * (angle * 1.7).sin(),
            target[2] + b * 0.31,
        ];
        Some(Plan::go(Goal::Gather, circle, 0.07).within(0.02))
    }

    pub(super) fn select_home(&mut self, homes: &BTreeMap<Cell, apiary::Home>, p: Point) {
        if let Some(home) = self.home {
            if homes
                .get(&home)
                .is_some_and(|h| h.residents.len() < apiary::CAPACITY)
                && dist(p, center(home)) < 48. * 48.
            {
                return;
            }
            self.home = None;
        }
        if self.search != 0 {
            return;
        }
        self.search = 20;
        let x = cell(p)[0];
        self.home = homes
            .range([x - RANGE, i32::MIN, i32::MIN]..=[x + RANGE, i32::MAX, i32::MAX])
            .filter(|&(&q, h)| h.residents.len() < apiary::CAPACITY && in_reach(p, q))
            .map(|(&q, _)| q)
            .min_by(|&a, &b| dist(p, center(a)).total_cmp(&dist(p, center(b))));
    }

    pub(super) fn fertilize(
        &mut self,
        w: &mut World,
        env: &mut crate::environment::Environment,
        s: &Senses,
    ) {
        if !self.nectar || self.pollinated >= 10 || !s.draw(w).is_multiple_of(20) {
            return;
        }
        let Some(p) = self.home else {
            return;
        };
        if !at(w, p).bee_home() {
            self.home = None;
            return;
        }
        let [x, y, z] = cell(s.me.at);
        for offset in 1..=2 {
            let q = [x, y - offset, z];
            if env.pollinate(w, s.now, q) {
                self.pollinated += 1;
                break;
            }
            if at(w, q).is_solid() {
                break;
            }
        }
    }
}
