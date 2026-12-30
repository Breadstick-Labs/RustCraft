use super::*;
pub(super) mod conditions;
mod slots;
pub(super) mod wear;
use crate::vitals::Impact;
use crate::{
    alchemy::{BrewingStand, Dose, Effect, Formula, active_effects, add_effect, age_effects},
    enchant,
};

#[derive(Clone, Copy)]
enum Protection {
    Standard(u8),
    Fireball,
}

impl Protection {
    fn fire(self) -> bool {
        matches!(self, Self::Standard(1) | Self::Fireball)
    }

    fn bonus(self, gear: &Gear) -> u8 {
        match self {
            Self::Standard(0) => 0,
            Self::Standard(2) => 3 * gear.armor_enchantment(2),
            Self::Standard(special) => 2 * gear.armor_enchantment(special),
            Self::Fireball => 2 * (gear.armor_enchantment(1) + gear.armor_enchantment(4)),
        }
    }
}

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
        298..=301 if hand.leather_tint().is_some() && level > 0 => {
            ("wash leather armor", Some((level - 1, hand.id)))
        }
        298..=301 if hand.leather_tint().is_some() => ("Cauldron empty", None),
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

/// A wash edits one physical item in every mode. Use the same result
/// both at the cauldron and when deciding whether Creative should refill.
pub(super) fn washed(hand: Stack) -> Option<Stack> {
    match hand.id {
        4338..=4353 => Some(Stack { id: 4337, ..hand }),
        512 if hand.meta != 0 => Some(Stack::one(512)),
        298..=301 => hand.without_leather_tint(),
        703 if hand.wolf_tint().is_some() => Some(hand.without_wolf_tint()),
        4257..=4272 => hand.wash_banner(),
        _ => None,
    }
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
    #[serde(default, deserialize_with = "slots::read_armor")]
    pub armor: [Option<Stack>; 4],
    pub effects: Vec<Dose>,
    pub stand: Option<BrewingStand>,
    absorption: Option<conditions::Absorption>,
    #[serde(default, deserialize_with = "slots::read_offhand")]
    pub offhand: Option<Stack>,
    // Set by the host on every room validation. Older worlds retain the
    // original level-only table even when opened by a current client.
    #[serde(default)]
    lapis_required: bool,
}

impl Gear {
    /// The world controls offer eligibility even when a Creative player
    /// owes no lapis. This flag is refreshed on every table validation.
    pub fn can_enchant_books(&self) -> bool {
        self.lapis_required
    }

    /// Project the current offer without spending levels or advancing the
    /// nonce. Keep the level check separate to allow unaffordable previews.
    pub fn enchant_preview(&self, index: u8, target: Option<Stack>) -> Option<Stack> {
        let mut stack = target?;
        if !stack.valid() || stack.count != 1 || stack.spells().0 != 0 {
            return None;
        }
        let cost = *self.offers.get(usize::from(index))?;
        let seed = self.nonce ^ u64::from(index);
        let marks = if self.lapis_required {
            enchant::table_roll(stack.id, cost, seed)?
        } else {
            enchant::roll(stack.id, cost, seed)?
        };
        if stack.id == 340 {
            return Stack::checked(403, marks.book_data()?, 1);
        }
        stack.durability()?;
        stack.enchant(marks);
        (stack.valid() && stack.spells() == marks).then_some(stack)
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

    pub(super) fn refresh_offers(
        &mut self,
        w: &mut World,
        p: Cell,
        journey: &crate::travel::Journey,
    ) {
        self.lapis_required = journey.fields_rules(w.generator());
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

    #[cfg(test)]
    pub(crate) fn assert_xp(&self, points: u32) {
        let mut expected = Self::default();
        expected.gain(points);
        assert_eq!(
            (self.levels, self.progress),
            (expected.levels, expected.progress),
            "expected {points} XP"
        );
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

    fn armor_cost(&self, hit: f32) -> f32 {
        let toughness: u8 = self
            .armor
            .iter()
            .flatten()
            .map(|s| s.armor_toughness())
            .sum();
        let armor = f32::from(self.armor_points());
        let protection = (armor - 4. * hit / (8. + f32::from(toughness))).clamp(armor / 5., 20.);
        hit * (1. - protection / 25.)
    }

    pub(super) fn reduce_damage(
        &mut self,
        damage: f32,
        special: u8,
        physical: bool,
        seed: u64,
    ) -> Impact {
        self.mitigate(damage, Protection::Standard(special), physical, seed)
    }

    fn mitigate(
        &mut self,
        damage: f32,
        protection: Protection,
        physical: bool,
        seed: u64,
    ) -> Impact {
        if damage == 0. {
            return Impact::default();
        }
        let damage = if physical {
            // The protection enchantment type selects the later magic reduction.
            // Every armor-reducible hit first pays the same toughness-adjusted cost.
            let cost = self.armor_cost(damage);
            for (slot, piece) in self.armor.iter_mut().enumerate() {
                // Gliders wear only during flight, never as body armor.
                if piece.is_some_and(|s| s.id == 842)
                    || protection.fire() && piece.is_some_and(Stack::resists_fire)
                {
                    continue;
                }
                wear::damage(piece, (damage / 4.).max(1.) as u16, seed, slot);
            }
            // Settle any fraction saved by the integer-health format once.
            cost + f32::from(std::mem::take(&mut self.remainders.armor)) / 25.
        } else {
            damage
        };
        let magic = (self.armor_enchantment(0) + protection.bonus(self)).min(20);
        let remaining = self.resistance(damage) * (1. - f32::from(magic) / 25.);
        Impact {
            damage: self.spend_absorption(remaining),
            physical,
        }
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
    pub fn enchant_lapis_costs(&self) -> [u8; 3] {
        if self.gear.lapis_required && self.mode != crate::progress::Mode::Creative {
            [1, 2, 3]
        } else {
            [0; 3]
        }
    }

    pub fn lapis_count(&self) -> u16 {
        let items = &self.pack.items;
        items
            .bag
            .iter()
            .chain(&items.belt)
            .flatten()
            .filter(|s| s.id == 775 && s.valid())
            .map(|s| u16::from(s.count))
            .sum()
    }

    // Only called after all other offer checks. Count the whole payment
    // before consuming, and leave the selected belt stacks until last.
    fn pay_lapis(&mut self, index: u8) -> bool {
        let mut needed = self.enchant_lapis_costs()[usize::from(index)];
        if needed == 0 {
            return true;
        }
        if self.lapis_count() < u16::from(needed) {
            return false;
        }
        let items = &mut self.pack.items;
        for slot in items.bag.iter_mut().chain(&mut items.belt) {
            if let Some(stack) = slot
                && stack.id == 775
                && stack.valid()
            {
                let paid = needed.min(stack.count);
                needed -= paid;
                stack.count -= paid;
                if stack.count == 0 {
                    *slot = None;
                }
                if needed == 0 {
                    break;
                }
            }
        }
        true
    }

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
        self.receive_hit(
            f32::from(damage),
            Protection::Standard(protection),
            physical,
        )
    }

    pub(super) fn contact_hit(&mut self, damage: f32) -> bool {
        self.receive_hit(damage, Protection::Standard(0), true)
    }

    pub(super) fn fireball_hit(&mut self, damage: u8) -> bool {
        self.receive_hit(f32::from(damage), Protection::Fireball, true)
    }

    fn receive_hit(&mut self, damage: f32, protection: Protection, physical: bool) -> bool {
        if self.mode == crate::progress::Mode::Creative {
            return false;
        }
        // Standing on a heat source bypasses a guard but still uses armor.
        let damage =
            if physical && !matches!(protection, Protection::Standard(1)) && self.blocking() {
                (damage / 2.).ceil()
            } else {
                damage
            };
        let accepted = self.vitals.accept_hit(damage);
        if accepted > 0. {
            self.gear.infested_hit(self.owner, self.vitals.health);
        }
        let seed = self.armor_seed();
        let damage = self.gear.mitigate(accepted, protection, physical, seed);
        self.take_damage(damage);
        accepted > 0.
    }
    pub fn reset_fall(&mut self) {
        self.marks
            .interrupt(self.gear.active(Effect::Levitation).is_some());
        self.last_height = None;
        self.wind_height = None;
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
            a.achieve(crate::progress::Goal::AxolotlAssist);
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
        self.effect_goals(a);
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
        let held = a.held(slot);
        if let (Station::Pack, Some(Command::Click(Slot::Offhand, right))) = (&a.station, cmd) {
            if a.pack
                .cursor
                .is_some_and(|s| !super::transfers::accepts(Slot::Offhand, s))
            {
                return true;
            }
            crate::Pack::deposit(
                Slot::Offhand,
                &mut a.pack.cursor,
                &mut a.gear.offhand,
                right,
            );
            return true;
        }
        if let (Station::Pack, Some(Command::Click(Slot::Armor(i), right))) = (&a.station, cmd) {
            if let Some(dest) = a.gear.armor.get_mut(usize::from(i))
                && a.pack
                    .cursor
                    .is_none_or(|s| super::transfers::accepts(Slot::Armor(i), s))
            {
                let old = *dest;
                crate::Pack::deposit(Slot::Armor(i), &mut a.pack.cursor, dest, right);
                if old != *dest {
                    self.machines.vibrate_from(
                        w,
                        cell(aim.feet),
                        self.time,
                        if dest.is_some() { 5 } else { 4 },
                        Some(a.owner),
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
                        && crate::Pack::deposit(s, &mut a.pack.cursor, target, right)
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
                let table = *p;
                if nonce == a.gear.nonce
                    && prices == a.gear.offers
                    && target == a.pack.cursor
                    && let Some(stack) = a.gear.enchant_preview(index, target)
                    && let Some(&cost) = a.gear.offers.get(usize::from(index))
                    && a.gear.levels >= u32::from(cost)
                    && a.pay_lapis(index)
                {
                    a.pack.cursor = Some(stack);
                    a.gear.spend_levels(cost);
                    a.gear.nonce = a.gear.nonce.wrapping_add(1);
                    a.gear.refresh_offers(w, table, &a.journey);
                    a.achieve(crate::progress::Goal::Enchant);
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
            let mut hand = held;
            let equipped =
                crate::Pack::deposit(Slot::Armor(0), &mut hand, &mut a.gear.armor[0], false);
            *a.held_mut(slot) = hand;
            return equipped;
        }
        if self.bottle_dragon_breath(a, aim) {
            return true;
        }
        if let Some((h, p)) = aim.hit {
            let igniting = held.is_some_and(|s| ignition::igniter(s.id));
            if igniting
                && (held.is_none_or(|s| !s.valid())
                    || dist(aim.feet, center(h)) > 36.
                    || (0..3).map(|i| u64::from(h[i].abs_diff(p[i]))).sum::<u64>() != 1)
            {
                return true;
            }
            let block = at(w, h);
            // A soaked or already lit cluster consumes the ignition attempt
            // without placing fire next to it or wearing out the tool.
            if let Some((count, lit)) = block.candle() {
                if igniting {
                    if let Some(next) = block.ignite_candle()
                        && self.change(w, h, next)
                    {
                        a.finish_ignition(slot, self.time);
                        out.changed = Some(h);
                    }
                    return true;
                }
                if held.is_none() && lit && !a.sneaking_with_item(slot, player) {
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
                    *a.held_mut(slot) = Some(Stack::one(374));
                }
                self.machines
                    .vibrate_from(w, h, self.time, 11, Some(a.owner));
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
                    && (!matches!(hand.id, 326 | 327 | 374) || hand.meta == 0)
                    && self.change(w, h, next)
                {
                    a.journal.use_item(hand.id);
                    out.changed = Some(h);
                    if let Some(result) = washed(hand) {
                        if hand.count == 1 {
                            *a.held_mut(slot) = Some(result);
                        } else {
                            consume(a.held_mut(slot));
                            if let Some(extra) = a.pack.items.insert(result) {
                                self.drop_stack(aim.feet, extra);
                            }
                        }
                    } else {
                        self.fill_container(a, slot, aim.feet, Stack::one(item));
                        match (hand.id, item) {
                            (325, 326) | (374, 373) => {
                                a.interaction.tell(Feedback::DrewWater, self.time);
                            }
                            (326, 325) | (373, 374) => {
                                a.interaction.tell(Feedback::PouredWater, self.time);
                            }
                            _ => {}
                        }
                    }
                }
                return true;
            }
            if block.launch_id() == 117 && !a.sneaking_with_item(aim.slot, player) {
                if dist(aim.feet, center(h)) <= super::interactions::STATION_REACH_SQUARED {
                    self.stand(h);
                    a.station = Station::Brew(h);
                }
                return true;
            }
            if block == Block::EnchantingTable && !a.sneaking_with_item(aim.slot, player) {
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
                (_, Block::Tnt | Block::UnstableTnt) if igniting => {
                    if self.machines.prime_from(w, h, self.time, Some(a.owner)) {
                        a.finish_ignition(slot, self.time);
                        out.changed = Some(h);
                    }
                    return true;
                }
                _ if igniting => {
                    if block == Block::Obsidian
                        && let Some(origin) = self.light_gate(w, p)
                    {
                        a.finish_ignition(slot, self.time);
                        out.changed = Some(origin);
                    } else if aim.can_place
                        && crate::environment::can_light_fire(w, p)
                        && self.change(w, p, Block::Fire)
                    {
                        a.finish_ignition(slot, self.time);
                        out.changed = Some(p);
                    }
                    return true;
                }
                (Some(374), source) if source.water_material() == Block::Water => {
                    if let Some(glass) = held.filter(|s| s.valid() && s.meta == 0) {
                        self.fill_container(a, slot, aim.feet, Stack::one(373));
                        a.journal.use_item(glass.id);
                        a.interaction.tell(Feedback::DrewWater, self.time);
                    }
                    return true;
                }
                (_, bed) if bed.is_straw_bed() && !w.generator().is_overworld() => {
                    if self.change(w, h, Block::Air) {
                        out.changed = Some(h);
                    }
                    return true;
                }
                _ => {}
            }
        }
        false
    }
}
