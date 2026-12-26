//! Conservative bounds over consecutive runs of the start-of-tick population.
//! Keep the original order even for filters that read terrain during sight tests.
use super::*;

const RUN: usize = 16;

pub(super) struct Group {
    low: Point,
    high: Point,
    kinds: u64,
}

// A collision can only cause an extra scan. Always check the actual species.
fn bit(kind: Creature) -> u64 {
    1_u64.wrapping_shl(kind as u32)
}

pub(super) fn groups(mobs: &[(usize, Mob)]) -> Vec<Group> {
    if mobs.len() <= 4 * RUN {
        return Vec::new();
    }
    mobs.chunks(RUN)
        .map(|run| {
            let mut low = run[0].1.at;
            let mut high = low;
            let mut kinds = 0;
            for (_, m) in run {
                kinds |= bit(m.kind);
                for axis in 0..3 {
                    low[axis] = low[axis].min(m.at[axis]);
                    high[axis] = high[axis].max(m.at[axis]);
                }
            }
            Group { low, high, kinds }
        })
        .collect()
}

impl Group {
    fn outside(&self, at: Point, limit: f32) -> bool {
        // Distance to the nearest point in the box. Use the same squared
        // metric as individual candidates. Equal distances may win by ID.
        let nearest = std::array::from_fn(|i| at[i].max(self.low[i]).min(self.high[i]));
        dist(at, nearest) > limit
    }
}

impl Senses<'_> {
    pub(super) fn closest_matching(
        &self,
        range: f32,
        kind: Option<Creature>,
        mut filter: impl FnMut(&Mob) -> bool,
    ) -> Option<Mob> {
        let mut best = None;
        let mut limit = range * range;
        let mask = kind.map_or(u64::MAX, bit);
        for (i, run) in self.others.chunks(RUN).enumerate() {
            if let Some(group) = self.groups.get(i)
                && (group.kinds & mask == 0 || group.outside(self.me.at, limit))
            {
                continue;
            }
            for &(_, candidate) in run {
                if candidate.id == self.me.id || kind.is_some_and(|k| candidate.kind != k) {
                    continue;
                }
                let d = dist(self.me.at, candidate.at);
                // Concealment shortens a fresh hostile search. Direct
                // retaliation and remembered targets use their own checks.
                if candidate.veiled && self.me.kind.monster() && d > (range * 0.07).max(2.).powi(2)
                {
                    continue;
                }
                if (d < limit || (d == limit && best.is_some_and(|m: Mob| candidate.id < m.id)))
                    && filter(&candidate)
                {
                    limit = d;
                    best = Some(candidate);
                }
            }
        }
        best
    }
}

#[test]
fn bounds_preserve_sight_order_range_and_ties() {
    let me = Mob::unowned(Creature::Zombie, [0.; 3], false);
    let mut mobs: Vec<_> = (0..RUN * 9 + 1)
        .map(|i| {
            let mut m = Mob::unowned(Creature::Villager, [60., -8., 0.], false);
            m.id = 200 - i as u64;
            (i, m)
        })
        .collect();
    for (i, x) in [(0, 14.), (1, -8.), (RUN, 3.), (RUN * 4, 1.), (RUN * 9, -3.)] {
        mobs[i].1.at = [x, 0., 0.];
    }
    let mut senses = Senses {
        trusted: None,
        me,
        others: &mobs,
        groups: &[],
        lead: None,
        moved_pets: &[],
        players: &[],
        now: 0,
        night: false,
        sunny: false,
        sitting: false,
        ridden: false,
        jockey_chicken: false,
        seats: &crate::life::wildlife::NO_SEATS,
        work: None,
        mate: None,
    };
    let indexed = groups(&mobs);
    assert!(!indexed.is_empty());
    for index in [&[][..], indexed.as_slice()] {
        senses.groups = index;
        let mut visited = vec![];
        let best = senses
            .closest_matching(14., Some(Creature::Villager), |m| {
                visited.push(m.id);
                m.at[0] != 1.
            })
            .unwrap();
        assert_eq!(visited, [199, 184, 136, 56]);
        assert_eq!(best.id, 56);
        assert!(
            senses
                .closest_matching(100., Some(Creature::Wolf), |_| panic!())
                .is_none()
        );
    }
}
