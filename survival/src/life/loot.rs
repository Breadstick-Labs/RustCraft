use super::*;
use crate::environment::mix;

pub(super) mod gear;

// A fatal hit sweeps the body immediately. Keep the cell where the hit
// landed until the death is settled in this action or world step.
#[derive(Clone, Debug, Default)]
pub(super) struct CaptainImpacts(std::collections::BTreeMap<u64, Cell>);

impl CaptainImpacts {
    pub(super) fn record(&mut self, e: &Entity, before_push: Point) {
        if e.health == 0 && e.patrol_captain() && cell(before_push) != cell(e.at) {
            self.0.entry(e.id).or_insert_with(|| cell(before_push));
        }
    }
}

/// Environmental deaths can still earn player drops and experience for
/// five seconds. Direct kills pay on impact, so remove their pending credit.
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(transparent)]
pub(super) struct RecentHits(std::collections::BTreeMap<u64, LastHit>);

// Old worlds stored just the tick. They keep their loot window but have
// no evidence for awarding an individual player.
#[derive(Clone, Copy, Debug, Serialize, Deserialize)]
#[serde(untagged)]
pub(super) enum LastHit {
    Tick(u64),
    Known {
        tick: u64,
        owner: u64,
        player: bool,
        paid: bool,
    },
}

impl LastHit {
    fn time(&self) -> u64 {
        match *self {
            Self::Tick(tick) | Self::Known { tick, .. } => tick,
        }
    }

    pub(super) fn owner(self) -> Option<u64> {
        match self {
            Self::Known { owner, .. } => Some(owner),
            Self::Tick(_) => None,
        }
    }

    pub(super) fn paid(self) -> bool {
        matches!(self, Self::Known { paid: true, .. })
    }

    pub(super) fn direct(self) -> Option<u64> {
        self.owner()
            .filter(|_| matches!(self, Self::Known { player: true, .. }))
    }
}

impl RecentHits {
    pub(super) fn assign_solo_owner(&mut self, owner: u64) {
        for hit in self.0.values_mut() {
            if let LastHit::Known { owner: id @ 0, .. } = hit {
                *id = owner;
            }
        }
    }

    pub(super) fn check_records(&self, ids: crate::life::identity::Issued) -> std::io::Result<()> {
        ids.map(&self.0)?;
        Ok(())
    }

    pub(super) fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    /// A wolf gives its owner kill credit, but is still the last mob to
    /// hurt the victim. The catalyst needs the player personally.
    pub(super) fn credit(&mut self, id: u64, tick: u64, owner: u64, player: bool, paid: bool) {
        self.0.insert(
            id,
            LastHit::Known {
                tick,
                owner,
                player,
                paid,
            },
        );
    }

    pub(super) fn mob_hit(&mut self, id: u64) {
        if let Some(LastHit::Known { player, .. }) = self.0.get_mut(&id) {
            *player = false;
        }
    }

    #[cfg(test)]
    pub(super) fn remember(&mut self, id: u64, now: u64) {
        self.0.insert(id, LastHit::Tick(now));
    }

    pub(super) fn expire(&mut self, now: u64) {
        self.0.retain(|_, hit| now.wrapping_sub(hit.time()) <= 100);
    }

    // A player remains the preferred attacker on tick 100, even though the
    // payout window (claim) has already closed.
    pub(super) fn player_priority(&self, id: u64, now: u64) -> bool {
        self.0
            .get(&id)
            .is_some_and(|hit| now.wrapping_sub(hit.time()) <= 100)
    }

    pub(super) fn forget(&mut self, id: u64) {
        self.0.remove(&id);
    }

    #[cfg(test)]
    pub(super) fn take(&mut self, id: u64, now: u64) -> bool {
        self.claim(id, now).is_some_and(|hit| !hit.paid())
    }

    pub(super) fn claim(&mut self, id: u64, now: u64) -> Option<LastHit> {
        let hit = self.0.remove(&id)?;
        (now.wrapping_sub(hit.time()) < 100).then_some(hit)
    }

    /// Inspect kill credit without consuming loot or the general death event.
    pub(super) fn credited_player(&self, id: u64, now: u64) -> Option<u64> {
        let hit = *self.0.get(&id)?;
        hit.owner().filter(|_| now.wrapping_sub(hit.time()) < 100)
    }

    pub(super) fn transfer(&mut self, id: u64, now: u64) -> Option<(u64, LastHit)> {
        self.claim(id, now)
            .map(|hit| (now.wrapping_sub(hit.time()), hit))
    }

    pub(super) fn resume(&mut self, id: u64, tick: u64, mut hit: LastHit) {
        match &mut hit {
            LastHit::Tick(t) | LastHit::Known { tick: t, .. } => *t = tick,
        }
        self.0.insert(id, hit);
    }
}

/// Independent item draws keep cooked and raw yields paired. The enchanted
/// bonus rounds a uniform draw, giving each endpoint half the interior mass.
struct Rolls {
    seed: u64,
    level: u8,
}

impl Rolls {
    fn new(e: &Entity, time: u64, looting: u8) -> Self {
        Self {
            seed: mix(time ^ e.id.rotate_left(21)),
            level: looting.min(3),
        }
    }

    fn draw(&self, salt: u64, choices: u8) -> u8 {
        (mix(self.seed ^ salt) % u64::from(choices)) as u8
    }

    fn bonus(&self, id: u16) -> u8 {
        match self.level {
            0 => 0,
            level => self.draw(u64::from(id) | 1 << 32, 2 * level).div_ceil(2),
        }
    }

    /// These draws run from a negative minimum through one. Zero and
    /// negative results both leave an empty stack before Looting adds to it.
    fn rare_unit(&self, id: u16, choices: u8) -> u8 {
        u8::from(self.draw(id.into(), choices) == choices - 1) + self.bonus(id)
    }
}

/// Player and tamed-wolf kills only. The rare drop has three equally
/// likely choices. Reserve disjoint shares without changing old carrot rolls.
pub(super) fn zombie_rare(
    e: &Entity,
    time: u64,
    looting: u8,
    burning: &std::collections::BTreeMap<u64, u64>,
) -> Option<(Point, Stack)> {
    let (Body::Creature(Creature::Zombie | Creature::Husk)
    | Body::Young(Creature::Zombie | Creature::Husk)) = e.body
    else {
        return None;
    };
    let ticket = mix(time ^ e.id.rotate_left(21) ^ u64::from(crate::alchemy::CARROT)) % 600;
    let share = 5 + 2 * u64::from(looting.min(3));
    let id = if ticket < share {
        crate::alchemy::CARROT
    } else if ticket < 2 * share {
        265
    } else if ticket >= 600 - share {
        if burning.get(&e.id).is_some_and(|until| *until > time) {
            crate::orchard::BAKED_POTATO
        } else {
            crate::orchard::POTATO
        }
    } else {
        return None;
    };
    Some((e.at, Stack::one(id)))
}

pub(super) fn player_drop(
    e: &Entity,
    time: u64,
    looting: u8,
    burning: &std::collections::BTreeMap<u64, u64>,
) -> Option<(Point, Stack)> {
    use Creature::*;
    if let Body::Creature(kind @ (Stray | Bogged | Parched)) = e.body {
        use crate::alchemy::{Delivery, Formula, Grade, Kind, TIPPED};
        let rolls = Rolls::new(e, time, looting);
        // The enchanted count is capped at one, even at Looting III.
        if rolls.rare_unit(TIPPED, 2) == 0 {
            return None;
        }
        let kind = match kind {
            Stray => Kind::Slowness,
            Bogged => Kind::Poison,
            _ => Kind::Weakness,
        };
        return Some((
            e.at,
            Formula::find(kind, Grade::Base)?.stack(Delivery::Tipped),
        ));
    }
    if let Body::Creature(kind @ (Drowned | Pigman)) | Body::Young(kind @ (Drowned | Pigman)) =
        e.body
    {
        let rolls = Rolls::new(e, time, looting);
        let (id, chance) = if kind == Drowned {
            (605, 22 + 4 * rolls.level)
        } else {
            (266, 5 + 2 * rolls.level)
        };
        return (rolls.draw(id.into(), 200) < chance).then_some((e.at, Stack::one(id)));
    }
    if let Body::Creature(
        kind @ (Spider | CaveSpider | Blaze | Breeze | Phantom | Vindicator | Evoker | Nautilus
        | ZombieNautilus),
    ) = e.body
    {
        use crate::alchemy::{BREEZE_ROD, MEMBRANE};
        let rolls = Rolls::new(e, time, looting);
        let (id, count) = match kind {
            Blaze => (369, rolls.rare_unit(369, 2)),
            Breeze => (
                BREEZE_ROD,
                1 + rolls.draw(BREEZE_ROD.into(), 2) + rolls.level + rolls.bonus(BREEZE_ROD),
            ),
            Phantom => (MEMBRANE, rolls.rare_unit(MEMBRANE, 2)),
            Vindicator | Evoker => (388, rolls.rare_unit(388, 2)),
            Nautilus => (691, u8::from(rolls.draw(691, 100) < 5 + rolls.level)),
            ZombieNautilus => (367, rolls.draw(367, 4) + rolls.bonus(367)),
            _ => (375, rolls.rare_unit(375, 3)),
        };
        return (count > 0).then_some((e.at, Stack { id, count, meta: 0 }));
    }
    if matches!(e.body, Body::Creature(Guardian | ElderGuardian)) {
        let rolls = Rolls::new(e, time, looting);
        if rolls.draw(0xf157, 200) >= 5 + 2 * rolls.level {
            return None;
        }
        let hot = burning.get(&e.id).is_some_and(|until| *until > time);
        let id = match rolls.draw(0xf158, 100) {
            0..=59 if hot => 350,
            0..=59 => 349,
            60..=84 if hot => crate::fish::COOKED_SALMON,
            60..=84 => crate::fish::RAW_SALMON,
            85..=86 => crate::fish::REEF,
            _ => crate::fish::PUFFER,
        };
        return Some((e.at, Stack::one(id)));
    }
    if matches!(e.body, Body::Creature(Creature::Rabbit)) {
        let chance = 10 + u64::from(looting.min(3)) * 3;
        return (mix(time ^ e.id.rotate_left(21) ^ 586) % 100 < chance)
            .then_some((e.at, Stack::one(586)));
    }
    if matches!(e.body, Body::Creature(Creature::WitherSkeleton)) {
        let ticket = mix(time ^ e.id.rotate_left(21) ^ 4325) % 200;
        return (ticket < 5 + u64::from(looting.min(3)) * 2).then_some((e.at, Stack::one(4325)));
    }
    zombie_rare(e, time, looting, burning)
}

/// Roll the guaranteed and rare rewards independently of the equipment
/// slots, before releasing the victim's burning state.
pub(super) fn credited_drops(
    e: &Entity,
    time: u64,
    looting: u8,
    burning: &std::collections::BTreeMap<u64, u64>,
) -> [Option<(Point, Stack)>; 7] {
    let sponge = matches!(e.body, Body::Creature(Creature::ElderGuardian))
        .then_some((e.at, Stack::one(4232)));
    let [hand, head, chest, legs, feet] = gear::equipped(e, time, looting);
    [
        sponge,
        player_drop(e, time, looting, burning),
        hand,
        head,
        chest,
        legs,
        feet,
    ]
}

pub(super) fn rewards(
    e: &Entity,
    time: u64,
    looting: u8,
    burning: &std::collections::BTreeMap<u64, u64>,
    brain: Option<&wildlife::Brain>,
    recovery: &wildlife::recovery::Recovery,
    jockeys: &[Jockey],
) -> [Option<(Point, Stack)>; 7] {
    let mut drops = credited_drops(e, time, looting, burning);
    let drink = match e.body {
        Body::Creature(Creature::WanderingTrader) => brain.and_then(wildlife::Brain::trader_hand),
        Body::Creature(Creature::Witch) => brain.and_then(wildlife::Brain::witch_hand),
        _ => None,
    };
    if let Some(item) = drink
        && gear::drops(mix(e.id.rotate_left(37) ^ time), looting)
    {
        drops[2] = Some((e.at, item));
    }
    // The guaranteed reward slot is independent of rare ingredients and gear.
    // Inspect the live seat before death releases either body.
    if matches!(e.body, Body::Young(Creature::Zombie))
        && e.zombie_villager().is_none()
        && jockeys
            .iter()
            .any(|seat| seat.rider == e.id && recovery.jockey_chickens.contains(&seat.mount))
    {
        drops[0] = Some((e.at, Stack::one(crate::furnishings::Record::LAVA_CHICKEN)));
    }
    for (i, drop) in drops[2..].iter_mut().enumerate() {
        if recovery.acquired_slot(e.id, i) {
            *drop = None;
        } else if let Some((_, stack)) = drop {
            recovery.restore_enchantments(e.id, i, stack);
        }
    }
    if let Some((_, tool)) = &mut drops[2]
        && tool.id == 532
        && brain.is_some_and(wildlife::Brain::crossbow_loaded)
    {
        tool.load_arrow(Stack::one(262));
    }
    drops
}

impl Life {
    /// Projectiles clear delayed hit credit on a fatal impact. Pay the
    /// player's independent loot rolls now, even for a passive target.
    /// Only kills from the monster population advance the combat counter.
    pub(super) fn ranged_loss(
        &mut self,
        w: &World,
        victim: &Entity,
        owner: u64,
        players: &[wildlife::Observer],
        direct: bool,
    ) {
        self.achievements.defeated(owner, w, victim);
        self.recovery.reward(&mut self.encounter, victim, self.time);
        // A lethal magic effect on a surviving target still pays ordinary
        // credit to the archer. These reactions require the killing blow.
        if direct {
            self.raids.killed(victim, owner);
            self.families.assist(&self.brains, victim, owner, self.time);
        }
        self.ranged_loot(victim, owner, players);
        if matches!(victim.body, Body::Creature(k) | Body::Young(k) if k.monster()) {
            self.ranged_kills.entry(owner).or_default().0 += 1;
        }
    }

    /// Projectiles can outlive a weapon swap. Both the immediate player reward
    /// and the later body drops use the shooter's main hand on the lethal turn.
    pub(super) fn ranged_loot(
        &mut self,
        victim: &Entity,
        owner: u64,
        players: &[wildlife::Observer],
    ) {
        let level = wildlife::Observer::looting(players, owner);
        if level > 0 {
            self.ranged_looting.insert(victim.id, level);
        }
        self.player_loot(victim, level);
    }

    pub(super) fn player_loot(&mut self, e: &Entity, looting: u8) {
        for (at, stack) in rewards(
            e,
            self.time,
            looting,
            &self.burning,
            self.brains.get(&e.id),
            &self.recovery,
            &self.jockeys,
        )
        .into_iter()
        .flatten()
        {
            self.drop_stack(at, stack);
        }
    }

    pub(super) fn creature_loot(&mut self, e: &Entity, looting: u8) {
        use Creature::*;
        if let Some(stack) = self.carried(e) {
            self.families.eject(e.id);
            self.drop_stack(e.at, stack);
        }
        if let Some(item) = e.enderman_block().and_then(crate::placement::pick) {
            self.drop_stack(e.at, item);
        }
        if let Some(food) = self
            .families
            .panda_meals
            .remove(&e.id)
            .and_then(|m| m.food())
        {
            self.drop_stack(e.at, food);
        }
        self.return_unspent_gold(e);
        self.families.pickup_delay.remove(&e.id);
        self.forget_attacker(e.id);
        if e.bee() {
            self.apiary.flight.remove(&e.id);
            self.alchemy.clear_creature(e.id);
        }
        let burning = self
            .burning
            .remove(&e.id)
            .is_some_and(|until| until > self.time);
        let rolls = Rolls::new(e, self.time, looting);
        let roll = |salt, choices| rolls.draw(salt, choices);
        let bonus = |id| rolls.bonus(id);
        // The seat link survives until this victim's loot is resolved, including
        // when both bodies fell in the same tick. A chicken does not qualify.
        let mounted = match e.body {
            Body::Creature(Zombie) | Body::Young(Zombie)
                if self.jockey_vehicle(e) == Some(ZombieHorse) =>
            {
                Some(40u16)
            }
            Body::Creature(Husk) | Body::Young(Husk)
                if self.jockey_vehicle(e) == Some(CamelHusk) =>
            {
                Some(586)
            }
            _ => None,
        };
        let mut give = |id: u16, count: u8| {
            if count > 0 {
                self.drop_stack(e.at, Stack { id, count, meta: 0 });
            }
        };
        match e.body {
            Body::Young(k) if k.horse_mount() => {
                self.horses.remove(&e.id);
            }
            Body::Creature(k) if k.horse_mount() => {
                match k {
                    SkeletonHorse => give(352, roll(352, 3) + bonus(352)),
                    ZombieHorse => give(367, 2 + roll(367, 2) + bonus(367)),
                    _ => give(334, roll(334, 3) + bonus(334)),
                }
                if let Some(horse) = self.horses.remove(&e.id) {
                    if !horse.cargo.is_empty() {
                        self.drop_stack(e.at, Stack::one(54));
                        for stack in horse.cargo.into_iter().flatten() {
                            self.drop_stack(e.at, stack);
                        }
                    }
                    for stack in [horse.tack.saddle, horse.tack.armor].into_iter().flatten() {
                        self.drop_stack(e.at, stack);
                    }
                }
            }
            Body::Creature(Wither) => give(689, 1),
            Body::Creature(Evoker) => give(super::rescue::TOTEM, 1),
            Body::Creature(Ravager) => give(329, 1),
            Body::Creature(Pillager | Vindicator) if e.raid_captain() => {
                self.drop_stack(e.at, Stack::ominous_banner());
                let site = self
                    .captain_impacts
                    .0
                    .remove(&e.id)
                    .unwrap_or_else(|| cell(e.at));
                if e.patrol_captain() && !self.raids.covers(site) {
                    self.drop_stack(
                        e.at,
                        Stack {
                            meta: u64::from(roll(677, 5)),
                            ..Stack::one(677)
                        },
                    );
                }
            }
            Body::Creature(Warden) => give(4331, 1),
            Body::Creature(Panda) => give(203, 1),
            Body::Creature(Strider) => give(287, 2 + roll(287, 4) + bonus(287)),
            Body::Creature(Zoglin) | Body::Young(Zoglin) => {
                give(367, 1 + roll(367, 3) + bonus(367))
            }
            Body::Creature(CamelHusk) => give(367, 2 + roll(367, 2) + bonus(367)),
            Body::Creature(Witch) => {
                give(331, 4 + roll(331, 5) + bonus(331));
                // Sticks have twice the weight. A repeated ingredient still
                // rolls its own base count and Looting bonus each time.
                const INGREDIENTS: [u16; 7] = [348, 353, 375, 374, 289, 280, 280];
                for i in 0..=roll(0x7100, 3) {
                    let draw = Rolls {
                        seed: mix(rolls.seed ^ (0x7101 + u64::from(i))),
                        level: rolls.level,
                    };
                    let id = INGREDIENTS[usize::from(draw.draw(0, 7))];
                    give(id, draw.draw(id.into(), 3) + draw.bonus(id));
                }
            }
            Body::Creature(WitherSkeleton) => {
                give(263, rolls.rare_unit(263, 3));
                give(352, roll(352, 3) + bonus(352));
            }
            Body::Creature(Skeleton | Stray | Bogged | Parched) => {
                for id in [262, 352] {
                    give(id, roll(id.into(), 3) + bonus(id));
                }
            }
            Body::Creature(Parrot) => give(288, 1 + roll(288, 2) + bonus(288)),
            Body::Creature(PolarBear) => {
                let (raw, cooked) = if roll(0xb3a4, 4) == 0 {
                    (crate::fish::RAW_SALMON, crate::fish::COOKED_SALMON)
                } else {
                    (349, 350)
                };
                give(
                    if burning { cooked } else { raw },
                    roll(raw.into(), 3) + bonus(raw),
                );
            }
            Body::Creature(Chicken) => {
                give(288, roll(288, 3) + bonus(288));
                give(if burning { 366 } else { 365 }, 1 + bonus(365));
            }
            Body::Creature(Cow | Mooshroom) => {
                give(334, roll(334, 3) + bonus(334));
                give(
                    if burning { 364 } else { 363 },
                    1 + roll(363, 3) + bonus(363),
                );
            }
            Body::Creature(Hoglin) => {
                give(
                    if burning { 320 } else { 319 },
                    2 + roll(319, 3) + bonus(319),
                );
                give(334, roll(334, 2) + bonus(334));
            }
            Body::Creature(Pig) => {
                give(
                    if burning { 320 } else { 319 },
                    1 + roll(319, 3) + bonus(319),
                );
                if self.saddles.remove(&e.id).is_some() {
                    self.drop_stack(e.at, Stack::one(329));
                }
            }
            Body::Creature(Rabbit) => {
                give(415, roll(415, 2) + bonus(415));
                give(if burning { 412 } else { 411 }, 1 + bonus(411));
            }
            Body::Creature(Sheep) => {
                give(
                    if burning { 424 } else { 423 },
                    1 + roll(423, 2) + bonus(423),
                );
                if !e.form.shorn() {
                    self.drop_stack(
                        e.at,
                        Stack {
                            meta: u64::from(e.form.coat()),
                            ..Stack::one(35)
                        },
                    );
                }
            }
            Body::Creature(Cat) => give(287, roll(287, 3)),
            Body::Creature(Spider | CaveSpider) => {
                give(287, roll(287, 3) + bonus(287));
            }
            Body::Creature(Ghast) => {
                give(370, roll(370, 2) + bonus(370));
                give(289, roll(289, 3) + bonus(289));
            }
            Body::Creature(Pigman) | Body::Young(Pigman) => {
                give(367, roll(367, 2) + bonus(367));
                give(371, roll(371, 2) + bonus(371));
            }
            Body::Creature(Creeper) => give(289, roll(289, 3) + bonus(289)),
            Body::Creature(kind @ (Zombie | Husk | Drowned | Frostbite))
            | Body::Young(kind @ (Zombie | Husk | Drowned | Frostbite)) => {
                give(367, roll(367, 3) + bonus(367));
                if let Some(id) = mounted {
                    give(id, roll(id.into(), 2) + bonus(id));
                }
                if e.carries_shell() {
                    give(691, 1);
                }
                if kind == Frostbite {
                    let ice = crate::alchemy::ICE_BALL;
                    give(ice, roll(ice.into(), 4) + bonus(ice));
                }
            }
            Body::Creature(Enderman) => give(368, roll(368, 2) + bonus(368)),
            // Keep the existing squid draw. A sac now needs one crafting step
            // before it becomes black dye, without changing its quantity.
            Body::Creature(Squid) => give(601, 1 + roll(351, 3) + bonus(351)),
            Body::Creature(GlowSquid) => give(602, 1 + roll(602, 3) + bonus(602)),
            // Looting adds one favorable draw per level, never a second shell.
            Body::Creature(Shulker) => give(683, u8::from(roll(683, 16) < 8 + looting.min(3))),
            Body::Creature(Turtle) => give(4282, roll(4282, 3) + bonus(4282)),
            Body::Creature(Dolphin) => {
                give(if burning { 350 } else { 349 }, roll(349, 2) + bonus(349))
            }
            Body::Creature(kind @ (Guardian | ElderGuardian)) => {
                if kind == ElderGuardian && roll(0x71de, 5) == 0 {
                    give(crate::trim::TIDE, 1);
                }
                give(648, roll(648, 3) + bonus(648));
                // Either two crystal tickets, one empty ticket, or cod.
                match roll(0x6a4d, if kind == ElderGuardian { 6 } else { 5 }) {
                    0 | 1 => give(649, 1 + bonus(649)),
                    2 => (),
                    _ => give(if burning { 350 } else { 349 }, 1 + bonus(349)),
                }
            }
            Body::Creature(kind @ (Cod | Salmon | TropicalFish | Pufferfish)) => {
                let item = match kind {
                    Cod if burning => 350,
                    Cod => 349,
                    Salmon if burning => crate::fish::COOKED_SALMON,
                    Salmon => crate::fish::RAW_SALMON,
                    TropicalFish => crate::fish::REEF,
                    _ => crate::fish::PUFFER,
                };
                give(item, 1);
                if roll(351, 20) == 0 {
                    self.drop_stack(
                        e.at,
                        Stack {
                            meta: 15,
                            ..Stack::one(351)
                        },
                    );
                }
                self.swimmers.remove(&e.id);
            }
            Body::Creature(IronGolem) => {
                give(265, 3 + roll(265, 3));
                let count = roll(250, 3);
                if count > 0 {
                    self.drop_stack(
                        e.at,
                        Stack {
                            count,
                            ..farming::POPPY
                        },
                    );
                }
            }
            Body::Creature(CopperGolem) => give(605, 1 + roll(605, 3) + bonus(605)),
            Body::Creature(SnowGolem) => give(332, roll(332, 16)),
            Body::Young(Slime) => give(341, roll(341, 3) + bonus(341)),
            Body::Creature(MagmaCube) if e.cube_size() > Some(1) => {
                give(378, rolls.rare_unit(378, 4))
            }
            Body::Creature(Wolf | Villager | Silverfish | Slime | MagmaCube) | Body::Young(_) => (),
            _ => (),
        }
    }
}
