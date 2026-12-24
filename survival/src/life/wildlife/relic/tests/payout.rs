//! A single Survival inventory connects both waves to both vaults in Chamber 4.
use super::*;
use rustcraft_voxel::{
    Generator,
    player::{Player, standing_on},
};

const CAGE: Cell = [792, -20, -1368];
const BREEZE: Block = Block::TrialBreezeSpawner;

struct Run {
    life: Life,
    world: World,
    actor: Explorer,
    avatar: Player,
}

impl Run {
    fn until(&mut self, tick: u64) {
        assert!(self.life.time <= tick);
        while self.life.time < tick {
            self.life
                .tick_players(&mut self.world, [(&self.actor, &self.avatar)]);
            self.life
                .tick_actor(&mut self.world, &mut self.actor, self.avatar.feet, false);
            assert!(self.actor.vitals.health > 0, "died at {}", self.life.time);
        }
    }

    fn select(&mut self, id: u16) {
        self.avatar.slot = self
            .actor
            .pack
            .items
            .belt
            .iter()
            .position(|s| s.is_some_and(|s| s.id == id))
            .unwrap_or_else(|| panic!("missing {id} in {:?}", self.actor.pack.items));
    }

    fn aim_at(&mut self, [x, y, z]: Point) -> Aim {
        let p = &mut self.avatar;
        let eye = p.eye();
        let (dx, dz) = (x - eye.x, z - eye.z);
        p.yaw = dx.atan2(-dz);
        p.pitch = (y - eye.y).atan2(dx.hypot(dz));
        let target =
            crate::placement::target(&mut self.world, p, self.actor.pack.items.belt[p.slot]);
        Aim {
            feet: p.feet,
            direction: p.forward().into(),
            slot: p.slot,
            hit: target.map(|t| t.hit),
            can_place: target.is_some_and(|t| t.clear_of(p)),
        }
    }

    fn act(&mut self, aim: Aim, command: Option<Command>) -> Option<Cell> {
        self.life
            .act_from(
                &mut self.world,
                &mut self.actor,
                aim,
                false,
                command,
                Some(&self.avatar),
            )
            .changed
    }

    // Knockback can carry a Breeze behind a pillar. Use the nearest
    // chamber floor where the normal attack ray reaches that Breeze.
    fn approach(&mut self, id: u64, pos: Point) -> Aim {
        let [x, _, z] = cell(pos);
        let mut stands = Vec::new();
        for dx in -2..=2 {
            for dz in -2..=2 {
                if let Some(feet) = standing_on(&mut self.world, [x + dx, -21, z + dz])
                    && dist(feet, pos) >= 0.8
                {
                    stands.push(feet);
                }
            }
        }
        let start = self.avatar.feet;
        stands.sort_by(|a, b| dist(*a, start).total_cmp(&dist(*b, start)));
        for feet in stands {
            self.avatar.feet = feet;
            let aim = self.aim_at(above(pos, 0.9));
            let eye = self.avatar.eye().to_array();
            let reach = aim
                .hit
                .and_then(|(cell, _)| {
                    rustcraft_voxel::player::surface_distance(
                        &mut self.world,
                        cell,
                        eye,
                        aim.direction,
                    )
                })
                .unwrap_or(4.);
            if let Some((index, _)) = self.life.creature_target(eye, aim.direction, reach)
                && self.life.entities[index].id == id
            {
                return aim;
            }
        }
        panic!(
            "no clear attack from {start:?} to {pos:?} at {}",
            self.life.time
        )
    }

    fn win_key(&mut self, start: u64, ominous: bool) {
        self.until(start - 1);
        let cage_side = standing_on(&mut self.world, [792, -21, -1369]).unwrap();
        self.avatar.feet = cage_side;
        self.select(663);
        self.until(start);
        // Deliver the new hand before combat. The preceding bottle use
        // leaves the rematch sword uncharged until the switch is observed.
        let ready = self.aim_at(middle(CAGE));
        self.act(ready, None);
        assert_eq!(at(&mut self.world, CAGE), BREEZE.trial_pose(ominous, 2));
        let before = self.actor.journal.kills;
        // Three fully charged Sharpness II hits defeat a Breeze. Keep
        // twelve ticks even when changing targets. The first kill at +53
        // preserves the second spawn. The last blow sets the seeded key draw.
        let swings: &[u64] = if ominous {
            &[20, 32, 53, 65, 77, 90]
        } else {
            &[20, 32, 53, 65, 77, 89]
        };
        for &offset in swings {
            self.until(start + offset);
            let breeze = self
                .life
                .entities
                .iter()
                .find(|e| matches!(e.body, Body::Creature(Creature::Breeze)))
                .unwrap_or_else(|| panic!("no Breeze at {}", self.life.time));
            let pos = breeze.at;
            let id = breeze.id;
            let health = breeze.health;
            let aim = if ominous {
                self.approach(id, pos)
            } else {
                self.aim_at(above(pos, 0.9))
            };
            self.act(aim, Some(Command::Attack));
            assert_eq!(
                self.life
                    .entities
                    .iter()
                    .find(|e| e.id == id)
                    .map_or(0, |e| e.health),
                health - 10,
                "at {offset} from {:?} to {pos:?}, ominous {ominous}",
                self.avatar.feet
            );
        }
        assert!(self.actor.journal.kills >= before + 2);
        let end = start + swings.last().unwrap() + 1;
        self.until(end);
        assert_eq!(at(&mut self.world, CAGE), BREEZE.trial_pose(ominous, 3));
        self.avatar.feet = cage_side;
        self.until(end + 69);
        let key = Stack::one(if ominous { 676 } else { 675 });
        assert!(!drops(&self.life).contains(&key));
        let mut bytes = Vec::new();
        self.world.snapshot().write_to(&mut bytes).unwrap();
        self.world = World::from_bytes(&bytes).unwrap();
        self.life = serde_json::from_slice(&serde_json::to_vec(&self.life).unwrap()).unwrap();
        assert_eq!(at(&mut self.world, CAGE), BREEZE.trial_pose(ominous, 4));
        self.until(end + 70);
        assert_eq!(at(&mut self.world, CAGE), BREEZE.trial_pose(ominous, 5));
        assert!(drops(&self.life).contains(&key));
        assert!(!self.actor.pack.items.belt.contains(&Some(key)));
        self.until(end + 80);
        assert!(!drops(&self.life).contains(&key));
        self.select(key.id);
        assert_eq!(self.actor.pack.items.belt[self.avatar.slot], Some(key));
    }

    fn unlock(&mut self, tick: u64, vault: Cell, floor: Cell, ominous: bool) {
        self.avatar.feet = standing_on(&mut self.world, floor).unwrap();
        let idle = at(&mut self.world, vault);
        let (face, mode, phase) = idle.vault_state().unwrap();
        assert_eq!((mode, phase), (ominous, 0));
        self.until(tick);
        assert_eq!(at(&mut self.world, vault), Block::vault(face, ominous, 1));
        let aim = self.aim_at(middle(vault));
        assert_eq!(aim.hit.unwrap().0, vault);
        assert_eq!(self.act(aim, Some(Command::Use)), Some(vault));
        assert_eq!(self.actor.pack.items.belt[aim.slot], None);
        self.until(tick + 140);
        assert_eq!(at(&mut self.world, vault), idle);
        assert!(self.life.relics.claimed(vault, self.actor.owner));
    }
}

#[test]
fn generated_trials_earn_both_keys_and_turn_the_first_vault_bottle_into_a_core() {
    // Choose favorable encounter and opening times. Only gear and safe
    // standing positions are supplied. The walking route is tested separately.
    let mut run = Run {
        life: Life {
            time: 123_077,
            ..Default::default()
        },
        world: World::with_generator(3905553, Generator::Trials),
        actor: player(18),
        avatar: Player::new(3905553),
    };
    run.life.rules.difficulty = Difficulty::Easy;
    let mut sword = Stack::one(663);
    let mut spells = crate::enchant::Enchantments::default();
    spells.add(16, 2);
    sword.enchant(spells);
    run.actor.pack.items.belt[0] = Some(sword);
    run.actor.gear.armor = [668, 669, 670, 671].map(|id| Some(Stack::one(id)));
    assert_eq!(at(&mut run.world, CAGE), BREEZE.trial_pose(false, 1));
    run.win_key(123_078, false);
    run.unlock(123_251, [782, -19, -1376], [783, -20, -1376], false);
    assert!(!run.actor.pack.items.belt.contains(&Some(Stack::one(4317))));

    run.select(677);
    let aim = run.aim_at(middle([783, -20, -1376]));
    run.act(aim, Some(Command::Use));
    for _ in 0..32 {
        run.until(run.life.time + 1);
        run.act(aim, None);
    }
    assert_eq!(run.actor.pack.items.belt[aim.slot], None);
    assert_eq!(at(&mut run.world, CAGE), BREEZE.trial_pose(false, 5));
    run.win_key(123_455, true);
    run.unlock(123_680, [784, -13, -1379], [784, -14, -1378], true);
    assert!(run.actor.pack.items.belt.contains(&Some(Stack::one(4317))));
}
