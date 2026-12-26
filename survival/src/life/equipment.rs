use super::*;
pub(super) mod conditions;
use crate::{
    alchemy::{BrewingStand, Dose, Effect, Formula, active_effects, add_effect, age_effects},
    enchant,
};
use rustcraft_voxel::portals;

pub(super) fn can_turn_to_mud(block: Block) -> bool {
    matches!(block, Block::Dirt | Block::CoarseDirt | Block::RootedDirt)
}

// A water bucket fills the vessel to capacity, including a partial fill.
// Consume even a refused press so it cannot drink the bottle or spill
// the bucket against the neighboring face.
struct CauldronUse {
    hint: &'static str,
    exchange: Option<(Block, u16)>,
}

fn cauldron_use(block: Block, hand: Stack) -> Option<CauldronUse> {
    // A manually poured lava bucket replaces the old contents. A drip
    // from a stalactite, in contrast, requires an empty vessel.
    if hand.id == 327 && block.cauldron_fill().is_some() && block != Block::LavaCauldron {
        return Some(CauldronUse {
            hint: "fill cauldron with lava",
            exchange: Some((Block::LavaCauldron, 325)),
        });
    }
    if block == Block::LavaCauldron {
        let (hint, exchange) = match hand.id {
            325 => ("collect lava", Some((Block::Cauldron, 327))),
            326 => ("replace lava with water", Some((Block::CauldronFull, 325))),
            327 => ("Cauldron full", None),
            652 => (
                "replace lava with powder snow",
                Some((Block::PowderCauldronFull, 325)),
            ),
            374 => ("Cannot collect lava in a bottle", None),
            _ => return None,
        };
        return Some(CauldronUse { hint, exchange });
    }
    if block == Block::Cauldron && hand.id == 652 {
        return Some(CauldronUse {
            hint: "fill cauldron with powder snow",
            exchange: Some((Block::PowderCauldronFull, 325)),
        });
    }
    if let Some(level) = block.powder_level() {
        // A full bucket targets the adjacent face even for a partial basin.
        return (hand.id == 325).then_some(CauldronUse {
            hint: if level == 3 {
                "collect powder snow"
            } else {
                "Wait for more snow"
            },
            exchange: (level == 3).then_some((Block::Cauldron, 652)),
        });
    }
    let level = block.cauldron_level()?;
    let (hint, exchange) = match hand.id {
        325 if level == 3 => ("fill bucket", Some((0, 326))),
        325 => ("Fill the cauldron to draw a bucket", None),
        326 if level < 3 => ("fill cauldron", Some((3, 325))),
        326 => ("Cauldron full", None),
        373 if hand.meta == 0 && level < 3 => ("add water", Some((level + 1, 374))),
        373 if hand.meta == 0 => ("Cauldron full", None),
        374 if level > 0 => ("fill bottle", Some((level - 1, 373))),
        374 => ("Cauldron empty", None),
        4257..=4272 if level > 0 && hand.wash_banner().is_some() => {
            ("wash banner", Some((level - 1, hand.id)))
        }
        4338..=4353 if level > 0 => ("wash shulker box", Some((level - 1, 4337))),
        512 if hand.valid() && hand.meta != 0 && level > 0 => {
            ("wash horse armor", Some((level - 1, 512)))
        }
        512 if hand.valid() && hand.meta != 0 => ("Cauldron empty", None),
        703 if hand.wolf_tint().is_some() && level > 0 => {
            ("wash wolf armor", Some((level - 1, 703)))
        }
        703 if hand.wolf_tint().is_some() => ("Cauldron empty", None),
        _ => return None,
    };
    Some(CauldronUse {
        hint,
        exchange: exchange.map(|(level, id)| (Block::cauldron(level), id)),
    })
}

pub fn cauldron_hint(block: Block, hand: Stack, press: &str) -> Option<String> {
    let action = cauldron_use(block, hand)?;
    Some(if action.exchange.is_some() {
        format!("{press} to {}", action.hint)
    } else {
        action.hint.into()
    })
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Gear {
    pub levels: u32,
    #[serde(rename = "armor_remainder", with = "conditions::stored")]
    remainders: conditions::Remainders,
    pub progress: u32,
    pub nonce: u64,
    pub offers: [u8; 3],
    pub armor: [Option<Stack>; 4],
    pub effects: Vec<Dose>,
    pub stand: Option<BrewingStand>,
    absorption: Option<conditions::Absorption>,
}
impl Gear {
    /// Project the current offer without spending levels or advancing the
    /// nonce. Keep the level check separate to allow unaffordable previews.
    pub fn enchant_preview(&self, index: u8, target: Option<Stack>) -> Option<Stack> {
        let mut stack = target?;
        if !stack.valid()
            || stack.count != 1
            || stack.spells().0 != 0
            || stack.durability().is_none()
        {
            return None;
        }
        let cost = *self.offers.get(usize::from(index))?;
        stack.enchant(enchant::roll(
            stack.id,
            cost,
            self.nonce ^ u64::from(index),
        )?);
        Some(stack)
    }

    /// Snapshot the entire menu as well as the cursor. The host may have
    /// refreshed this actor or received another inventory command in flight.
    pub fn enchant_command(&self, index: u8, target: Option<Stack>) -> Command {
        Command::EnchantOffer {
            index,
            nonce: self.nonce,
            prices: self.offers,
            target,
        }
    }

    pub(super) fn refresh_offers(&mut self, w: &mut World, p: Cell) {
        self.offers = enchant::offers(w.seed() ^ self.nonce, shelves(w, p));
    }

    fn level_size(&self) -> u32 {
        7 + self.levels.saturating_mul(7) / 2
    }

    pub(super) fn spend_levels(&mut self, cost: u8) {
        // Preserve progress as a fraction of the new, shorter level. Raw
        // leftover points could grant several levels on the next XP gain.
        let before = self.level_size();
        self.levels -= u32::from(cost);
        self.progress = (u64::from(self.progress.min(before - 1)) * u64::from(self.level_size())
            / u64::from(before)) as u32;
    }

    pub fn gain(&mut self, amount: u32) {
        self.progress = self.progress.saturating_add(amount);
        while self.progress >= self.level_size() {
            self.progress -= self.level_size();
            self.levels += 1;
        }
    }
    pub fn active(&self, e: Effect) -> Option<u8> {
        self.effects
            .iter()
            .find(|d| d.effect == e && d.ticks > 0)
            .map(|d| d.amplifier)
            .or_else(|| {
                (matches!(
                    e,
                    Effect::WaterBreathing | Effect::NightVision | Effect::Haste
                ) && self
                    .effects
                    .iter()
                    .any(|d| d.effect == Effect::ConduitPower && d.ticks > 0))
                .then_some(0)
            })
    }
    pub fn armor_enchantment(&self, id: u8) -> u8 {
        self.armor
            .iter()
            .flatten()
            .map(|s| s.spells().level(id))
            .sum()
    }
    pub fn armor_points(&self) -> u8 {
        self.armor
            .iter()
            .flatten()
            .map(|s| crate::equipment(s.id).armor)
            .sum::<u8>()
            .min(20)
    }
    pub fn knockback_scale(&self) -> f32 {
        let resistance: u8 = self
            .armor
            .iter()
            .flatten()
            .map(|s| s.knockback_resistance())
            .sum();
        1. - f32::from(resistance) / 10.
    }

    fn contact_cost(&self, damage: u8) -> u16 {
        let toughness: u8 = self
            .armor
            .iter()
            .flatten()
            .map(|s| s.armor_toughness())
            .sum();
        let armor = f32::from(self.armor_points());
        let hit = f32::from(damage);
        let protection = (armor - 4. * hit / (8. + f32::from(toughness))).clamp(armor / 5., 20.);
        // Keep the persisted remainder in twenty-fifths of a health point.
        (hit * (25. - protection)).round() as u16
    }

    pub(super) fn reduce_damage(&mut self, damage: u8, special: u8, physical: bool) -> u8 {
        if damage == 0 {
            return 0;
        }
        let damage = if physical {
            let cost = if special == 0 {
                self.contact_cost(damage)
            } else {
                u16::from(damage) * u16::from(25 - self.armor_points())
            };
            let numerator = cost + u16::from(self.remainders.armor);
            self.remainders.armor = (numerator % 25) as u8;
            for piece in &mut self.armor {
                wear_tool(piece, u16::from((damage / 4).max(1)));
            }
            (numerator / 25) as u8
        } else {
            damage
        };
        let magic = (self.armor_enchantment(0)
            + if special == 0 {
                0
            } else {
                2 * self.armor_enchantment(special)
            })
        .min(20);
        let remaining = (u32::from(damage) * u32::from(25 - magic)).div_ceil(25) as u8;
        let remaining = self.resistance(remaining);
        self.spend_absorption(remaining)
    }
    pub(crate) const STRENGTH: u8 = 3;
    pub(crate) const SPEED_PERCENT: u8 = 20;
    pub(crate) const SLOW_PERCENT: u8 = 15;

    pub fn strength(&self) -> u8 {
        self.active(Effect::Strength)
            .map_or(0, |n| Self::STRENGTH * (n + 1))
    }
    pub fn speed(&self) -> f32 {
        let speed = self.active(Effect::Speed).map_or(0., |n| {
            f32::from(Self::SPEED_PERCENT) / 100. * f32::from(n + 1)
        });
        let slow = self.active(Effect::Slowness).map_or(0., |n| {
            f32::from(Self::SLOW_PERCENT) / 100. * f32::from(n + 1)
        });
        (1. + speed - slow).max(0.1) * (1. - f32::from(self.frost()) / 280.)
    }
}
impl Explorer {
    pub(super) fn frost_walker(&self) -> Option<(u16, u8)> {
        let boots = self.gear.armor[3]?;
        let level = boots.frost_walker_boots();
        (level != 0 && boots.valid()).then_some((boots.id, level))
    }

    pub(super) fn brew_edited(&mut self, stand: &mut BrewingStand) {
        stand.contents_changed();
        // validate_station captured the live contents before this command.
        // Count withdrawals, including a reverse swap and duplicate doses.
        // Rearranging the stand itself gives no player a potion.
        let copies = |b: &BrewingStand, stack: Stack| {
            b.bottles.iter().filter(|s| **s == Some(stack)).count()
        };
        if let Some(before) = &self.gear.stand {
            for &s in before.bottles.iter().flatten() {
                if crate::alchemy::flask(s) && copies(before, s) > copies(stand, s) {
                    self.journal.award(crate::progress::Goal::LocalBrewery);
                    if Formula::read(s)
                        .is_some_and(|(formula, form)| formula.doses(form).next().is_some())
                    {
                        self.journal.award(crate::progress::Goal::Potion);
                    }
                }
            }
        }
        self.gear.stand = Some(stand.clone());
    }

    /// A repeated contact during hurt recovery can only apply damage in excess
    /// of the previous hit. Durability is taken from each equipped piece once.
    pub fn hurt(&mut self, damage: u8, protection: u8, physical: bool) {
        self.apply_hit(damage, protection, physical);
    }

    // A blow can land while armor absorbs its entire cost in health.
    pub(super) fn apply_hit(&mut self, damage: u8, protection: u8, physical: bool) -> bool {
        if self.mode == crate::progress::Mode::Creative {
            return false;
        }
        let damage = if physical && self.blocking() {
            damage.div_ceil(2)
        } else {
            damage
        };
        let accepted = self.vitals.accept_hit(damage, physical);
        if accepted > 0 {
            self.gear.infested_hit(self.owner, self.vitals.health);
        }
        let damage = self.gear.reduce_damage(accepted, protection, physical);
        self.vitals.lose_health(damage);
        accepted > 0
    }
    pub fn reset_fall(&mut self) {
        self.last_height = None;
        self.progress = 0.;
        self.mining = None;
    }
    pub(super) fn apply(&mut self, d: Dose) {
        if self.vitals.health == 0 {
            return;
        }
        match d.effect {
            Effect::Healing => self.vitals.heal(4 << d.amplifier),
            Effect::Harming => {
                if self.mode != crate::progress::Mode::Creative {
                    self.hurt(6 << d.amplifier, 0, false);
                }
            }
            _ => self.gear.absorb(d, true),
        }
    }

    pub(super) fn tick_food_effects(&mut self) {
        if self.vitals.health == 0 || self.mode == crate::progress::Mode::Creative {
            return;
        }
        if let Some(level) = self.gear.active(Effect::Hunger) {
            self.vitals.exhaust(0.005 * (1. + f32::from(level)));
        }
        if let Some(level) = self.gear.active(Effect::Saturation) {
            self.vitals.eat_meal(level.saturating_add(1), 1., true);
        }
    }
}
fn shelves(w: &mut World, [x, y, z]: Cell) -> u8 {
    let mut count = 0;
    for dx in -2i32..=2 {
        for dz in -2i32..=2 {
            if dx.abs().max(dz.abs()) != 2 {
                continue;
            }
            // The ring is two blocks from the table with a clear gap at both heights.
            if (0..2).any(|dy| w.get(x + dx.signum(), y + dy, z + dz.signum()) != Block::Air) {
                continue;
            }
            for dy in 0..2 {
                if w.get(x + dx, y + dy, z + dz) == Block::Bookshelf {
                    count += 1;
                }
            }
        }
    }
    count.min(30)
}
impl Life {
    pub(super) fn stand(&mut self, p: Cell) -> &mut BrewingStand {
        let index = self
            .brewing
            .iter()
            .position(|v| v.0 == p)
            .unwrap_or_else(|| {
                self.brewing.push((p, Default::default()));
                self.brewing.len() - 1
            });
        &mut self.brewing[index].1
    }
    pub(super) fn tick_effects(&mut self, a: &mut Explorer, feet: Point) {
        a.tick_food_effects();
        self.tick_body_effects(a, feet, false, false);
    }
    pub(super) fn tick_body_effects(
        &mut self,
        a: &mut Explorer,
        feet: Point,
        hot: bool,
        powder: bool,
    ) {
        let assists = self.pond_support(a.owner, feet);
        if assists > 0 && a.vitals.health > 0 {
            self.afflictions.lift_fatigue(a.owner);
            for _ in 0..assists {
                let previous = active_effects(&a.gear.effects)
                    .find(|d| d.effect == Effect::Regeneration)
                    .map_or(0, |d| d.ticks);
                if previous >= 2400 {
                    break;
                }
                a.apply(Dose {
                    effect: Effect::Regeneration,
                    ticks: (previous + 100).min(2400),
                    amplifier: 0,
                    splash: false,
                });
            }
        }
        let creative = a.mode == crate::progress::Mode::Creative;
        let damage = a.gear.chill(hot || a.vitals.fire_ticks > 0, powder);
        if !creative {
            if damage > 0 {
                a.hurt(damage, 0, false);
            }
            // Cave spider bites have a separate saved timer. Only the
            // strongest, longest active poison can pulse before both age.
            let mut poison = Dose {
                effect: Effect::Poison,
                ticks: a.poison,
                amplifier: 0,
                splash: false,
            };
            for d in active_effects(&a.gear.effects) {
                match d.effect {
                    Effect::Regeneration if d.pulse(50) => a.vitals.heal(1),
                    Effect::Poison if d.amplifier > 0 || d.ticks > poison.ticks => poison = *d,
                    _ => {}
                }
            }
            if poison.ticks > 0 && poison.pulse(25) && a.vitals.health > 1 {
                a.hurt(1, 0, false);
            }
        }
        a.poison = a.poison.saturating_sub(1);
        let fireproof = a.gear.active(Effect::FireResistance).is_some();
        a.gear.age();
        if !creative && !fireproof {
            for hit in &self.impacts {
                if !self.rules.pvp && hit.owner.is_some_and(|owner| owner != a.owner) {
                    continue;
                }
                let radius = if hit.item == 51 {
                    3.5
                } else if hit.item == 377 {
                    1.5
                } else {
                    continue;
                };
                if dist(hit.at, [feet[0], feet[1] + 0.8, feet[2]]) < radius * radius {
                    a.hurt(
                        if hit.item == 51 { 6 } else { 4 },
                        if hit.item == 51 { 3 } else { 4 },
                        true,
                    );
                    a.vitals.fire_ticks = 80;
                }
            }
        }
    }
    // Launch-era test fixtures predate tagged in-flight contents.
    #[cfg(test)]
    pub(super) fn throw_bottle(&mut self, start: Point, dir: Point, meta: u16, owner: Option<u64>) {
        let id = self.throw_item(start, dir, 373, owner);
        self.alchemy.bottles.insert(id, meta);
    }
    pub(super) fn nether_impacts(&mut self, w: &mut World) {
        if !w.generator().is_nether() {
            return;
        }
        let blasts: Vec<_> = self
            .impacts
            .iter()
            .filter(|hit| hit.item == 51)
            .map(|hit| cell(hit.at))
            .collect();
        for p in blasts {
            for dx in -1..=1 {
                for dz in -1..=1 {
                    let q = [p[0] + dx, p[1], p[2] + dz];
                    if matches!(at(w, q), Block::Netherrack | Block::SoulSand) {
                        self.change(w, q, Block::Air);
                    }
                }
            }
        }
    }
    pub(super) fn equipment(
        &mut self,
        w: &mut World,
        a: &mut Explorer,
        aim: Aim,
        cmd: Option<Command>,
        out: &mut Outcome,
        player: Option<&Player>,
    ) -> bool {
        let slot = aim.slot;
        let held = a.pack.items.belt[slot];
        if let (Station::Pack, Some(Command::Click(Slot::Armor(i), right))) = (&a.station, cmd) {
            if let Some(dest) = a.gear.armor.get_mut(usize::from(i))
                && a.pack
                    .cursor
                    .is_none_or(|s| super::transfers::accepts(Slot::Armor(i), s))
            {
                let old = *dest;
                super::transfers::deposit(Slot::Armor(i), &mut a.pack.cursor, dest, right);
                if old != *dest {
                    self.machines.vibrate(
                        w,
                        cell(aim.feet),
                        self.time,
                        if dest.is_some() { 5 } else { 4 },
                        true,
                    );
                }
            }
            return true;
        }
        match (&a.station, cmd) {
            (Station::Brew(p), Some(Command::Click(s, right))) => {
                let b = self.stand(*p);
                if let Slot::Brew(index) = s {
                    if a.pack
                        .cursor
                        .is_some_and(|stack| !super::transfers::accepts(s, stack))
                    {
                        return true;
                    }
                    if let Some(target) = b.slot(index)
                        && super::transfers::deposit(s, &mut a.pack.cursor, target, right)
                    {
                        a.brew_edited(b);
                    }
                } else if matches!(s, Slot::Bag(_) | Slot::Belt(_)) {
                    a.pack.click(s, right, false, None);
                }
                return true;
            }
            // validate_station checked both the table identity and current
            // room before this command. A changed price is a new decision.
            (
                Station::Enchant(p),
                Some(Command::EnchantOffer {
                    index,
                    nonce,
                    prices,
                    target,
                }),
            ) => {
                if nonce == a.gear.nonce
                    && prices == a.gear.offers
                    && target == a.pack.cursor
                    && let Some(stack) = a.gear.enchant_preview(index, target)
                    && let Some(&cost) = a.gear.offers.get(usize::from(index))
                    && a.gear.levels >= u32::from(cost)
                {
                    a.pack.cursor = Some(stack);
                    a.gear.spend_levels(cost);
                    a.gear.nonce = a.gear.nonce.wrapping_add(1);
                    a.gear.refresh_offers(w, *p);
                }
                return true;
            }
            (Station::Enchant(_), Some(Command::Click(s, right))) => {
                if matches!(s, Slot::Belt(_) | Slot::Bag(_)) {
                    a.pack.click(s, right, false, None);
                }
                return true;
            }
            (Station::Closed, Some(Command::Use)) => {}
            _ => return false,
        }
        if aim.hit.is_none()
            && a.gear.armor[0].is_none()
            && let Some(stack) = held
            && matches!(stack.id, 4320..=4326)
            && stack.armor_slot() == Some(0)
        {
            return super::transfers::deposit(
                Slot::Armor(0),
                &mut a.pack.items.belt[slot],
                &mut a.gear.armor[0],
                false,
            );
        }
        if self.bottle_dragon_breath(a, aim) {
            return true;
        }
        if let Some((h, p)) = aim.hit {
            let block = at(w, h);
            // A soaked or already lit cluster consumes the ignition attempt
            // without placing fire next to it or wearing out the tool.
            if let Some((count, lit)) = block.candle() {
                if let Some(flint) = held.filter(|s| s.id == 259) {
                    if flint.valid()
                        && let Some(next) = block.ignite_candle()
                        && self.change(w, h, next)
                    {
                        crate::use_tool(&mut a.pack.items.belt[slot], self.time);
                        a.journal.use_item(259);
                        out.changed = Some(h);
                    }
                    return true;
                }
                if held.is_none() && lit {
                    if self.change(w, h, block.with_candles(count, false, false).unwrap()) {
                        out.changed = Some(h);
                    }
                    return true;
                }
            }
            if block.is_campfire()
                && let Some(hand) = held
                && self.use_campfire(w, a, aim, hand)
            {
                out.changed = Some(h);
                return true;
            }
            if can_turn_to_mud(block)
                && p[1] >= h[1]
                && let Some(water) = held
                && water.valid()
                && matches!(
                    (water.id, water.meta),
                    (373, 0 | 16384) | (crate::alchemy::LINGERING, 0)
                )
                && self.change(w, h, Block::Mud)
            {
                if a.mode != crate::progress::Mode::Creative {
                    a.pack.items.belt[slot] = Some(Stack::one(374));
                }
                self.machines.vibrate(w, h, self.time, 11, true);
                a.journal.use_item(water.id);
                out.changed = Some(h);
                a.interaction.tell(Feedback::PouredWater, self.time);
                return true;
            }
            if let Some(hand) = held
                && let Some(action) = cauldron_use(block, hand)
            {
                if let Some((next, item)) = action.exchange
                    && hand.valid()
                    && (item != 652 || hand == Stack::one(325))
                    && self.change(w, h, next)
                {
                    a.journal.use_item(hand.id);
                    out.changed = Some(h);
                    // Washing removes color from the same piece in any mode.
                    if item == 4337 {
                        a.pack.items.belt[slot] = Some(Stack { id: item, ..hand });
                        return true;
                    }
                    if item == 512 {
                        a.pack.items.belt[slot] = Some(Stack::one(item));
                        return true;
                    }
                    if item == 703 {
                        a.pack.items.belt[slot] = Some(Stack {
                            meta: hand.meta ^ hand.wolf_color_bits(),
                            ..hand
                        });
                        return true;
                    }
                    if item == 652 {
                        a.take_powder(slot);
                        return true;
                    }
                    let washed = hand.wash_banner();
                    if washed.is_none() && !matches!(hand.id, 327 | 652) && item != 327 {
                        a.interaction.tell(
                            if matches!(item, 326 | 373) {
                                Feedback::DrewWater
                            } else {
                                Feedback::PouredWater
                            },
                            self.time,
                        );
                    }
                    if washed.is_some() || a.mode != crate::progress::Mode::Creative {
                        let result = washed.unwrap_or_else(|| Stack::one(item));
                        if hand.count == 1 {
                            a.pack.items.belt[slot] = Some(result);
                        } else {
                            consume(&mut a.pack.items.belt[slot]);
                            if let Some(extra) = a.pack.items.insert(result) {
                                self.drop_stack(aim.feet, extra);
                            }
                        }
                    }
                }
                return true;
            }
            if block.launch_id() == 117 {
                if dist(aim.feet, center(h)) <= super::interactions::STATION_REACH_SQUARED {
                    self.stand(h);
                    a.station = Station::Brew(h);
                }
                return true;
            }
            if block == Block::EnchantingTable {
                if dist(aim.feet, center(h)) <= super::interactions::STATION_REACH_SQUARED {
                    a.station = Station::Enchant(h);
                    a.gear.nonce = a.gear.nonce.wrapping_add(1);
                    // act_from validates the new window and computes prices.
                }
                return true;
            }
            match (held.map(|s| s.id), block) {
                // Using the target takes priority over placing fire on its
                // adjacent face, even if that space is occupied.
                (Some(259), Block::Tnt) => {
                    if self.machines.prime(w, h, self.time) {
                        crate::use_tool(&mut a.pack.items.belt[slot], self.time);
                        a.journal.use_item(259);
                        out.changed = Some(h);
                    }
                    return true;
                }
                (Some(259), _) => {
                    if block == Block::Obsidian
                        && !w.generator().is_end()
                        && let Some(origin) = portals::ignite(w, p)
                    {
                        if !self.gates.contains(&origin) {
                            self.gates.push(origin);
                        }
                        if let Some(field) = portals::active_field(w, origin) {
                            for cell in field {
                                self.environment.mark(cell);
                                self.environment.wake_in(w.generator(), self.time, cell);
                            }
                        }
                        crate::use_tool(&mut a.pack.items.belt[slot], self.time);
                        a.journal.use_item(259);
                        out.changed = Some(origin);
                    } else if aim.can_place
                        && at(w, p) == Block::Air
                        && self.change(w, p, Block::Fire)
                    {
                        crate::use_tool(&mut a.pack.items.belt[slot], self.time);
                        a.journal.use_item(259);
                        out.changed = Some(p);
                    }
                    return true;
                }
                (Some(374), source) if source.water_material() == Block::Water => {
                    let items = &mut a.pack.items;
                    let water = Stack::one(373);
                    if let Some(glass) = held.filter(|s| s.valid() && s.meta == 0) {
                        if a.mode == crate::progress::Mode::Creative {
                            // Keep the glass selected. Do not overwrite the
                            // filled bottle on restoration or flood a full bag.
                            if !items
                                .belt
                                .iter()
                                .chain(&items.bag)
                                .any(|s| *s == Some(water))
                                && items.insert(water).is_none()
                            {
                                a.journal.use_item(glass.id);
                                a.interaction.tell(Feedback::DrewWater, self.time);
                            }
                        } else {
                            if glass.count == 1 {
                                items.belt[slot] = Some(water);
                            } else {
                                consume(&mut items.belt[slot]);
                                if let Some(s) = items.insert(water) {
                                    self.drop_stack(aim.feet, s);
                                }
                            }
                            a.journal.use_item(glass.id);
                            a.interaction.tell(Feedback::DrewWater, self.time);
                        }
                    }
                    return true;
                }
                (_, bed) if bed.is_straw_bed() && !w.generator().is_overworld() => {
                    if self.change(w, h, Block::Air) {
                        out.changed = Some(h);
                    }
                    return true;
                }
                (_, bed) if bed.launch_id() == 26 && !w.generator().is_overworld() => {
                    for x in -2..=2 {
                        for y in -2..=2 {
                            for z in -2..=2 {
                                if x * x + y * y + z * z <= 5 {
                                    let q = [h[0] + x, h[1] + y, h[2] + z];
                                    let block = at(w, q);
                                    if !Block::is_logic_item(block.launch_id())
                                        && !matches!(block.launch_id(), 4389 | 4390)
                                        && !matches!(block, Block::Obsidian | Block::Bedrock)
                                    {
                                        self.change(w, q, Block::Air);
                                    }
                                }
                            }
                        }
                    }
                    a.hurt(14, 3, true);
                    out.changed = Some(h);
                    return true;
                }
                _ => {}
            }
        }
        if let Some(bottle) = held.filter(|s| crate::alchemy::throwable(*s)) {
            let player = player.filter(|p| p.feet == a.aim_anchor(aim.feet));
            let mut source = player.map_or([aim.feet[0], aim.feet[1] + 1.62, aim.feet[2]], |p| {
                p.eye().to_array()
            });
            source[1] -= 0.1;
            let motion = player.map_or([0.; 3], Player::throw_motion);
            self.cast_bottle(source, aim.direction, bottle, Some(a.owner), motion);
            if a.mode != crate::progress::Mode::Creative {
                a.pack.items.belt[slot] = None;
                a.journal.use_item(bottle.id);
            }
            return true;
        }
        false
    }
}
