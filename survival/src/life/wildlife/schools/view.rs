use super::*;

// Only tropical patterns need a side channel. Never expose timers or the
// persistence flag, and only include the cages in the active viewing area.
#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct FishView {
    pub patterns: Vec<(u64, Pattern)>,
    pub cages: Vec<(Cell, u16)>,
}

impl FishView {
    /// Build an isolated studio subject without creating simulation or
    /// save records. The caller assigns stable, increasing scene IDs.
    pub fn staged(&mut self, fish: Fish, id: u64, at: Point) -> Entity {
        if let Fish::Tropical(t) = fish {
            self.patterns.push((id, t.pattern));
        }
        Entity {
            id,
            at,
            body: Body::Creature(fish.kind()),
            health: 3,
            age: 0,
            kit: Default::default(),
            fleece: fish.appearance(),
        }
    }

    fn pattern(&self, id: u64) -> Option<Pattern> {
        let i = self.patterns.binary_search_by_key(&id, |m| m.0).ok()?;
        Some(self.patterns[i].1)
    }

    pub fn animal(&self, e: &Entity) -> Option<Fish> {
        let Body::Creature(kind) = e.body else {
            return None;
        };
        let pattern = if kind == Creature::TropicalFish {
            self.pattern(e.id)?
        } else {
            Pattern::default()
        };
        Fish::from_parts(kind, e.fleece, pattern)
    }

    pub fn cage(&self, p: Cell) -> Option<crate::eggs::Egg> {
        let i = self.cages.binary_search_by_key(&p, |m| m.0).ok()?;
        crate::eggs::from_meta(self.cages[i].1.into()).filter(|egg| egg.kind.aquatic_cage())
    }

    pub fn valid(&self, entities: &[Entity]) -> bool {
        if entities.len() > Life::VIEW_LIMIT
            || self.patterns.len() > entities.len()
            || self.cages.len() > Life::VIEW_LIMIT
            || self.cages.windows(2).any(|v| v[0].0 >= v[1].0)
            || self
                .cages
                .iter()
                .any(|&(p, _)| !crate::life::saved_cell(p[1]) || self.cage(p).is_none())
            || self.patterns.windows(2).any(|v| v[0].0 >= v[1].0)
        {
            return false;
        }
        let mut seen = BTreeSet::new();
        let mut reef = 0;
        for e in entities {
            if e.glow_squid() && (!e.valid_glow() || !seen.insert(e.id)) {
                return false;
            }
            match e.body {
                Body::Young(kind) if kind.fish() => return false,
                Body::Creature(kind) if kind.fish() => {
                    if e.id == 0
                        || e.health > 3
                        || !e.at.into_iter().all(f32::is_finite)
                        || !seen.insert(e.id)
                        || self.animal(e).is_none()
                    {
                        return false;
                    }
                    reef += usize::from(kind == Creature::TropicalFish);
                }
                _ => (),
            }
        }
        reef == self.patterns.len()
    }
}

impl Life {
    pub fn fish_view(&self, feet: Point, entities: &[Entity]) -> FishView {
        let mut view = FishView::default();
        let x = cell(feet)[0];
        view.cages.extend(
            self.spawner_ticks
                .range(
                    [x.saturating_sub(17), i32::MIN, i32::MIN]
                        ..=[x.saturating_add(17), i32::MAX, i32::MAX],
                )
                .filter(|&(&p, _)| super::super::spawners::in_range(p, feet))
                .filter_map(|(&p, count)| count.fish().map(|egg| (p, egg.meta)))
                .take(Self::VIEW_LIMIT),
        );
        if !self.swimmers.is_empty() || !self.defeated_patterns.is_empty() {
            for e in entities.iter().take(Self::VIEW_LIMIT) {
                // Vehicle and falling-block views can have independent ID spaces.
                if !matches!(e.body, Body::Creature(Creature::TropicalFish)) {
                    continue;
                }
                let pattern = self
                    .swimmers
                    .get(&e.id)
                    .and_then(|record| record.pattern)
                    .or_else(|| {
                        self.defeated_patterns
                            .get(&e.id)
                            .map(|(_, pattern)| *pattern)
                    });
                if let Some(pattern) = pattern {
                    view.patterns.push((e.id, pattern));
                }
            }
            view.patterns.sort_unstable_by_key(|m| m.0);
        }
        view
    }
}
