use super::*;
use crate::progress::Mode;
use std::collections::BTreeMap;

mod farming;
mod market;
mod orders;
pub use market::{MarketOffer, MarketStock};
pub use orders::MasonOrders;

const GOLD: u16 = 371;
const EMERALD: u16 = 388;
const BREAD: u16 = 297;
const STOCK: u8 = 12;
const PROMOTIONS: [u8; 4] = [10, 70, 150, 250];

/// A basic post buys a local resource for one unit of local currency and sells a
/// profession-specific stack. Both exchanges draw from the same supply.
#[derive(Debug, Clone, Copy)]
pub struct Offer {
    pub buys: Stack,
    pub price: u8,
    pub sells: Stack,
}

const fn stack(id: u16, count: u8) -> Stack {
    Stack {
        count,
        ..Stack::one(id)
    }
}

impl Profession {
    /// The fisher also buys catches. Quotes and exchanges must use the
    /// same lot size, including gratitude discounts and stock limits.
    pub fn offer_for(self, hand: Option<Stack>) -> Option<Offer> {
        let mut deal = self.offer()?;
        if self == Self::Fisherman
            && let Some(item) = hand
        {
            let count = match item.id {
                349 => 15,
                crate::fish::RAW_SALMON => 13,
                crate::fish::PUFFER => 4,
                crate::fish::REEF => 6,
                _ => return Some(deal),
            };
            deal.buys = stack(item.id, count);
        }
        Some(deal)
    }

    pub fn offer(self) -> Option<Offer> {
        use Profession::*;
        let (item, count, price, goods, quantity) = match self {
            Unemployed | Nitwit => return None,
            Armorer => (263, 15, 5, 306, 1),
            Butcher => (319, 7, 1, 320, 5),
            Cartographer => (339, 24, 7, 345, 1),
            Cleric => (367, 32, 1, 331, 2),
            Farmer => (296, 20, 1, 297, 6),
            Fisherman => (287, 20, 1, 350, 6),
            Fletcher => (280, 32, 1, 262, 16),
            Leatherworker => (334, 6, 3, 300, 1),
            Librarian => (339, 24, 9, 47, 1),
            Mason => (337, 10, 1, 336, 10),
            Shepherd => (35, 18, 2, 359, 1),
            Toolsmith => (263, 15, 1, 274, 1),
            Weaponsmith => (263, 15, 3, 258, 1),
        };
        Some(Offer {
            buys: stack(item, count),
            price,
            sells: stack(goods, quantity),
        })
    }
}

impl Offer {
    fn discount(base: u8, grateful: bool, hero_level: u8) -> u8 {
        let hero = match hero_level {
            1..=5 => {
                let rate = 24 + 5 * u16::from(hero_level - 1);
                (u16::from(base) * rate / 80).max(1) as u8
            }
            _ => 0,
        };
        hero + u8::from(grateful)
    }

    fn price_for(base: u8, grateful: bool, hero_level: u8) -> u8 {
        base.saturating_sub(Self::discount(base, grateful, hero_level))
            .max(1)
    }

    pub fn quote(self, grateful: bool) -> Self {
        self.discounted(grateful, 0)
    }

    /// Both discounts use the original lot. Each level beyond the
    /// first adds one sixteenth to the initial thirty percent.
    pub fn discounted(mut self, grateful: bool, hero_level: u8) -> Self {
        let cost = |base| Self::price_for(base, grateful, hero_level);
        self.price = cost(self.price);
        self.buys.count = cost(self.buys.count);
        self
    }

    pub fn exchange(self, hand: Stack, emeralds: bool) -> Option<(Stack, Stack)> {
        if !hand.valid() {
            return None;
        }
        let currency = if emeralds { EMERALD } else { GOLD };
        let (cost, goods) = if hand.id == currency && hand.meta == 0 {
            (stack(currency, self.price), self.sells)
        } else if hand.matches(self.buys) {
            (self.buys, Stack::one(currency))
        } else {
            return None;
        };
        (hand.count >= cost.count).then_some((cost, goods))
    }
}

/// Keep the original workbench combinations for established villages.
/// Dedicated posts work even when placed directly at the build floor.
fn workshop(w: &World, [x, y, z]: Cell) -> Option<Profession> {
    if !w.contains_y(y) {
        return None;
    }
    let top = w.loaded_block([x, y, z])?;
    independent_post(top).or_else(|| job_at(top, w.loaded_block([x, y - 1, z])?))
}

// Legacy posts use one of these support blocks under the work surface.
fn paired_jobs(top: Block) -> &'static [(u16, Profession)] {
    use Profession::*;
    match top.launch_id() {
        61 | 62 => &[(42, Armorer), (17, Butcher), (4, Weaponsmith)],
        58 => &[
            (20, Cartographer),
            (86, Farmer),
            (13, Fletcher),
            (1, Mason),
            (35, Shepherd),
            (42, Toolsmith),
        ],
        54 => &[(5, Fisherman)],
        47 => &[(5, Librarian)],
        _ => &[],
    }
}

fn job_at(top: Block, support: Block) -> Option<Profession> {
    paired_jobs(top)
        .iter()
        .find_map(|&(id, job)| (support.launch_id() == id).then_some(job))
        .or_else(|| independent_post(top))
}

// These jobs do not depend on the block under the post.
fn independent_post(top: Block) -> Option<Profession> {
    match top.launch_id() {
        117 => Some(Profession::Cleric),
        118 => Some(Profession::Leatherworker),
        149 => Some(Profession::Mason),
        4250 => Some(Profession::Fisherman),
        4289 => Some(Profession::Farmer),
        4290 => Some(Profession::Librarian),
        4291 => Some(Profession::Cartographer),
        4292 => Some(Profession::Fletcher),
        4293 => Some(Profession::Shepherd),
        4294 => Some(Profession::Armorer),
        4295 => Some(Profession::Butcher),
        4299 => Some(Profession::Weaponsmith),
        4300 => Some(Profession::Toolsmith),
        _ => None,
    }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub(in crate::life) struct Career {
    site: Option<Cell>,
    traded: bool,
    used: u8,
    last_supply: Option<u64>,
    #[serde(default)]
    experience: u8,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    produce: Option<market::Supply>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    demand: Option<Box<[i32; 18]>>,
    #[serde(default, skip_serializing_if = "empty_orders")]
    filled: [u8; 4],
    #[serde(default, skip_serializing_if = "Option::is_none")]
    farm: Option<Box<farming::Farm>>,
}

fn empty_orders(filled: &[u8; 4]) -> bool {
    *filled == [0; 4]
}

impl Career {
    pub(in crate::life::wildlife) fn claimed_post(
        &self,
        w: &World,
        job: Profession,
    ) -> Option<Cell> {
        self.site.filter(|&site| workshop(w, site) == Some(job))
    }

    // The assigned site, unlike an unclaimed nearby post, is evidence
    // across a restart. Known edits still override the previous assignment.
    pub(in crate::life::wildlife) fn pending_post(
        &self,
        w: &World,
        job: Profession,
    ) -> Option<Cell> {
        self.site.filter(|&site @ [x, y, z]| {
            if w.loaded_block(site).is_some()
                || matches!(job, Profession::Unemployed | Profession::Nitwit)
            {
                return false;
            }
            let Some(top) = w.edited_block(site) else {
                return true;
            };
            match w.edited_block([x, y - 1, z]) {
                Some(base) => job_at(top, base) == Some(job),
                None => {
                    independent_post(top) == Some(job)
                        || paired_jobs(top)
                            .iter()
                            .any(|&(_, candidate)| candidate == job)
                }
            }
        })
    }

    pub(in crate::life::wildlife) fn legacy(e: &Entity) -> Self {
        Self {
            traded: e
                .villager()
                .is_some_and(|look| look.profession.offer().is_some()),
            used: if e.sold_out() { STOCK } else { 0 },
            ..Self::default()
        }
    }
    pub(in crate::life::wildlife) fn suspend(&mut self) {
        self.site = None;
        if let Some(farm) = &mut self.farm {
            farm.destination = None;
        }
    }
    pub(in crate::life::wildlife) fn exhausted(&self) -> bool {
        self.used >= STOCK
    }

    // Ordinary sales award two points and purchases one. More demanding
    // stone and quartz orders confer journeyman and expert credit.
    fn advance(&mut self, payment: u16) -> bool {
        self.earn(match payment {
            GOLD | EMERALD => 1,
            161 => 20,
            560 => 30,
            _ => 2,
        })
    }

    fn earn(&mut self, xp: u8) -> bool {
        let before = self.experience;
        self.experience = before.saturating_add(xp).min(250);
        PROMOTIONS
            .into_iter()
            .any(|threshold| before < threshold && self.experience >= threshold)
    }
}

fn shift(time: u64) -> Option<u64> {
    let hour = time % DAY;
    (2_000..9_000)
        .contains(&hour)
        .then(|| (time / DAY) * 2 + u64::from(hour >= 5_500))
}

fn reachable(w: &mut World, begin: Point, site: Cell) -> bool {
    let end = site.map(|v| v as f32 + 0.5);
    let start = above(begin, 1.);
    let gap = dist(start, end);
    if gap > 4. {
        return false;
    }
    // Stop outside the workstation itself. The rest of the segment must
    // be clear, including a separating wall between two adjacent shops.
    let longest = (0..3).map(|i| (end[i] - start[i]).abs()).fold(0., f32::max);
    if longest < 0.5 {
        return false;
    }
    let edge = std::array::from_fn(|i| end[i] + (start[i] - end[i]) * 0.501 / longest);
    clear_line(w, start, edge)
}

// The path to a workstation ends just outside its cell, sometimes in a
// different column. Validate the claimed post even across that boundary.
fn still_workshop(w: &mut World, site: Cell, job: Profession, supply: Option<Point>) -> bool {
    if w.loaded_block(site).is_some() {
        return workshop(w, site) == Some(job);
    }
    let [x, y, z] = site;
    let top = w.edited_block(site);
    if let Some(role) = top.and_then(independent_post) {
        return role == job;
    }
    match (top, w.edited_block([x, y - 1, z])) {
        (Some(top), Some(base)) => job_at(top, base) == Some(job),
        (Some(Block::Air), _) => false,
        // Unedited terrain still contains the original post. Resolve a
        // partially edited pair only when a worker could actually refill.
        (None, None) => true,
        _ if supply.is_some_and(|at| reachable(w, at, site)) => {
            w.get(x, y, z);
            workshop(w, site) == Some(job)
        }
        _ => true,
    }
}

impl Life {
    pub(in crate::life::wildlife) fn assign_work(
        &mut self,
        w: &mut World,
        mobs: &[(usize, Mob)],
        players: &[Observer],
    ) {
        let mut workers = Vec::new();
        let miller = self.mill.as_ref().and_then(|m| m.trader);
        for &(index, m) in mobs {
            if m.kind != Creature::Villager {
                continue;
            }
            // A resident in an older save may already be roaming. Check
            // the nearby posts immediately, before that walk carries them
            // out of range during the first second back in the village.
            let newcomer = self.entities[index].form == Form::Natural;
            if newcomer {
                arrival(w, &mut self.entities[index], false);
            }
            if !m.young
                && miller != Some(m.id)
                && (newcomer || self.time % 20 == m.id % 20 || !self.brains.contains_key(&m.id))
            {
                workers.push((index, m));
            }
        }
        if workers.is_empty() {
            return;
        }
        workers.sort_unstable_by_key(|(_, m)| m.id);
        let mut taken: BTreeMap<_, _> = self
            .careers
            .iter()
            .filter_map(|(&id, c)| Some((c.site?, id)))
            .collect();
        let now = self.world_time();
        for &(index, m) in &workers {
            let e = &mut self.entities[index];
            let mut look = e.villager().unwrap();
            if look.profession == Profession::Nitwit {
                continue;
            }
            let mut career = self.careers.remove(&m.id).unwrap_or_else(|| {
                // If a legacy host resaved a modern world, it retained the
                // public identity but not career records. Keep that identity.
                Career::legacy(e)
            });
            // A cure briefly retains an untraded outfit. Release that job
            // on the first active scan, even if the resident was dormant.
            // A new claim can start on the third turn after conversion.
            let unassigned = !career.traded && career.site.is_none();
            let recovering = unassigned
                && (look.profession != Profession::Unemployed || e.age < 3)
                && self.recovery.cured(m.id);
            if unassigned {
                look.profession = Profession::Unemployed;
            }
            let supply = shift(now).filter(|&period| career.last_supply != Some(period));
            if let Some(p) = career.site
                && (taken.get(&p) != Some(&m.id)
                    || !still_workshop(w, p, look.profession, supply.map(|_| m.at)))
            {
                if taken.get(&p) == Some(&m.id) {
                    taken.remove(&p);
                }
                career.site = None;
                if !career.traded {
                    look.profession = Profession::Unemployed;
                }
            }
            if !recovering && career.site.is_none() && now % DAY < 12_000 {
                let [x, y, z] = cell(m.at);
                let mut best = None;
                for dx in -2..=2 {
                    for dz in -2..=2 {
                        for dy in -1..=2 {
                            let p = [x + dx, y + dy, z + dz];
                            if taken.contains_key(&p) {
                                continue;
                            }
                            let Some(job) = workshop(w, p) else { continue };
                            if career.traded && job != look.profession {
                                continue;
                            }
                            let d = dist(above(m.at, 1.), p.map(|v| v as f32 + 0.5));
                            if best.is_none_or(|(limit, _, _)| d < limit) && reachable(w, m.at, p) {
                                best = Some((d, p, job));
                            }
                        }
                    }
                }
                if let Some((_, site, job)) = best {
                    taken.insert(site, m.id);
                    career.site = Some(site);
                    look.profession = job;
                }
            }
            career.update_market(w, look.profession);
            let mut cleric = None;
            if let Some(period) = supply
                && let Some(site) = career.site
                && reachable(w, m.at, site)
            {
                career.used = 0;
                career.filled = [0; 4];
                career.refill(m.id, look.profession);
                career.last_supply = Some(period);
                cleric = (look.profession == Profession::Cleric).then_some(site);
            }
            e.form = Form::Villager {
                outfit: look,
                exhausted: career.used >= STOCK,
            };
            if let Some(site) = cleric {
                self.stand_sound(site, crate::life::StandSound::Cleric);
            }
            if look.profession == Profession::Farmer
                && shift(now).is_some()
                && let Some(site) = career.site
                && w.loaded_block(site)
                    .is_some_and(|b| b.compost_level().is_some())
            {
                let farm = career.farm.get_or_insert_with(Default::default);
                farm.work(self, w, m, site, players);
            } else if let Some(farm) = &mut career.farm {
                farm.destination = None;
            }
            if career.site.is_some()
                || career.traded
                || career.farm.as_ref().is_some_and(|farm| farm.has_items())
            {
                self.careers.insert(m.id, career);
            }
        }
        // All residents now have their updated professions.
        for (index, m) in workers {
            self.villager_meals(w, mobs, players, index, m);
        }
    }

    pub(in crate::life::wildlife) fn workplace(&self, m: Mob) -> Option<Point> {
        if m.kind != Creature::Villager || m.young || shift(self.world_time()).is_none() {
            return None;
        }
        let career = self.careers.get(&m.id)?;
        let site = career.site?;
        if let Some(plot) = career.farm.as_ref().and_then(|farm| farm.destination) {
            return Some(plot);
        }
        let [x, _, z] = center(site);
        let dx = m.at[0] - x;
        let dz = m.at[2] - z;
        let span = dx.hypot(dz);
        if span <= 1.1 {
            return Some(m.at);
        }
        Some([x + dx * 1.1 / span, m.at[1], z + dz * 1.1 / span])
    }

    pub(in crate::life::wildlife) fn may_court(&self, m: Mob) -> bool {
        self.world_time() % DAY < 12_000
            && self.workplace(m).is_none()
            && !self
                .mill
                .as_ref()
                .is_some_and(|mill| mill.trader == Some(m.id))
    }

    // The host and the player hint use the identical nearest-body test.
    pub fn villager_target(
        &self,
        w: &mut World,
        p: &Player,
        target: Option<Cell>,
    ) -> Option<&Entity> {
        if !self.entities.iter().any(|e| e.has_offers()) {
            return None;
        }
        let index = self.nearest_animal(
            w,
            p.feet,
            p.eye().to_array(),
            p.forward().to_array(),
            target,
        )?;
        let e = &self.entities[index];
        e.can_discuss(w, p).then_some(e)
    }
}

impl Actor {
    pub fn has_offers(&self) -> bool {
        self.health > 0
            && (self.villager().is_some()
                || self.zombie_villager().is_some()
                || matches!(self.body, Body::Creature(Creature::WanderingTrader)))
    }

    pub fn can_discuss(&self, w: &mut World, p: &Player) -> bool {
        self.has_offers()
            && clear_line(
                w,
                p.eye().to_array(),
                above(
                    self.at,
                    if matches!(self.body, Body::Young(_)) {
                        0.5
                    } else {
                        1.
                    },
                ),
            )
    }
}

impl ActorView {
    pub fn villager_target<'a>(
        entities: &'a [Self],
        w: &mut World,
        p: &Player,
        hit: Option<Cell>,
    ) -> Option<&'a Self> {
        if !entities.iter().any(|e| e.has_offers()) {
            return None;
        }
        Self::nearest(entities, w, p, hit).filter(|e| e.can_discuss(w, p))
    }
}

impl Life {
    // Quoting the offhand must use the same prices, workplace and selected
    // row as settling it. The normal interaction still rechecks sight.
    fn village_deal(
        &self,
        w: &World,
        a: &Explorer,
        aim: Aim,
        index: usize,
        hand: Stack,
        player: Option<&Player>,
    ) -> Option<(MarketOffer, Option<usize>)> {
        let e = &self.entities[index];
        let look = e.villager()?;
        let id = e.id;
        let career = self.careers.get(&id)?;
        if a.mode == Mode::Creative
            || !career.traded
                && career.site.and_then(|site| workshop(w, site)) != Some(look.profession)
        {
            return None;
        }
        let emeralds = a.journey.emerald_market(w.generator());
        let grateful = self.recovery.grateful(id, a.owner);
        let hero = self.relics.hero_level(a.owner);
        if emeralds
            && let Some(stock) =
                career.buyer_stock(id, look, self.recovery.reputation(id, a.owner, self.time))
        {
            stock
                .quote_with_hero(
                    look,
                    aim.slot,
                    Some(hand),
                    hero,
                    player.is_some_and(|p| p.sneaking),
                )
                .filter(|(_, offer)| offer.available_in(w.generator()))
                .map(|(i, offer)| (offer, Some(i)))
        } else {
            look.profession
                .offer_with_orders(
                    Some(hand),
                    career.orders(id),
                    emeralds,
                    e.sold_out() || career.exhausted(),
                )
                .and_then(|o| o.discounted(grateful, hero).exchange(hand, emeralds))
                .map(|(cost, goods)| {
                    (
                        MarketOffer {
                            cost,
                            goods,
                            ingredient: None,
                            stock: STOCK,
                            sold_out: false,
                        },
                        None,
                    )
                })
        }
    }

    fn serving(&self, id: u64) -> bool {
        !self
            .brains
            .get(&id)
            .is_some_and(|b| b.sleeping_at.is_some())
            && !self.mill.as_ref().is_some_and(|m| m.trader == Some(id))
    }

    pub(in crate::life) fn villager_payment(
        &self,
        w: &World,
        a: &Explorer,
        aim: Aim,
        index: usize,
        hand: Stack,
        player: Option<&Player>,
    ) -> bool {
        if !self.serving(self.entities[index].id) {
            return false;
        }
        hand.covers(stack(BREAD, 3))
            || self
                .village_deal(w, a, aim, index, hand, player)
                .is_some_and(|(offer, _)| !offer.sold_out && hand.covers(offer.cost))
    }

    pub(in crate::life) fn villager_use(
        &mut self,
        w: &mut World,
        a: &mut Explorer,
        aim: Aim,
        index: usize,
        player: Option<&Player>,
    ) -> bool {
        let e = &self.entities[index];
        // Let a press through to the sleeper's bed or the mill counter.
        if e.villager().is_none() || !self.serving(e.id) {
            return false;
        }
        let Some(hand) = a.held(aim.slot) else {
            return true;
        };
        let eye = player.map_or_else(|| above(aim.feet, 1.62), |p| p.eye().to_array());
        if matches!(e.body, Body::Young(_)) || !clear_line(w, eye, above(e.at, 1.)) {
            return true;
        }
        let id = e.id;
        let pos = e.at;
        if hand.id == BREAD && hand.meta == 0 && hand.valid() && hand.count >= 3 {
            if !self
                .environment
                .cooldown
                .get(&id)
                .is_some_and(|&t| t > self.time)
                && !self
                    .environment
                    .love
                    .get(&id)
                    .is_some_and(|&t| t > self.time)
            {
                for _ in 0..3 {
                    consume(a.held_mut(aim.slot));
                }
                a.journal.use_item(BREAD);
                self.environment.love.insert(id, self.time + 600);
                self.families.fed(id, a.owner);
                a.interaction.tell(Feedback::Fed, self.time);
            }
            return true;
        }
        let Some((offer, listing)) = self.village_deal(w, a, aim, index, hand, player) else {
            return true;
        };
        let Some(career) = self.careers.get_mut(&id) else {
            return true;
        };
        if offer.sold_out
            || !hand.covers(offer.cost)
            || !a.exchange_held(aim.slot, offer.cost.count, |items| offer.deliver(items))
        {
            return true;
        }
        a.traded(aim.feet[1]);
        let cost = offer.cost;
        a.journal.use_item(cost.id);
        if let Some(ingredient) = offer.ingredient {
            a.journal.use_item(ingredient.id);
        }
        career.traded = true;
        let promoted = if let Some(i) = listing {
            self.recovery.traded(id, a.owner, self.time);
            career.fill_order(i)
        } else {
            career.record(cost);
            if career.used == STOCK
                && let Form::Villager { exhausted, .. } = &mut self.entities[index].form
            {
                *exhausted = true;
            }
            career.advance(cost.id)
        };
        if promoted {
            self.alchemy.grant_regeneration(id, 200);
        }
        // Food market listings reward promotion. Existing posts keep the
        // historical bonus for recently fed residents.
        let bonus = if listing.is_some() {
            promoted
        } else {
            self.environment
                .love
                .get(&id)
                .is_some_and(|&until| until > self.time)
        };
        let xp = if bonus { 8 } else { 3 } + (mix(id ^ self.time.rotate_left(17)) % 4) as u32;
        self.encounter.drop_experience(xp, pos, self.time);
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn barrel_is_a_fisherman_post_on_any_foundation() {
        for base in [Block::Air, Block::Stone, Block::Planks] {
            assert_eq!(job_at(Block::BarrelDown, base), Some(Profession::Fisherman));
        }
        assert_eq!(job_at(Block::Chest, Block::Stone), None);
    }

    #[test]
    fn specialized_posts_keep_jobs_across_heat_and_unload() {
        for (post, job) in [
            (Block::BlastFurnaceEast, Profession::Armorer),
            (Block::SmokerWest, Profession::Butcher),
        ] {
            let mut w = World::new(22);
            let site = [16, 117, 0];
            w.set(16, 116, 0, Block::Stone);
            w.set(16, 117, 0, post);
            assert_eq!(workshop(&w, site), Some(job));
            w.set(16, 117, 0, post.furnace_state(true));
            w.unload(rustcraft_voxel::ChunkPos::at(16, 0));
            assert!(still_workshop(&mut w, site, job, None));
            assert!(!still_workshop(&mut w, site, Profession::Weaponsmith, None));
        }
    }

    #[test]
    fn villager_promotions_trigger_once_even_when_sales_cross_a_threshold() {
        let mut career = Career::default();
        assert!(!career.advance(GOLD));
        let mut reached = Vec::new();
        for _ in 0..140 {
            if career.advance(296) {
                reached.push(career.experience);
            }
        }
        assert_eq!(reached, [11, 71, 151, 250]);
        assert_eq!(career.experience, 250);
        assert!(!career.advance(GOLD));
    }

    #[test]
    fn restored_posts_across_a_seam_must_still_match_the_job_to_refill() {
        use crate::life::StandSound;
        use rustcraft_voxel::Block::{Air, BrewingStand, CraftingTable, Pumpkin, Stone};

        let site = [16, 117, 0];
        let guest = [15.5, 116., 2.5];
        // The path ends in the worker's column just before the post.
        for (post, top, base, intact) in [
            (CraftingTable, Air, Pumpkin, false),
            (CraftingTable, CraftingTable, Air, false),
            (CraftingTable, CraftingTable, Stone, false),
            (CraftingTable, CraftingTable, Pumpkin, true),
            (BrewingStand, Air, Pumpkin, false),
            (BrewingStand, BrewingStand, Pumpkin, true),
        ] {
            let mut w = World::new(65);
            for x in 12..=18 {
                for z in -2..=4 {
                    w.set(x, 115, z, Stone);
                }
            }
            w.set(16, 116, 0, Pumpkin);
            w.set(16, 117, 0, post);
            let mut life = Life::default();
            life.rules.spawn_animals = false;
            life.rules.spawn_monsters = false;
            life.set_world_time(5480);
            if post == BrewingStand {
                life.brewing.push((site, Default::default()));
            }
            life.entity([15.5, 116., 0.5], Body::Creature(Creature::Villager), 20);
            life.tick(&mut w, &[guest]);
            let id = life.entities[0].id;
            assert_eq!(life.careers[&id].site, Some(site));
            let sold_out = |life: &Life| {
                let worker = &life.entities[0];
                if post == BrewingStand {
                    life.village_view(guest, 0, &life.resident_views())
                        .market_offer(worker, 0, Some(Stack::one(EMERALD)))
                        .unwrap()
                        .sold_out
                } else {
                    worker.sold_out()
                }
            };
            let mut customer = Explorer::default();
            let aim = Aim {
                feet: guest,
                direction: [0., -0.25, -1.],
                hit: None,
                slot: 0,
                can_place: false,
            };
            for _ in 0..STOCK {
                customer.pack.items.belt[0] = Some(Stack::one(EMERALD));
                assert!(life.villager_use(&mut w, &mut customer, aim, 0, None));
            }
            assert!(sold_out(&life));
            life.change(&mut w, site, top);
            life.change(&mut w, [16, 116, 0], base);
            life.take_changes();
            while (life.time + 1) % 20 != id % 20 {
                life.tick(&mut w, &[guest]);
                life.take_changes();
            }
            assert_eq!(life.world_time(), 5500);
            let mut terrain = Vec::new();
            w.snapshot().write_to(&mut terrain).unwrap();
            let mut restored = World::from_bytes(&terrain).unwrap();
            let mut life: Life =
                serde_json::from_slice(&serde_json::to_vec(&life).unwrap()).unwrap();
            let previous = life.time;
            life.tick(&mut restored, &[guest]);
            assert_eq!(sold_out(&life), !intact, "{post:?} to {top:?} on {base:?}");
            assert_eq!(life.careers[&id].site, intact.then_some(site));
            assert!(restored.loaded_block(site).is_none());
            let gain = life.brewing_view(&customer, guest).gain(
                StandSound::Cleric,
                previous,
                life.time,
                guest,
            );
            assert_eq!(gain > 0., post == BrewingStand && intact);
        }
    }

    #[test]
    fn the_village_saw_is_an_exclusive_mason_post_that_restocks_after_reload() {
        use rustcraft_voxel::Generator;
        for (generator, site, side) in [
            (Generator::Trials, [1235, 71, 877], 1.),
            (Generator::Watersheds, [1683, 67, 2797], 1.),
        ] {
            let mut w = World::with_generator(3905553, generator);
            let [x, y, z] = site;
            let mason = [x as f32 - 0.5, y as f32, z as f32 + 0.5];
            let visitor = [mason[0], mason[1], mason[2] + side];
            let neighbor = [x as f32 + 0.5, visitor[1], visitor[2]];
            assert_eq!(w.get(x, y, z).launch_id(), Block::Stonecutter.launch_id());
            let mut l = Life::default();
            l.rules.spawn_animals = false;
            l.rules.spawn_monsters = false;
            l.set_world_time(2500);
            for feet in [mason, neighbor] {
                l.entity(feet, Body::Creature(Creature::Villager), 20);
            }
            l.tick(&mut w, &[visitor]);
            let id = l.entities[0].id;
            assert_eq!(l.careers.len(), 1);
            assert_eq!(l.careers[&id].site, Some(site));
            assert_eq!(
                l.entities[0].villager().unwrap().profession,
                Profession::Mason
            );
            assert_eq!(
                l.entities[1].villager().unwrap().profession,
                Profession::Unemployed
            );
            // Reopen a traded saw from before individual clay and brick stock.
            let career = l.careers.get_mut(&id).unwrap();
            assert!(career.market_stock(id, Profession::Mason).is_some());
            career.produce = None;
            career.traded = true;
            let mut customer = Explorer::default();
            let aim = Aim {
                feet: visitor,
                direction: [0., 0., 1.],
                hit: None,
                slot: 0,
                can_place: false,
            };
            for _ in 0..STOCK {
                customer.pack.items.belt[0] = Some(stack(337, 10));
                assert!(l.villager_use(&mut w, &mut customer, aim, 0, None));
                assert_eq!(customer.pack.items.belt[0], Some(Stack::one(EMERALD)));
            }
            l = serde_json::from_slice(&serde_json::to_vec(&l).unwrap()).unwrap();
            assert!(l.entities[0].sold_out());
            w.set(x, y, z, Block::Air);
            l.set_world_time(5600);
            for _ in 0..21 {
                l.tick(&mut w, &[visitor]);
            }
            assert_eq!(l.careers[&id].site, None);
            assert!(l.entities[0].sold_out());
            assert_eq!(
                l.entities[0].villager().unwrap().profession,
                Profession::Mason
            );
            // A customer has locked the career, but only an available post
            // permits a second shift. No duplicate claim during the test.
            // Return the mason to the shop at the next work check. While
            // unemployed residents roam, they can climb the neighboring table
            // and lose the clear approach to this post.
            while (l.time + 1) % 20 != id % 20 {
                l.tick(&mut w, &[visitor]);
            }
            l.entities[0].at = mason;
            l.entities[1].at = [mason[0] - 9., mason[1], mason[2]];
            w.set(x, y, z, Block::StonecutterWest);
            for _ in 0..21 {
                l.tick(&mut w, &[visitor]);
            }
            assert_eq!(l.careers[&id].site, Some(site));
            assert!(!l.entities[0].sold_out());
        }
    }

    #[test]
    fn village_professions_follow_the_post_across_fill_and_page_changes() {
        for &b in Block::ALL {
            let job = match b.launch_id() {
                4289 => Profession::Farmer,
                4290 => Profession::Librarian,
                4288 => {
                    assert_eq!(independent_post(b), None);
                    continue;
                }
                _ => continue,
            };
            assert_eq!(job_at(b, Block::Stone), Some(job));
            assert_eq!(job_at(b, Block::Air), Some(job));
        }
    }

    #[test]
    fn independent_workshops_accept_untraded_villagers_in_every_orientation() {
        for (b, job) in [
            (Block::Stonecutter, Profession::Mason),
            (Block::StonecutterEast, Profession::Mason),
            (Block::StonecutterSouth, Profession::Mason),
            (Block::StonecutterWest, Profession::Mason),
            (Block::CartographyTable, Profession::Cartographer),
            (Block::FletchingTable, Profession::Fletcher),
            (Block::Loom, Profession::Shepherd),
            (Block::LoomEast, Profession::Shepherd),
            (Block::LoomSouth, Profession::Shepherd),
            (Block::LoomWest, Profession::Shepherd),
        ] {
            let mut w = World::new(15);
            for anchor in [Block::Air, Block::Stone, Block::Planks] {
                w.set(0, 115, 0, anchor);
                w.set(0, 116, 0, b);
                assert_eq!(workshop(&w, [0, 116, 0]), Some(job));
            }
            let mut l = Life::default();
            l.rules.spawn_animals = false;
            l.rules.spawn_monsters = false;
            l.set_world_time(2500);
            l.entity([1.5, 116., 0.5], Body::Creature(Creature::Villager), 20);
            for x in -2..=3 {
                for z in -3..=3 {
                    w.set(x, 115, z, Block::Stone);
                }
            }
            let nearby = [[1.5, 116., 2.5]];
            l.tick(&mut w, &nearby);
            assert_eq!(l.entities[0].villager().unwrap().profession, job);
            w.set(0, 116, 0, Block::Air);
            for _ in 0..21 {
                l.tick(&mut w, &nearby);
            }
            assert!(l.careers.is_empty());
            assert_eq!(
                l.entities[0].villager().unwrap().profession,
                Profession::Unemployed
            );
        }
    }
}
