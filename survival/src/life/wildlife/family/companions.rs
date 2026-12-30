//! Commands and trust are checked against the live hand and player ID.
//! An offered meal may still be accepted from a visitor.
use super::*;
use brain::Focus;

impl Life {
    /// The local slot uses zero until its first tame. Guests always have
    /// nonzero numbers. Older saves may still have local relationships
    /// in a dimension that was parked during the first tame.
    pub fn restore_local_records(&mut self, owner: u64) {
        if owner != 0 {
            self.families.assign_solo_owner(owner);
            self.recovery.assign_solo_owner(owner);
            self.library.assign_solo_author(owner);
            self.relics.assign_solo_claims(owner);
        }
    }

    pub(super) fn bond_to(&mut self, id: u64, a: &mut Explorer) {
        if a.owner == 0 {
            a.owner = mix(self.time ^ id ^ 49311).max(1);
            // A local player can tame their first pet while seated.
            if let Some(Ride::Cushion(p)) = a.mount
                && let Some(seat) = self.furnishings.cushions.get_mut(&p)
                && seat.rider == Some(0)
            {
                seat.rider = Some(a.owner);
            }
            self.families.assign_solo_owner(a.owner);
            self.recovery.assign_solo_owner(a.owner);
            self.restore_local_records(a.owner);
            self.assign_solo_hero(a.owner);
        }
        self.environment.owner.insert(id, a.owner);
    }

    fn interrupt_companion(&mut self, id: u64) {
        if let Some(b) = self.brains.get_mut(&id)
            && b.kind == Creature::Wolf
        {
            // A new order cancels the pursuit, without magically drying
            // the coat, clearing recoil or granting an extra attack.
            b.plan = Plan::wait(Goal::Rest, b.plan.destination).until(self.time);
            b.next_thought = self.time;
            b.defend = None;
            b.protect = None;
            b.alarm = None;
            b.navigation.clear_route();
        } else {
            self.brains.remove(&id);
        }
    }

    pub(in crate::life) fn command_pet(&mut self, id: u64) {
        if !self.environment.sitting.insert(id) {
            self.environment.sitting.remove(&id);
        }
        // Discard the old pursuit before another contact can land.
        self.interrupt_companion(id);
    }

    pub(in crate::life) fn notify_parrot_loss(&mut self, a: &mut Explorer) {
        let mut lost = false;
        for (tick, owner) in self.parrot_losses.values_mut() {
            if *owner == Some(a.owner) && self.time.wrapping_sub(*tick) <= 1 {
                *owner = None;
                lost = true;
            }
        }
        if lost
            && matches!(
                a.interaction.message(self.time),
                None | Some(
                    Feedback::Hold
                        | Feedback::Tamed
                        | Feedback::Taming
                        | Feedback::Fed
                        | Feedback::FedSittingWolf
                )
            )
        {
            a.interaction.tell(Feedback::ParrotLost, self.time);
        }
    }

    pub(in crate::life) fn companion_use(
        &mut self,
        w: &mut World,
        feet: Point,
        a: &mut Explorer,
        slot: usize,
        index: usize,
    ) -> bool {
        use Creature::*;
        let e = &self.entities[index];
        let (Body::Creature(kind) | Body::Young(kind)) = e.body else {
            return false;
        };
        if !kind.companion() && kind != Ocelot {
            return false;
        }
        let hand = a.held(slot);
        if e.health == 0 || a.vitals.health == 0 || hand.is_some_and(|s| !s.valid()) {
            return true;
        }
        let id = e.id;
        let held = hand.map_or(0, |s| s.id);
        let meal = hand.is_some_and(|s| kind.accepts_food_stack(s));
        // Unlike equipment, these offerings have no metadata variants.
        if hand.is_some_and(|s| {
            ((meal || matches!(s.id, 352 | 357)) && s.meta != 0) || (s.id == 351 && s.meta > 15)
        }) {
            return true;
        }
        if kind == Parrot && held == 357 {
            consume(a.held_mut(slot));
            a.journal.use_item(held);
            // This interaction is a lethal player hit. The ordinary death pass
            // consumes credit and pays the drops and experience exactly once.
            a.journal.kills = a.journal.kills.saturating_add(1);
            self.recent_hits.remember(id, self.time);
            self.flowers.rose_mobs.remove(&id);
            self.machines
                .vibrate_from(w, cell(e.at), self.time, 15, Some(a.owner));
            self.entities[index].health = 0;
            self.parrot_losses
                .insert(id, (self.time, self.environment.owner.get(&id).copied()));
            self.notify_parrot_loss(a);
            return true;
        }
        if kind == Ocelot
            && (!meal
                || self.families.trust.contains_key(&id)
                || dist(feet, e.at) >= 9.
                || !self.brains.get(&id).is_some_and(|b| {
                    b.plan.goal == Goal::Follow && b.plan.focus == Some(Focus::Player(a.owner))
                }))
        {
            // Ordinary feeding is still available without an approach.
            return false;
        }
        let Some(&owner) = self.environment.owner.get(&id) else {
            if kind == Wolf {
                if held != 352 {
                    return false;
                }
                if self
                    .environment
                    .angry
                    .get(&id)
                    .is_some_and(|&end| end > self.time)
                    || self
                        .brains
                        .get(&id)
                        .is_some_and(|b| b.wolf_pose(self.time).2)
                {
                    return true;
                }
            } else if !meal {
                return false;
            }
            consume(a.held_mut(slot));
            a.journal.use_item(held);
            if matches!(kind, Cat | Parrot) {
                self.pet_meals.insert(id, self.time);
            }
            if !mix(self.time ^ id).is_multiple_of(if kind == Parrot { 10 } else { 3 }) {
                a.interaction.tell(Feedback::Taming, self.time);
                return true;
            }
            if kind == Ocelot {
                self.families.trust.insert(id, [a.owner; 2]);
            } else {
                self.bond_to(id, a);
                if kind == Wolf {
                    self.entities[index].health = TAMED_WOLF_HEALTH;
                }
                if kind != Parrot
                    && !(kind == Wolf && terrain::water(at(w, cell(self.entities[index].at))))
                {
                    self.environment.sitting.insert(id);
                }
            }
            self.interrupt_companion(id);
            self.environment.angry.remove(&id);
            self.wild_since.remove(&id);
            self.affection.insert(id, self.time + 24);
            a.interaction.tell(Feedback::Tamed, self.time);
            return true;
        };
        if meal && kind != Parrot {
            return false;
        }
        if owner != a.owner {
            if matches!(held, 0 | 352)
                || hand.and_then(Stack::dye_color).is_some()
                || (kind == Wolf && matches!(held, 359 | 702 | 703))
            {
                a.interaction.tell(Feedback::NotOwner, self.time);
                return true;
            }
            return false;
        }
        if kind == Parrot {
            let bird = Mob::unowned(kind, e.at, false);
            if !terrain::floor_here(w, bird).is_some_and(|y| (e.at[1] - y).abs() < 0.001) {
                return false;
            }
        } else if let Some(dye) = hand.and_then(Stack::dye_color)
            && self.families.collars.get(&id).copied().unwrap_or(1) != dye
        {
            if dye == 1 {
                self.families.collars.remove(&id);
            } else {
                self.families.collars.insert(id, dye);
            }
            consume(a.held_mut(slot));
            a.journal.use_item(held);
            a.interaction.tell(Feedback::Dyed, self.time);
            return true;
        }
        if kind == Wolf && self.wolf_gear_use(a, slot, index) {
            return true;
        }
        self.command_pet(id);
        true
    }
}
