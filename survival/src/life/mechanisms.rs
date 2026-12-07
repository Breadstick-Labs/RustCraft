use super::*;
use rustcraft_voxel::{machines::Effect, vehicles::VehicleKind};

impl Life {
    pub(super) fn step_machines(&mut self, w: &mut World, players: &[Point]) {
        if !self.machines.is_empty() {
            for &pos in players {
                self.machines.contact(w, cell(pos), false, false, self.time);
            }
            for e in &self.entities {
                self.machines.contact(
                    w,
                    cell(e.at),
                    false,
                    matches!(e.body, Body::Drop(_)),
                    self.time,
                );
            }
        }
        self.fleet.tick(w, &mut self.machines, players, self.time);
        self.machines.tick(w, self.time);
        self.notes.retain(|n| self.time.saturating_sub(n.tick) < 10);
        for event in self.machines.take_effects() {
            match event {
                Effect::Dispense { at, item, meta, .. } => self.drop_stack(
                    center(at),
                    Stack {
                        id: item,
                        meta,
                        count: 1,
                    },
                ),
                Effect::Note { at, pitch } => {
                    if self.notes.len() < 128 && w.get(at[0], at[1] + 1, at[2]) == Block::Air {
                        let instrument = rustcraft_voxel::machines::Instrument::above(w.get(
                            at[0],
                            at[1] - 1,
                            at[2],
                        ));
                        self.notes.push(rustcraft_voxel::machines::Note {
                            tick: self.time,
                            at,
                            pitch,
                            instrument,
                        });
                    }
                }
                Effect::Blast { at } => {
                    for e in &mut self.entities {
                        let distance = dist(center(at), e.at).sqrt();
                        if distance < 5. {
                            e.health = e.health.saturating_sub(((5. - distance) * 5.) as u8);
                        }
                    }
                    self.last_blast = Some((self.time, at));
                }
            }
        }
    }

    pub(super) fn travel(
        &mut self,
        w: &mut World,
        a: &mut Explorer,
        aim: Aim,
        cmd: Option<Command>,
        out: &mut Outcome,
    ) -> bool {
        let hand = &mut a.pack.items.belt[aim.slot];
        if let Some(s) = hand
            && s.id == 358
        {
            if self.time.is_multiple_of(10) || a.chart.is_empty() {
                let p = cell(aim.feet);
                a.chart = self.atlas.survey(w, &mut s.meta, [p[0], p[2]]);
            }
        } else {
            a.chart.clear();
        }
        if let Some(id) = a.mount {
            if matches!(cmd, Some(Command::Use)) || a.vitals.health == 0 {
                self.fleet.dismount(id);
                a.mount = None;
                out.teleport = Some([aim.feet[0], aim.feet[1] + 0.7, aim.feet[2]]);
                return true;
            }
            out.teleport = self.fleet.steer(id, aim.direction, a.moving, self.time);
            if out.teleport.is_none() {
                a.mount = None;
            }
            if out.teleport.is_some() {
                return true;
            }
        }
        if !matches!(cmd, Some(Command::Use | Command::Attack)) {
            return false;
        }
        let eye = [aim.feet[0], aim.feet[1] + 1.62, aim.feet[2]];
        let reach = aim
            .hit
            .map_or(5., |(p, _)| (dist(eye, center(p)).sqrt() + 0.4).min(5.));
        if let Some(v) = self.fleet.target(eye, aim.direction, reach) {
            if matches!(cmd, Some(Command::Attack)) {
                for (id, meta, count) in self.fleet.break_vehicle(v.id) {
                    self.drop_stack(v.at, Stack { id, meta, count });
                }
            } else {
                match v.kind {
                    VehicleKind::Boat | VehicleKind::Cart => {
                        a.mount = self.fleet.board(v.id, self.time);
                    }
                    VehicleKind::FurnaceCart => {
                        if hand.is_some_and(|s| s.id == 263) && self.fleet.fuel(v.id, aim.direction)
                        {
                            consume(hand);
                        }
                    }
                    VehicleKind::ChestCart => {
                        if let Some(s) = *hand {
                            if self.fleet.store(
                                v.id,
                                s.id,
                                s.meta,
                                crate::item(s.id).map_or(1, |d| d.limit),
                            ) {
                                consume(hand);
                            }
                        } else if let Some((id, meta, count)) = self.fleet.unload(v.id)
                            && let Some(s) = a.pack.items.insert(Stack { id, meta, count })
                        {
                            self.drop_stack(aim.feet, s);
                        }
                    }
                }
            }
            return true;
        }
        if !matches!(cmd, Some(Command::Use)) {
            return false;
        }
        let Some((h, p)) = aim.hit else {
            // Source water does not block the ordinary mining ray.
            if hand.is_some_and(|s| s.id == 333) {
                for i in 1..=20 {
                    let q = cell(std::array::from_fn(|axis| {
                        eye[axis] + aim.direction[axis] * i as f32 * 0.25
                    }));
                    if self
                        .fleet
                        .launch(w, VehicleKind::Boat, q, aim.direction)
                        .is_some()
                    {
                        consume(hand);
                        return true;
                    }
                }
            }
            return false;
        };
        let held = hand.map_or(0, |s| s.id);
        if let Some(kind) = VehicleKind::from_item(held) {
            if self
                .fleet
                .launch(w, kind, h, aim.direction)
                .or_else(|| self.fleet.launch(w, kind, p, aim.direction))
                .is_some()
            {
                consume(hand);
            }
            return true;
        }
        if held == 259 && self.machines.prime(w, h, self.time) {
            wear_tool(hand, 1);
            return true;
        }
        if let Some(s) = *hand
            && self.machines.load_dispenser(
                w,
                h,
                s.id,
                s.meta,
                crate::item(s.id).map_or(1, |d| d.limit),
            )
        {
            consume(hand);
            return true;
        }
        self.machines.interact(w, h, self.time)
    }
}
