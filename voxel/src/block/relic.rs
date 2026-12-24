//! The fourteen launch-52 chamber cages are stable species selectors.
//! New chambers keep their phase on the voxel, including for late subscribers.
use super::Block;

impl Block {
    pub(crate) const fn cage_or_vault(self) -> bool {
        matches!(self.launch_id(), 52 | 4318 | 4319)
    }

    pub(crate) const fn indexed_device(self) -> bool {
        self.configured_spawner() || matches!(self.launch_id(), 4318 | 4319)
    }

    /// Convert only the configured trial cages, never a generic dungeon cage.
    pub fn as_trial_spawner(self) -> Option<Self> {
        self.trial_spawner().then(|| self.trial_pose(false, 1))
    }

    /// Phase 0 is an empty cage. Phases 1–5 are waiting for players, active,
    /// waiting for rewards, ejecting, and cooling down. An egg placed by a
    /// player uses EmptySpawner as its selector and stores its meta on the host.
    pub const fn trial_state(self) -> Option<(Self, bool, u8)> {
        if self.launch_id() != 4318 {
            return None;
        }
        let index = self as usize - Self::TrialSpawner as usize;
        if index < 2 {
            return Some((Self::TrialSpawner, index == 1, 0));
        }
        let pose = index - 2;
        let cage = if pose / 10 == 14 {
            Self::EmptySpawner
        } else {
            Self::ALL[Self::TrialZombieSpawner as usize + pose / 10]
        };
        Some((cage, pose % 10 >= 5, (pose % 5 + 1) as u8))
    }

    /// Construct a phase from a selector returned by trial_state.
    pub fn trial_pose(self, ominous: bool, phase: u8) -> Self {
        let base = Self::TrialSpawner as usize;
        if phase == 0 {
            return Self::ALL[base + usize::from(ominous)];
        }
        assert!(phase <= 5);
        let species = if self == Self::EmptySpawner {
            14
        } else {
            assert!(self.trial_spawner());
            self as usize - Self::TrialZombieSpawner as usize
        };
        Self::ALL[base + 1 + species * 10 + usize::from(ominous) * 5 + usize::from(phase)]
    }

    /// Clockwise from north. Phases are inactive, active, unlocking, ejecting.
    pub const fn vault(facing: u8, ominous: bool, phase: u8) -> Self {
        assert!(facing < 4 && phase < 4);
        Self::ALL
            [Self::Vault as usize + facing as usize + 4 * ominous as usize + 8 * phase as usize]
    }

    pub const fn vault_state(self) -> Option<(u8, bool, u8)> {
        if self.launch_id() != 4319 {
            return None;
        }
        let index = (self as usize - Self::Vault as usize) as u8;
        Some((index % 4, index & 4 != 0, index / 8))
    }
}

#[test]
fn relic_poses_keep_chamber_species_and_portable_identity() {
    for &b in Block::ALL {
        assert_eq!(b.as_trial_spawner().is_some(), b.trial_spawner());
        if let Some(trial) = b.as_trial_spawner() {
            assert_eq!(b.launch_id(), 52);
            assert_eq!(trial.trial_state(), Some((b, false, 1)));
        }
        if let Some((cage, ominous, phase)) = b.trial_state() {
            assert_eq!(cage.trial_pose(ominous, phase), b);
            assert_eq!(b.variant(), 0);
            assert_eq!(
                b.emission(),
                match phase {
                    1 => 4,
                    2..=4 => 8,
                    _ => 0,
                }
            );
        }
        if let Some((turn, ominous, phase)) = b.vault_state() {
            assert_eq!(Block::vault(turn, ominous, phase), b);
            assert_eq!(b.variant(), 0);
            assert_eq!(b.emission(), if phase == 0 { 6 } else { 12 });
            assert_eq!(b.facing([1., 0., 0.]), Block::vault(3, ominous, phase));
        }
    }
    let b = Block::HeavyCore;
    assert!(b.can_waterlog() && b.with_waterlogged(true).is_waterlogged());
    for wet in [false, true] {
        let pose = b.with_waterlogged(wet);
        let shape = crate::shape::at(pose, [Block::Air; 4], true);
        assert_eq!(shape.parts().len(), 1);
        assert_eq!(shape.parts()[0].min, [4, 0, 4]);
        assert_eq!(shape.parts()[0].max, [12, 8, 12]);
        assert_eq!(shape.parts(), crate::shape::item(pose).parts());
        assert!(!crate::shape::full_face(pose, [0, -1, 0]));
    }
}
