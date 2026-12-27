//! Resolve seat changes once, in frame order. Sampling never depends on the
//! previous displayed frame, including when seeking or exporting a range.
use super::*;

impl Role {
    pub(in crate::renderer::studio::cinema) fn vehicle(&self, frame: u32) -> Option<VehicleKind> {
        let Part::ActorView(track) = &self.part else {
            return None;
        };
        match track.at(frame)?.1 {
            Model::Vehicle(k) => Some(*k),
            _ => None,
        }
    }
    pub(in crate::renderer::studio::cinema) fn ride(&self, frame: u32) -> Option<(usize, usize)> {
        self.rides.at(frame)?.1.1
    }
    fn eligible(&self, frame: u32, kind: VehicleKind) -> bool {
        match &self.part {
            Part::Player(_) => true,
            Part::ActorView(models) => {
                matches!(models.at(frame),Some((_,Model::Creature(mob))) if mob.body().can_ride_in(kind))
            }
        }
    }
}

impl Shot {
    pub(super) fn ride_cue(
        &mut self,
        line: usize,
        frame: u32,
        cmd: &str,
        args: &str,
        vars: &Names,
    ) -> Result<()> {
        let (name, rest) = word(args);
        let actor = self.role(name)?;
        if cmd == "gaze" {
            ensure!(
                matches!(self.cast[actor].part, Part::Player(_)),
                "gaze needs a seated player"
            );
            self.cast[actor].gaze_keys.push((frame, line));
            let gaze = &mut self.cast[actor].gaze;
            if frame > 0 && gaze.is_empty() {
                gaze.add(0, line, "0,0", vars)?;
            }
            return gaze.add(frame, line, rest, vars);
        }
        let seat = if cmd == "board" {
            let [target, place] = fields(rest)?;
            Some((
                self.role(target)?,
                place.parse::<usize>().context("board ACTOR VEHICLE SEAT")?,
            ))
        } else {
            ensure!(rest.is_empty(), "leave ACTOR");
            None
        };
        self.cast[actor].rides.add(frame, (line, seat))
    }

    pub(super) fn check_rides(&mut self) -> Result<()> {
        let mut changes = BTreeMap::<u32, Vec<usize>>::new();
        for (actor, role) in self.cast.iter().enumerate() {
            for &(frame, line) in &role.gaze_keys {
                ensure!(
                    role.ride(frame.min(self.length.saturating_sub(1)))
                        .is_some(),
                    "line {line} frame {frame}: gaze needs a seated player"
                );
            }
            for &frame in role.rides.0.keys() {
                changes.entry(frame).or_default().push(actor);
            }
        }
        let mut occupied = BTreeMap::new();
        for (frame, actors) in changes {
            let mut changed = BTreeSet::new();
            // Resolve releases before claims, independent of declaration order.
            for &actor in &actors {
                let role = &self.cast[actor];
                let (line, target) = role.rides.0[&frame];
                let previous = frame.checked_sub(1).and_then(|t| role.ride(t));
                ensure!(
                    previous.is_some() != target.is_some(),
                    "line {line} frame {frame}: {} is already seated or has no seat to leave",
                    role.name
                );
                if let Some(key) = previous {
                    occupied.remove(&key);
                    changed.insert(key.0);
                    ensure!(
                        role.poses.contains_key(&frame),
                        "line {line} frame {frame}: give {} a pose at the exit",
                        role.name
                    );
                }
            }
            for actor in actors {
                let role = &self.cast[actor];
                let (line, Some((v, seat))) = role.rides.0[&frame] else {
                    continue;
                };
                let hull = &self.cast[v];
                let end = role
                    .rides
                    .0
                    .range(frame + 1..)
                    .next()
                    .map_or(self.length.saturating_add(1), |(&n, _)| n);
                let mut keys = BTreeSet::from([frame]);
                keys.extend(role.lines.range(frame..end).map(|(&n, _)| n));
                keys.extend(hull.lines.range(frame..end).map(|(&n, _)| n));
                for at in keys {
                    // On entry the board command must accept the existing state.
                    // Later errors belong to the property that changed at this frame.
                    let source_for = |r: &Role, cue: fn(&CueLines) -> Option<usize>| {
                        if at == frame {
                            line
                        } else {
                            r.lines.get(&at).and_then(cue).unwrap_or(line)
                        }
                    };
                    let source = source_for(hull, |c| c.model);
                    let kind = hull.vehicle(at).with_context(|| {
                        format!("line {source} frame {at}: {} is not a vehicle", hull.name)
                    })?;
                    ensure!(
                        seat < kind.seat_count(),
                        "line {source} frame {at}: {} has {} seats, cannot use seat {seat}",
                        hull.name,
                        kind.seat_count()
                    );
                    let source = source_for(hull, |c| c.visible);
                    ensure!(
                        !matches!(hull.visible.at(at), Some((_, false))),
                        "line {source} frame {at}: cannot hide occupied vehicle {}",
                        hull.name
                    );
                    let source = source_for(role, |c| c.visible);
                    ensure!(
                        !matches!(role.visible.at(at), Some((_, false))),
                        "line {source} frame {at}: cannot hide seated actor {}",
                        role.name
                    );
                    let source = source_for(role, |c| c.model);
                    ensure!(
                        role.eligible(at, kind),
                        "line {source} frame {at}: {} cannot ride",
                        role.name
                    );
                    let source = source_for(role, |c| c.bed);
                    ensure!(
                        !matches!(role.bed.at(at), Some((_, Some(_)))),
                        "line {source} frame {at}: {} cannot sleep in a seat",
                        role.name
                    );
                    let source = source_for(role, |c| c.crouch);
                    ensure!(
                        !matches!(role.crouch.at(at), Some((_, true))),
                        "line {source} frame {at}: {} cannot crouch in a seat",
                        role.name
                    );
                }
                if let Some((at, source)) = role.poses.range(frame..end).next() {
                    bail!(
                        "line {} frame {at}: {} is attached, use gaze instead of pose",
                        source,
                        role.name
                    );
                }
                ensure!(
                    occupied.insert((v, seat), actor).is_none(),
                    "line {line} frame {frame}: seat {seat} of {} is occupied",
                    hull.name
                );
                changed.insert(v);
            }
            for v in changed {
                let state = match (
                    occupied.contains_key(&(v, 0)),
                    occupied.contains_key(&(v, 1)),
                ) {
                    (false, false) => 0,
                    (true, false) => 1,
                    (true, true) => 2,
                    (false, true) => 3,
                };
                self.cast[v].seats.add(frame, state)?;
            }
        }
        Ok(())
    }

    pub(in crate::renderer::studio::cinema) fn actor_pose(
        &self,
        index: usize,
        frame: u32,
        vars: &[f32],
    ) -> Result<[f32; 5]> {
        let role = &self.cast[index];
        let Some((vehicle, seat)) = role.ride(frame) else {
            return role.pose.sample(frame, vars);
        };
        let hull = &self.cast[vehicle];
        let [x, y, z, yaw, pitch] = hull.pose.sample(frame, vars)?;
        let kind = hull.vehicle(frame).context("missing vehicle")?;
        let view = VehicleView {
            id: 0,
            at: [x, y, z],
            yaw,
            kind,
        };
        let [x, y, z] = view.seat(seat).context("missing seat")?;
        let [turn, tilt] = if role.gaze.is_empty() {
            [0., 0.]
        } else {
            role.gaze.sample(frame, vars)?
        };
        Ok([x, y, z, std::f32::consts::PI - yaw + turn, pitch + tilt])
    }
}
