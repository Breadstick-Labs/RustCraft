use super::*;
use crate::furnishings::{FishingLine, Picture, Record, RodCast, near, within};
use rustcraft_voxel::machines::{Instrument, Note};

// The cake and candle share a cell, even when both are targeted from above.
fn targets_candle(
    w: &mut World,
    cell: Cell,
    aim: Aim,
    player: Option<&rustcraft_voxel::player::Player>,
) -> bool {
    let [x, y, z] = aim.feet;
    let eye = player.map_or([x, y + 1.62, z], |p| p.eye().to_array());
    rustcraft_voxel::player::surface_distance(w, cell, eye, aim.direction)
        .is_some_and(|t| eye[1] + t * aim.direction[1] > cell[1] as f32 + 0.5)
}

impl FishingLine {
    /// Check the line limit from the angler's feet, including the endpoint.
    pub fn reachable(feet: Point, float: Point) -> bool {
        dist(feet, float) <= 32. * 32.
    }

    pub(crate) fn landing(w: &mut World, eye: Point, aim: Point) -> Option<Point> {
        // Bound both segment searches before converting coordinates to cells.
        if !eye.iter().all(|v| v.abs() < 16_000_000.) || !aim.iter().all(|v| v.abs() <= 1.) {
            return None;
        }
        let mut p = eye;
        let mut velocity = aim.map(|d| d * 0.85);
        for step in 0..39 {
            let end = std::array::from_fn(|i| p[i] + velocity[i]);
            let impact = arrows::contact(w, p, velocity);
            let limit = impact.as_ref().map_or(f32::INFINITY, |hit| hit.fraction);
            // A submerged cast travels one unobstructed step out of the hand.
            let immersed = step == 0 && w.medium(eye).is_water();
            if !immersed && let Some(q) = Self::first_water(w, p, end, velocity, limit) {
                return Self::surface(w, q);
            }
            if impact.is_some() {
                return None;
            }
            p = end;
            velocity[1] -= 0.055;
        }
        None
    }

    // A single segment can cross a shallow pool and reach stone. Test the
    // same water triangles as picking, including the water in aquatic plants.
    fn first_water(
        w: &mut World,
        p: Point,
        end: Point,
        velocity: Point,
        mut limit: f32,
    ) -> Option<Point> {
        use rustcraft_voxel::water;
        let a = cell(p);
        let b = cell(end);
        let [xs, ys, zs] = std::array::from_fn(|i| a[i].min(b[i])..=a[i].max(b[i]));
        let mut first = None;
        for y in ys {
            for x in xs.clone() {
                for z in zs.clone() {
                    if !Self::can_float(w.get(x, y, z)) {
                        continue;
                    }
                    let pos = [x, y, z];
                    let heights = water::corners(pos, |c| at(w, c));
                    let origin: Point = std::array::from_fn(|i| p[i] - pos[i] as f32);
                    if let Some((t, _)) =
                        water::intersection(heights, origin.into(), velocity.into(), 1.)
                        && t < limit
                    {
                        limit = t;
                        // Keep a hit on a shared face in its actual wet cell.
                        first = Some(std::array::from_fn(|i| {
                            let low = pos[i] as f32;
                            (p[i] + velocity[i] * t).clamp(low, (low + 1.).next_down())
                        }));
                    }
                }
            }
        }
        first
    }
}

impl Explorer {
    pub fn running(&self, requested: bool, forward: f32, sneak: bool) -> bool {
        requested
            && forward > 0.
            && !sneak
            && self.mount.is_none()
            && !self.flying
            && self
                .weapon
                .is_none_or(|h| combat::spear::profile(h.item).is_some())
            && !self.interaction.eating()
            && !self.interaction.resting()
            && self.vitals.sprint_allowed()
            && matches!(self.station, Station::Closed)
    }
}
impl Life {
    pub(super) fn boost_pig(&mut self, a: &mut Explorer, slot: usize) -> bool {
        let Some(Ride::Pig(id)) = a.mount else {
            return false;
        };
        let main = &mut a.pack.items.belt[slot];
        let hand = if main.is_some_and(|s| s.id == 643) {
            main
        } else {
            &mut a.gear.offhand
        };
        if !hand.is_some_and(|s| s.id == 643 && s.valid())
            || a.interaction.resting()
            || self.arrivals.contains_key(&a.owner)
            || !matches!(self.saddles.get(&id), Some(Some((owner,_))) if *owner == a.owner)
        {
            return false;
        }
        if let Some(brain) = self.brains.get_mut(&id)
            && brain.start_boost(id, self.time)
        {
            if a.mode != crate::progress::Mode::Creative {
                crate::equipment::use_steering_rod(hand, self.time);
            }
            a.journal.use_item(643);
        }
        true
    }

    pub(super) fn field_action(
        &mut self,
        w: &mut World,
        a: &mut Explorer,
        aim: Aim,
        cmd: Command,
        player: Option<&rustcraft_voxel::player::Player>,
    ) -> Option<Outcome> {
        let mut out = Outcome::default();
        if a.vitals.health == 0 || a.journey.ending == crate::encounter::Ending::Reading {
            return None;
        }
        let held = a.pack.items.belt.get(aim.slot).copied()?;
        let id = held.map_or(0, |s| s.id);
        if let Command::WriteSign(row, text) | Command::EditSign { row, text, .. } = cmd {
            if let Station::Sign(p) = a.station
                && dist(aim.feet, center(p)) <= 36.
                && aim.hit.is_some_and(|(h, _)| h == p)
                && at(w, p)
                    .sign()
                    .is_some_and(|s| s.back_from(p, aim.feet) == a.editing_back())
            {
                if let Command::EditSign { expected, .. } = cmd {
                    let current = self
                        .furnishings
                        .signs
                        .face(&p, a.editing_back())
                        .and_then(|lines| lines.get(usize::from(row)))
                        .map_or("", String::as_str);
                    if !current
                        .chars()
                        .eq(expected.into_iter().take_while(|c| *c != '\0'))
                    {
                        return Some(out);
                    }
                }
                let line: String = text.into_iter().take_while(|c| *c != '\0').collect();
                self.furnishings
                    .write_sign(w, p, a.editing_back(), row, line.as_bytes());
            }
            return Some(out);
        }
        if !matches!(a.station, Station::Closed) {
            return None;
        }
        let free = a.mode == crate::progress::Mode::Creative;
        match cmd {
            Command::Toss => {
                if let Some(mut s) = held.filter(|&s| self.exact_home(s)) {
                    consume(&mut a.pack.items.belt[aim.slot]);
                    s.count = 1;
                    let [x, y, z] = aim.feet;
                    // Keep the whole quarter-block item inside the short body,
                    // even when a swimmer has stopped under a low ceiling.
                    let hand =
                        if a.mount.is_none() && player.map_or(a.swimming_pose, |p| p.swimming) {
                            rustcraft_voxel::player::SWIM_EYE - 0.1
                        } else {
                            1.25
                        };
                    self.drop_stack([x, y + hand, z], s);
                    self.pickups.toss(self.next_id, aim.direction, a.owner);
                }
            }
            Command::PickBlock if free => {
                if let Some((p, _)) = aim.hit
                    && dist(center(p), aim.feet) < 36.
                {
                    let block = at(w, p);
                    // Copy a level only onto an already granted light.
                    let picked = if let Some(stack) = held.filter(|s| s.id == 4390 && s.valid())
                        && let Some(level) = block.light_level()
                    {
                        Some(Stack {
                            meta: u64::from(level) + 1,
                            ..stack
                        })
                    } else if let Some(pot) = self.pot_item(p, block) {
                        Some(pot)
                    } else {
                        crate::placement::pick(block).map(|s| self.furnishings.mounted(w, p, s))
                    };
                    if let Some(stack) = picked
                        && stack.valid_for_transfer()
                        && let Some(old) = a.pack.items.belt[aim.slot].replace(stack)
                    {
                        self.discard_home(old);
                    }
                }
            }
            Command::Use if id == 643 => {
                self.boost_pig(a, aim.slot);
            }
            Command::Use if id == 346 => {
                if let Some(line) = self.furnishings.lines.get(&a.owner).copied() {
                    if line.biting(self.time)
                        && line.in_water(w)
                        && FishingLine::reachable(aim.feet, line.float)
                    {
                        let roll = crate::environment::mix(
                            w.seed()
                                ^ line.cast.rotate_left(19)
                                ^ line.nibble
                                ^ a.owner.rotate_left(37),
                        );
                        let fish = self.alchemy.retrieve(w, a, line, roll);
                        self.drop_stack(aim.feet, fish);
                        if !free {
                            let xp = 1 + ((roll >> 32) % 6) as u32;
                            self.encounter.drop_experience(xp, aim.feet, self.time);
                            crate::use_tool(&mut a.pack.items.belt[aim.slot], self.time);
                        }
                    }
                    self.stop_fishing(a.owner);
                } else {
                    let eye = player.map_or_else(
                        || [aim.feet[0], aim.feet[1] + a.eye_height(false), aim.feet[2]],
                        |p| p.eye().to_array(),
                    );
                    let spells = held?.spells();
                    let rod = RodCast {
                        time: self.time,
                        lure: spells.level(crate::enchant::LURE),
                        luck: spells.level(crate::enchant::LUCK_OF_THE_SEA),
                    };
                    if let Some(start) = self.furnishings.cast_rod(
                        w,
                        a.owner,
                        (aim.feet, eye),
                        aim.direction,
                        rod,
                        self.environment.weather,
                    ) {
                        if rod.lure != 0 || rod.luck != 0 {
                            self.alchemy.rods.insert(a.owner, rod);
                        }
                        self.alchemy.approaches.insert(a.owner, start);
                        a.journal.use_item(id);
                    }
                }
            }
            Command::Use | Command::Attack => {
                let (h, p) = aim.hit?;
                if dist(aim.feet, center(h)) > 36. {
                    return None;
                }
                let delta = std::array::from_fn::<_, 3, _>(|i| p[i] - h[i]);
                if delta.iter().map(|v| v.abs()).sum::<i32>() != 1 {
                    return None;
                }
                if matches!(cmd, Command::Attack) {
                    if let Some(picture) = self.furnishings.paintings.get(&p)
                        && picture.normal == [delta[0] as i8, delta[2] as i8]
                    {
                        self.furnishings.paintings.remove(&p);
                        if !free {
                            self.drop_stack(center(p), Stack::one(321));
                        }
                    } else {
                        return None;
                    }
                } else if let Some(s) = at(w, h).sign()
                    && !matches!(id, 325..=327 | 652)
                    && !(id == 600
                        && s.mount.hanging()
                        && (delta[1] == -1
                            || delta[1] == 0 && s.mount == rustcraft_voxel::signs::Mount::Bracket))
                {
                    if id == 603 {
                        if self.furnishings.signs.wax(h) {
                            if !free {
                                consume(&mut a.pack.items.belt[aim.slot]);
                            }
                            a.journal.use_item(id);
                            out.field_action = Some(FieldAction::Wax);
                        }
                        return Some(out);
                    }
                    if self.furnishings.signs.waxed(&h) {
                        return Some(out);
                    }
                    let back = s.back_from(h, aim.feet);
                    if let Some(ink) = held.filter(|s| matches!(s.id, 601 | 602) && s.valid())
                        && self.furnishings.signs.apply_ink(h, back, ink.id == 602)
                    {
                        if !free {
                            consume(&mut a.pack.items.belt[aim.slot]);
                        }
                        a.journal.use_item(id);
                        let glow = ink.id == 602;
                        a.interaction.tell(Feedback::SignGlow(glow), self.time);
                        out.field_action = Some(FieldAction::Ink { glow });
                    } else if let Some(dye) = held.and_then(Stack::dye_color)
                        && self.furnishings.signs.apply_dye(h, back, u64::from(dye))
                    {
                        if !free {
                            consume(&mut a.pack.items.belt[aim.slot]);
                        }
                        a.journal.use_item(id);
                        a.interaction.tell(Feedback::Dyed, self.time);
                    } else {
                        self.open_sign(a, h, back);
                    }
                } else if let Some(remaining) = at(w, h).cake_slices() {
                    let cake = at(w, h);
                    let candle = cake.cake_candle();
                    let ignition = candle.filter(|_| ignition::igniter(id));
                    // Secondary use gives the held item priority. Flint and
                    // steel acts on the wick itself, even while sneaking.
                    if player.is_some_and(|p| p.sneaking) && held.is_some() && ignition.is_none() {
                        return None;
                    }
                    if cake == Block::Cake
                        && let Some(next) = Block::candle_cake(id, false)
                    {
                        let occupants = FarmOccupants {
                            players: &self.growth_players,
                            entities: &self.entities,
                            user: Some(player.map_or(aim.feet, |p| p.feet)),
                        };
                        if held.is_some_and(Stack::valid_for_transfer)
                            && w.get(h[0], h[1] - 1, h[2]).is_solid()
                            && !self.placement_blocked(
                                occupants,
                                h,
                                &rustcraft_voxel::shape::at(next, [Block::Air; 4], true),
                            )
                            && self.change(w, h, next)
                        {
                            if !free {
                                consume(&mut a.pack.items.belt[aim.slot]);
                            }
                            a.journal.use_item(id);
                            self.machines.vibrate(w, h, self.time, 11, true);
                            out.changed = Some(h);
                        }
                    } else if let Some((wax, lit)) = ignition {
                        if !lit
                            && held.is_some_and(Stack::valid)
                            && self.change(w, h, Block::candle_cake(wax, true).unwrap())
                        {
                            a.finish_ignition(aim.slot, self.time);
                            self.machines.vibrate(w, h, self.time, 11, true);
                            out.changed = Some(h);
                        }
                    } else if let Some((wax, true)) = candle
                        && held.is_none()
                        && targets_candle(w, h, aim, player)
                    {
                        if self.change(w, h, Block::candle_cake(wax, false).unwrap()) {
                            self.machines.vibrate(w, h, self.time, 11, true);
                            out.changed = Some(h);
                        }
                    } else if !free && a.vitals.food >= 20 {
                        // Declining a serving still allows the item in hand to be used.
                        return None;
                    } else if self.change(w, h, Block::cake(remaining - 1)) {
                        if let Some((wax, _)) = candle {
                            self.drop_stack(center(h), Stack::one(wax));
                        }
                        let before = a.vitals.food;
                        a.vitals.eat_meal(2, 0.1, free);
                        self.machines
                            .vibrate_from(w, h, self.time, 8, Some(a.owner));
                        if remaining == 1 {
                            self.machines
                                .vibrate_from(w, h, self.time, 12, Some(a.owner));
                        }
                        a.interaction
                            .tell(Feedback::Ate(354, a.vitals.food - before), self.time);
                        out.changed = Some(h);
                    }
                } else if at(w, h) == Block::Jukebox {
                    if let Some(record) = self.furnishings.records.remove(&h) {
                        self.drop_stack(center(h), Stack::one(record.disc));
                    } else if Record::DISCS.contains(&id) {
                        self.furnishings.records.insert(
                            h,
                            Record {
                                disc: id,
                                started: self.time,
                            },
                        );
                        a.journal.use_item(id);
                        if !free {
                            consume(&mut a.pack.items.belt[aim.slot]);
                        }
                    }
                } else if id == 321
                    && delta[1] == 0
                    && at(w, h).is_solid()
                    && at(w, p) == Block::Air
                {
                    if self
                        .furnishings
                        .picture(p, [delta[0] as i8, delta[2] as i8], w.seed())
                    {
                        a.journal.use_item(id);
                        if !free {
                            consume(&mut a.pack.items.belt[aim.slot]);
                        }
                    }
                } else {
                    return None;
                }
            }
            _ => return None,
        }
        Some(out)
    }
    pub(super) fn tick_furnishings(&mut self, w: &mut World, players: &[Point]) {
        self.furnishings.tick_rods(
            w,
            self.time,
            self.environment.weather,
            &self.alchemy.rods,
            &mut self.alchemy.approaches,
        );
        let check_supports = self.time.is_multiple_of(20);
        if players.is_empty()
            || (self.furnishings.records.is_empty()
                && (!check_supports
                    || (self.furnishings.attachments.is_empty()
                        && self.furnishings.paintings.is_empty())))
        {
            return;
        }
        let mut signs = Vec::new();
        let mut pictures = Vec::new();
        let mut records = Vec::new();
        for &feet in players {
            if check_supports {
                for (&p, &support) in near(&self.furnishings.attachments, feet) {
                    if !super::inscriptions::supported(w, p, support) {
                        signs.push(p);
                    }
                }
                for (&p, Picture { normal, .. }) in near(&self.furnishings.paintings, feet) {
                    if at(w, p) != Block::Air
                        || !at(
                            w,
                            [
                                p[0] - i32::from(normal[0]),
                                p[1],
                                p[2] - i32::from(normal[1]),
                            ],
                        )
                        .is_solid()
                    {
                        pictures.push(p);
                    }
                }
            }
            // Records emit the same notes. Include every audible source
            // even when no second player is standing closer to it.
            for (&p, rec) in within(&self.furnishings.records, feet, Note::RADIUS as u32) {
                if at(w, p) != Block::Jukebox {
                    records.push(p);
                    continue;
                }
                let age = self.time.saturating_sub(rec.started);
                let disc = rec.disc.saturating_sub(2256);
                let period = 5 + u64::from(disc % 4);
                if age > 0 && rec.playing(self.time) && age.is_multiple_of(period) {
                    let notes = [0, 7, 12, 4, 9, 2, 5, 11, 3, 10, 5, 7];
                    let step = (age / period) as usize;
                    let note = Note {
                        at: p,
                        tick: self.time,
                        pitch: (notes[(step + usize::from(disc) * 3) % notes.len()]
                            + (disc % 7) as u8)
                            .min(24),
                        instrument: match (step + usize::from(disc)) % 8 {
                            0 | 4 => Instrument::Bass,
                            2 | 6 => Instrument::Drum,
                            7 => Instrument::Hat,
                            _ => Instrument::Harp,
                        },
                    };
                    if !self.notes.contains(&note) {
                        self.notes.push(note);
                    }
                }
            }
        }
        if !signs.is_empty() {
            for p in signs {
                self.detach_sign(w, p);
            }
            self.release_detached(w);
        }
        for p in pictures {
            if self.furnishings.paintings.remove(&p).is_some() {
                self.drop_stack(center(p), Stack::one(321));
            }
        }
        for p in records {
            if let Some(rec) = self.furnishings.records.remove(&p) {
                self.drop_stack(center(p), Stack::one(rec.disc));
            }
        }
    }
}
