//! A dormant walker wakes when first seen. Any eligible onlooker can
//! then keep it still, even if someone else is its nearest prey.
use super::*;
use Creature::Creaking;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub(in crate::life::wildlife) struct Grove {
    heart: Option<Cell>,
    updated: u64,
    active: bool,
    frozen: bool,
    stride: u8,
    overlap: u8,
    gaze: Option<Point>,
}

impl crate::life::Actor {
    fn link_heart(&mut self, linked: bool) {
        if let Form::Creaking { rooted, .. } = &mut self.form {
            *rooted = linked;
        } else if linked {
            self.form = Form::Creaking {
                rooted: true,
                still: false,
                awake: false,
            };
        }
    }
    pub(in crate::life::wildlife) fn pause_creaking(&mut self) {
        self.form = Form::Creaking {
            rooted: self.linked_creaking(),
            still: false,
            awake: false,
        };
    }

    pub(in crate::life) fn linked_creaking(&self) -> bool {
        matches!(self.body, Body::Creature(Creaking))
            && matches!(self.form, Form::Creaking { rooted: true, .. })
    }
    /// The body holds still under observation, even during an interrupted swing.
    pub fn creaking_frozen(&self) -> bool {
        matches!(self.body, Body::Creature(Creaking))
            && matches!(self.form, Form::Creaking { still: true, .. })
    }

    /// Eye glow continues while stalking, including brief breaks in sight.
    pub fn creaking_awake(&self) -> bool {
        matches!(self.body, Body::Creature(Creaking))
            && self.health > 0
            && matches!(
                self.form,
                Form::Creaking { still: true, .. } | Form::Creaking { awake: true, .. }
            )
    }
}

impl Grove {
    pub(in crate::life::wildlife) fn signal(
        &self,
        now: u64,
        release: Option<(u64, Point)>,
    ) -> Option<(MobSignal, Point)> {
        if self.updated != now || !self.active {
            return None;
        }
        if self.frozen {
            return Some((MobSignal::Rest, self.gaze?));
        }
        if let Some((t, point)) = release
            && let Some(age @ 0..=7) = now.checked_sub(t)
        {
            return Some((MobSignal::Strike(age as u8), point));
        }
        Some((MobSignal::Follow, self.gaze?))
    }
}

fn sees(w: &mut World, me: Mob, p: Observer) -> bool {
    // A short wall may hide the lower trunk while leaving the crown
    // exposed. Each sample needs both the correct angle and a clear ray.
    let eye = me.kind.species().dimensions(me.young)[2];
    [eye, 0.5, eye * 0.5].into_iter().any(|height| {
        let point = above(me.at, height);
        let dot = (0..3)
            .map(|i| (point[i] - p.eye[i]) * p.gaze[i])
            .sum::<f32>();
        dot > 0.5 * dist(point, p.eye).sqrt() && terrain::loaded_sight(w, p.eye, point)
    })
}

fn root_distance(at: Point, [x, y, z]: Cell) -> f32 {
    dist(at, [x as f32 + 0.5, y as f32, z as f32 + 0.5])
}

impl Brain {
    // A walker may be displaced beyond its normal walking radius.
    // Keep inward steps possible throughout the extra two blocks.
    pub(in crate::life::wildlife) fn leaves_grove(&self, from: Point, to: Point) -> bool {
        if from[0] == to[0] && from[2] == to[2] {
            return false;
        }
        self.heart().is_some_and(|root| {
            let next = root_distance(to, root);
            next > 32. * 32. && next > root_distance(from, root)
        })
    }

    pub(in crate::life) fn heart(&self) -> Option<Cell> {
        self.grove.as_ref()?.heart
    }

    pub(in crate::life::wildlife) fn stalk(
        &mut self,
        w: &mut World,
        s: &Senses,
        e: &mut Entity,
    ) -> Plan {
        let mut grove = self.grove.take().unwrap_or_default();
        let me = s.me;
        if grove.updated.checked_add(1) != Some(s.now) {
            grove.active = false;
            grove.stride = 0;
            self.last_seen = None;
            self.release = None;
        }
        grove.updated = s.now;
        let eligible = |p: &Observer| {
            p.vulnerable && p.active && !p.position_only && dist(p.feet, me.at) <= 32. * 32.
        };
        let nearest = |a: &Observer, b: &Observer| {
            dist(a.feet, me.at)
                .total_cmp(&dist(b.feet, me.at))
                .then(a.owner.cmp(&b.owner))
        };
        let players = s.players.iter().copied().filter(eligible);
        let watcher = players
            .clone()
            .filter(|p| {
                (if grove.active {
                    p.helmet != 4256
                } else {
                    dist(p.feet, me.at) < 144.
                }) && sees(w, me, *p)
            })
            .min_by(nearest);
        let frozen = watcher.is_some();
        let target = players
            .clone()
            .filter(|p| {
                terrain::loaded_sight(
                    w,
                    above(me.at, me.kind.species().dimensions(me.young)[2]),
                    p.eye,
                )
            })
            .min_by(nearest);
        grove.active = frozen || grove.active && players.count() != 0;
        let wait = Plan::wait(Goal::Rest, me.at);
        let plan = if let Some(p) = watcher {
            grove.gaze = Some(above(p.eye, -1.62));
            grove.stride = 0;
            self.release = None;
            self.last_seen = Some((p.feet, s.now + 60));
            wait
        } else if grove.active {
            if grove.frozen {
                self.next_attack = self.next_attack.max(s.now + 1);
            }
            grove.stride = grove.stride.saturating_add(1).min(12);
            let speed = 0.12 + 0.018 * f32::from(grove.stride);
            if let Some(p) = target {
                self.last_seen = Some((p.feet, s.now + 60));
                grove.gaze = Some(above(p.eye, -1.62));
                Plan::go(Goal::Pursue, p.feet, speed)
                    .within(1.)
                    .target(Focus::Player(p.owner))
            } else if let Some((point, until)) = self.last_seen.filter(|(_, until)| *until > s.now)
            {
                grove.gaze = Some(point);
                Plan::go(Goal::Investigate, point, speed)
                    .until(until)
                    .within(0.65)
            } else {
                grove.gaze = None;
                wait
            }
        } else {
            self.last_seen = None;
            self.release = None;
            grove.gaze = None;
            grove.stride = 0;
            if self.plan.goal == Goal::Roam && self.plan.until > s.now {
                self.plan
            } else {
                self.roam(w, s, 0.045, 8.)
            }
        };
        grove.frozen = frozen;
        e.form = Form::Creaking {
            rooted: grove.heart.is_some(),
            still: frozen,
            awake: grove.active,
        };
        self.grove = Some(grove);
        plan
    }
}

impl Life {
    // One player can replace a broken heart before the next world tick.
    // Sever by the private association while the removal is still known.
    pub(in crate::life) fn sever_heart(&mut self, p: Cell) {
        for e in &mut self.entities {
            if matches!(e.body, Body::Creature(Creaking))
                && self.brains.get(&e.id).and_then(Brain::heart) == Some(p)
            {
                e.health = 0;
                e.form = Form::Natural;
                self.brains.remove(&e.id);
            }
        }
    }

    // Only the persistent brain owns this association. A stale entity
    // marker alone can never grant an unlinked creature immunity.
    pub(in crate::life) fn prepare_hearts(&mut self) {
        self.environment.heart_links.clear();
        self.environment.heart_calls.clear();
        for e in &mut self.entities {
            if !matches!(e.body, Body::Creature(Creaking)) || e.health == 0 {
                continue;
            }
            let root = self.brains.get(&e.id).and_then(Brain::heart);
            if let Some(root) = root {
                if self.environment.heart_links.insert(root) {
                    e.link_heart(true);
                } else {
                    // A duplicate claim from an edited save cannot double the crop.
                    e.health = 0;
                    e.form = Form::Natural;
                    self.brains.remove(&e.id);
                }
            } else {
                e.link_heart(false);
            }
        }
    }

    pub(in crate::life) fn awaken_hearts(&mut self, w: &mut World, players: &[Observer]) {
        let night = w.generator().is_overworld()
            && (12600..=23400).contains(&(self.world_time() % DAY))
            && self.rules.difficulty != Difficulty::Peaceful;
        for e in &mut self.entities {
            if !e.linked_creaking() {
                continue;
            }
            let Some(g) = self.brains.get_mut(&e.id).and_then(|b| b.grove.as_mut()) else {
                continue;
            };
            let Some(root) = g.heart else {
                continue;
            };
            if (!night && !self.names.contains_key(&e.id))
                || root_distance(e.at, root) > 34. * 34.
                || w.loaded_block(root).is_some_and(|b| b.heart().is_none())
            {
                e.health = 0;
                continue;
            }
            if players
                .iter()
                .any(|p| p.active && cell(p.feet) == cell(e.at))
            {
                g.overlap = g.overlap.saturating_add(1);
                if g.overlap > 100 {
                    e.health = 0;
                }
            } else {
                g.overlap = 0;
            }
        }
        if !night || !self.rules.spawn_monsters {
            return;
        }
        for root in std::mem::take(&mut self.environment.heart_calls) {
            if !players
                .iter()
                .any(|p| p.active && dist(p.feet, center(root)) < 32. * 32.)
                || self.environment.heart_links.contains(&root)
            {
                continue;
            }
            if let Some(at) = self.grove_site(w, root, players) {
                self.entity(at, Body::Creature(Creaking), Creaking.max_hp());
                let e = self.entities.last_mut().unwrap();
                e.form = Form::Creaking {
                    rooted: true,
                    still: false,
                    awake: false,
                };
                let mut body = Mob::unowned(Creaking, at, false);
                body.id = e.id;
                let mut brain = Brain::new(body, self.time);
                brain.grove = Some(Box::new(Grove {
                    heart: Some(root),
                    ..Default::default()
                }));
                self.brains.insert(e.id, brain);
                self.environment.heart_due.remove(&root);
                self.environment.heart_links.insert(root);
            }
        }
    }

    fn grove_site(&self, w: &mut World, root: Cell, players: &[Observer]) -> Option<Point> {
        let [x, y, z] = root;
        let mut roll =
            mix(w.seed() ^ self.time ^ (x as u64).rotate_left(27) ^ (z as u64).rotate_left(43));
        for _ in 0..8 {
            roll = mix(roll);
            let x = x + (roll % 33) as i32 - 16;
            let z = z + ((roll >> 32) % 33) as i32 - 16;
            for h in (y - 8..=y + 8).rev() {
                let Some(base) = w.loaded_block([x, h - 1, z]) else {
                    continue;
                };
                if base.is_leaves()
                    || !rustcraft_voxel::shape::at(base, [Block::Air; 4], true).full()
                {
                    continue;
                }
                let at = [x as f32 + 0.5, h as f32, z as f32 + 0.5];
                let body = Mob::unowned(Creaking, at, false);
                if (0..3).any(|dy| {
                    let b = w.get(x, h + dy, z);
                    b.is_water() || matches!(b, Block::Lava | Block::FlowingLava)
                }) || !terrain::fits(w, body, at)
                    || !self.room_for(body)
                    || players.iter().any(|p| p.active && dist(at, p.feet) < 2.)
                {
                    continue;
                }
                return Some(at);
            }
        }
        None
    }
}
