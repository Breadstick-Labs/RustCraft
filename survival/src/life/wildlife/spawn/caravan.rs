//! An occasional overworld visitor has a private lifetime and its own
//! deterministic rolls. Regular herds and spawn eggs never inherit an escort.
use super::*;
use Creature::{TraderLlama, WanderingTrader};

fn admitted(misses: u8, roll: u64, gate: u64) -> bool {
    // The first roll is zero-based and the threshold is inclusive.
    roll % 100 <= 25 * (1 + u64::from(misses.min(2))) && gate.is_multiple_of(10)
}

fn meeting_place(w: &World, at: Cell) -> Cell {
    let [x, y, z] = at;
    let mut nearest = None;
    // Only after both rolls succeed. Check loaded sections directly so a
    // remote or absent bell cannot force generation during a visit.
    for (pos, col) in w.loaded_columns() {
        let (ox, oz) = (pos.x * 16, pos.z * 16);
        if ox.abs_diff(x) > 63 || oz.abs_diff(z) > 63 {
            continue;
        }
        let lo = y.saturating_sub(48).max(w.min_y());
        let hi = y.saturating_add(48).min(w.max_y() - 1);
        for i in 0..16 {
            for k in 0..16 {
                let a = ox + i as i32;
                let b = oz + k as i32;
                let d2 = a.abs_diff(x).pow(2) + b.abs_diff(z).pow(2);
                if d2 > 48 * 48 {
                    continue;
                }
                for h in lo..=hi {
                    let dist = d2 + h.abs_diff(y).pow(2);
                    if dist <= 48 * 48 && col.get_signed(i, h, k).bell_state().is_some() {
                        let choice = (dist, [a, h, b]);
                        nearest = Some(nearest.map_or(choice, |old| choice.min(old)));
                    }
                }
            }
        }
    }
    nearest.map_or(at, |(_, pos)| pos)
}

fn surface(w: &World, x: i32, z: i32) -> Option<Cell> {
    let col = w.loaded(ChunkPos::at(x, z))?;
    let h = (col.min_y()..col.max_y()).rev().find(|&h| {
        col.get_signed(x.rem_euclid(16) as usize, h, z.rem_euclid(16) as usize)
            .effective()
            != Block::Air
    })?;
    let floor = w.loaded_block([x, h, z])?;
    let y = if floor.is_solid() { h + 1 } else { h };
    (y + 1 < w.max_y() && w.habitat(x, y, z).key() != "the_void").then_some([x, y, z])
}

impl Life {
    fn visitor_site(
        &self,
        w: &mut World,
        players: &[Point],
        origin: Cell,
        kind: Creature,
        draw: u64,
    ) -> Option<Point> {
        let radius = if kind == TraderLlama { 4 } else { 48 };
        let offset = |roll: u64| (roll % (2 * radius) as u64) as i32 - radius;
        (0..10).find_map(|n| {
            let roll = mix(draw.wrapping_add(n));
            let x = origin[0].checked_add(offset(roll))?;
            let z = origin[2].checked_add(offset(roll >> 32))?;
            let p = surface(w, x, z)?;
            let at = self.spawn_position(w, p, kind)?;
            if kind == TraderLlama && dist(at, center(origin)) > 12. * 12. {
                return None;
            }
            self.clear_of_travelers(w, Mob::unowned(kind, at, false), players)
                .then_some(at)
        })
    }

    pub(super) fn try_caravan(&mut self, w: &mut World, players: &[Point]) {
        let draw = mix(w.seed() ^ self.time.rotate_left(19) ^ 0x5452_4144_4552);
        let misses = self.families.caravan_attempts.unwrap_or(0).min(2);
        self.families.caravan_attempts = Some((misses + 1).min(2));
        if !admitted(misses, draw, mix(draw)) {
            return;
        }
        let feet = players[(mix(draw ^ 1) % players.len() as u64) as usize];
        let origin = meeting_place(w, cell(feet));
        let Some(at) = self.visitor_site(w, players, origin, WanderingTrader, mix(draw ^ 2)) else {
            return;
        };
        self.families.caravan_attempts = None;
        self.spawn_creature(at, WanderingTrader);
        let trader = self.next_id;
        self.families.visitors.insert(trader, 48_000);
        for n in 3_u64..=4 {
            if let Some(place) = self.visitor_site(w, players, cell(at), TraderLlama, mix(draw ^ n))
            {
                self.spawn_with_roll(place, TraderLlama, mix(draw ^ n.rotate_left(23)));
                let llama = self.next_id;
                self.families.visitors.insert(llama, 47_999);
                self.leads.push(leads::Link::escort(llama, trader, place));
            }
        }
    }

    pub(in crate::life::wildlife) fn retire_visitors(&mut self, w: &World, players: &[Observer]) {
        if !self.families.markets.is_empty() {
            let present: BTreeSet<_> = self
                .entities
                .iter()
                .filter(|e| e.health > 0 && matches!(e.body, Body::Creature(WanderingTrader)))
                .map(|e| e.id)
                .collect();
            self.families.markets.retain(|id, _| present.contains(id));
        }
        if self.families.visitors.is_empty() {
            return;
        }
        let mut leaving = Vec::new();
        let active = |e: &Entity| {
            let [x, _, z] = cell(e.at);
            w.loaded(ChunkPos::at(x, z)).is_some()
                && players
                    .iter()
                    .any(|p| p.active && dist(p.feet, e.at) <= ACTIVE_RADIUS * ACTIVE_RADIUS)
        };
        let timers = std::mem::take(&mut self.families.visitors);
        for e in &self.entities {
            let id = e.id;
            if e.health == 0 || !timers.contains_key(&id) {
                continue;
            }
            let trader = matches!(e.body, Body::Creature(WanderingTrader));
            if !trader
                && (!matches!(e.body, Body::Creature(TraderLlama))
                    || self
                        .horses
                        .get(&id)
                        .is_some_and(|horse| horse.tamer.is_some()))
            {
                continue;
            }
            self.families.visitors.insert(id, timers[&id]);
            if !active(e) || (trader && self.trading_now(id)) {
                continue;
            }
            let mut left = timers[&id].saturating_sub(1);
            if !trader {
                if self.horses.get(&id).is_some_and(|h| h.rider().is_some()) {
                    continue;
                }
                if let Some(link) = self.leads.iter().find(|link| link.holds(id)) {
                    // An animal re-tied by a player waits. A surviving escort
                    // must depart before its original trader's last tick.
                    let Some(anchor) = link.resident_holder().and_then(|a| {
                        self.entities.iter().find(|e| {
                            e.id == a
                                && e.health > 0
                                && matches!(e.body, Body::Creature(WanderingTrader))
                        })
                    }) else {
                        continue;
                    };
                    if let Some(&remaining) = timers.get(&anchor.id) {
                        if self.trading_now(anchor.id) {
                            continue;
                        }
                        left = left.min(remaining.saturating_sub(1 + u32::from(active(anchor))));
                    }
                }
            }
            if left == 0 {
                leaving.push((id, trader));
                self.families.visitors.remove(&id);
            } else {
                self.families.visitors.insert(id, left);
            }
        }
        for (id, trader) in leaving {
            self.families.markets.remove(&id);
            self.retire_escort(id, trader);
            self.entities.retain(|e| e.id != id);
            self.brains.remove(&id);
            self.horses.remove(&id);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn zero_based_gates_saturate_and_reset_after_success() {
        for (misses, threshold) in [(0, 25), (1, 50), (2, 75), (6, 75), (255, 75)] {
            assert!(admitted(misses, threshold, 0));
            assert!(!admitted(misses, threshold + 1, 0));
            assert!(!admitted(misses, threshold, 1));
            let count = (0..1000)
                .filter(|n| admitted(misses, n / 10, n % 10))
                .count();
            assert_eq!(count, threshold as usize + 1);
        }
        let mut w = World::new(7);
        let mut l = Life::default();
        for misses in [1, 2, 2] {
            l.try_caravan(&mut w, &[[0.5, 116., 0.5]]);
            assert_eq!(l.families.caravan_attempts, Some(misses));
        }
        assert_eq!(w.loaded_count(), 0);
        assert!(l.families.visitors.is_empty());
    }

    #[test]
    fn meeting_place_and_surface_use_only_loaded_columns_and_the_topmost_floor() {
        let mut w = World::new(7);
        let center = [0, 116, 0];
        assert_eq!(meeting_place(&w, center), center);
        w.set(47, 116, 0, Block::Bell);
        w.set(0, 116, -8, Block::Bell);
        w.set(-8, 116, 0, Block::Bell);
        w.set(0, 115, 0, Block::Stone);
        let n = w.loaded_count();
        assert_eq!(meeting_place(&w, center), [-8, 116, 0]);
        assert_eq!(surface(&w, 0, 0), Some(center));
        w.set(0, 120, 0, Block::Stone);
        assert_eq!(surface(&w, 0, 0), Some([0, 121, 0]));
        w.set(0, 121, 0, Block::Water);
        let l = Life::default();
        let p = surface(&w, 0, 0).unwrap();
        assert!(l.spawn_position(&mut w, p, WanderingTrader).is_none());
        w.set(0, w.max_y() - 2, 0, Block::Stone);
        assert_eq!(surface(&w, 0, 0), None);
        assert!(surface(&w, i32::MIN, i32::MAX).is_none());
        assert_eq!(w.loaded_count(), n);
    }
}

#[test]
fn fresh_watersheds_host_a_full_caravan_without_growing_the_active_area() {
    for generator in [Generator::Watersheds, Generator::WatershedsWilderness] {
        let mut w = World::with_generator(3_905_553, generator);
        for x in -2..=1 {
            for z in -2..=1 {
                w.column(ChunkPos { x, z });
            }
        }
        let feet = [0.5, w.surface(0, 0).height as f32 + 1., 0.5];
        let mut l = Life {
            time: 864_000,
            ..Default::default()
        };
        l.try_caravan(&mut w, &[feet]);
        assert_eq!(w.loaded_count(), 16);
        assert_eq!(l.leads.len(), 2);
        assert_eq!(l.families.caravan_attempts, None);
        assert_eq!(l.entities.len(), 3);
        let [x, _, z] = cell(l.entities[0].at);
        assert!((-48..48).contains(&x) && (-48..48).contains(&z));
        for llama in &l.entities[1..] {
            let h = &l.horses[&llama.id];
            assert_eq!(h.traits.health, llama.health);
            assert!((15..=30).contains(&llama.health));
            assert!(h.tamer.is_none());
            let [a, _, b] = cell(llama.at);
            assert!((-4..4).contains(&(a - x)) && (-4..4).contains(&(b - z)));
        }
        let mut loaded: Life = serde_json::from_slice(&serde_json::to_vec(&l).unwrap()).unwrap();
        assert!(loaded.valid_horses());
        assert_eq!(loaded.horses.len(), 2);
        for timer in loaded.families.visitors.values_mut() {
            *timer = 1;
        }
        loaded.retire_visitors(&w, &[Observer::at(l.entities[0].at)]);
        assert!(loaded.entities.is_empty() && loaded.horses.is_empty());
        assert_eq!(w.loaded_count(), 16);
    }
}

#[test]
fn a_bystander_jumping_through_the_proposed_visitor_or_escort_is_not_clear() {
    use rustcraft_voxel::player::Player;
    let mut w = World::with_generator(3_905_553, Generator::Watersheds);
    for x in -2..2 {
        for z in -2..2 {
            w.column(ChunkPos { x, z });
        }
    }
    let home = [0.5, w.surface(0, 0).height as f32 + 1., 0.5];
    let visit = |w: &mut World, players: &[Point]| {
        let mut life = Life {
            time: 864_000,
            ..Default::default()
        };
        life.families.caravan_attempts = Some(2);
        life.try_caravan(w, players);
        life
    };
    let first = visit(&mut w, &[home]);
    assert_eq!(first.entities.len(), 3);
    for e in &first.entities {
        let mut player = Player::in_world(&w);
        player.relocate(e.at);
        player.step(&mut w, Default::default(), false, 0.05);
        for i in 0..10 {
            player.step(&mut w, Default::default(), i == 0, 0.05);
            if player.feet[1] >= e.at[1] + 1. {
                break;
            }
        }
        assert!((1.0..1.75).contains(&(player.feet[1] - e.at[1])));
        let Body::Creature(kind) = e.body else {
            panic!()
        };
        let m = Mob::unowned(kind, e.at, false);
        assert!(!first.clear_of_travelers(&w, m, &[player.feet]));
        assert!(first.clear_of_travelers(&w, m, &[above(e.at, 3.)]));
        let again = visit(&mut w, &[player.feet, home]);
        for actor in &again.entities {
            let Body::Creature(kind) = actor.body else {
                panic!()
            };
            assert!(again.clear_of_travelers(
                &w,
                Mob::unowned(kind, actor.at, false),
                &[player.feet]
            ));
        }
    }
}
