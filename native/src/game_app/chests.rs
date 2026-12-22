//! Reconcile public inventory viewers once per draw. Lid movement runs on
//! presentation time so opening a menu cannot freeze the hinge.
use super::Desktop;
use crate::renderer::ChestLids;
use glam::Vec3;
use rustcraft_survival::life::{Body, OpenChest};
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
        (1. - (1. - self.phase).powi(3)) * std::f32::consts::FRAC_PI_2
    }
}

fn center(p: [i32; 3], block: Block) -> Vec3 {
    let delta = block.chest_partner([0; 3]).map_or([0; 3], |(d, _)| d);
    Vec3::from(p.map(|n| n as f32)) + (Vec3::ONE + Vec3::from(delta.map(|n| n as f32))) * 0.5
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
            let step = elapsed / 0.28;
            track.phase = (track.phase + if open { step } else { -step }).clamp(0., 1.);
            open || track.phase > 0.
        });
    }

    pub(super) fn blocks(&self) -> ChestLids {
        let mut data = ChestLids::default();
        let blocks = self
            .tracks
            .iter()
            .filter(|t| matches!(t.key, OpenChest::Block(_)));
        for (entry, track) in data.iter_mut().zip(blocks) {
            let [x, _, z] = track.block.chest_front();
            let (sin, cos) = track.angle().sin_cos();
            let width = if track.block.chest_side() == 0 {
                0.5
            } else {
                1.
            };
            *entry = [
                track.center.extend(width).to_array(),
                [x as f32, z as f32, sin, cos],
            ];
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
                let block = self.world.loaded_block(p).filter(|b| b.is_chest())?;
                Some((block, center(p, block)))
            }
            OpenChest::Vehicle(id) => {
                let at = if self.online.playing {
                    self.life
                        .entities
                        .iter()
                        .find(|e| e.id == id && matches!(e.body, Body::Vehicle(..)))?
                        .at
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
