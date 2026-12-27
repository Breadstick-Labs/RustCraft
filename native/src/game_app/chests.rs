//! Reconcile public inventory viewers once per draw. Lid movement runs on
//! presentation time so opening a menu cannot freeze the hinge.
use super::Desktop;
use crate::chest::{self, center};
use crate::renderer::ChestLids;
use glam::Vec3;
use rustcraft_survival::life::{ActorView, Body, OpenChest};
use rustcraft_voxel::Block;
use web_time::Instant;

#[derive(Default)]
pub(super) struct Lids {
    last: Option<Instant>,
    tracks: Vec<Track>,
}

struct Track {
    key: OpenChest,
    block: Block,
    center: Vec3,
    open: bool,
    phase: f32,
}

impl Track {
    fn angle(&self) -> f32 {
        chest::angle(self.block, self.phase)
    }
}

impl Lids {
    fn advance(
        &mut self,
        keys: &[OpenChest],
        elapsed: f32,
        locate: impl Fn(OpenChest) -> Option<(Block, Vec3)>,
        mut cue: impl FnMut(Block, Vec3, bool),
    ) {
        for &key in keys {
            if !self.tracks.iter().any(|t| t.key == key)
                && let Some((block, center)) = locate(key)
            {
                self.tracks.push(Track {
                    key,
                    block,
                    center,
                    open: false,
                    phase: 0.,
                });
            }
        }
        self.tracks.retain_mut(|track| {
            let Some((block, center)) = locate(track.key) else {
                return false;
            };
            track.center = center;
            track.block = block;
            let open = keys.contains(&track.key);
            if open != track.open {
                cue(block, center, open);
                track.open = open;
            }
            let step = elapsed / chest::duration(block);
            track.phase = (track.phase + if open { step } else { -step }).clamp(0., 1.);
            open || track.phase > 0.
        });
    }

    pub(super) fn blocks(&self) -> ChestLids {
        let mut data = ChestLids::default();
        let blocks = self
            .tracks
            .iter()
            .filter(|t| matches!(t.key, OpenChest::Block(_)) && (!t.block.is_barrel() || t.open));
        for (entry, track) in data.iter_mut().zip(blocks) {
            *entry = chest::transform(track.block, track.center, track.angle());
        }
        data
    }

    pub(super) fn vehicles(&self) -> impl Iterator<Item = (u64, f32)> + '_ {
        self.tracks.iter().filter_map(|t| match t.key {
            OpenChest::Vehicle(id) => Some((id, t.angle())),
            _ => None,
        })
    }
}

fn remote_vehicle(subjects: &[ActorView], id: u64) -> Option<[f32; 3]> {
    subjects.iter().find_map(|view| {
        (view.id == id && matches!(view.body, Body::Vehicle(..))).then_some(view.at)
    })
}

impl Desktop {
    pub(super) fn update_lids(&mut self) {
        let now = Instant::now();
        let dt = self
            .lids
            .last
            .replace(now)
            .map_or(0., |last| (now - last).as_secs_f32());
        let local;
        let keys = if self.online.playing {
            self.remote.open_chests.as_slice()
        } else {
            local = self.life.open_chest(&self.explorer);
            local.as_slice()
        };
        let locate = |key| match key {
            OpenChest::Block(p) => {
                let block = self
                    .world
                    .loaded_block(p)
                    .filter(|b| b.is_chest() || b.is_barrel() || b.is_shulker_box())?;
                Some((block, center(p, block)))
            }
            OpenChest::Vehicle(id) => {
                let at = if self.online.playing {
                    remote_vehicle(&self.subjects, id)?
                } else {
                    self.life.fleet.views().find(|v| v.id == id)?.at
                };
                Some((Block::Chest, Vec3::from(at)))
            }
        };
        self.lids
            .advance(keys, dt.min(0.1), locate, |block, at, open| {
                let gain = (1. - at.distance(self.player.feet.into()) / 16.).max(0.);
                self.audio.chest(block, open, self.prefs.sound * gain);
            });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_moving_remote_lid_uses_the_vehicle_namespace_and_follows_removal() {
        use rustcraft_survival::life::Creature;
        use rustcraft_voxel::vehicles::VehicleKind;
        let mut actors = vec![
            ActorView::staged(
                7,
                [2.; 3],
                Body::Creature(Creature::Cow),
                rustcraft_survival::life::Form::Natural,
            ),
            ActorView::staged(
                7,
                [4.; 3],
                Body::Vehicle(VehicleKind::ChestCart, 0.),
                rustcraft_survival::life::Form::Natural,
            ),
        ];
        let mut lids = Lids::default();
        let mut cues = Vec::new();
        for at in [Some([4.; 3]), Some([5.; 3]), None] {
            if let Some(at) = at {
                actors[1].at = at;
            } else {
                actors.pop();
            }
            lids.advance(
                &[OpenChest::Vehicle(7)],
                0.05,
                |_| Some((Block::Chest, remote_vehicle(&actors, 7)?.into())),
                |_, center, open| cues.push((center, open)),
            );
            assert_eq!(lids.tracks.first().map(|t| t.center.to_array()), at);
        }
        assert_eq!(cues, [(Vec3::splat(4.), true)]);
    }

    #[test]
    fn barrels_only_show_open_caps_while_watched_and_never_drive_the_chest_hinge() {
        let a = OpenChest::Block([-1, 65, -16]);
        let b = OpenChest::Block([0, 65, -16]);
        let chest = OpenChest::Block([1, 65, -16]);
        let mut lids = Lids::default();
        let mut cues = Vec::new();
        let locate = |key| {
            let OpenChest::Block(at) = key else {
                return None;
            };
            let block = if key == chest {
                Block::Chest
            } else {
                Block::Barrel
            };
            Some((block, center(at, block)))
        };
        for (keys, owners) in [
            (&[a, a, b, chest][..], &[-0.5, 0.5][..]),
            (&[a, chest][..], &[-0.5][..]),
            (&[chest][..], &[][..]),
        ] {
            lids.advance(keys, 0.05, locate, |block, _, open| {
                cues.push((block, open))
            });
            let transforms = lids.blocks();
            for (i, x) in owners.iter().enumerate() {
                assert_eq!(transforms[i], [[*x, 65.5, -15.5, -1.], [0.; 4]]);
            }
            let index = owners.len();
            assert_eq!(transforms[index][0], [1.5, 65.5, -15.5, 0.5]);
            assert!(transforms[index][1][2] > 0.);
            assert_eq!(transforms[index + 1], [[0.; 4]; 2]);
        }
        assert_eq!(
            cues,
            [
                (Block::Barrel, true),
                (Block::Barrel, true),
                (Block::Chest, true),
                (Block::Barrel, false),
                (Block::Barrel, false)
            ]
        );
    }

    #[test]
    fn chest_lids_share_one_hinge_and_one_sound_until_the_last_viewer_leaves() {
        let p = [-1, 67, 15];
        for turn in 0..4 {
            let b = Block::Chest.chest_pose(turn, 1);
            let (q, mate) = b.chest_partner(p).unwrap();
            assert_eq!(center(p, b), center(q, mate));
            let key = OpenChest::Block(p);
            let mut lids = Lids::default();
            let mut sounds = Vec::new();
            let locate = |_| Some((b, center(p, b)));
            let mut cue = |_, _, open| sounds.push(open);
            lids.advance(&[key, key], 0.1, locate, &mut cue);
            let first = lids.blocks()[0][1][2];
            assert!(first > 0. && first < 1.);
            lids.advance(&[key], 0.3, locate, &mut cue);
            let data = lids.blocks();
            assert_eq!(data[0][0][3], 1.);
            assert_eq!(data[0][1][2], 1.);
            assert_eq!(data[1][0][3], 0.);
            lids.advance(&[], 0.1, locate, &mut cue);
            assert!(lids.blocks()[0][1][2] < 1.);
            lids.advance(&[], 0.3, locate, &mut cue);
            assert!(lids.tracks.is_empty());
            assert_eq!(sounds, [true, false]);
        }
    }
}

#[test]
fn shulker_viewers_share_one_lift_through_reversal_and_removal() {
    use rustcraft_survival::life::OpenChest;
    let p = [-16, -50, 15];
    let key = OpenChest::Block(p);
    for &b in Block::ALL.iter().filter(|b| b.is_shulker_box()) {
        let mut lids = Lids::default();
        let mut sounds = Vec::new();
        let mut tick = |keys: &[OpenChest], dt| {
            lids.advance(
                keys,
                dt,
                |_| Some((b, center(p, b))),
                |_, _, open| sounds.push(open),
            );
            lids.blocks()[0]
        };
        let [base, motion] = tick(&[key, key], 0.25);
        assert_eq!(base, [-15.5, -49.5, 15.5, -1.]);
        assert_eq!(motion[..3], b.shulker_face().map(|n| n as f32));
        assert_eq!(motion[3], 0.5);
        assert_eq!(tick(&[key], 0.25)[1][3], 1.);
        assert_eq!(tick(&[], 0.125)[1][3], 0.75);
        assert_eq!(tick(&[key], 0.125)[1][3], 1.);
        assert_eq!(tick(&[], 0.5)[0][3], 0.);
        assert_eq!(sounds, [true, false, true, false]);
        lids.advance(&[key], 0.25, |_| Some((b, center(p, b))), |_, _, _| {});
        lids.advance(&[key], 0.25, |_| None, |_, _, _| panic!("removed box"));
        assert!(lids.tracks.is_empty());
    }
}
