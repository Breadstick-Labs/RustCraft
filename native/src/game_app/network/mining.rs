//! One visual swing. Terrain, wear, drops and completion belong to the host.
use super::{Block, Desktop, Edit, Input, Instant, input};
use rustcraft_net::TICK_DURATION;
use rustcraft_survival::life::{Cell, Command};

#[derive(Clone, Copy, PartialEq, Eq)]
struct Target {
    cell: Cell,
    material: Block,
    slot: u8,
    tool: Option<(u16, u64)>,
}

struct Swing {
    target: Target,
    sequence: u64,
    last: Instant,
    progress: f32,
    accepted: bool,
}

#[derive(Default)]
pub(super) struct Mining {
    swing: Option<Swing>,
    pub grounded: bool,
    pub delay: u8,
}

impl Mining {
    fn sample(
        &mut self,
        now: Instant,
        sequence: u64,
        target: Option<(Target, f32)>,
        pressed: bool,
    ) {
        let Some((key, step)) = target else {
            self.swing = None;
            return;
        };
        if !pressed
            && let Some(s) = &mut self.swing
            && s.target == key
        {
            // A denied swing stays quiet until a fresh edge or real progress.
            if s.progress > 0. {
                let ticks = now
                    .saturating_duration_since(s.last)
                    .div_duration_f32(TICK_DURATION);
                s.progress = (s.progress + ticks * step).min(1.);
            }
            s.last = now;
            return;
        }
        self.swing = Some(Swing {
            target: key,
            sequence,
            last: now,
            progress: step,
            accepted: false,
        });
        #[cfg(feature = "interaction-trace")]
        if key.cell == [8, 120, 5] && key.material == Block::Dirt {
            crate::interaction::mark("predict", 2, 0);
        }
    }

    pub(super) fn reconcile(
        &mut self,
        through: u64,
        cell: Option<Cell>,
        progress: f32,
        material: Option<Block>,
        delay: u8,
    ) {
        if self.swing.as_ref().is_some_and(|s| through < s.sequence) {
            return;
        }
        self.delay = delay;
        let Some(s) = &mut self.swing else { return };
        let valid = Some(s.target.cell) == cell
            && progress > 0.
            && material.is_some_and(|block| block.mining_state() == s.target.material);
        #[cfg(feature = "interaction-trace")]
        if s.target.cell == [8, 120, 5] && s.target.material == Block::Dirt && !s.accepted {
            if valid {
                crate::interaction::mark("confirm", 2, 0);
            } else if s.progress > 0. {
                crate::interaction::mark("rollback", 2, 0);
            }
        }
        if valid {
            // The view generally trails local progress by one round trip.
            s.accepted = true;
            s.progress = s.progress.max(progress);
        } else {
            s.progress = 0.;
        }
    }

    pub(super) fn cell(&self) -> Option<Cell> {
        self.swing.as_ref().map(|s| s.target.cell)
    }

    pub(super) fn progress(&self, cell: Option<Cell>) -> Option<f32> {
        self.swing
            .as_ref()
            .filter(|s| Some(s.target.cell) == cell)
            .map(|s| s.progress)
    }
}

// The attack ray extends to the selected surface. Name labels have a
// shorter reach and cannot establish that this block is unobstructed.
fn clear_ray(
    life: &super::Life,
    remote: Option<&[super::ActorView]>,
    world: &mut super::World,
    player: &super::Player,
    cell: Cell,
) -> bool {
    let eye = player.eye().to_array();
    let direction = player.forward().to_array();
    rustcraft_voxel::player::surface_distance(world, cell, eye, direction).is_some_and(|distance| {
        match remote {
            Some(actors) => super::ActorView::aimed(actors, eye, direction, distance).is_none(),
            None => life.creature_target(eye, direction, distance).is_none(),
        }
    })
}

impl Desktop {
    fn mining_target(&mut self, input: Input, pressed: bool) -> Option<(Target, f32)> {
        let Some(Edit::Mine(cell)) = input.edit else {
            return None;
        };
        if !self.input.mine_held
            || input::locked(&self.explorer)
            || self.explorer.interaction.resting()
            || self.explorer.mount.is_some()
            || (!pressed && self.remote.mining.delay > 1)
        {
            return None;
        }
        let mut player = self.aiming_view();
        player.slot = usize::from(input.slot);
        let material = self.world.loaded_block(cell)?.mining_state();
        if !clear_ray(
            &self.life,
            self.online.playing.then_some(&self.subjects),
            &mut self.world,
            &player,
            cell,
        ) {
            return None;
        }
        let step = self.explorer.mining_increment(
            &mut self.world,
            &player,
            cell,
            if self.online.playing {
                self.remote.mining.grounded
            } else {
                self.player.grounded()
            },
            if self.online.playing {
                self.remote.elixirs.mining_fatigue != 0
            } else {
                self.life.mining_fatigue(self.explorer.owner) != 0
            },
        )?;
        let tool = self.explorer.pack.items.belt[player.slot].map(|s| (s.id, s.meta));
        Some((
            Target {
                cell,
                material,
                slot: input.slot,
                tool,
            },
            step,
        ))
    }

    pub(in crate::game_app) fn predict_mining(&mut self, input: Input, sequence: u64) {
        let press = matches!(input.command, Some(Command::Attack));
        let target = self.mining_target(input, press);
        let now = Instant::now();
        let mining = &mut self.remote.mining;
        if press {
            mining.delay = 0;
        }
        mining.sample(now, sequence, target, press);
        let current = match input.edit {
            Some(Edit::Mine(c)) => Some(c),
            _ => None,
        };
        self.mining_feedback(current);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_creature_beyond_the_name_label_range_still_intercepts_a_swing() {
        use rustcraft_survival::life::{Body, Creature, Life};
        use rustcraft_voxel::{Generator, World, player::Player};
        let mut world = World::with_generator(70, Generator::End);
        let mut life = Life::default();
        let mut p = Player::new(70);
        p.feet = [0.5, 100., 0.5];
        p.yaw = 0.;
        p.pitch = 0.;
        world.set(0, 101, -5, Block::Dirt);
        let empty = Life::default();
        life.entity([0.5, 100., -3.5], Body::Creature(Creature::Skeleton), 20);
        let actors = life.visible(p.feet);
        assert_eq!(actors.len(), 1);
        for (local, snapshot, clear) in [
            (&empty, None, true),
            (&life, None, false),
            (&empty, Some(actors.as_slice()), false),
            (&life, Some(&[][..]), true),
        ] {
            assert_eq!(
                clear_ray(local, snapshot, &mut world, &p, [0, 101, -5]),
                clear
            );
        }
        world.set(0, 101, -2, Block::Stone);
        assert!(clear_ray(&life, None, &mut world, &p, [0, 101, -2]));
        assert!(clear_ray(
            &empty,
            Some(&actors),
            &mut world,
            &p,
            [0, 101, -2]
        ));
    }

    const DIRT: Target = Target {
        cell: [1, 2, 3],
        material: Block::Dirt,
        slot: 0,
        tool: None,
    };

    #[test]
    fn local_cracks_lead_the_ack_and_cancel_without_authoritative_mutation() {
        let now = Instant::now();
        let mut m = Mining::default();
        let hit = Some((DIRT, 0.1));
        m.sample(now, 4, hit, true);
        assert_eq!(m.progress(Some(DIRT.cell)), Some(0.1));
        m.reconcile(3, None, 0., None, 5);
        assert_eq!(m.delay, 0);
        m.sample(now + TICK_DURATION * 3, 9, hit, false);
        m.reconcile(4, Some(DIRT.cell), 0.1, Some(Block::Dirt), 0);
        assert!((m.progress(Some(DIRT.cell)).unwrap() - 0.4).abs() < 1e-5);
        m.sample(now + TICK_DURATION * 4, 10, None, false);
        m.reconcile(9, Some(DIRT.cell), 0.5, Some(Block::Dirt), 0);
        assert_eq!(m.cell(), None);
    }

    #[test]
    fn target_tool_slot_and_fresh_press_each_start_new_work() {
        let mut m = Mining::default();
        let now = Instant::now();
        let mut next = DIRT;
        for i in 0..6 {
            match i {
                1 => next.cell[0] += 1,
                2 => next.tool = Some((256, 1)),
                3 => next.tool = Some((256, 2)),
                4 => next.slot = 1,
                _ => {}
            }
            m.sample(
                now + TICK_DURATION * i,
                u64::from(i + 2),
                Some((next, 0.1)),
                i == 5,
            );
            m.reconcile(u64::from(i + 1), Some(next.cell), 0.9, Some(Block::Dirt), 0);
            assert_eq!(m.progress(Some(next.cell)), Some(0.1));
        }
    }

    #[test]
    fn another_player_breaking_the_target_or_a_rejection_stops_feedback() {
        for material in [Block::Air, Block::Stone, Block::Dirt] {
            let now = Instant::now();
            let mut m = Mining::default();
            m.sample(now, 1, Some((DIRT, 0.1)), true);
            m.reconcile(1, None, 0., Some(material), 0);
            m.sample(now + TICK_DURATION, 2, Some((DIRT, 0.1)), false);
            assert_eq!(m.progress(Some(DIRT.cell)), Some(0.));
            m.sample(now + TICK_DURATION * 2, 3, Some((DIRT, 0.1)), true);
            assert_eq!(m.progress(Some(DIRT.cell)), Some(0.1));
        }
    }
}
