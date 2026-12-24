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

    fn win_key(&mut self, start: u64, ominous: bool) {
        self.until(start - 1);
        self.avatar.feet = standing_on(&mut self.world, [792, -21, -1369]).unwrap();
        self.select(663);
        self.until(start);
        // Deliver the new hand before combat. The preceding bottle use
        // leaves the rematch sword uncharged until the switch is observed.
        let ready = self.aim_at(middle(CAGE));
        self.act(ready, None);
        assert_eq!(at(&mut self.world, CAGE), BREEZE.trial_pose(ominous, 2));
        let before = self.actor.journal.kills;
        // Three fully charged Sharpness II hits defeat a Breeze. Keep
        // at least twelve ticks between swings even when changing targets.
        // The last blow sets the seeded key draw in each wave.
        let swings: &[u64] = if ominous {
            &[20, 32, 44, 92, 104, 119]
        } else {
            &[20, 32, 53, 65, 77, 89]
        };
        let mut defeated = BTreeSet::new();
        for offset in 20..=*swings.last().unwrap() {
            self.until(start + offset);
            let Some(breeze) = self
                .life
                .entities
                .iter()
                .find(|e| matches!(e.body, Body::Creature(Creature::Breeze)))
            else {
                assert!(!swings.contains(&offset), "no Breeze at {}", self.life.time);
                continue;
            };
            let (id, feet, health) = (breeze.id, breeze.at, breeze.health);
            let aim = self.aim_at(above(feet, 0.9));
            if swings.contains(&offset) {
                self.act(aim, Some(Command::Attack));
                let remaining = self
                    .life
                    .entities
                    .iter()
                    .find(|e| e.id == id)
                    .map_or(0, |e| e.health);
                assert_eq!(
                    remaining,
                    health - 10,
                    "at {offset} from {:?} to {feet:?}, ominous {ominous}",
                    self.avatar.feet
                );
                if remaining == 0 {
                    defeated.insert(id);
                }
            }
            // Circle the edge of the stairs to keep the retreating
            // Breeze in reach without placing the player through a wall.
            if ominous && (33..44).contains(&offset) {
                self.avatar.yaw = std::f32::consts::FRAC_PI_2;
                self.avatar
                    .step(&mut self.world, [0., 1.].into(), false, 0.05);
            } else if dist(self.avatar.feet, feet) > 1.8 * 1.8 {
                self.avatar
                    .step(&mut self.world, [0., 1.].into(), false, 0.05);
            }
        }
        assert_eq!(defeated.len(), 2);
        assert!(self.actor.journal.kills >= before + 2);
        let end = start + swings.last().unwrap() + 1;
        self.until(end);
        assert_eq!(at(&mut self.world, CAGE), BREEZE.trial_pose(ominous, 3));

        // Walk back to the cage in time to collect the reward.
        let pickup = standing_on(&mut self.world, [792, -21, -1369]).unwrap();
        for tick in 1..=60 {
            if dist(self.avatar.feet, pickup) < 0.09 {
                break;
            }
            self.aim_at(pickup);
            self.avatar
                .step(&mut self.world, [0., 1.].into(), false, 0.05);
            self.until(end + tick);
        }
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
        // A quit after pickup must preserve the actual key in the pack,
        // independently of the earlier reload during the pending payout.
        self.actor = serde_json::from_slice(&serde_json::to_vec(&self.actor).unwrap()).unwrap();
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
    for version in [Generator::Trials, Generator::Watersheds] {
        earn_trial_keys(version);
    }
}

fn earn_trial_keys(version: Generator) {
    // Choose favorable encounter and opening times. Only gear and safe
    // standing positions are supplied. The walking route is tested separately.
    let mut run = Run {
        life: Life {
            time: 123_077,
            ..Default::default()
        },
        world: World::with_generator(3905553, version),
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
