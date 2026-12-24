use super::*;

impl Brain {
    pub(in crate::life::wildlife) fn school(&self, w: &mut World, s: &Senses) -> Plan {
        let me = s.me;
        if me.kind != Creature::Pufferfish {
            // Choose the oldest nearby member as leader. A small separation
            // radius prevents a following group converging to a single point.
            let limit = if me.kind == Creature::Cod { 9 } else { 7 };
            // Partition a crowded pool into schools, rather than leaving
            // every fish after the first full group leaderless. Recompute
            // from living, submerged neighbors so capture promotes a successor.
            let mut older: Vec<_> = s
                .neighbors()
                .filter(|other| {
                    other.kind == me.kind
                        && other.id < me.id
                        && dist(other.at, me.at) < 64.
                        && terrain::water(at(w, cell(other.at)))
                })
                .collect();
            let rank = older.len() % limit;
            if rank > 0 {
                let start = older.len() - rank;
                let leader = older.select_nth_unstable_by_key(start, |m| m.id).1;
                let angle = rank as f32 * 2.4;
                let r = 0.7 + 0.32 * (rank as f32).sqrt();
                let dest = [
                    leader.at[0] + r * angle.sin(),
                    leader.at[1] + 0.16 * (angle + s.now as f32 * 0.04).sin(),
                    leader.at[2] + r * angle.cos(),
                ];
                if terrain::breathable_water(at(w, cell(dest))) && terrain::fits(w, me, dest) {
                    return Plan::go(Goal::Swim, dest, 0.09).until(s.now + 8);
                }
            }
        }
        self.squid(w, s)
    }
}

impl Swimmer {
    // A seated fish keeps its air supply and damage timer, but cannot flop.
    pub(in crate::life::wildlife) fn breathe(&mut self, fluid: Block, e: &mut Entity) -> bool {
        if terrain::breathable_water(fluid) || fluid.is_waterlogged() {
            self.dry = 0;
            return false;
        }
        self.dry += 1;
        if self.dry >= 220 {
            self.dry = 200;
        }
        if self.dry == 200 {
            e.health = e.health.saturating_sub(2);
        }
        true
    }

    // Return true if helpless on dry land. A flop can take a fish back
    // into a stream, but never raises it through a solid block.
    pub(in crate::life::wildlife) fn update(
        &mut self,
        w: &mut World,
        e: &mut Entity,
        s: &Senses,
        actions: &mut Vec<Action>,
    ) -> bool {
        if s.me.kind == Creature::Pufferfish {
            self.inflate(w, e, s, actions);
        }
        let fluid = at(w, cell(e.at));
        if !self.breathe(fluid, e) || fluid.is_bubble_column() {
            return false;
        }
        let floor = terrain::floor_here(w, s.me);
        if self.dry % 10 == 1 && floor.is_some() {
            let angle = (s.draw(w) & 255) as f32 * 0.025;
            let jump = [
                e.at[0] + angle.cos() * 0.24,
                e.at[1] + 0.36,
                e.at[2] + angle.sin() * 0.24,
            ];
            if terrain::fits(w, s.me, above(e.at, 0.36)) && terrain::fits(w, s.me, jump) {
                e.at = jump;
                return true;
            }
        }
        e.at[1] = floor.unwrap_or(e.at[1] - 0.18);
        if e.at[1] < w.min_y() as f32 - 64. {
            e.health = 0;
        }
        true
    }

    pub(in crate::life::wildlife) fn wild(self) -> bool {
        !self.released
    }
}
