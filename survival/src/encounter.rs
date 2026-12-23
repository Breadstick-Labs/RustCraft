//! Shared End progression. Each dimension owns one encounter, including its in-flight projectiles.
use crate::{
    Stack,
    dragon::{Dragon, Phase},
    eyes::{FlyingEye, InsertResult, PortalEyes},
    life::{Aim, Body, Cell, Collected, Command, Creature, Explorer, Life, Point},
};
use rustcraft_voxel::{Block, World};
use serde::{Deserialize, Serialize};

#[derive(Default, Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum Ending {
    #[default]
    Unseen,
    Reading,
    Seen,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Reward {
    pub at: Point,
    pub xp: u32,
    #[serde(default)]
    expires: Option<u64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    victim: Option<u64>,
}

#[derive(Default, Clone, Debug, Serialize, Deserialize)]
pub struct Encounter {
    pub dragon: Option<Dragon>,
    portal: Option<PortalEyes>,
    eyes: Vec<FlyingEye>,
    rewards: Vec<Reward>,
    sequence: u64,
    #[serde(skip)]
    blasts: Vec<Point>,
}

#[derive(Default, Clone, Debug, Serialize, Deserialize)]
pub struct View {
    pub dragon: Option<Dragon>,
    pub eyes: Vec<Point>,
    pub filled: Vec<Cell>,
    pub rewards: Vec<Point>,
}

fn distance(a: Point, b: Point) -> f32 {
    (0..3).map(|i| (a[i] - b[i]).powi(2)).sum()
}

impl Encounter {
    pub(crate) fn filled_frame(&self, p: Cell) -> bool {
        self.portal.as_ref().is_some_and(|portal| portal.filled(p))
    }

    pub(crate) fn creature_xp(kind: Creature, time: u64) -> u32 {
        match kind {
            Creature::Villager | Creature::SnowGolem => 0,
            Creature::Blaze => 10,
            k if k.monster() => 5,
            _ => 1 + (crate::environment::mix(time) % 3) as u32,
        }
    }

    pub(crate) fn creature_reward(&mut self, id: u64, xp: u32, at: Point, time: u64) {
        if xp > 0 {
            self.drop_experience(xp, at, time);
            self.rewards.last_mut().unwrap().victim = Some(id);
        }
    }

    /// A death may share a cell and tick with other deaths and mined ore.
    pub(crate) fn consume_creature_reward(&mut self, id: u64) -> Option<u32> {
        let index = self.rewards.iter().position(|r| r.victim == Some(id))?;
        Some(self.rewards.remove(index).xp)
    }

    pub(crate) fn drop_experience(&mut self, xp: u32, at: Point, time: u64) {
        if xp > 0 {
            self.rewards.push(Reward {
                at,
                xp,
                expires: Some(time.saturating_add(6000)),
                victim: None,
            });
        }
    }
    pub fn view(&self, feet: Point) -> View {
        let close = |p: Point| distance(p, feet) < 96.0_f32.powi(2);
        View {
            dragon: self.dragon.clone(),
            eyes: self
                .eyes
                .iter()
                .map(|e| e.position)
                .filter(|p| close(*p))
                .collect(),
            filled: self
                .portal
                .iter()
                .flat_map(PortalEyes::positions)
                .copied()
                .filter(|p| close(p.map(|v| v as f32)))
                .take(128)
                .collect(),
            rewards: self
                .rewards
                .iter()
                .map(|r| r.at)
                .filter(|p| close(*p))
                .collect(),
        }
    }
}

impl Life {
    pub(super) fn forget_frame(&mut self, p: Cell) {
        if let Some(portal) = &mut self.encounter.portal {
            portal.forget(p);
        }
    }

    pub(crate) fn encounter_tick(&mut self, w: &mut World, players: &[Point], targets: &[Point]) {
        if players.is_empty() {
            return;
        }
        if let Some(portal) = &mut self.encounter.portal {
            portal.reconcile(w);
        } else if w.generator().structures() {
            self.encounter.portal = Some(PortalEyes::for_world(w));
        }
        if w.generator().is_end() {
            if self.rules.allows_monsters()
                && self.time.is_multiple_of(100)
                && self.entities.len() < 128
            {
                let n = self.time / 100;
                let p = players[n as usize % players.len()];
                let angle = ((w.seed().wrapping_add(n * 29) % 360) as f32).to_radians();
                let x = (p[0] + angle.sin() * 28.).floor() as i32;
                let z = (p[2] + angle.cos() * 28.).floor() as i32;
                if let Some(pos) = (32..105).rev().find_map(|y| {
                    if w.get(x, y, z) != Block::EndStone || w.get(x, y + 1, z) != Block::Air {
                        return None;
                    }
                    self.spawn_position(w, [x, y + 1, z], Creature::Enderman)
                }) && self
                    .entities
                    .iter()
                    .filter(|e| {
                        matches!(e.body, Body::Creature(Creature::Enderman))
                            && distance(e.at, p) < 64. * 64.
                    })
                    .count()
                    < 12
                {
                    self.spawn_creature(pos, Creature::Enderman);
                }
            }
            let dragon = self
                .encounter
                .dragon
                .get_or_insert_with(|| Dragon::new(w.seed()));
            let shattered = dragon.take_shattered();
            self.encounter.blasts = Dragon::crystal_positions(w.seed())
                .into_iter()
                .enumerate()
                .filter_map(|(i, p)| (shattered & (1 << i) != 0).then_some(p))
                .collect();
            let observers = if matches!(dragon.phase, crate::dragon::Phase::Dying(_)) {
                players
            } else {
                targets
            };
            let outcome = dragon.tick(w, observers);
            // Crystal destruction provokes a return shot. Fireballs leave
            // harvestable breath only on impact, never at the player's feet
            // through an intervening wall.
            if dragon.phase == crate::dragon::Phase::Flying
                && self.rules.difficulty != crate::Difficulty::Peaceful
                && (shattered != 0 || self.time.is_multiple_of(160))
                && let Some(&target) = targets.iter().min_by(|a, b| {
                    distance(**a, dragon.position).total_cmp(&distance(**b, dragon.position))
                })
            {
                let head = dragon.head();
                for _ in 0..shattered.count_ones().max(1) {
                    self.cast_dragon_fireball(head, target);
                }
            }
            for cell in outcome.changes {
                self.reconcile_cell(w, cell);
                self.environment.mark(cell);
            }
            if let Some((at, xp)) = outcome.experience {
                if let Some(sites) = rustcraft_voxel::structures::gateway_sites(w) {
                    for p in sites {
                        self.change(w, p, Block::EndGateway);
                    }
                    self.gateway_birth = Some(self.time);
                }
                for i in 0..20 {
                    let angle = i as f32 * std::f32::consts::TAU / 20.;
                    self.encounter.rewards.push(Reward {
                        at: [at[0] + angle.cos() * 4., at[1], at[2] + angle.sin() * 4.],
                        xp: xp / 20,
                        expires: None,
                        victim: None,
                    });
                }
            }
        }
        self.encounter.rewards.retain_mut(|orb| {
            if orb.expires.is_some_and(|t| self.time >= t) {
                return false;
            }
            if let Some(target) = players
                .iter()
                .min_by(|a, b| distance(**a, orb.at).total_cmp(&distance(**b, orb.at)))
            {
                let d = distance(*target, orb.at).sqrt();
                if (0.1..8.).contains(&d) {
                    for (coordinate, goal) in orb.at.iter_mut().zip(target) {
                        *coordinate += (goal - *coordinate) * (1. - d / 8.) * 0.2 / d;
                    }
                }
            }
            true
        });
        let mut drops = Vec::new();
        self.encounter.eyes.retain_mut(|e| {
            if !e.tick() {
                return true;
            }
            if e.recoverable {
                drops.push((e.position, 381));
            }
            false
        });
        for (p, id) in drops {
            self.drop_stack(p, Stack::one(id));
        }
    }
    pub(crate) fn encounter_actor(&mut self, actor: &mut Explorer, feet: Point) {
        for &blast in &self.encounter.blasts {
            let d = distance(blast, feet).sqrt();
            if d < 6. {
                actor.hurt(((6. - d) * 4.) as u8, 3, true);
            }
        }
        if let Some(dragon) = &self.encounter.dragon
            && dragon.phase == Phase::Flying
            && self.time.is_multiple_of(10)
            && distance(feet, dragon.position) < 4.5 * 4.5
        {
            actor.hurt(10, 0, true);
        }
        if actor.vitals.health == 0 {
            return;
        }
        self.collect_experience(actor, feet);
    }

    pub(crate) fn collect_experience(&mut self, actor: &mut Explorer, feet: Point) {
        self.encounter.rewards.retain(|reward| {
            if distance(feet, reward.at) < 9. {
                actor.gear.gain(reward.xp);
                self.receipts.record(
                    self.time,
                    actor.owner,
                    reward.at,
                    feet,
                    Collected::Experience(reward.xp),
                );
                false
            } else {
                true
            }
        });
    }
    pub(crate) fn encounter_act(
        &mut self,
        w: &mut World,
        actor: &mut Explorer,
        aim: Aim,
        cmd: Option<Command>,
    ) -> bool {
        let item = actor.pack.items.belt[aim.slot].map_or(0, |s| s.id);
        let origin = [aim.feet[0], aim.feet[1] + 1.62, aim.feet[2]];
        if matches!(cmd, Some(Command::Use | Command::Attack))
            && let Some((p, _)) = aim.hit
            && w.get(p[0], p[1], p[2]) == Block::DragonEgg
        {
            let mut r = w.seed() ^ self.time ^ self.encounter.sequence;
            for _ in 0..128 {
                r = r.wrapping_mul(6364136223846793005).wrapping_add(1);
                let q = [
                    p[0] + ((r >> 24) % 31) as i32 - 15,
                    p[1] + ((r >> 40) % 15) as i32 - 7,
                    p[2] + ((r >> 8) % 31) as i32 - 15,
                ];
                if (w.min_y() + 1..w.max_y() - 1).contains(&q[1])
                    && w.get(q[0], q[1], q[2]) == Block::Air
                {
                    self.encounter.sequence = self.encounter.sequence.wrapping_add(1);
                    self.change(w, p, Block::Air);
                    self.change(w, q, Block::DragonEgg);
                    break;
                }
            }
            return true;
        }
        match cmd {
            Some(Command::Use) if item == 381 && w.generator().is_overworld() => {
                if let Some((p, _)) = aim.hit
                    && w.get(p[0], p[1], p[2]) == Block::EndPortalFrame
                {
                    let portal = self
                        .encounter
                        .portal
                        .get_or_insert_with(|| PortalEyes::for_world(w));
                    match portal.insert(w, p) {
                        InsertResult::Invalid | InsertResult::Duplicate => return true,
                        InsertResult::Opened([x, y, z]) => {
                            for dx in -1..=1 {
                                for dz in -1..=1 {
                                    self.environment.mark([x + dx, y, z + dz]);
                                }
                            }
                        }
                        InsertResult::Added => {}
                    }
                } else if w.generator().structures() && self.encounter.eyes.len() < 64 {
                    self.encounter.sequence = self.encounter.sequence.wrapping_add(1);
                    self.encounter.eyes.push(FlyingEye::toward(
                        w.generator(),
                        w.seed(),
                        origin,
                        self.encounter.sequence,
                    ));
                } else {
                    return true;
                }
                actor.journal.use_item(item);
                crate::inventory::take_one(&mut actor.pack.items.belt[aim.slot]);
                true
            }
            Some(Command::Attack) if self.encounter.dragon.is_some() => {
                let dragon = self.encounter.dragon.as_mut().unwrap();
                let weapon = match item {
                    268 | 283 => 4,
                    272 => 5,
                    267 => 6,
                    276 => 7,
                    _ => 1,
                };
                let damage = weapon
                    + u16::from(actor.gear.strength())
                    + actor.pack.items.belt[aim.slot]
                        .map_or(0, |s| u16::from(s.spells().level(16)));
                let damage = damage.saturating_sub(u16::from(actor.gear.weakness()));
                for step in 1..=24 {
                    let p =
                        std::array::from_fn(|i| origin[i] + aim.direction[i] * step as f32 / 6.);
                    let [x, y, z] = p.map(|v| v.floor() as i32);
                    if w.get(x, y, z).is_solid() {
                        break;
                    }
                    if dragon.hit_at(w.seed(), p, damage) {
                        if actor.mode != crate::progress::Mode::Creative {
                            crate::wear_on_hit(&mut actor.pack.items.belt[aim.slot], self.time);
                        }
                        return true;
                    }
                }
                false
            }
            _ => false,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{CraftGrid, Inventory, progress::Mode, travel::Dimension};
    use rustcraft_voxel::Generator;
    use rustcraft_voxel::{portals, strongholds};

    #[test]
    fn only_an_orb_transfer_emits_a_collection_even_across_a_level_boundary() {
        let (mut life, mut actor) = (Life::default(), Explorer::default());
        let feet = [0., 100., 0.];
        life.time = 24;
        actor.gear.gain(7);
        assert_eq!(actor.gear.levels, 1);
        assert!(life.collections(&actor, feet).is_empty());
        for xp in [1, 2, 7] {
            life.encounter.drop_experience(xp, feet, life.time);
        }
        life.encounter_actor(&mut actor, [3., 100., 0.]);
        assert!(life.collections(&actor, feet).is_empty());
        life.encounter_actor(&mut actor, feet);
        life.encounter_actor(&mut actor, feet);
        assert_eq!(actor.gear.levels, 2);
        assert_eq!(
            life.collections(&actor, feet)
                .iter()
                .map(|e| e.kind)
                .collect::<Vec<_>>(),
            [1, 2, 7].map(Collected::Experience)
        );
    }

    #[test]
    fn creative_collects_experience_once_without_encounter_damage() {
        let (mut life, mut actor) = (Life::default(), Explorer::default());
        let mut world = World::new(64);
        let feet = [0., 110., 0.];
        actor.mode = Mode::Creative;
        life.encounter.blasts.push(feet);
        life.encounter.drop_experience(7, feet, life.time);
        for _ in 0..2 {
            life.tick_actor(&mut world, &mut actor, feet, false);
            assert_eq!(actor.gear.levels, 1);
            assert_eq!(actor.vitals.health, 20);
            assert!(life.encounter.rewards.is_empty());
            assert_eq!(life.collections(&actor, feet).len(), 1);
        }
    }

    fn aim(p: Point, hit: Option<(Cell, Cell)>) -> Aim {
        Aim {
            feet: p,
            direction: [1., 0., 0.],
            slot: 0,
            hit,
            can_place: true,
        }
    }

    #[test]
    fn locator_credit_tracks_launch_and_first_insert_even_when_the_hand_is_restored() {
        let feet = [0.5, 110., 0.5];
        let frame = [2, 111, 0];
        for mode in [Mode::Survival, Mode::Creative, Mode::Hardcore] {
            let mut world = World::new(73);
            world.set(2, 111, 0, Block::EndPortalFrame);
            let mut life = Life::default();
            let mut actor = Explorer::default();
            actor.mode = mode;
            actor.pack.items.belt[0] = Some(Stack {
                count: 3,
                ..Stack::one(381)
            });
            let hit = Some((frame, [1, 111, 0]));
            for (target, uses) in [(None, 1), (hit, 2), (hit, 2)] {
                life.act(
                    &mut world,
                    &mut actor,
                    aim(feet, target),
                    false,
                    Some(Command::Use),
                );
                assert_eq!(life.encounter.eyes.len(), 1);
                if target.is_some() {
                    assert!(life.encounter.portal.as_ref().unwrap().filled(frame));
                }
                let spent = if mode == Mode::Creative {
                    0
                } else {
                    uses as u8
                };
                assert_eq!(actor.pack.items.belt[0].unwrap().count, 3 - spent);
                assert_eq!(
                    actor.journal.used.get(&381),
                    Some(&uses),
                    "{mode:?} {target:?}"
                );
            }
        }
    }

    #[test]
    fn refused_locator_launch_preserves_hand_and_journal() {
        let feet = [0.5, 110., 0.5];
        for generator in [
            Generator::WILDERNESS,
            Generator::Nether,
            Generator::End,
            Generator::CURRENT,
        ] {
            let mut world = World::with_generator(73, generator);
            let mut life = Life::default();
            let count = if generator.structures() { 64 } else { 0 };
            life.encounter
                .eyes
                .resize(count, FlyingEye::throw(73, feet, 1));
            for mode in [Mode::Survival, Mode::Creative] {
                let mut actor = Explorer::default();
                actor.mode = mode;
                actor.pack.items.belt[0] = Some(Stack::one(381));
                life.act(
                    &mut world,
                    &mut actor,
                    aim(feet, None),
                    false,
                    Some(Command::Use),
                );
                assert_eq!(life.encounter.eyes.len(), count);
                assert_eq!(actor.pack.items.belt[0], Some(Stack::one(381)));
                assert!(!actor.journal.used.contains_key(&381));
            }
        }
    }

    #[test]
    fn creative_removal_retires_only_the_old_frame_even_across_reload() {
        use rustcraft_voxel::player::Player;
        let mut world = World::new(73);
        let mut life = Life::default();
        let mut player = Player::new(73);
        player.feet = [-0.5, 110., 2.5];
        player.yaw = 0.;
        player.pitch = 0.;
        let frame = [-1, 111, -1];
        let back = [-1, 111, -2];
        world.set(-1, 109, 2, Block::Stone);
        world.set(-1, 111, -2, Block::Stone);
        world.set(-1, 111, -1, Block::EndPortalFrame);
        let mut builder = Explorer::default();
        builder.mode = Mode::Creative;
        let mut visitor = Explorer::default();
        visitor.owner = 2;
        visitor.pack.items.belt[0] = Some(Stack {
            count: 2,
            ..Stack::one(381)
        });
        let press =
            |w: &mut World, life: &mut Life, actor: &mut Explorer, target, cmd: Option<Command>| {
                let hit = player.target(w).unwrap();
                assert_eq!(hit.cell.to_array(), target);
                let aim = Aim {
                    feet: player.feet,
                    direction: player.forward().to_array(),
                    slot: 0,
                    hit: Some((target, hit.previous.to_array())),
                    can_place: !player.overlaps(hit.previous),
                };
                life.act_from(w, actor, aim, cmd.is_none(), cmd, Some(&player))
            };
        let visible = |l: &Life| l.encounter.view(player.feet).filled.contains(&frame);
        let pick = Some(Command::PickBlock);
        let use_item = Some(Command::Use);
        press(&mut world, &mut life, &mut builder, frame, pick);
        assert_eq!(builder.pack.items.belt[0], Some(Stack::one(120)));
        press(&mut world, &mut life, &mut visitor, frame, use_item);
        assert!(visible(&life));
        press(&mut world, &mut life, &mut visitor, frame, None);
        assert!(visible(&life));
        press(&mut world, &mut life, &mut builder, frame, None);
        assert!(!visible(&life));
        assert_eq!(world.get(-1, 111, -1), Block::Air);

        let mut bytes = Vec::new();
        world.snapshot().write_to(&mut bytes).unwrap();
        world = World::from_bytes(&bytes).unwrap();
        let save = serde_json::to_vec(&(life, builder, visitor)).unwrap();
        (life, builder, visitor) = serde_json::from_slice(&save).unwrap();
        assert!(!visible(&life));
        press(&mut world, &mut life, &mut builder, back, use_item);
        assert_eq!(world.get(-1, 111, -1), Block::EndPortalFrame);
        assert!(!visible(&life));
        assert_eq!(visitor.pack.items.belt[0], Some(Stack::one(381)));
        assert_eq!(visitor.journal.used.get(&381), Some(&1));
        assert!(!builder.journal.used.contains_key(&381));
        assert_eq!(builder.journal.used.get(&120), Some(&1));
        assert_eq!(builder.pack.items.belt[0], Some(Stack::one(120)));
        assert!(life.entities.is_empty());
        for actor in [&visitor, &builder] {
            let items = &actor.pack.items;
            assert!(
                items.belt[1..]
                    .iter()
                    .chain(&items.bag)
                    .all(Option::is_none)
            );
            assert_eq!(actor.journal.bits(), 0);
        }
        press(&mut world, &mut life, &mut visitor, frame, use_item);
        assert_eq!(visitor.pack.items.belt[0], None);
        assert_eq!(visitor.journal.used.get(&381), Some(&2));
        assert!(visible(&life));
    }

    #[test]
    fn legacy_frame_cleanup_preserves_real_fills_without_loading_columns() {
        let mut world = World::new(73);
        let mut life = Life::default();
        let mut portal = PortalEyes::generated(world.seed());
        let natural = *portal.positions().next().unwrap();
        let removed = [-33, 111, -17];
        let kept = [47, 111, 31];
        for [x, y, z] in [removed, kept] {
            world.set(x, y, z, Block::EndPortalFrame);
            assert_eq!(portal.insert(&mut world, [x, y, z]), InsertResult::Added);
        }
        world.set(-33, 111, -17, Block::Air);
        life.encounter.portal = Some(portal);
        let mut bytes = Vec::new();
        world.snapshot().write_to(&mut bytes).unwrap();
        world = World::from_bytes(&bytes).unwrap();
        life = serde_json::from_slice(&serde_json::to_vec(&life).unwrap()).unwrap();
        let columns = world.loaded_count();
        life.encounter_tick(&mut world, &[[0., 110., 0.]], &[]);
        let portal = life.encounter.portal.as_ref().unwrap();
        assert_eq!(world.loaded_count(), columns);
        assert!(!portal.filled(removed));
        assert!(portal.filled(kept));
        assert!(portal.filled(natural));

        // An edit before lazy initialization must also retire a generated fill.
        let mut fresh = Life::default();
        assert!(fresh.change(&mut world, natural, Block::Air));
        assert!(fresh.change(&mut world, natural, Block::EndPortalFrame));
        fresh.encounter_tick(&mut world, &[[0., 110., 0.]], &[]);
        assert!(!fresh.encounter.portal.as_ref().unwrap().filled(natural));
    }

    #[test]
    fn craft_eyes_find_stronghold_and_open_only_after_twelve_frames() {
        let mut world = World::new(73);
        let mut life = Life::default();
        let mut actor = Explorer::default();
        let mut grid = CraftGrid::default();
        let mut ingredients = Inventory::default();
        grid.slots[0] = Some(Stack::one(369));
        assert_eq!(grid.collect(false, &mut ingredients).unwrap().id, 377);
        for _ in 0..7 {
            grid.slots[0] = Some(Stack::one(369));
            grid.collect(false, &mut ingredients).unwrap();
        }
        let mut powder = ingredients.belt[0].take().unwrap();
        for _ in 0..14 {
            powder.count -= 1;
            grid.slots[0] = Some(Stack::one(377));
            grid.slots[1] = Some(Stack::one(368));
            assert_eq!(grid.collect(false, &mut actor.pack.items).unwrap().id, 381);
        }
        assert_eq!(powder.count, 2);
        let home = [0., 70., 0.];
        life.tick(&mut world, &[home]);
        life.act(
            &mut world,
            &mut actor,
            aim(home, None),
            false,
            Some(Command::Use),
        );
        assert_eq!(life.encounter.view(home).eyes.len(), 1);
        let [x, z] = strongholds(world.seed())[0];
        let (_, frames) = portals::end_frame(&mut world, [x + 2, 25, z]).unwrap();
        let feet = [x as f32 + 0.5, 26., z as f32 + 0.5];
        let count = actor.pack.items.belt[0].unwrap().count;
        let remaining = frames
            .iter()
            .filter(|&&f| !life.encounter.portal.as_ref().unwrap().filled(f))
            .count();
        for cell in frames {
            life.act(
                &mut world,
                &mut actor,
                aim(feet, Some((cell, cell))),
                false,
                Some(Command::Use),
            );
        }
        assert_eq!(
            usize::from(count - actor.pack.items.belt[0].unwrap().count),
            remaining
        );
        assert_eq!(actor.journal.used.get(&381), Some(&(1 + remaining as u32)));
        let travel = actor
            .journey
            .contact(&mut world, [feet[0], 25., feet[2]])
            .unwrap();
        assert_eq!(travel.dest, Dimension::End);
    }
    #[test]
    fn egg_falls_onto_torch_and_becomes_one_collectible_trophy() {
        let mut world = World::with_generator(12, Generator::End);
        let mut life = Life::default();
        let feet = [12.5, 107., 12.5];
        life.change(&mut world, [12, 106, 12], Block::EndStone);
        life.change(&mut world, [12, 107, 12], Block::Torch);
        life.change(&mut world, [12, 110, 12], Block::DragonEgg);
        for _ in 0..30 {
            life.tick(&mut world, &[feet]);
        }
        assert!((107..=110).all(|y| world.get(12, y, 12) != Block::DragonEgg));
        assert_eq!(
            life.entities
                .iter()
                .filter(|e| matches!(e.body,Body::Drop(s) if s.id==122))
                .count(),
            1
        );
    }
    #[test]
    fn bow_and_melee_defeat_shared_dragon_and_collect_reward_once() {
        defeat_shared_dragon(Generator::End);
    }

    fn defeat_shared_dragon(generator: Generator) -> (World, Life) {
        let mut world = World::with_generator(124, generator);
        let mut life = Life::default();
        let mut a = Explorer::default();
        let mut b = Explorer::default();
        let far = [120., 65., 0.];
        life.tick(&mut world, &[far]);
        a.pack.items.belt[0] = Some(Stack::one(261));
        a.pack.items.bag[0] = Some(Stack {
            count: 10,
            ..Stack::one(262)
        });
        for p in Dragon::crystal_positions(world.seed()) {
            let feet = [p[0] - 5., p[1] - 1.62, p[2]];
            life.act(
                &mut world,
                &mut a,
                aim(feet, None),
                false,
                Some(Command::Use),
            );
            for _ in 0..20 {
                life.tick(&mut world, &[feet]);
            }
            life.act(
                &mut world,
                &mut a,
                aim(feet, None),
                false,
                Some(Command::ReleaseWeapon),
            );
            for _ in 0..3 {
                life.tick(&mut world, &[feet]);
            }
        }
        assert!(a.pack.items.bag[0].is_none());
        assert_eq!(life.encounter.dragon.as_ref().unwrap().crystals, 0);
        a.pack.items.belt[0] = Some(Stack::one(276));
        for _ in 0..50 {
            if !matches!(life.encounter.dragon.as_ref().unwrap().phase, Phase::Flying) {
                break;
            }
            let p = life.encounter.dragon.as_ref().unwrap().head();
            let feet = [p[0] - 2., p[1] - 1.62, p[2]];
            life.act(
                &mut world,
                &mut a,
                aim(feet, None),
                false,
                Some(Command::Attack),
            );
            for _ in 0..10 {
                life.tick(&mut world, &[far]);
            }
        }
        assert!(matches!(
            life.encounter.dragon.as_ref().unwrap().phase,
            Phase::Dying(_)
        ));
        let persisted = serde_json::to_vec(&life).unwrap();
        life = serde_json::from_slice(&persisted).unwrap();
        for _ in 0..200 {
            life.tick(&mut world, &[far]);
        }
        assert_eq!(
            life.encounter.dragon.as_ref().unwrap().phase,
            Phase::Finished
        );
        assert_eq!(
            life.encounter.rewards.iter().map(|r| r.xp).sum::<u32>(),
            20_000
        );
        let locations: Vec<_> = life.encounter.rewards.iter().map(|r| r.at).collect();
        life.encounter_actor(&mut a, locations[0]);
        for &p in &locations {
            life.encounter_actor(&mut b, p);
        }
        assert!(a.gear.levels > 0 && b.gear.levels > 0 && life.encounter.rewards.is_empty());
        for _ in 0..220 {
            life.tick(&mut world, &[far]);
        }
        assert!(life.encounter.rewards.is_empty());
        assert!((0..125).any(|y| world.get(0, y, 0) == Block::DragonEgg));
        (world, life)
    }

    #[test]
    fn passage_walk_through_a_saved_gateway_after_the_dragon_fight() {
        use rustcraft_voxel::player::Player;
        let (mut world, life) = defeat_shared_dragon(Generator::FurnishedEnd);
        let mut actor = Explorer::default();
        actor.journey.dimension = Dimension::End;
        for blocked in [true, false] {
            world.set(1153, 66, 0, if blocked { Block::Stone } else { Block::Air });
            let mut bytes = Vec::new();
            world.snapshot().write_to(&mut bytes).unwrap();
            let mut w = World::from_bytes(&bytes).unwrap();
            let mut l: Life = serde_json::from_slice(&serde_json::to_vec(&life).unwrap()).unwrap();
            let mut player = Player::new(w.seed());
            player.relocate([59.5, 68., 0.5]);
            player.yaw = std::f32::consts::FRAC_PI_2;
            for _ in 0..20 {
                actor.move_player(&mut w, &mut player, [0., 1.], false, false, false);
                if player.feet[0] >= 60. {
                    break;
                }
            }
            assert_eq!(player.feet.map(|v| v.floor() as i32), [60, 68, 0]);
            assert_eq!(w.loaded_block([1152, 65, 0]), None);
            let out = l.act_from(
                &mut w,
                &mut actor,
                aim(player.feet, None),
                false,
                None,
                Some(&player),
            );
            if blocked {
                assert_eq!(out.teleport, None);
                assert_eq!(w.get(1153, 66, 0), Block::Stone);
                continue;
            }
            assert_eq!(out.teleport, Some([1153.5, 65., 0.5]));
            player.relocate(out.teleport.unwrap());
            for _ in 0..3 {
                for _ in 0..3 {
                    actor.move_player(&mut w, &mut player, [0., 0.], false, false, false);
                }
                l.tick(&mut w, &[player.feet]);
                let out = l.act_from(
                    &mut w,
                    &mut actor,
                    aim(player.feet, None),
                    false,
                    None,
                    Some(&player),
                );
                assert_eq!(out.teleport, None);
                assert_eq!(player.feet, [1153.5, 65., 0.5]);
            }
        }
    }
}
