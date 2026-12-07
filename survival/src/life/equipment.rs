use super::*;
use crate::{
    alchemy::{BrewingStand, Dose, Effect, dose},
    enchant,
};
use rustcraft_voxel::{Generator, portals};

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct Gear {
    pub levels: u32,
    pub progress: u32,
    pub nonce: u64,
    pub offers: [u8; 3],
    pub armor: [Option<Stack>; 4],
    pub effects: Vec<Dose>,
    pub stand: Option<BrewingStand>,
}
impl Gear {
    pub fn gain(&mut self, amount: u32) {
        self.progress = self.progress.saturating_add(amount);
        while self.progress >= 7 + self.levels.saturating_mul(7) / 2 {
            self.progress -= 7 + self.levels.saturating_mul(7) / 2;
            self.levels += 1;
        }
    }
    pub fn active(&self, e: Effect) -> Option<u8> {
        self.effects
            .iter()
            .find(|d| d.effect == e)
            .map(|d| d.amplifier)
    }
    pub fn armor_enchantment(&self, id: u8) -> u8 {
        self.armor
            .iter()
            .flatten()
            .map(|s| s.spells().level(id))
            .sum()
    }
    pub fn mitigate(&self, damage: u8, special: u8, physical: bool) -> u8 {
        const POINTS: [[u8; 4]; 5] = [
            [1, 3, 2, 1],
            [2, 5, 4, 1],
            [2, 6, 5, 2],
            [3, 8, 6, 3],
            [2, 5, 3, 1],
        ];
        let armor: u8 = if physical {
            self.armor
                .iter()
                .flatten()
                .filter(|s| (298..318).contains(&s.id))
                .map(|s| POINTS[usize::from((s.id - 298) / 4)][usize::from((s.id - 298) % 4)])
                .sum()
        } else {
            0
        };
        let magic = (self.armor_enchantment(0)
            + if special == 0 {
                0
            } else {
                2 * self.armor_enchantment(special)
            })
        .min(20);
        (u32::from(damage) * u32::from(25 - armor) * u32::from(25 - magic)).div_ceil(625) as u8
    }
    pub fn strength(&self) -> u8 {
        self.active(Effect::Strength).map_or(0, |n| 3 * (n + 1))
    }
    pub fn speed(&self) -> f32 {
        let speed = self
            .active(Effect::Speed)
            .map_or(0., |n| 0.2 * f32::from(n + 1));
        let slow = self
            .active(Effect::Slowness)
            .map_or(0., |n| 0.15 * f32::from(n + 1));
        (1. + speed - slow).max(0.1)
    }
}
impl Explorer {
    pub fn reset_fall(&mut self) {
        self.last_height = None;
        self.progress = 0.;
        self.mining = None;
    }
    fn apply(&mut self, d: Dose) {
        match d.effect {
            Effect::Healing => {
                self.vitals.health = self.vitals.health.saturating_add(6 << d.amplifier).min(20)
            }
            Effect::Harming => self.vitals.hit(6 << d.amplifier),
            _ => {
                if let Some(old) = self.gear.effects.iter_mut().find(|e| e.effect == d.effect) {
                    if d.amplifier > old.amplifier
                        || (d.amplifier == old.amplifier && d.ticks > old.ticks)
                    {
                        *old = d
                    }
                } else {
                    self.gear.effects.push(d)
                }
            }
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
    fn stand(&mut self, p: Cell) -> &mut BrewingStand {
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
    pub(super) fn nether_spawn(&mut self, w: &mut World, players: &[Point]) {
        if w.generator() != Generator::Nether
            || players.is_empty()
            || !(self.time == 1 || self.time.is_multiple_of(120))
        {
            return;
        }
        let p = cell(players[(self.time / 120) as usize % players.len()]);
        let i = self.time / 120;
        let (x, z) = (
            p[0] + if i & 1 == 0 { 6 } else { -6 },
            p[2] + if i & 2 == 0 { 5 } else { -5 },
        );
        let Some(y) = (4..124)
            .filter(|&y| {
                at(w, [x, y - 1, z]).is_solid()
                    && at(w, [x, y, z]) == Block::Air
                    && at(w, [x, y + 1, z]) == Block::Air
            })
            .min_by_key(|y| y.abs_diff(p[1]))
        else {
            return;
        };
        let fortress = (-2..=2)
            .any(|dx| (-2..=2).any(|dz| at(w, [x + dx, y - 1, z + dz]) == Block::NetherBricks));
        let k = if fortress && i.is_multiple_of(2) {
            Creature::Blaze
        } else {
            [Creature::Ghast, Creature::Pigman, Creature::MagmaCube][i as usize % 3]
        };
        if self.entities.len() < 240
            && !self.entities.iter().any(|e| {
                matches!(e.body,Body::Creature(c) if c==k) && dist(e.at, center([x, y, z])) < 36.
            })
        {
            self.entity(
                center([x, y, z]),
                Body::Creature(k),
                if k == Creature::Ghast { 10 } else { 20 },
            );
        }
    }
    pub(super) fn tick_effects(&mut self, w: &mut World, a: &mut Explorer, feet: Point) {
        for d in &mut a.gear.effects {
            let period = match d.effect {
                Effect::Regeneration => 50,
                Effect::Poison => 25,
                _ => 0,
            } >> d.amplifier;
            if period > 0 && d.ticks.is_multiple_of(period) {
                if d.effect == Effect::Regeneration {
                    a.vitals.health = (a.vitals.health + 1).min(20)
                }
                if d.effect == Effect::Poison && a.vitals.health > 1 {
                    a.vitals.hit(1)
                }
            }
            d.ticks = d.ticks.saturating_sub(1);
        }
        a.gear.effects.retain(|d| d.ticks > 0);
        if let Station::Brew(p) = a.station {
            a.gear.stand = Some(self.stand(p).clone());
        } else {
            a.gear.stand = None;
        }
        if w.generator() == Generator::Nether && self.time.is_multiple_of(40) {
            for e in &self.entities {
                if matches!(e.body, Body::Creature(Creature::Blaze | Creature::Ghast))
                    && dist(e.at, feet) < 144.
                    && a.gear.active(Effect::FireResistance).is_none()
                {
                    let delta = [feet[0] - e.at[0], feet[1] - e.at[1], feet[2] - e.at[2]];
                    if (1..9).all(|i| {
                        !at(
                            w,
                            cell(std::array::from_fn(|n| e.at[n] + delta[n] * i as f32 / 9.)),
                        )
                        .is_solid()
                    }) {
                        a.vitals.hit(a.gear.mitigate(4, 4, true));
                        a.vitals.fire_ticks = 60;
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
    ) -> bool {
        let slot = aim.slot;
        let held = a.pack.items.belt[slot];
        if let (Station::Pack, Some(Command::Click(Slot::Armor(i), right))) = (&a.station, cmd) {
            if let Some(dest) = a.gear.armor.get_mut(usize::from(i))
                && a.pack
                    .cursor
                    .is_none_or(|s| (298..318).contains(&s.id) && (s.id - 298) % 4 == u16::from(i))
            {
                Pack::transfer(&mut a.pack.cursor, dest, right);
            }
            return true;
        }
        match (&a.station, cmd) {
            (Station::Brew(p), Some(Command::Click(s, right)))
                if dist(aim.feet, center(*p)) <= 36. && at(w, *p) == Block::BrewingStand =>
            {
                let b = self.stand(*p);
                if let Slot::Brew(index) = s {
                    let target = match index {
                        0..=2 if a.pack.cursor.is_none_or(|s| s.id == 373) => {
                            &mut b.bottles[index as usize]
                        }
                        3 => &mut b.ingredient,
                        _ => return true,
                    };
                    Pack::transfer(&mut a.pack.cursor, target, right);
                } else if matches!(s, Slot::Bag(_) | Slot::Belt(_)) {
                    a.pack.click(s, right, false, None);
                }
                a.gear.stand = Some(b.clone());
                return true;
            }
            (Station::Enchant(p), Some(Command::Enchant(index)))
                if dist(aim.feet, center(*p)) <= 36. && at(w, *p) == Block::EnchantingTable =>
            {
                if let Some(target) = a.pack.cursor.as_mut()
                    && target.spells().0 == 0
                    && let Some(&cost) = a.gear.offers.get(index as usize)
                    && a.gear.levels >= u32::from(cost)
                    && let Some(ench) =
                        enchant::roll(target.id, cost, a.gear.nonce ^ u64::from(index))
                {
                    target.enchant(ench);
                    a.gear.levels -= u32::from(cost);
                    a.gear.nonce = a.gear.nonce.wrapping_add(1);
                    a.gear.offers = enchant::offers(w.seed() ^ a.gear.nonce, shelves(w, *p));
                }
                return true;
            }
            (Station::Enchant(p), Some(Command::Click(s, right)))
                if dist(aim.feet, center(*p)) <= 36. && at(w, *p) == Block::EnchantingTable =>
            {
                if matches!(s, Slot::Belt(_) | Slot::Bag(_)) {
                    a.pack.click(s, right, false, None);
                }
                return true;
            }
            (Station::Closed, Some(Command::Use)) => {}
            _ => return false,
        }
        if let Some((h, p)) = aim.hit {
            let block = at(w, h);
            if block == Block::BrewingStand {
                a.station = Station::Brew(h);
                a.gear.stand = Some(self.stand(h).clone());
                return true;
            }
            if block == Block::EnchantingTable {
                a.station = Station::Enchant(h);
                a.gear.nonce = a.gear.nonce.wrapping_add(1);
                a.gear.offers = enchant::offers(w.seed() ^ a.gear.nonce, shelves(w, h));
                return true;
            }
            match (held.map(|s| s.id), block) {
                (Some(259), Block::Obsidian) if w.generator() != Generator::End => {
                    if let Some(origin) = portals::ignite(w, p) {
                        self.gates.push(origin);
                        for dx in -2..=2 {
                            for dz in -2..=2 {
                                self.environment
                                    .mark([origin[0] + dx, origin[1], origin[2] + dz]);
                            }
                        }
                        wear_tool(&mut a.pack.items.belt[slot], 1);
                        out.changed = Some(origin);
                    }
                    return true;
                }
                (Some(374), Block::Water | Block::FlowingWater) => {
                    consume(&mut a.pack.items.belt[slot]);
                    if let Some(s) = a.pack.items.insert(Stack::one(373)) {
                        self.drop_stack(aim.feet, s);
                    }
                    return true;
                }
                (Some(379), _) if aim.can_place && at(w, p) == Block::Air => {
                    self.change(w, p, Block::BrewingStand);
                    consume(&mut a.pack.items.belt[slot]);
                    out.changed = Some(p);
                    return true;
                }
                (Some(372), Block::SoulSand)
                    if w.generator() == Generator::Nether && at(w, p) == Block::Air =>
                {
                    self.environment.plant(w, self.time, p, Block::NetherWart);
                    consume(&mut a.pack.items.belt[slot]);
                    out.changed = Some(p);
                    return true;
                }
                (Some(326), _) if w.generator() == Generator::Nether => {
                    a.pack.items.belt[slot] = Some(Stack::one(325));
                    return true;
                }
                (_, Block::Bed) if matches!(w.generator(), Generator::Nether | Generator::End) => {
                    for x in -2..=2 {
                        for y in -2..=2 {
                            for z in -2..=2 {
                                if x * x + y * y + z * z <= 5 {
                                    let q = [h[0] + x, h[1] + y, h[2] + z];
                                    if !matches!(at(w, q), Block::Obsidian | Block::Bedrock) {
                                        self.change(w, q, Block::Air);
                                    }
                                }
                            }
                        }
                    }
                    a.vitals.hit(14);
                    out.changed = Some(h);
                    return true;
                }
                _ => {}
            }
        }
        if let Some(s) = held
            && s.id == 373
        {
            let d = dose(s.meta as u16);
            if let Some(d) = d
                && d.splash
            {
                let target = aim.hit.map_or_else(
                    || std::array::from_fn(|i| aim.feet[i] + aim.direction[i] * 4.),
                    |(p, _)| center(p),
                );
                if dist(target, aim.feet) < 16. {
                    a.apply(d)
                }
                for e in &mut self.entities {
                    if matches!(e.body, Body::Creature(_)) && dist(target, e.at) < 16. {
                        match d.effect {
                            Effect::Harming => e.health = e.health.saturating_sub(6 << d.amplifier),
                            Effect::Healing => {
                                e.health = e.health.saturating_add(6 << d.amplifier).min(20)
                            }
                            Effect::Poison => {
                                e.health = e.health.saturating_sub(4 << d.amplifier).max(1)
                            }
                            _ => {}
                        }
                    }
                }
                a.pack.items.belt[slot] = None;
            } else {
                if let Some(d) = d {
                    a.apply(d)
                }
                a.pack.items.belt[slot] = Some(Stack::one(374));
            }
            return true;
        }
        false
    }
}
