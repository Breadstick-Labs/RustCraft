//! Independent LZ4 blocks for negotiated native snapshots. Requests, login,
//! WebSockets and legacy frames keep their original length and payload.
use super::{
    BLOCK_PROTOCOL, CAGE_COMPACT_PROTOCOL, CAGE_PROTOCOL, CHEST_PROTOCOL, COMPACT_BLOCK_PROTOCOL,
    COMPACT_PROTOCOL, HEIGHT_COMPACT_PROTOCOL, HEIGHT_PROTOCOL, LANDMARK_COMPACT_PROTOCOL,
    LANDMARK_PROTOCOL, NATURAL_COMPACT_PROTOCOL, NATURAL_PROTOCOL, Result, TRIAL_COMPACT_PROTOCOL,
    TRIAL_PROTOCOL, VEIN_COMPACT_PROTOCOL, VEIN_PROTOCOL, ensure,
};
use lz4_flex::block;

/// Transport preferences never change item support, the scene layout or
/// the protocol used to validate a player's actions.
#[derive(Clone, Copy)]
pub(crate) struct FrameProtocol {
    pub(crate) version: u32,
    pub(crate) compact: bool,
}

impl FrameProtocol {
    pub(crate) fn new(version: u32, native: bool) -> Self {
        let plain = match version {
            TRIAL_COMPACT_PROTOCOL if native => TRIAL_PROTOCOL,
            VEIN_COMPACT_PROTOCOL if native => VEIN_PROTOCOL,
            COMPACT_BLOCK_PROTOCOL if native => BLOCK_PROTOCOL,
            HEIGHT_COMPACT_PROTOCOL if native => HEIGHT_PROTOCOL,
            CAGE_COMPACT_PROTOCOL if native => CAGE_PROTOCOL,
            NATURAL_COMPACT_PROTOCOL if native => NATURAL_PROTOCOL,
            LANDMARK_COMPACT_PROTOCOL if native => LANDMARK_PROTOCOL,
            COMPACT_PROTOCOL if native => CHEST_PROTOCOL,
            _ => version,
        };
        Self {
            version: plain,
            compact: plain != version,
        }
    }
}

pub(super) const FLAG: u32 = 1 << 31;

pub(super) fn pack(data: &[u8]) -> Option<Vec<u8>> {
    // Small updates already fit in one datagram. Avoid growing noisy blocks.
    if data.len() < 1024 {
        return None;
    }
    let block = block::compress_prepend_size(data);
    (block.len() < data.len()).then_some(block)
}

pub(super) fn expand(data: &[u8], limit: usize) -> Result<Vec<u8>> {
    let (size, input) = block::uncompressed_size(data)?;
    ensure!(size <= limit, "Expanded frame too large");
    let mut output = vec![0; size];
    ensure!(
        block::decompress_into(input, &mut output)? == size,
        "Incorrect expanded frame length"
    );
    Ok(output)
}

pub(super) fn header(raw: u32, limit: usize, compact: bool) -> Result<(usize, bool)> {
    let packed = raw & FLAG != 0;
    ensure!(!packed || compact, "Unexpected compressed packet");
    let len = (raw & !FLAG) as usize;
    ensure!(len <= limit, "Frame too large");
    Ok((len, packed))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::wire::{MAX_FRAME, Welcome, item_set, previous_protocol};
    use rustcraft_survival::ItemSet;

    #[test]
    fn transport_is_native_only_and_falls_back_to_the_same_scene() {
        let tall = FrameProtocol::new(HEIGHT_COMPACT_PROTOCOL, true);
        assert!(tall.compact);
        assert_eq!(tall.version, HEIGHT_PROTOCOL);
        assert_eq!(previous_protocol(HEIGHT_PROTOCOL), Some(CAGE_PROTOCOL));
        assert_eq!(
            previous_protocol(HEIGHT_COMPACT_PROTOCOL),
            Some(CAGE_COMPACT_PROTOCOL)
        );
        let cages = FrameProtocol::new(CAGE_COMPACT_PROTOCOL, true);
        assert!(cages.compact);
        assert_eq!(cages.version, CAGE_PROTOCOL);
        assert_eq!(item_set(cages.version), ItemSet::Chest);
        assert!(crate::wire::supports_chests(cages.version));
        assert_eq!(
            previous_protocol(CAGE_COMPACT_PROTOCOL),
            Some(NATURAL_COMPACT_PROTOCOL)
        );
        assert_eq!(previous_protocol(CAGE_PROTOCOL), Some(NATURAL_PROTOCOL));
        let web = FrameProtocol::new(CAGE_COMPACT_PROTOCOL, false);
        assert!(!web.compact);
        assert!(!crate::wire::supports_emeralds(web.version));
        let natural = FrameProtocol::new(NATURAL_COMPACT_PROTOCOL, true);
        assert!(natural.compact);
        assert_eq!(natural.version, NATURAL_PROTOCOL);
        assert_eq!(
            previous_protocol(NATURAL_COMPACT_PROTOCOL),
            Some(LANDMARK_COMPACT_PROTOCOL)
        );
        assert_eq!(previous_protocol(NATURAL_PROTOCOL), Some(LANDMARK_PROTOCOL));
        let newest = FrameProtocol::new(LANDMARK_COMPACT_PROTOCOL, true);
        assert!(newest.compact);
        assert_eq!(newest.version, LANDMARK_PROTOCOL);
        assert_eq!(item_set(newest.version), ItemSet::Chest);
        assert_eq!(
            previous_protocol(LANDMARK_COMPACT_PROTOCOL),
            Some(COMPACT_PROTOCOL)
        );
        assert_eq!(previous_protocol(LANDMARK_PROTOCOL), Some(CHEST_PROTOCOL));
        let frames = FrameProtocol::new(COMPACT_PROTOCOL, true);
        assert!(frames.compact);
        assert_eq!(frames.version, CHEST_PROTOCOL);
        assert_eq!(item_set(frames.version), ItemSet::Chest);
        // A stale count cannot opt into the scene or inventory by toggling
        // only the terrain or transport bits.
        for native in [false, true] {
            let version = if native {
                TRIAL_COMPACT_PROTOCOL
            } else {
                TRIAL_PROTOCOL
            };
            // Check the published Veins palette, the last state before
            // CakeSix and one unknown future state on both transports.
            let states = rustcraft_voxel::Block::ALL.len() as u32;
            for count in [
                11_658,
                rustcraft_voxel::Block::CakeSix.state_id() as u32,
                rustcraft_voxel::Block::ColdRuinGravel.state_id() as u32,
                states + 1,
            ] {
                let other = (version & !(0xffff << 8)) | (count << 8);
                let frames = FrameProtocol::new(other, native);
                assert!(!frames.compact);
                assert!(!crate::wire::supports_emeralds(frames.version));
                assert!(!crate::wire::supports_blocks(frames.version));
                assert!(!crate::wire::supports_trials(frames.version));
                assert_eq!(item_set(frames.version), ItemSet::Original);
                assert_eq!(previous_protocol(other), None);
            }
        }
        let trials = FrameProtocol::new(TRIAL_COMPACT_PROTOCOL, true);
        assert!(trials.compact);
        assert_eq!(trials.version, TRIAL_PROTOCOL);
        assert_eq!(item_set(trials.version), ItemSet::Current);
        assert_eq!(
            previous_protocol(TRIAL_COMPACT_PROTOCOL),
            Some(VEIN_COMPACT_PROTOCOL)
        );
        assert_eq!(previous_protocol(TRIAL_PROTOCOL), Some(VEIN_PROTOCOL));
        assert!(!FrameProtocol::new(TRIAL_PROTOCOL, true).compact);
        let web_trial = FrameProtocol::new(TRIAL_COMPACT_PROTOCOL, false);
        assert!(!web_trial.compact);
        assert!(!crate::wire::supports_emeralds(web_trial.version));
        let veins = FrameProtocol::new(VEIN_COMPACT_PROTOCOL, true);
        assert!(veins.compact);
        assert_eq!(veins.version, VEIN_PROTOCOL);
        assert_eq!(item_set(veins.version), ItemSet::Current);
        assert_eq!(
            previous_protocol(VEIN_COMPACT_PROTOCOL),
            Some(COMPACT_BLOCK_PROTOCOL)
        );
        assert_eq!(previous_protocol(VEIN_PROTOCOL), Some(BLOCK_PROTOCOL));
        assert!(!FrameProtocol::new(VEIN_PROTOCOL, true).compact);
        let web_veins = FrameProtocol::new(VEIN_COMPACT_PROTOCOL, false);
        assert!(!web_veins.compact);
        assert!(!crate::wire::supports_emeralds(web_veins.version));
        let current = FrameProtocol::new(COMPACT_BLOCK_PROTOCOL, true);
        assert!(current.compact);
        assert_eq!(current.version, BLOCK_PROTOCOL);
        assert_eq!(item_set(current.version), ItemSet::Current);
        assert_eq!(
            previous_protocol(COMPACT_BLOCK_PROTOCOL),
            Some(HEIGHT_COMPACT_PROTOCOL)
        );
        assert_eq!(previous_protocol(BLOCK_PROTOCOL), Some(HEIGHT_PROTOCOL));
        assert!(!FrameProtocol::new(BLOCK_PROTOCOL, true).compact);
        let web_block = FrameProtocol::new(COMPACT_BLOCK_PROTOCOL, false);
        assert!(!web_block.compact);
        assert!(!crate::wire::supports_emeralds(web_block.version));
        assert_eq!(previous_protocol(COMPACT_PROTOCOL), Some(CHEST_PROTOCOL));
        assert!(!Welcome::Rejected("Invalid invite".into()).protocol_rejected());
        assert!(!FrameProtocol::new(CHEST_PROTOCOL, true).compact);
        let web = FrameProtocol::new(COMPACT_PROTOCOL, false);
        assert!(!web.compact);
        assert!(!crate::wire::supports_emeralds(web.version));
    }

    #[test]
    fn independent_blocks_and_raw_fallback() -> Result<()> {
        use rand::{RngCore, SeedableRng, rngs::StdRng};
        let mut noise = [0; 4096];
        StdRng::seed_from_u64(42).fill_bytes(&mut noise);
        assert!(pack(&noise).is_none());
        assert!(pack(&[0; 1023]).is_none());
        for n in [1024, MAX_FRAME] {
            let bytes = vec![7; n];
            let packed = pack(&bytes).unwrap();
            assert!(packed.len() < n);
            assert_eq!(expand(&packed, MAX_FRAME)?, bytes);
        }
        assert_eq!(header(123, MAX_FRAME, true)?, (123, false));
        assert_eq!(header(FLAG | 123, MAX_FRAME, true)?, (123, true));
        Ok(())
    }

    #[test]
    fn both_lengths_are_bounded_before_allocation() {
        assert!(header(FLAG | 1, MAX_FRAME, false).is_err());
        let huge = MAX_FRAME as u32 + 1;
        assert!(header(huge, MAX_FRAME, true).is_err());
        assert!(header(FLAG | huge, MAX_FRAME, true).is_err());
        assert!(expand(&huge.to_le_bytes(), MAX_FRAME).is_err());
        assert!(expand(&[0; 3], MAX_FRAME).is_err());
        let mut data = pack(&[0; 1024]).unwrap();
        assert!(expand(&data[..data.len() - 1], MAX_FRAME).is_err());
        for size in [1_u32, 1023, 1025] {
            data[..4].copy_from_slice(&size.to_le_bytes());
            assert!(expand(&data, MAX_FRAME).is_err());
        }
    }
}
