//! Record effects at impact or death, before the body is removed. Drain
//! the queue after machine strokes so a burst can move the same contacts
//! once, including on the first tick back from a checkpoint.
use super::*;
use crate::environment::mix;
use cloud::Target;
use rustcraft_voxel::machines::PressureBody;

#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
pub(super) struct Reaction {
    source: Target,
    feet: Point,
    half: f32,
    event: Event,
}
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
enum Event {
    Hatch(u8),
    Release { ooze: bool, web: bool, wind: bool },
}

impl Reaction {
    pub(super) fn resident(&self) -> Option<u64> {
        self.source.resident()
    }

    pub(super) fn valid(&self) -> bool {
        self.feet.iter().all(|v| v.abs() < 16_000_000.)
            && (0.05..=8.).contains(&self.half)
            && match self.event {
                Event::Hatch(n) => (1..=2).contains(&n),
                Event::Release { ooze, web, wind } => ooze || web || wind,
            }
    }
    fn center(self) -> Point {
        let [x, y, z] = self.feet;
        [x, y + self.half, z]
    }
}

impl Alchemy {
    pub(super) fn valid_reactions(&self) -> bool {
        self.reactions.iter().all(Reaction::valid)
    }

    fn react(&mut self, r: Reaction) {
        if r.valid() {
            self.reactions.push(r);
        }
    }

    pub(super) fn hatch_creature(&mut self, e: &Entity, count: u8) {
        if count > 0
            && let PressureBody::Creature { height, .. } = e.pressure_body()
        {
            self.react(Reaction {
                source: Target::Creature(e.id),
                feet: e.at,
                half: height * 0.5,
                event: Event::Hatch(count),
            });
        }
    }

    pub(in crate::life) fn shed(&mut self, e: &Entity) {
        if let Some(effects) = self.affected.get(&e.id)
            && let PressureBody::Creature { height, .. } = e.pressure_body()
        {
            self.release(
                Target::Creature(e.id),
                e.at,
                height * 0.5,
                active_effects(effects).fold([false; 3], flags),
            );
        }
        self.clear_creature(e.id);
    }

    pub(in crate::life) fn avatar(&mut self, actor: &mut Explorer, feet: Point, dead: bool) {
        let source = Target::Avatar(actor.owner);
        let half = actor.body_height() * 0.5;
        let mut count = actor.gear.take_hatchlings();
        while count > 0 {
            self.react(Reaction {
                source,
                feet,
                half,
                event: Event::Hatch(count.min(2)),
            });
            count = count.saturating_sub(2);
        }
        if dead {
            self.release(
                source,
                feet,
                half,
                active_effects(&actor.gear.effects).fold([false; 3], flags),
            );
        }
    }

    fn release(&mut self, source: Target, feet: Point, half: f32, [ooze, web, wind]: [bool; 3]) {
        if ooze || web || wind {
            self.react(Reaction {
                source,
                feet,
                half,
                event: Event::Release { ooze, web, wind },
            });
        }
    }
}
fn flags(mut set: [bool; 3], dose: &Dose) -> [bool; 3] {
    match dose.effect {
        Effect::Oozing => set[0] = true,
        Effect::Weaving => set[1] = true,
        Effect::WindCharged => set[2] = true,
        _ => (),
    }
    set
}

impl Life {
    pub(in crate::life) fn reactions(&mut self, w: &mut World, observers: &[wildlife::Observer]) {
        for r in std::mem::take(&mut self.alchemy.reactions) {
            let id = match r.source {
                Target::Avatar(id) | Target::Creature(id) => id,
            };
            let roll = mix(w.seed() ^ id.rotate_left(19) ^ self.time);
            match r.event {
                Event::Hatch(n) if self.rules.allows_monsters() => {
                    let direction = match r.source {
                        Target::Avatar(owner) => {
                            observers.iter().find(|o| o.owner == owner).map(|o| o.gaze)
                        }
                        Target::Creature(id) => self.brains.get(&id).map(|b| b.heading(r.feet)),
                    }
                    .unwrap_or([0.; 3]);
                    let angle = if direction[0].hypot(direction[2]) > 0.01 {
                        direction[2].atan2(direction[0])
                    } else {
                        (roll as u16 as f32) * std::f32::consts::TAU / 65536.
                    };
                    for i in 0..n {
                        let a = angle
                            + if n == 1 {
                                0.
                            } else if i == 0 {
                                -0.39
                            } else {
                                0.39
                            };
                        let center = r.center();
                        self.entity(
                            center,
                            Body::Creature(Creature::Silverfish),
                            Creature::Silverfish.max_hp(),
                        );
                        let e = self.entities.last_mut().unwrap();
                        shove(e, w, [a.cos() * 0.9, a.sin() * 0.9]);
                    }
                }
                Event::Hatch(_) => (),
                Event::Release { ooze, web, wind } => {
                    if wind {
                        self.burst(w, r.center(), observers);
                    }
                    if web {
                        self.spin(w, cell(r.feet), roll);
                    }
                    if ooze && self.rules.allows_monsters() {
                        let crowded = self
                            .entities
                            .iter()
                            .filter(|e| {
                                e.health > 0
                                    && matches!(
                                        e.body,
                                        Body::Creature(Creature::Slime)
                                            | Body::Young(Creature::Slime)
                                    )
                                    && (0..3).all(|i| (e.at[i] - r.feet[i]).abs() <= 2.5)
                            })
                            .take(24)
                            .count();
                        for _ in 0..2.min(24 - crowded) {
                            self.entity(r.feet, Body::Creature(Creature::Slime), 4);
                            // The regular splitting cube has a one-block
                            // footprint. Mark these for the lower HP cap.
                            self.entities.last_mut().unwrap().form = Form::Cube { units: 2 };
                        }
                    }
                }
            }
        }
    }

    fn spin(&mut self, w: &mut World, [x, y, z]: Cell, roll: u64) {
        let mut places = Vec::new();
        for i in x - 1..=x + 1 {
            for j in y - 1..=y + 1 {
                for k in z - 1..=z + 1 {
                    if w.get(i, j, k) == Block::Air
                        && rustcraft_voxel::shape::full_face(w.get(i, j - 1, k), [0, -1, 0])
                    {
                        places.push([i, j, k]);
                    }
                }
            }
        }
        for n in 0..(2 + roll % 2) {
            if places.is_empty() {
                break;
            }
            let p = places.swap_remove((mix(roll ^ n) % places.len() as u64) as usize);
            self.change(w, p, Block::Cobweb);
        }
    }

    pub(in crate::life) fn burst(
        &mut self,
        w: &mut World,
        from: Point,
        observers: &[wildlife::Observer],
    ) {
        let mut moved = Vec::new();
        for actor in observers.iter().filter(|o| o.active) {
            let body = actor.body();
            if moved.contains(&body) {
                continue;
            }
            let at = w.pushed_feet(body);
            if let Some(delta) = force(from, at, body.height * 0.5) {
                w.wind_push_body(body, delta);
                moved.push(body);
            }
        }
        for e in &mut self.entities {
            if e.health > 0
                && let Some([dx, _, dz]) = force(from, e.at, 0.9)
            {
                shove(e, w, [dx, dz]);
            }
        }
        self.sync_jockeys();
        let [x, y, z] = cell(from);
        for i in x - 2..=x + 2 {
            for j in y - 2..=y + 2 {
                for k in z - 2..=z + 2 {
                    let p = [i, j, k];
                    if dist(from, center(p)) > 4. {
                        continue;
                    }
                    let b = at(w, p);
                    if let Some(next) = extinguished(b) {
                        self.change(w, p, next);
                    } else if matches!(b.launch_id(), 64 | 69 | 77 | 96 | 107 | 228 | 229)
                        && !b.is_upper_door()
                    {
                        self.machines.interact(w, p, self.time);
                    }
                }
            }
        }
    }
}
fn force(from: Point, at: Point, half: f32) -> Option<Point> {
    let x = at[0] - from[0];
    let z = at[2] - from[2];
    let length = x.hypot(z);
    let power = (1. - (at[1] + half - from[1]).hypot(length) / 3.5).max(0.);
    let scale = 2. * power / length.max(0.05);
    (power > 0.).then_some([x * scale, 1.4 * power, z * scale])
}
fn shove(e: &mut Entity, w: &mut World, [dx, dz]: [f32; 2]) {
    let [x, y, z] = e.at;
    for n in (1..=8).rev() {
        let scale = n as f32 / 8.;
        e.knockback(w, [x + dx * scale, y, z + dz * scale], false);
        if e.at != [x, y, z] {
            break;
        }
    }
}

#[test]
fn a_wind_burst_swings_each_leaf_once_without_changing_its_power_or_finish() {
    let mut w = World::new(543);
    let mut l = Life::default();
    let p = [-1, 117, 15];
    let roof = [-1, 118, 15];
    let hatch = [0, 117, 15];
    for m in 0..8 {
        let mut door = Block::from_item(228, m).unwrap().copper_fixture().unwrap();
        door.right = true;
        door.powered = true;
        let low = door.block().unwrap();
        let mut lid = Block::from_item(229, m).unwrap().copper_fixture().unwrap();
        lid.upper = true;
        lid.wet = true;
        w.set(-1, 117, 15, low);
        w.set(-1, 118, 15, low.door_partner(p).unwrap().1);
        w.set(0, 117, 15, lid.block().unwrap());
        w.set(1, 117, 15, Block::IronDoor);
        for open in [true, false] {
            l.time += 1;
            l.burst(&mut w, center(p), &[]);
            door.open = open;
            lid.open = open;
            let expected = door.block().unwrap();
            assert_eq!(at(&mut w, p), expected);
            assert_eq!(at(&mut w, roof), expected.door_partner(p).unwrap().1);
            assert_eq!(at(&mut w, hatch), lid.block().unwrap());
            assert_eq!(at(&mut w, [1, 117, 15]), Block::IronDoor);
            let events = l
                .machines
                .audible_devices(l.time, center(p))
                .filter(|e| e.tick == l.time)
                .count();
            assert_eq!(events, 2);
        }
    }
}

#[test]
fn wind_douses_only_nearby_candles_and_preserves_the_cluster() {
    let mut w = World::new(29);
    for x in [1, 3] {
        w.set(x, 116, 0, Block::LitTwoRedCandle);
        w.set(x, 116, 1, Block::LitGreenCandleCake);
    }
    Life::default().burst(&mut w, [0.5, 116.5, 0.5], &[]);
    assert_eq!(w.get(1, 116, 0), Block::TwoRedCandle);
    assert_eq!(w.get(3, 116, 0), Block::LitTwoRedCandle);
    assert_eq!(w.get(1, 116, 1), Block::GreenCandleCake);
    assert_eq!(w.get(3, 116, 1), Block::LitGreenCandleCake);
}
