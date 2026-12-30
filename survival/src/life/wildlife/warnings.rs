//! The block owns an accepted shriek, even if its caller leaves. The
//! caller's party owns the warning progress, independent of that block.
use super::*;

fn middle(p: Cell) -> Point {
    p.map(|v| v as f32 + 0.5)
}

impl Life {
    pub(in crate::life) fn try_warning(&mut self, w: &mut World, p: Cell, owner: u64) {
        if !w
            .loaded_block(p)
            .is_some_and(|b| b.launch_id() == 4333 && !b.sculk_active())
        {
            return;
        }
        let mut rank = 0;
        if self.rules.difficulty != Difficulty::Peaceful
            && self.machines.retain_shrieker(w, p).is_some()
        {
            let c = middle(p);
            // The exclusion volume intersects bodies, not just their feet.
            if self.entities.iter().any(|e| {
                e.health > 0
                    && matches!(e.body, Body::Creature(Creature::Warden))
                    && (e.at[0] - c[0]).abs() < 24.45
                    && (e.at[2] - c[2]).abs() < 24.45
                    && e.at[1] < c[1] + 24.
                    && e.at[1] + 2.9 > c[1] - 24.
            }) {
                return;
            }
            let Some(level) = self.afflictions.warn(owner, c, &self.listeners) else {
                return;
            };
            rank = level;
        }
        self.machines.start_shriek(w, p, self.time, rank);
    }

    pub(in crate::life) fn finish_warning(&mut self, w: &World, p: Cell, rank: u8) {
        if self.rules.difficulty == Difficulty::Peaceful {
            return;
        }
        self.afflictions
            .darken(self.time, middle(p), &self.listeners);
        if rank != 4 {
            return;
        }
        let mut draw = p
            .into_iter()
            .fold(w.seed() ^ self.time, |n, x| mix(n ^ x as u64));
        for _ in 0..20 {
            draw = mix(draw.wrapping_add(1));
            let x = p[0] + (draw % 11) as i32 - 5;
            let z = p[2] + (draw / 11 % 11) as i32 - 5;
            let Some(at) = emergence_site(w, [x, p[1], z]) else {
                continue;
            };
            let mob = Mob::unowned(Creature::Warden, at, false);
            if !self.room_for(mob) || !self.clear_of_travelers(w, mob, &self.growth_players) {
                continue;
            }
            self.spawn_creature(at, Creature::Warden);
            self.recovery.emerging.insert(self.next_id, 136);
            break;
        }
    }
}

// No ambient spawn light check or speculative loads. Test the full body
// at the first supported surface, even while the mob is still emerging.
fn emergence_site(w: &World, [x, y, z]: Cell) -> Option<Point> {
    for h in (y - 6..=y + 6).rev() {
        let below = [x, h - 1, z];
        if !w
            .loaded_block(below)
            .is_some_and(|b| b.is_solid() && rustcraft_voxel::shape::full_face(b, [0, -1, 0]))
        {
            continue;
        }
        let b = w.loaded_block([x, h, z])?;
        if b.is_solid() {
            continue;
        }
        if b.is_fluid() || b.is_waterlogged() {
            return None;
        }
        let feet = [x as f32 + 0.5, h as f32, z as f32 + 0.5];
        return terrain::loaded_space(w, feet, 0.45, 2.9).then_some(feet);
    }
    None
}

impl recovery::Recovery {
    pub(in crate::life) fn reset_emergence(&mut self, id: u64) {
        self.emerging.remove(&id);
    }

    pub(in crate::life) fn emerging_warden(&self, e: &Entity) -> bool {
        matches!(e.body, Body::Creature(Creature::Warden)) && self.emerging.contains_key(&e.id)
    }

    // Only active turns count. The first normal turn is also vulnerable.
    pub(super) fn emerge(&mut self, id: u64) -> bool {
        let Some(turns) = self.emerging.get_mut(&id) else {
            return false;
        };
        if *turns > 1 {
            *turns -= 1;
            return true;
        }
        self.emerging.remove(&id);
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rustcraft_voxel::{Generator, player::Player};

    const P: Cell = [38, -37, 100];

    fn cavern() -> (Life, World) {
        let mut w = World::with_generator(3905553, Generator::Watersheds);
        assert_eq!(w.get(38, -37, 100), Block::SculkShrieker);
        let mut life = Life::default();
        life.rules.spawn_monsters = false;
        life.rules.spawn_animals = false;
        for x in 33..=43 {
            for z in 95..=105 {
                w.set(x, -38, z, Block::Stone);
                for y in -37..=-30 {
                    if [x, y, z] != P {
                        w.set(x, y, z, Block::Air);
                    }
                }
            }
        }
        (life, w)
    }

    #[test]
    fn peaceful_and_previously_edited_shriekers_make_noise_without_warning() {
        for peaceful in [false, true] {
            let (mut life, mut w) = cavern();
            if peaceful {
                life.rules.difficulty = Difficulty::Peaceful;
            } else {
                w.set(38, -37, 100, Block::Air);
                w.set(38, -37, 100, Block::SculkShrieker);
            }
            life.try_warning(&mut w, P, 0);
            assert!(w.get(38, -37, 100).sculk_active());
            assert!(life.afflictions.empty());
        }
    }

    #[test]
    fn warning_checks_bodies_and_pays_on_early_removal_once() {
        let (mut life, mut w) = cavern();
        let mut player = Player::new(0);
        player.feet = middle(P);
        let a = Explorer::default();
        let b = Explorer {
            owner: a.owner + 1,
            ..Explorer::default()
        };
        life.tick_players(&mut w, [(&a, &player), (&b, &player)]);
        let [x, y, z] = player.feet;
        life.spawn_creature([x + 24.44, y, z], Creature::Warden);
        life.try_warning(&mut w, P, a.owner);
        assert!(!w.get(38, -37, 100).sculk_active());
        assert!(life.afflictions.empty());
        life.entities.last_mut().unwrap().at[0] = x + 24.45;
        life.change(&mut w, P, Block::SculkShrieker.with_waterlogged(true));
        life.try_warning(&mut w, P, b.owner);
        assert!(w.get(38, -37, 100).sculk_active());
        assert_eq!(life.machines.retain_shrieker(&w, P), Some(1));
        life.entities.clear();
        assert!(life.change(&mut w, P, Block::Air));
        assert_eq!((life.darkness(a.owner), life.darkness(b.owner)), (260, 260));
        for (viewer, other) in [(&a, &b), (&b, &a)] {
            let entities = life.visible(player.feet);
            let view = life.elixir_view(player.feet, &entities, viewer, [other]);
            assert!(view.valid(&entities, 1, life.time));
            assert_eq!(view.darkness, 260);
        }
        for _ in 0..90 {
            life.tick_players(&mut w, [(&b, &player), (&a, &player)]);
        }
        assert_eq!((life.darkness(a.owner), life.darkness(b.owner)), (170, 170));
    }

    #[test]
    fn blast_finishes_only_an_active_natural_warning_once() {
        for (placed, rank) in [(false, 0), (true, 4), (false, 1), (false, 4)] {
            let (mut life, mut w) = cavern();
            let mut player = Player::new(0);
            player.feet = [42.5, -37., 100.5];
            let actor = Explorer::default();
            if placed {
                life.change(&mut w, P, Block::Air);
                life.change(&mut w, P, Block::SculkShrieker);
            }
            life.tick_players(&mut w, [(&actor, &player)]);
            if rank == 1 {
                life.try_warning(&mut w, P, actor.owner);
            } else if rank != 0 {
                life.machines.start_shriek(&mut w, P, life.time, rank);
            }
            life = serde_json::from_slice(&serde_json::to_vec(&life).unwrap()).unwrap();
            for _ in 0..40 {
                life.tick_players(&mut w, [(&actor, &player)]);
            }
            assert_eq!(w.get(38, -37, 100).sculk_active(), rank != 0);
            assert_eq!(life.darkness(actor.owner), 0);
            let blast = life.machines.detonate(&mut w, P, 4, life.time);
            assert!(blast.broken.contains_key(&P));
            life.apply_blast(&mut w, blast);
            let responds = !placed && rank > 0;
            let wardens = |life: &Life| {
                life.entities
                    .iter()
                    .filter(|e| matches!(e.body, Body::Creature(Creature::Warden)))
                    .count()
            };
            assert_eq!(life.darkness(actor.owner), if responds { 260 } else { 0 });
            assert_eq!(wardens(&life), usize::from(responds && rank == 4));
            // Neither a replacement nor the old deadline can respond again.
            life.change(&mut w, P, Block::SculkShrieker);
            for _ in 0..51 {
                life.tick_players(&mut w, [(&actor, &player)]);
            }
            assert_eq!(life.darkness(actor.owner), if responds { 209 } else { 0 });
            assert_eq!(wardens(&life), usize::from(responds && rank == 4));
        }
    }

    #[test]
    fn an_unattended_sensor_cannot_spend_a_bystanders_warning() {
        for legacy in [false, true] {
            let (mut life, mut w) = cavern();
            let actor = Explorer::default();
            let mut player = Player::new(0);
            player.feet = [41.5, -37., 100.5];
            w.set(40, -37, 100, Block::SculkSensor);
            life.machines.vibrate(&mut w, [41, -37, 100], 0, 1, legacy);
            for _ in 0..3 {
                life.tick_players(&mut w, [(&actor, &player)]);
            }
            assert!(w.get(40, -37, 100).sculk_active());
            assert_eq!(w.get(38, -37, 100).sculk_active(), legacy);
            assert!(life.afflictions.empty());
        }
    }

    #[test]
    fn blocked_floor_or_water_at_the_feet_prevents_emergence_without_loading() {
        let (mut life, mut w) = cavern();
        for x in 33..=43 {
            for z in 95..=105 {
                w.set(x, -37, z, Block::Water);
            }
        }
        let n = w.loaded_count();
        life.finish_warning(&w, P, 4);
        assert!(life.entities.is_empty(), "{:?}", life.entities);
        for x in 33..=43 {
            for z in 95..=105 {
                w.set(x, -37, z, Block::Air);
                for y in -35..=-30 {
                    w.set(x, y, z, Block::Stone);
                }
            }
        }
        life.finish_warning(&w, P, 4);
        assert!(life.entities.is_empty(), "{:?}", life.entities);
        assert_eq!(w.loaded_count(), n);
    }

    #[test]
    fn an_emerging_warden_rejects_the_shaft_and_coating_before_starting_recovery() {
        use crate::{
            alchemy::{Effect, SPECTRAL},
            progress::Goal,
        };
        let (mut life, mut w) = cavern();
        life.finish_warning(&w, P, 4);
        let id = life.entities[0].id;
        let hp = life.entities[0].health;
        let mut archer = Explorer {
            owner: 33,
            ..Default::default()
        };
        let mut avatar = Player::new(1);
        avatar.feet = middle(P);
        // Shots resolve just before the wildlife turn. The first arrow
        // arrives on the last protected step, the second one tick later.
        for _ in 0..135 {
            life.tick(&mut w, &[avatar.feet]);
        }
        for protected in [true, false] {
            let target = life.entities.iter().find(|e| e.id == id).unwrap();
            assert_eq!(life.recovery.emerging_warden(target), protected);
            let [x, y, z] = target.at;
            let dx = if x < avatar.feet[0] { 2. } else { -2. };
            let shot = life.launch_projectile(
                [x + dx, y + 1.5, z],
                [-dx, 0., 0.],
                262,
                Some(archer.owner),
            );
            life.alchemy.payloads.insert(shot, Stack::one(SPECTRAL));
            life = serde_json::from_slice(&serde_json::to_vec(&life).unwrap()).unwrap();
            life.tick_players(&mut w, [(&archer, &avatar)]);
            life.deliver_progress(&mut archer);
            let target = life.entities.iter().find(|e| e.id == id).unwrap();
            assert_eq!(target.health == hp, protected);
            assert_eq!(life.creature_recovery.contains_key(&id), !protected);
            assert_eq!(
                life.recent_hits.credited_player(id, life.time),
                (!protected).then_some(archer.owner)
            );
            assert_eq!(
                life.alchemy.active(id, Effect::Glowing).is_some(),
                !protected
            );
            assert_eq!(archer.journal.has(Goal::ShootArrow), !protected);
        }
    }

    #[test]
    fn emerging_warden_waits_for_active_turns_and_survives_damage_until_turn_136() {
        let (mut life, mut w) = cavern();
        life.finish_warning(&w, P, 4);
        let id = life.entities[0].id;
        let hp = life.entities[0].health;
        let at = life.entities[0].at;
        for step in 1..=136 {
            if step == 70 {
                life = serde_json::from_slice(&serde_json::to_vec(&life).unwrap()).unwrap();
                life.tick(&mut w, &[]);
            }
            life.tick(&mut w, &[middle(P)]);
            let e = life.entities.iter_mut().find(|e| e.id == id).unwrap();
            if step <= 135 {
                assert_eq!(e.at, at);
            }
            rescue::hands!(life).injure(e, 1, &mut life.alchemy);
            assert_eq!(e.health, hp - u16::from(step == 136), "turn {step}");
        }
    }
}
