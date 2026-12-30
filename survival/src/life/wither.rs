//! Structure matching is anchored to the skull just placed. Looking at all
//! perpendicular axes lets inverted and horizontal arrangements work too.
use super::*;
use Creature::Wither;

impl crate::life::Actor {
    pub(super) fn charging(&self) -> bool {
        self.form.spawn_ticks() != 0 && matches!(self.body, Body::Creature(Wither))
    }
    pub(super) fn wither_armor(&self) -> bool {
        self.health <= 150 && matches!(self.body, Body::Creature(Wither))
    }
}

impl Life {
    pub fn summon_wither(&mut self, at: Point) {
        self.entity(at, Body::Creature(Wither), 100);
        self.entities.last_mut().unwrap().form = Form::Wither { spawn_ticks: 220 };
    }
    pub(super) fn construct_wither(&mut self, w: &mut World, p: Cell, dispenser: bool) -> bool {
        if self.rules.difficulty == Difficulty::Peaceful || p[1] < w.min_y() || p[1] >= w.max_y() {
            return false;
        }
        let soul = |b| matches!(b, Block::SoulSoil | Block::SoulSand);
        if dispenser && at(w, p) != Block::Air {
            return false;
        }
        for up in [1, 2, 0] {
            for sign in [1, -1] {
                let mut below = p;
                below[up] -= sign;
                if below[1] < w.min_y() || below[1] >= w.max_y() || !soul(at(w, below)) {
                    continue;
                }
                for across in (0..3).filter(|i| *i != up) {
                    for offset in [-1, 0, 1] {
                        let pos = |h: i32, delta: i32| {
                            let mut q = p;
                            q[up] -= h * sign;
                            q[across] += delta + offset;
                            q
                        };
                        let fits = (-1..=1).all(|delta| {
                            let head = pos(0, delta);
                            let root = pos(2, delta);
                            let valid = |q: Cell| q[1] >= w.min_y() && q[1] < w.max_y();
                            valid(head)
                                && valid(root)
                                && (dispenser && head == p || at(w, head).launch_id() == 4325)
                                && soul(at(w, pos(1, delta)))
                                && (if delta == 0 {
                                    soul(at(w, root))
                                } else {
                                    at(w, root) == Block::Air
                                })
                        });
                        if !fits {
                            continue;
                        }
                        // No part is consumed until every occupied and empty
                        // cell has passed the same validation.
                        for delta in -1..=1 {
                            for h in 0..=1 {
                                self.change(w, pos(h, delta), Block::Air);
                            }
                        }
                        let root = pos(2, 0);
                        self.change(w, root, Block::Air);
                        let mut spawn = center(root);
                        spawn[1] = root[1] as f32 + 0.05;
                        self.summon_wither(spawn);
                        self.constructed(Wither, spawn);
                        return true;
                    }
                }
            }
        }
        false
    }
}
impl Life {
    pub(super) fn sunder(&mut self, w: &mut World, [x, y, z]: Cell, blue: bool) {
        if !self.rules.mob_griefing {
            return;
        }
        // Both the body and an empowered skull bypass ordinary resistance.
        // Use the world edit path so affected containers still shed contents.
        for dx in -1..=1 {
            for dz in -1..=1 {
                for dy in if blue { -1..=1 } else { 0..=3 } {
                    if blue && dx * dx + dy * dy + dz * dz > 1 {
                        continue;
                    }
                    if y + dy < w.min_y() || y + dy >= w.max_y() {
                        continue;
                    }
                    let p = [x + dx, y + dy, z + dz];
                    let b = at(w, p);
                    if b.is_air()
                        || (!blue && b.is_fluid())
                        || b == Block::NetherPortal
                        || crate::encounter::boss_immune(b)
                    {
                        continue;
                    }
                    let drop =
                        crate::mining::harvest_state(b, 278, false, true).and_then(|d| d.drop);
                    if self.change(w, p, Block::Air)
                        && !b.is_shulker_box()
                        && !b.is_head()
                        && b.launch_id() != 4328
                        && let Some(stack) = drop
                    {
                        self.drop_stack(center(p), stack);
                    }
                }
            }
        }
    }
}

impl Life {
    pub(super) fn heal_crown(&mut self, id: u64) {
        if let Some(e) = self
            .entities
            .iter_mut()
            .find(|e| e.id == id && e.health > 0 && matches!(e.body, Body::Creature(Wither)))
        {
            e.health = e.health.saturating_add(5).min(Wither.max_hp());
        }
    }

    // Resolve after the skull blast so it cannot consume its own reward.
    pub(super) fn rose_for(&mut self, w: &mut World, point: Point, credit: Option<(u64, u64)>) {
        if let Some((source, hit)) = credit
            && self.time.wrapping_sub(hit) <= 100
            && self
                .entities
                .iter()
                .any(|e| e.id == source && e.health > 0 && matches!(e.body, Body::Creature(Wither)))
        {
            self.rose(w, point);
        }
    }

    fn rose(&mut self, w: &mut World, point: Point) {
        let p = cell(point);
        if self.rules.mob_griefing
            && at(w, p) == Block::Air
            && crate::environment::plant_supported(w, p, Block::WitherRose)
            && self.change(w, p, Block::WitherRose)
        {
            return;
        }
        let flower = crate::placement::pick(Block::WitherRose).expect("wither rose item");
        self.drop_stack(point, flower);
    }
}
#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wither_body_and_blue_skulls_spare_operator_blocks_and_obey_griefing() {
        use Block::*;
        for blue in [false, true] {
            let mut life = Life::default();
            let mut w = World::with_generator(9, rustcraft_voxel::Generator::Void);
            let p = [8, 115, 8];
            for block in [
                Bedrock,
                MovingPiston,
                NetherPortal,
                EndPortal,
                EndPortalFrameEast,
                EndGateway,
                ReinforcedDeepslate,
                Barrier,
                Light3,
                CommandBlock1,
                ChainCommandBlock5,
                RepeatingCommandBlock8,
                Jigsaw,
                StructureSave,
                TestLog,
                TestPassed,
            ] {
                w.set(8, 115, 8, block);
                w.set(9, 115, 8, IronBars);
                for enabled in [false, true] {
                    life.rules.mob_griefing = enabled;
                    life.sunder(&mut w, p, blue);
                    assert_eq!(at(&mut w, p), block);
                    assert_eq!(w.get(9, 115, 8), if enabled { Air } else { IronBars });
                }
            }
        }
    }

    #[test]
    fn blocked_rose_drops_the_same_flower_that_grows_on_grass() {
        let mut life = Life::default();
        let mut world = World::new(913);
        let p = [0, 115, 0];
        let point = [0.5, 115., 0.5];
        world.set(0, 114, 0, Block::Grass);
        world.set(0, 115, 0, Block::Air);
        life.rose(&mut world, point);
        assert_eq!(at(&mut world, p), Block::WitherRose);
        assert!(life.entities.is_empty());
        // The second flower cannot replace the first. A default stack
        // for the shared flower ID would craft the wrong stew.
        life.rose(&mut world, point);
        assert_eq!(life.entities.len(), 1);
        let Body::Drop(stack) = life.entities[0].body else {
            panic!("missing flower drop");
        };
        assert_eq!(stack.count, 1);
        assert_eq!(crate::placement::block(stack), Some(Block::WitherRose));
        assert_eq!(
            Stack::stew_from_flower(stack),
            Stack::stew_with(crate::alchemy::Effect::Wither, 140)
        );
    }

    fn frame(w: &mut World, up: usize, sign: i32, across: usize) -> [Cell; 3] {
        let point = |h: i32, dx: i32| {
            let mut p = [0, 115, 0];
            p[up] += h * sign;
            p[across] += dx;
            p
        };
        let mut skulls = [[0; 3]; 3];
        for dx in -1..=1 {
            for h in 0..=2 {
                let [x, y, z] = point(h, dx);
                let b = match (h, dx) {
                    (0, 0) => Block::SoulSand,
                    (0, _) => Block::Air,
                    (1, _) => Block::SoulSoil,
                    _ => {
                        skulls[(dx + 1) as usize] = [x, y, z];
                        Block::WitherSkeletonSkullN
                    }
                };
                w.set(x, y, z, b);
            }
        }
        skulls
    }
    #[test]
    fn only_the_final_skull_can_complete_a_valid_frame_in_each_orientation() {
        let mut w = World::new(1);
        for up in 0..3 {
            for across in (0..3).filter(|i| *i != up) {
                for sign in [-1, 1] {
                    for index in 0..3 {
                        let mut l = Life::default();
                        l.rules.difficulty = Difficulty::Normal;
                        let skulls = frame(&mut w, up, sign, across);
                        let p = skulls[index];
                        let [x, y, z] = p;
                        w.set(x, y, z, Block::Air);
                        assert!(!l.construct_wither(&mut w, skulls[(index + 1) % 3], false));
                        let dispenser = index == 1;
                        if !dispenser {
                            w.set(x, y, z, Block::WitherSkeletonSkull);
                        }
                        let mut corner = [0, 115, 0];
                        corner[across] += 1;
                        l.change(&mut w, corner, Block::Stone);
                        assert!(!l.construct_wither(&mut w, p, dispenser));
                        l.change(&mut w, corner, Block::Air);
                        l.rules.difficulty = Difficulty::Peaceful;
                        assert!(!l.construct_wither(&mut w, p, dispenser));
                        l.rules.difficulty = Difficulty::Normal;
                        assert!(l.construct_wither(&mut w, p, dispenser));
                        assert_eq!(l.entities.len(), 1);
                        assert!(l.entities[0].charging());
                        assert_eq!(l.entities[0].health, 100);
                        assert!(!l.construct_wither(&mut w, p, dispenser));
                        for pos in skulls {
                            assert_eq!(at(&mut w, pos), Block::Air);
                        }
                    }
                }
            }
        }
    }
    #[test]
    fn looting_changes_skull_odds_but_never_the_number_of_stars() {
        let mut l = Life::default();
        l.entity([0., 115., 0.], Body::Creature(Creature::WitherSkeleton), 0);
        let victim = l.entities.pop().unwrap();
        for level in 0..=3 {
            let wins = (0..20000)
                .filter(|t| loot::player_drop(&victim, *t, level, &l.burning).is_some())
                .count();
            assert!(wins.abs_diff(500 + level as usize * 200) < 110, "{wins}");
            l.creature_loot(&victim, level);
            assert!(
                !l.entities
                    .iter()
                    .any(|e| matches!(e.body,Body::Drop(s) if s.id==4325))
            );
            let mut boss = victim.clone();
            boss.body = Body::Creature(Wither);
            l.creature_loot(&boss, level);
            assert_eq!(
                l.entities
                    .iter()
                    .filter(|e| matches!(e.body,Body::Drop(s) if s.id==689&&s.count==1))
                    .count(),
                usize::from(level + 1)
            );
        }
    }

    #[test]
    fn placing_a_skull_consumes_one_frame_and_a_victory_pays_once() {
        let mut w = World::new(1);
        let mut l = Life::default();
        l.rules.difficulty = Difficulty::Normal;
        l.rules.spawn_monsters = false;
        l.rules.spawn_animals = false;
        let [_, p, _] = frame(&mut w, 1, 1, 0);
        w.set(p[0], p[1], p[2], Block::Air);
        let mut a = Explorer::default();
        a.pack.items.belt[0] = Some(Stack::one(4325));
        let aim = Aim {
            feet: [0.5, 115., 3.5],
            direction: [0., 0., -1.],
            hit: Some(([0, 116, 0], p)),
            slot: 0,
            can_place: true,
        };
        l.act(&mut w, &mut a, aim, false, Some(Command::Use));
        assert!(a.pack.items.belt[0].is_none());
        assert_eq!(l.entities.len(), 1);
        assert!(l.entities[0].charging());
        assert!(a.journal.has(crate::progress::Goal::SummonWither));
        let id = l.entities[0].id;
        let stars = |l: &Life| {
            l.entities
                .iter()
                .filter(|e| matches!(e.body,Body::Drop(s) if s.id==689))
                .count()
        };
        l.entities[0].form = Form::Wither { spawn_ticks: 1 };
        l.tick(&mut w, &[aim.feet]);
        assert!(!l.entities[0].charging());
        assert_eq!(stars(&l), 0);
        l.entities[0].health = 1;
        // Intrinsic armor softens the first punch below a full point.
        assert!(l.attack(&mut w, aim, 0, &mut a, 0));
        assert_eq!(stars(&l), 0);
        assert_eq!(l.entities[0].health, 1);
        l.time += 11;
        assert!(l.attack(&mut w, aim, 0, &mut a, 0));
        assert_eq!(stars(&l), 1);
        l = serde_json::from_slice(&serde_json::to_vec(&l).unwrap()).unwrap();
        assert_eq!(l.encounter.consume_creature_reward(id), Some(50));
        assert_eq!(l.encounter.consume_creature_reward(id), None);
        let blast = l.machines.detonate(&mut w, [0, 115, 0], 4, l.time);
        l.apply_blast(&mut w, blast);
        l.tick(&mut w, &[aim.feet]);
        assert_eq!(stars(&l), 1);
    }
}
