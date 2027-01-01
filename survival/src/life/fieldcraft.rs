use super::*;
use crate::furnishings::{FishingLine, Picture, Record, RodCast, near, within};
use rustcraft_voxel::machines::{Instrument, Note};

mod fishing;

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
        if !a.held(slot).is_some_and(|s| s.id == 643 && s.valid())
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
                crate::equipment::use_steering_rod(a.held_mut(slot), self.time);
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
        let held = a.held(aim.slot);
        let id = held.map_or(0, |s| s.id);
        if let Command::WriteSign(row, text) | Command::EditSign { row, text, .. } = cmd {
            if let Station::Sign(p) = a.station
                && dist(aim.feet, center(p)) <= 36.
                && aim.hit.is_some_and(|(h, _)| h == p)
                && self
                    .furnishings
                    .board(p, at(w, p))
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
                    consume(a.held_mut(aim.slot));
                    s.count = 1;
                    let [x, y, z] = aim.feet;
                    self.drop_stack([x, y + 1.25, z], s);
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
                    } else if let Some(pot) = self.pot_at(w, p, block) {
                        Some(pot)
                    } else if block.is_piston_head() {
                        // The head carries direction only. A verified extended
                        // base supplies the sticky type. Orphans pick as plain.
                        let owner = self
                            .machines
                            .piston_owner(w, p)
                            .map_or(Block::Piston, |base| at(w, base));
                        crate::placement::pick(owner)
                    } else {
                        crate::placement::pick(block).map(|s| self.furnishings.mounted(w, p, s))
                    };
                    if let Some(stack) = picked
                        && stack.valid_for_transfer()
                        && let Some(old) = a.held_mut(aim.slot).replace(stack)
                    {
                        self.discard_home(old);
                    }
                }
            }
            Command::Use if id == 643 => {
                self.boost_pig(a, aim.slot);
            }
            Command::Use if id == 346 => {
                let eye = player.map_or_else(
                    || [aim.feet[0], aim.feet[1] + a.eye_height(false), aim.feet[2]],
                    |p| p.eye().to_array(),
                );
                let cast = self.furnishings.lines.get(&a.owner).copied();
                if let Some(line) = cast {
                    if line.hooked() {
                        if let Some(wear) = self.reel_hook(w, a, aim.feet, eye)
                            && !free
                        {
                            crate::equipment::spend_tool_points(
                                a.held_mut(aim.slot),
                                wear,
                                self.time,
                            );
                        }
                    } else if line.biting(self.time)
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
                        a.reeled_item(fish);
                        self.drop_stack(aim.feet, fish);
                        if !free {
                            let xp = 1 + ((roll >> 32) % 6) as u32;
                            self.encounter.drop_experience(xp, aim.feet, self.time);
                            crate::use_tool(a.held_mut(aim.slot), self.time);
                        }
                    }
                    self.stop_fishing(a.owner);
                } else {
                    self.cast_line(w, a, aim, eye, held?);
                }
                // Only a cast or a reel with a surviving rod has use
                // effects. A line that snaps or is put away is silent.
                if player.is_some_and(|p| p.sneaking)
                    && a.held(aim.slot).is_some()
                    && (cast.is_some() || self.furnishings.lines.contains_key(&a.owner))
                {
                    self.avoided_vibration(w, a, cell(aim.feet));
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
                } else if let Some(s) = self.furnishings.board(h, at(w, h))
                    && !a.sneaking_with_item(aim.slot, player)
                    && !matches!(id, 325..=327 | 652)
                    && !(id == 600 && inscriptions::chains_on(s, delta))
                {
                    if id == 603 {
                        if self.furnishings.signs.wax(h) {
                            if !free {
                                consume(a.held_mut(aim.slot));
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
                            consume(a.held_mut(aim.slot));
                        }
                        a.journal.use_item(id);
                        let glow = ink.id == 602;
                        if glow {
                            a.achieve(crate::progress::Goal::GlowSign);
                        }
                        a.interaction.tell(Feedback::SignGlow(glow), self.time);
                        out.field_action = Some(FieldAction::Ink { glow });
                    } else if let Some(dye) = held.and_then(Stack::dye_color)
                        && self.furnishings.signs.apply_dye(h, back, u64::from(dye))
                    {
                        if !free {
                            consume(a.held_mut(aim.slot));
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
                    if a.sneaking_with_item(aim.slot, player) && ignition.is_none() {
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
                                consume(a.held_mut(aim.slot));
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
                    // Place the playlist chest on an empty jukebox, or
                    // sneak to do so without ejecting a disc.
                    if a.sneaking_with_item(aim.slot, player) {
                        return None;
                    }
                    if self.furnishings.records.contains_key(&h) {
                        self.eject_record(w, h);
                    } else if Record::DISCS.contains(&id) {
                        self.playlists.entry(h).or_default();
                        self.furnishings.records.insert(
                            h,
                            Record {
                                disc: id,
                                started: self.time,
                            },
                        );
                        self.machines.jukebox_record_changed(w, h, self.time, true);
                        if w.habitat(h[0], h[1], h[2]) == rustcraft_voxel::climate::Habitat::Meadow
                        {
                            a.achieve(crate::progress::Goal::MeadowMusic);
                        }
                        a.journal.use_item(id);
                        if !free {
                            consume(a.held_mut(aim.slot));
                        }
                    } else {
                        return None;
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
                            consume(a.held_mut(aim.slot));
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
        if check_supports {
            self.check_displays(w, players);
        }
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
            self.playlists.remove(&p);
            self.machines.jukebox_playback(w, p, false);
            if let Some(rec) = self.furnishings.records.remove(&p) {
                self.drop_stack(center(p), Stack::one(rec.disc));
            }
        }
    }
}
