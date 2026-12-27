//! Independent LZ4 blocks for snapshots. A slow connection never creates
//! a dependency on the previous view. Requests and login remain unchanged.
use super::{Frame, MAX_FRAME, MAX_WEB_PACKET, Result, ensure};
use anyhow::Context;
use lz4_flex::block;

#[cfg(not(target_arch = "wasm32"))]
pub(super) const FLAG: u32 = 1 << 31;

#[cfg(not(target_arch = "wasm32"))]
pub(crate) fn pack(data: &[u8]) -> Option<Vec<u8>> {
    // Small updates already fit in one datagram. Avoid growing noisy blocks.
    if data.len() < 1024 {
        return None;
    }
    let block = block::compress_prepend_size(data);
    (block.len() < data.len()).then_some(block)
}

pub(crate) fn expand(data: &[u8], limit: usize) -> Result<Vec<u8>> {
    let (size, input) = block::uncompressed_size(data)?;
    ensure!(size <= limit, "Expanded frame too large");
    let mut output = vec![0; size];
    ensure!(
        block::decompress_into(input, &mut output)? == size,
        "Incorrect expanded frame length"
    );
    Ok(output)
}

#[cfg(not(target_arch = "wasm32"))]
pub(super) fn header(raw: u32, limit: usize, compact: bool) -> Result<(usize, bool)> {
    let packed = raw & FLAG != 0;
    ensure!(!packed || compact, "Unexpected compressed packet");
    let len = (raw & !FLAG) as usize;
    ensure!(len <= limit, "Frame too large");
    Ok((len, packed))
}

// QUIC has a length prefix with a free high bit. WebSockets already carry
// the length. Append one byte so the raw path never has to shift its buffer.
const RAW: u8 = 0;
const LZ4: u8 = 1;

impl Frame {
    #[cfg(not(target_arch = "wasm32"))]
    pub(crate) fn web_packet(&self) -> Result<Vec<u8>> {
        let bytes = postcard::to_allocvec(&self.scene())?;
        ensure!(bytes.len() <= MAX_FRAME, "Frame too large");
        let (mut data, tag) = match pack(&bytes) {
            Some(data) => (data, LZ4),
            None => (bytes, RAW),
        };
        data.push(tag);
        Ok(data)
    }

    pub fn from_web_packet(packet: &[u8]) -> Result<Self> {
        ensure!(packet.len() <= MAX_WEB_PACKET, "Frame too large");
        let (&tag, bytes) = packet.split_last().context("Missing frame codec")?;
        let raw;
        let payload = match tag {
            RAW => bytes,
            LZ4 => {
                raw = expand(bytes, MAX_FRAME)?;
                raw.as_slice()
            }
            _ => anyhow::bail!("Unknown frame codec"),
        };
        let (scene, rest) = postcard::take_from_bytes(payload)?;
        ensure!(rest.is_empty(), "Unexpected trailing frame bytes");
        Self::from_scene(scene).context("Invalid world view")
    }
}

#[cfg(all(test, not(target_arch = "wasm32")))]
mod tests {
    use super::*;
    #[test]
    fn web_rejects_unknown_missing_and_oversized_packets() {
        for invalid in [&[][..], &[2], &[RAW], &[LZ4], &[1, 2, 3, LZ4]] {
            assert!(Frame::from_web_packet(invalid).is_err());
        }
        let mut header = (MAX_FRAME as u32 + 1).to_le_bytes().to_vec();
        header.push(LZ4);
        assert!(Frame::from_web_packet(&header).is_err());
        assert!(Frame::from_web_packet(&vec![RAW; MAX_WEB_PACKET + 1]).is_err());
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
